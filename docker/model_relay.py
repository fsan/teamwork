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
import os
import socket
import socketserver
import ssl
import threading
import urllib.parse

PORT = int(os.environ.get("PORT", "18999"))
PRIMARY_URL = os.environ.get("UPSTREAM_URL", "http://host.docker.internal:11434").strip()
FALLBACK_URLS_ENV = os.environ.get("UPSTREAM_FALLBACKS", "")


def parse_upstream(raw):
    parsed = urllib.parse.urlsplit(raw)
    scheme = (parsed.scheme or "http").lower()
    host = parsed.hostname or "127.0.0.1"
    port = parsed.port or (443 if scheme == "https" else 80)
    return {"url": raw, "scheme": scheme, "host": host, "port": port}


def build_candidates():
    raws = [PRIMARY_URL]
    for raw in FALLBACK_URLS_ENV.split(","):
        raw = raw.strip()
        if raw:
            raws.append(raw)
    primary = parse_upstream(PRIMARY_URL)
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
        candidates.append(parse_upstream(raw))
    return candidates


CANDIDATES = build_candidates()
_active_candidate = None
_active_lock = threading.Lock()


def connect_upstream():
    global _active_candidate
    with _active_lock:
        active = _active_candidate
    order = []
    if active is not None:
        order.append(active)
    order.extend(c for c in CANDIDATES if c is not active)
    errors = []
    for cand in order:
        try:
            raw = socket.create_connection((cand["host"], cand["port"]), timeout=10)
            if cand["scheme"] == "https":
                ctx = ssl.create_default_context()
                raw = ctx.wrap_socket(raw, server_hostname=cand["host"])
            raw.settimeout(None)
            with _active_lock:
                _active_candidate = cand
            return raw, cand
        except Exception as exc:
            errors.append(f"{cand['url']}: {exc}")
    raise RuntimeError("; ".join(errors))


def read_headers(conn, limit=1024 * 1024):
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
    while True:
        line = b""
        while not line.endswith(b"\r\n"):
            c = conn.recv(1)
            if not c:
                return data
            line += c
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
                data += tline
                if tline == b"\r\n":
                    break
            return data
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
            headers = []
            for line in lines[1:]:
                if ":" in line:
                    k, v = line.split(":", 1)
                    headers.append((k.strip(), v.strip()))
            if path == "/healthz":
                send_simple_error(client, "200 OK", "ok")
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
                        content_length = 0
                elif lk == "transfer-encoding" and "chunked" in v.lower():
                    chunked = True
            if chunked:
                if not rest:
                    body = read_chunked(client)
                else:
                    body = rest + read_chunked(client)
            elif content_length > len(body):
                body += read_exact(client, content_length - len(body))
            elif content_length and len(body) > content_length:
                body = body[:content_length]

            try:
                raw, cand = connect_upstream()
            except Exception as exc:
                send_simple_error(client, "502 Bad Gateway", f"model upstream unavailable: {exc}")
                return

            try:
                host_header = cand["host"]
                default_port = 443 if cand["scheme"] == "https" else 80
                if cand["port"] != default_port:
                    host_header = f"{cand['host']}:{cand['port']}"
                out_headers = []
                for k, v in headers:
                    lk = k.lower()
                    if lk in ("host", "connection", "proxy-connection", "content-length", "transfer-encoding"):
                        continue
                    out_headers.append((k, v))
                out_headers.append(("Host", host_header))
                out_headers.append(("Connection", "close"))
                if body or method in ("POST", "PUT", "PATCH"):
                    out_headers.append(("Content-Length", str(len(body))))
                out = f"{method} {path} {version}\r\n" + "".join(f"{k}: {v}\r\n" for k, v in out_headers) + "\r\n"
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
