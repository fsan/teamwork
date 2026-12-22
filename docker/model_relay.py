#!/usr/bin/env python3
"""Raw HTTP reverse proxy for the LLM endpoint.

Agents live on an internal Docker network and can only reach the model API via
this relay. It preserves streaming responses (SSE/chunked) by relaying bytes
directly after rewriting the request to the upstream origin.

`UPSTREAM_URL` is tried first. If it is unreachable (connection refused / DNS
failure), the relay falls back to alternate host gateways such as the
`docker-host` extra_hosts alias (which maps to the Docker host gateway), so it
works both with Docker Desktop and on plain Linux Docker where
`host.docker.internal` may not be defined.
"""
import hmac
import ipaddress
import json
import os
import socket
import socketserver
import ssl
import threading
import urllib.parse

PORT = int(os.environ.get("PORT", "18999"))
PRIMARY_URL = os.environ.get("UPSTREAM_URL", "http://host.docker.internal:11434").strip()
FALLBACK_URLS_ENV = os.environ.get("UPSTREAM_FALLBACKS", "")
ROUTES_FILE = os.environ.get("ROUTES_FILE", "/data/relay/routes.json").strip()
TOKEN_FILE = os.environ.get("RELAY_TOKEN_FILE", "/data/relay/relay.token").strip()
MAX_HEADER_BYTES = 64 * 1024
MAX_BODY_BYTES = 32 * 1024 * 1024

_routes_lock = threading.Lock()
_routes_cache = {"mtime": None, "data": {}}


def load_relay_token():
    token = os.environ.get("RELAY_AUTH_TOKEN", "").strip()
    if token:
        return token
    if not TOKEN_FILE:
        return ""
    try:
        with open(TOKEN_FILE, "r", encoding="utf-8") as fh:
            return fh.read().strip()
    except OSError:
        return ""


def safe_upstream_url(raw):
    value = str(raw or "").strip()
    if not value or len(value) > 2048:
        return False
    if any(ord(ch) < 32 or ch.isspace() for ch in value):
        return False
    try:
        parsed = urllib.parse.urlsplit(value)
    except ValueError:
        return False
    if parsed.scheme.lower() not in ("http", "https"):
        return False
    if not parsed.hostname or parsed.username is not None or parsed.password is not None:
        return False
    return True


def is_local_llm_gateway(host, port):
    return host in ("host.docker.internal", "docker-host", "172.17.0.1") and port == 11434


def is_public_ip(raw_ip):
    try:
        ip = ipaddress.ip_address(raw_ip)
    except ValueError:
        return False
    return not (
        ip.is_private
        or ip.is_loopback
        or ip.is_link_local
        or ip.is_multicast
        or ip.is_unspecified
        or ip.is_reserved
    )


def parse_upstream(raw, allow_private=False):
    parsed = urllib.parse.urlsplit(raw)
    scheme = (parsed.scheme or "http").lower()
    host = parsed.hostname or "127.0.0.1"
    port = parsed.port or (443 if scheme == "https" else 80)
    return {
        "url": raw,
        "scheme": scheme,
        "host": host,
        "port": port,
        "allow_private": allow_private or is_local_llm_gateway(host, port),
    }


def candidates_for_url(raw_url, include_env_fallbacks=False, allow_private=False):
    primary = parse_upstream(raw_url, allow_private=allow_private)
    raws = [raw_url]
    if include_env_fallbacks:
        for raw in FALLBACK_URLS_ENV.split(","):
            raw = raw.strip()
            if raw:
                raws.append(raw)
    # Automatic gateway fallbacks for the default local-LLM setup.
    if primary["host"] == "host.docker.internal":
        default_port = 443 if primary["scheme"] == "https" else 80
        suffix = "" if primary["port"] == default_port else f":{primary['port']}"
        raws.append(f"{primary['scheme']}://docker-host{suffix}")
        if primary["port"] == 11434:
            raws.append("http://172.17.0.1:11434")
    candidates = []
    seen = set()
    for raw in raws:
        if raw in seen:
            continue
        seen.add(raw)
        candidates.append(parse_upstream(raw, allow_private=allow_private))
    return candidates


CANDIDATES = candidates_for_url(PRIMARY_URL, include_env_fallbacks=True, allow_private=True)


def resolve_target(cand):
    try:
        infos = socket.getaddrinfo(cand["host"], cand["port"], type=socket.SOCK_STREAM)
    except OSError as exc:
        raise RuntimeError(f"DNS resolution failed for {cand['host']}: {exc}")
    for family, socktype, proto, _canon, sockaddr in infos:
        ip = sockaddr[0]
        if cand.get("allow_private") or is_public_ip(ip):
            return family, socktype, proto, sockaddr
    raise RuntimeError(f"upstream {cand['host']} resolves only to private/reserved addresses")


