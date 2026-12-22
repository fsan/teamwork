#!/usr/bin/env python3
"""Token-authenticated HTTP(S) egress proxy with a per-agent policy file.

The app writes policies.json (shared volume). Each agent pane receives a unique
proxy token in HTTP_PROXY/HTTPS_PROXY. The proxy enforces `none`, `allowlist`, or
`unrestricted` per token and logs every decision for the web UI.
"""
import base64
import fnmatch
import hashlib
import ipaddress
import json
import os
import select
import socket
import socketserver
import threading
import time
import urllib.parse
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

PROXY_PORT = int(os.environ.get("PROXY_PORT", "8888"))
HEALTH_PORT = int(os.environ.get("HEALTH_PORT", "8088"))
POLICY_FILE = os.environ.get("POLICY_FILE", "/data/policy/policies.json")
LOG_FILE = os.environ.get("LOG_FILE", "/data/policy/access.log.jsonl")
MAX_LOG_BYTES = 5 * 1024 * 1024

_policy_lock = threading.Lock()
_policy_cache = {"mtime": None, "data": {"tokens": {}, "always_allow": [], "model_hosts": []}}
_log_lock = threading.Lock()


def load_policy():
    try:
        mtime = os.stat(POLICY_FILE).st_mtime_ns
    except OSError:
        return {"tokens": {}, "always_allow": [], "model_hosts": []}
    with _policy_lock:
        if _policy_cache["mtime"] == mtime:
            return _policy_cache["data"]
        try:
            with open(POLICY_FILE, "r", encoding="utf-8") as fh:
                data = json.load(fh)
            if not isinstance(data, dict):
                data = {}
        except Exception:
            data = {"tokens": {}, "always_allow": [], "model_hosts": []}
        data.setdefault("tokens", {})
        data.setdefault("always_allow", [])
        data.setdefault("model_hosts", [])
        _policy_cache["mtime"] = mtime
        _policy_cache["data"] = data
        return data


def normalize_host(value):
    host = (value or "").strip().lower()
    if host.startswith("[") and "]" in host:
        host = host[1 : host.index("]")]
    return host


def token_id(token):
    if not token:
        return ""
    return hashlib.sha256(str(token).encode("utf-8")).hexdigest()[:12]


def split_endpoint(entry):
    """Return (host_pattern, port) for a host:port policy entry, or (None, None)."""
    value = str(entry or "").strip().lower()
    if not value:
        return None, None
    if "://" in value:
        try:
            parsed = urllib.parse.urlsplit(value)
            host = normalize_host(parsed.hostname or "")
            port = parsed.port
        except Exception:
            return None, None
        return (host, port) if host and port else (None, None)
    if "/" in value:
        value = value.split("/", 1)[0]
    if value.startswith("["):
        end = value.find("]")
        if end < 0:
            return None, None
        host = value[1:end]
        rest = value[end + 1 :]
        if not rest.startswith(":") or not rest[1:].isdigit():
            return None, None
        return host, int(rest[1:])
    if ":" not in value:
        return None, None
    host, port_s = value.rsplit(":", 1)
    if not port_s.isdigit():
        return None, None
    return normalize_host(host), int(port_s)


def host_pattern_matches(host, pattern):
    host = normalize_host(host)
    pattern = normalize_host(pattern)
    if not host or not pattern:
        return False
    if pattern.startswith("*."):
        base = pattern[2:]
        return host == base or host.endswith("." + base)
    if "*" in pattern:
        return fnmatch.fnmatchcase(host, pattern)
    if pattern.startswith("."):
        base = pattern.lstrip(".")
        return host == base or host.endswith("." + base)
    return host == pattern or host.endswith("." + pattern)


def host_matches(host, entries):
    host = normalize_host(host)
    for raw in entries or []:
        entry = str(raw or "").strip().lower()
        if not entry:
            continue
        if "://" in entry:
            entry = entry.split("://", 1)[1]
        if "/" in entry:
            entry = entry.split("/", 1)[0]
        if entry.startswith("*."):
            base = entry[2:]
            if host == base or host.endswith("." + base):
                return True
        elif "*" in entry:
            if fnmatch.fnmatchcase(host, entry):
                return True
        elif entry.startswith("."):
            base = entry.lstrip(".")
            if host == base or host.endswith("." + base):
                return True
        else:
            if host == entry or host.endswith("." + entry):
                return True
    return False