def load_routes():
    if not ROUTES_FILE:
        return {}
    try:
        mtime = os.stat(ROUTES_FILE).st_mtime_ns
    except OSError:
        return {}
    with _routes_lock:
        if _routes_cache["mtime"] == mtime:
            return _routes_cache["data"]
        try:
            with open(ROUTES_FILE, "r", encoding="utf-8") as fh:
                data = json.load(fh)
            if not isinstance(data, dict):
                data = {}
        except Exception:
            data = {}
        _routes_cache["mtime"] = mtime
        _routes_cache["data"] = data
        return data


def connect_upstream(candidates):
    errors = []
    for cand in candidates:
        sock = None
        try:
            family, socktype, proto, sockaddr = resolve_target(cand)
            sock = socket.socket(family, socktype, proto)
            sock.settimeout(10)
            sock.connect(sockaddr)
            if cand["scheme"] == "https":
                ctx = ssl.create_default_context()
                sock = ctx.wrap_socket(sock, server_hostname=cand["host"])
            sock.settimeout(None)
            return sock, cand
        except Exception as exc:
            if sock is not None:
                try:
                    sock.close()
                except Exception:
                    pass
            errors.append(f"route upstream failed: {exc}")
    raise RuntimeError("; ".join(errors))


def read_headers(conn, limit=MAX_HEADER_BYTES):
    data = b""
    while b"\r\n\r\n" not in data:
        chunk = conn.recv(4096)
        if not chunk:
            break
        data += chunk
        if len(data) > limit:
            raise ValueError("headers too large")
    if b"\r\n\r\n" not in data:
        return None, b""
    head, rest = data.split(b"\r\n\r\n", 1)
    return head.decode("iso-8859-1", "replace"), rest


def read_exact(conn, count):
    if count < 0 or count > MAX_BODY_BYTES:
        raise ValueError("request body too large")
    data = b""
    while len(data) < count:
        chunk = conn.recv(min(65536, count - len(data)))
        if not chunk:
            break
        data += chunk
    return data


def read_chunked(conn):
    # Minimal chunked request reader (rare for LLM API calls but harmless).
    data = b""
    total = 0
    meta_bytes = 0
    while True:
        line = b""
        while not line.endswith(b"\r\n"):
            c = conn.recv(1)
            if not c:
                return data
            line += c
            if len(line) > 4096:
                raise ValueError("chunk header too large")
        meta_bytes += len(line)
        if meta_bytes > MAX_HEADER_BYTES:
            raise ValueError("chunk metadata too large")
        data += line
        size_s = line.strip().split(b";", 1)[0]
        try:
            size = int(size_s, 16)
        except ValueError:
            return data
        if size == 0:
            while True:
                tline = b""
                while not tline.endswith(b"\r\n"):
                    c = conn.recv(1)
                    if not c:
                        return data
                    tline += c
                    if len(tline) > 4096:
                        raise ValueError("chunk trailer too large")
                meta_bytes += len(tline)
                if meta_bytes > MAX_HEADER_BYTES:
                    raise ValueError("chunk metadata too large")
                data += tline
                if tline == b"\r\n":
                    break
            return data
        total += size
        if total > MAX_BODY_BYTES:
            raise ValueError("request body too large")
        chunk = read_exact(conn, size + 2)
        data += chunk
        if len(chunk) < size + 2:
            return data


def send_simple_error(conn, status, message):
    body = (message + "\n").encode()
    head = (
        f"HTTP/1.1 {status}\r\n"
        "Content-Type: text/plain\r\n"
        f"Content-Length: {len(body)}\r\n"
        "Connection: close\r\n\r\n"
    ).encode()
    try:
        conn.sendall(head + body)
    except Exception:
        pass