def endpoint_matches(host, port, entries):
    host = normalize_host(host)
    try:
        port = int(port)
    except Exception:
        return False
    for raw in entries or []:
        pattern, entry_port = split_endpoint(raw)
        if pattern is None or entry_port != port:
            continue
        if host_pattern_matches(host, pattern):
            return True
    return False


def is_public_ip(address):
    try:
        ip = ipaddress.ip_address(str(address).split("%", 1)[0])
    except ValueError:
        return False
    return bool(
        ip.is_global
        and not ip.is_private
        and not ip.is_loopback
        and not ip.is_link_local
        and not ip.is_multicast
        and not ip.is_reserved
        and not ip.is_unspecified
    )


def connect_target(host, port, timeout=20):
    infos = socket.getaddrinfo(host, port, type=socket.SOCK_STREAM)
    targets = []
    for family, socktype, proto, _canon, sockaddr in infos:
        if not is_public_ip(sockaddr[0]):
            raise ValueError("blocked_private_or_reserved_address")
        targets.append((family, socktype, proto, sockaddr))
    if not targets:
        raise OSError("no addresses resolved")
    last_error = None
    for family, socktype, proto, sockaddr in targets:
        sock = socket.socket(family, socktype, proto)
        try:
            sock.settimeout(timeout)
            sock.connect(sockaddr)
            return sock
        except OSError as exc:
            last_error = exc
            try:
                sock.close()
            except OSError:
                pass
    raise last_error or OSError("connection failed")


def parse_auth_token(headers):
    raw = None
    for key, value in headers:
        if key.lower() == "proxy-authorization":
            raw = value
            break
    if not raw:
        # Allow explicit token header for clients that don't support proxy auth.
        for key, value in headers:
            if key.lower() == "x-egress-token":
                return value.strip()
        return None
    parts = raw.strip().split(None, 1)
    if len(parts) == 2 and parts[0].lower() == "basic":
        try:
            decoded = base64.b64decode(parts[1]).decode("utf-8", "replace")
            if ":" in decoded:
                user, _password = decoded.split(":", 1)
                return user.strip() or None
            return decoded.strip() or None
        except Exception:
            return None
    if len(parts) == 2 and parts[0].lower() == "bearer":
        return parts[1].strip() or None
    return None


def authorize(token, host, port):
    data = load_policy()
    always = [normalize_host(h) for h in data.get("always_allow", [])]
    host_norm = normalize_host(host)
    if token:
        entry = data.get("tokens", {}).get(token)
    else:
        entry = None
    tid = token_id(token)
    if entry is None:
        return False, {"policy": "unknown", "reason": "unknown_or_missing_token", "token": tid, "agent": None}
    policy_mode = entry.get("policy", "allowlist")
    allow = entry.get("allow", [])
    model_hosts = data.get("model_hosts", [])
    try:
        port_num = int(port)
    except Exception:
        port_num = -1
    # Model endpoints are exact host:port pairs and still obey the agent's
    # policy mode (a `none` agent must never reach any network endpoint).
    if policy_mode != "none" and endpoint_matches(host_norm, port_num, model_hosts):
        allowed = True
        reason = "model_endpoint"
    elif policy_mode == "unrestricted":
        allowed = True
        reason = "unrestricted"
    elif policy_mode == "none":
        allowed = False
        reason = "no_internet"
    elif policy_mode == "allowlist":
        if host_norm in always:
            allowed = True
            reason = "always_allow"
        elif host_matches(host_norm, always):
            allowed = True
            reason = "always_allow"
        elif host_matches(host_norm, allow):
            allowed = True
            reason = "allowlist_match"
        else:
            allowed = False
            reason = "not_in_allowlist"
    else:
        allowed = False
        reason = "unknown_policy"
    return allowed, {
        "policy": policy_mode,
        "reason": reason,
        "token": tid,
        "agent": entry.get("agent"),
        "chat_id": entry.get("chat_id"),
    }


def log_decision(host, port, allowed, meta):
    entry = {
        "ts": int(time.time() * 1000),
        "host": host,
        "port": port,
        "allowed": bool(allowed),
        "policy": meta.get("policy"),
        "reason": meta.get("reason"),
        "token": meta.get("token"),
        "agent": meta.get("agent"),
        "chat_id": meta.get("chat_id"),
    }
    try:
        os.makedirs(os.path.dirname(LOG_FILE), exist_ok=True)
        with _log_lock:
            try:
                if os.path.getsize(LOG_FILE) > MAX_LOG_BYTES:
                    backup = LOG_FILE + ".1"
                    try:
                        os.replace(LOG_FILE, backup)
                    except OSError:
                        pass
            except OSError:
                pass
            fd = os.open(LOG_FILE, os.O_WRONLY | os.O_CREAT | os.O_APPEND, 0o600)
            os.chmod(LOG_FILE, 0o600)
            with os.fdopen(fd, "a", encoding="utf-8") as fh:
                fh.write(json.dumps(entry) + "\n")
    except Exception:
        pass


def read_headers(conn, limit=65536):
    data = b""
    while b"\r\n\r\n" not in data:
        chunk = conn.recv(4096)
        if not chunk:
            break
        data += chunk
        if len(data) > limit:
            raise ValueError("headers too large")
    if b"\r\n\r\n" not in data:
        return None, b"", b""
    head, rest = data.split(b"\r\n\r\n", 1)
    lines = head.decode("iso-8859-1", "replace").split("\r\n")
    request_line = lines[0]
    headers = []
    for line in lines[1:]:
        if ":" in line:
            k, v = line.split(":", 1)
            headers.append((k.strip(), v.strip()))
    return request_line, headers, rest


def parse_hostport(value, default_port):
    value = value.strip()
    if value.startswith("["):
        end = value.find("]")
        if end < 0:
            return value, default_port
        host = value[1:end]
        rest = value[end + 1 :]
        if rest.startswith(":") and rest[1:].isdigit():
            return host, int(rest[1:])
        return host, default_port
    if ":" in value:
        host, port_s = value.rsplit(":", 1)
        if port_s.isdigit():
            return host, int(port_s)
    return value, default_port


def relay(a, b):
    sockets = [a, b]
    try:
        while True:
            readable, _, _ = select.select(sockets, [], [], 60)
            if not readable:
                # Keep idle tunnels alive; TLS connections may be long-lived.
                continue
            for sock in readable:
                other = b if sock is a else a
                try:
                    data = sock.recv(65536)
                except Exception:
                    return
                if not data:
                    return
                try:
                    other.sendall(data)
                except Exception:
                    return
    finally:
        for sock in (a, b):
            try:
                sock.close()
            except Exception:
                pass


def deny_response(conn, meta):
    body = f"Blocked by egress policy: {meta.get('reason', 'denied')}\n".encode()
    head = (
        "HTTP/1.1 403 Forbidden\r\n"
        "Content-Type: text/plain\r\n"
        f"Content-Length: {len(body)}\r\n"
        "Connection: close\r\n\r\n"
    ).encode()
    try:
        conn.sendall(head + body)
    except Exception:
        pass


def handle_connect(conn, host, port, headers, rest=b""):
    token = parse_auth_token(headers)
    allowed, meta = authorize(token, host, port)
    log_decision(host, port, allowed, meta)
    if not allowed:
        deny_response(conn, meta)
        return
    try:
        upstream = connect_target(host, port, timeout=20)
        upstream.settimeout(None)
    except Exception as exc:
        body = f"Upstream connection failed: {exc}\n".encode()
        head = (
            "HTTP/1.1 502 Bad Gateway\r\n"
            "Content-Type: text/plain\r\n"
            f"Content-Length: {len(body)}\r\n"
            "Connection: close\r\n\r\n"
        ).encode()
        try:
            conn.sendall(head + body)
        except Exception:
            pass
        return
    try:
        conn.sendall(b"HTTP/1.1 200 Connection Established\r\nProxy-Agent: stormo-egress\r\n\r\n")
        if rest:
            upstream.sendall(rest)
    except Exception:
        upstream.close()
        return
    conn.settimeout(None)
    relay(conn, upstream)