class RelayHandler(socketserver.BaseRequestHandler):
    def handle(self):
        client = self.request
        try:
            client.settimeout(30)
            head_text, rest = read_headers(client)
            if not head_text:
                return
            lines = head_text.split("\r\n")
            request_line = lines[0]
            parts = request_line.split(" ")
            if len(parts) < 3:
                return
            method, path, version = parts[0], parts[1], parts[2]
            if not path.startswith("/"):
                send_simple_error(client, "400 Bad Request", "invalid request target")
                return
            if method not in ("GET", "POST", "PUT", "PATCH", "DELETE", "OPTIONS", "HEAD"):
                send_simple_error(client, "405 Method Not Allowed", "method not allowed")
                return
            headers = []
            for line in lines[1:]:
                if ":" in line:
                    k, v = line.split(":", 1)
                    headers.append((k.strip(), v.strip()))
            if path == "/healthz":
                send_simple_error(client, "200 OK", "ok")
                return
            supplied_token = ""
            for k, v in headers:
                lk = k.lower()
                if lk == "x-stormo-relay-token":
                    supplied_token = v.strip()
                    break
            expected_token = load_relay_token()
            if not expected_token or not supplied_token or not hmac.compare_digest(supplied_token, expected_token):
                send_simple_error(client, "401 Unauthorized", "relay authentication required")
                return
            body = rest
            content_length = 0
            chunked = False
            for k, v in headers:
                lk = k.lower()
                if lk == "content-length":
                    try:
                        content_length = int(v)
                    except ValueError:
                        content_length = -1
                elif lk == "transfer-encoding" and "chunked" in v.lower():
                    chunked = True
            if content_length < 0:
                send_simple_error(client, "400 Bad Request", "invalid content-length")
                return
            if content_length > MAX_BODY_BYTES or len(rest) > MAX_BODY_BYTES:
                send_simple_error(client, "413 Payload Too Large", "request body too large")
                return
            if chunked:
                if not rest:
                    body = read_chunked(client)
                else:
                    body = rest + read_chunked(client)
            elif content_length > len(body):
                body += read_exact(client, content_length - len(body))
            elif content_length and len(body) > content_length:
                body = body[:content_length]

            parsed = urllib.parse.urlsplit(path)
            forward_path = path
            candidates = CANDIDATES
            if parsed.path.startswith("/r/"):
                segment = parsed.path[3:]
                route_key, sep, remainder = segment.partition("/")
                route_key = urllib.parse.unquote(route_key)
                base_url = load_routes().get(route_key)
                if not isinstance(base_url, str) or not safe_upstream_url(base_url):
                    send_simple_error(
                        client,
                        "502 Bad Gateway",
                        f"unknown model route: {route_key}",
                    )
                    return
                remainder_path = "/" + remainder if sep else "/"
                if parsed.query:
                    remainder_path += "?" + parsed.query
                target = base_url.strip().rstrip("/") + remainder_path
                target_parts = urllib.parse.urlsplit(target)
                forward_path = target_parts.path or "/"
                if target_parts.query:
                    forward_path += "?" + target_parts.query
                candidates = candidates_for_url(target, allow_private=False)
            else:
                if not safe_upstream_url(PRIMARY_URL):
                    send_simple_error(client, "502 Bad Gateway", "invalid upstream configuration")
                    return
                target = PRIMARY_URL.rstrip("/") + path
                candidates = CANDIDATES

            try:
                raw, cand = connect_upstream(candidates)
            except Exception:
                send_simple_error(client, "502 Bad Gateway", "model upstream unavailable")
                return

            try:
                host_display = f"[{cand['host']}]" if ":" in cand["host"] else cand["host"]
                host_header = host_display
                default_port = 443 if cand["scheme"] == "https" else 80
                if cand["port"] != default_port:
                    host_header = f"{host_display}:{cand['port']}"
                out_headers = []
                for k, v in headers:
                    lk = k.lower()
                    if lk in (
                        "host",
                        "connection",
                        "proxy-connection",
                        "content-length",
                        "transfer-encoding",
                        "x-stormo-relay-token",
                        "keep-alive",
                        "te",
                        "trailer",
                        "upgrade",
                    ):
                        continue
                    out_headers.append((k, v))
                out_headers.append(("Host", host_header))
                out_headers.append(("Connection", "close"))
                if body or method in ("POST", "PUT", "PATCH"):
                    out_headers.append(("Content-Length", str(len(body))))
                out = f"{method} {forward_path} {version}\r\n" + "".join(f"{k}: {v}\r\n" for k, v in out_headers) + "\r\n"
                raw.sendall(out.encode("iso-8859-1", "replace"))
                if body:
                    raw.sendall(body)
            except Exception:
                try:
                    raw.close()
                except Exception:
                    pass
                return

            client.settimeout(None)
            try:
                while True:
                    data = raw.recv(65536)
                    if not data:
                        break
                    client.sendall(data)
            except Exception:
                pass
            finally:
                try:
                    raw.close()
                except Exception:
                    pass
        except Exception:
            pass
        finally:
            try:
                client.close()
            except Exception:
                pass


class ThreadingTCPServer(socketserver.ThreadingTCPServer):
    allow_reuse_address = True
    daemon_threads = True


def main():
    server = ThreadingTCPServer(("0.0.0.0", PORT), RelayHandler)
    print(
        "model relay listening on :{} -> {}".format(
            PORT, " | ".join(c["url"] for c in CANDIDATES)
        ),
        flush=True,
    )
    server.serve_forever()


if __name__ == "__main__":
    main()