def handle_http(conn, method, target, version, headers, rest):
    parsed = urllib.parse.urlsplit(target)
    if parsed.scheme and parsed.hostname:
        host = parsed.hostname
        port = parsed.port or (443 if parsed.scheme == "https" else 80)
        path = parsed.path or "/"
        if parsed.query:
            path += "?" + parsed.query
    else:
        host_header = next((v for k, v in headers if k.lower() == "host"), "")
        host, port = parse_hostport(host_header, 80)
        path = target
    token = parse_auth_token(headers)
    allowed, meta = authorize(token, host, port)
    log_decision(host, port, allowed, meta)
    if not allowed:
        deny_response(conn, meta)
        return
    if parsed.scheme == "https":
        # Plain HTTP request with absolute https target is not proxy-able.
        deny_response(conn, {"reason": "https_requires_CONNECT"})
        return
    try:
        upstream = connect_target(host, port, timeout=20)
    except Exception as exc:
        body = f"Upstream connection failed: {exc}\n".encode()
        head = (
            "HTTP/1.1 502 Bad Gateway\r\n"
            "Content-Type: text/plain\r\n"
            f"Content-Length: {len(body)}\r\n"
            "Connection: close\r\n\r\n"
        ).encode()
        try:
            conn.sendall(head + body)
        except Exception:
            pass
        return
    try:
        out_headers = []
        for k, v in headers:
            lk = k.lower()
            if lk in ("proxy-authorization", "proxy-connection", "connection", "host", "x-egress-token"):
                continue
            out_headers.append((k, v))
        # Force connection close so upstream closes after one response.
        out_headers.append(("Connection", "close"))
        out_headers.append(("Host", host if port in (80, 443) else f"{host}:{port}"))
        req = f"{method} {path} {version}\r\n" + "".join(f"{k}: {v}\r\n" for k, v in out_headers) + "\r\n"
        upstream.sendall(req.encode("iso-8859-1", "replace"))
        if rest:
            upstream.sendall(rest)
    except Exception:
        try:
            upstream.close()
        except Exception:
            pass
        return
    upstream.settimeout(None)
    conn.settimeout(None)
    relay(conn, upstream)


class ProxyHandler(socketserver.BaseRequestHandler):
    def handle(self):
        conn = self.request
        try:
            conn.settimeout(30)
            request_line, headers, rest = read_headers(conn)
            if not request_line:
                return
            parts = request_line.split(" ")
            if len(parts) < 3:
                return
            method, target, version = parts[0], parts[1], parts[2]
            if method.upper() == "CONNECT":
                host, port = parse_hostport(target, 443)
                handle_connect(conn, host, port, headers, rest)
            else:
                handle_http(conn, method, target, version, headers, rest)
        except Exception:
            pass
        finally:
            try:
                conn.close()
            except Exception:
                pass


class ThreadingTCPServer(socketserver.ThreadingTCPServer):
    allow_reuse_address = True
    daemon_threads = True


class HealthHandler(BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def do_GET(self):
        body = json.dumps({"ok": True, "policy_file": POLICY_FILE}).encode()
        self.send_response(200)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)


def main():
    health = ThreadingHTTPServer(("0.0.0.0", HEALTH_PORT), HealthHandler)
    threading.Thread(target=health.serve_forever, daemon=True).start()
    server = ThreadingTCPServer(("0.0.0.0", PROXY_PORT), ProxyHandler)
    print(
        f"egress proxy listening on :{PROXY_PORT}, health :{HEALTH_PORT}, policy={POLICY_FILE}",
        flush=True,
    )
    server.serve_forever()


if __name__ == "__main__":
    main()
