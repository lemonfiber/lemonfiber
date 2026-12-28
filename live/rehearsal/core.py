"""The core's metrics listener and Gatus's own page, made up: TLS on 28765, the page on 28766. `closed` turns the listener off."""
import http.server, json, os, pathlib, ssl, threading, time, urllib.parse
HERE = pathlib.Path(os.environ["REHEARSAL"])
KEY = (HERE / "key").read_text()
BEGAN = time.time()
def pages():
    n = int((time.time() - BEGAN) // 30)
    return [("gatus_results_total", {"group": "lemonfiber", "name": "door", "key": "a", "type": "HTTP", "success": "true"}, 4 + n),
            ("gatus_results_duration_seconds", {"group": "lemonfiber", "name": "door", "key": "a", "type": "HTTP"}, 0.25),
            ("gatus_results_endpoint_success", {"group": "lemonfiber", "name": "door", "key": "a", "type": "HTTP"}, 1)]
def told(expr, at):
    own = {"job": "gatus", "instance": "gatus:8080"}
    if "timestamp(" in expr: return [({}, at)]
    if expr in ("up", "scrape_duration_seconds"): return [({"__name__": expr, **own}, 1)]
    if "- min_over_time" in expr: return [({}, 1)]
    return [({"__name__": name, **labels, **own}, value) for name, labels, value in pages() if name in expr]
class Prom(http.server.BaseHTTPRequestHandler):
    def log_message(self, *a): pass
    def do_GET(self):
        path, _, query = self.path.partition("?")
        if (HERE / "closed").exists() or self.headers.get("Authorization") != f"Bearer {KEY}":
            self.send_response(401); self.end_headers(); return
        q = {k: v[0] for k, v in urllib.parse.parse_qs(query).items()}
        now = time.time()
        if path.endswith("/query"):
            expr = q["query"]
            data = {"resultType": "scalar", "result": [now, "2"]} if expr.replace(" ", "") == "1+1" else {"resultType": "vector", "result": [{"metric": m, "value": [now, str(v)]} for m, v in told(expr, now - 3)]}
        elif path.endswith("/query_range"):
            start, end, step = (float(q[k]) for k in ("start", "end", "step"))
            stamps = [start + i * step for i in range(int((end - start) / step) + 1)]
            data = {"resultType": "matrix", "result": [{"metric": m, "values": [[t, str(v)] for t in stamps]} for m, v in told(q["query"], now)]}
        else:
            data = {} if path.endswith("buildinfo") else []
        body = json.dumps({"status": "success", "data": data}).encode()
        self.send_response(200); self.send_header("Content-Type", "application/json"); self.end_headers(); self.wfile.write(body)
class Page(http.server.BaseHTTPRequestHandler):
    def log_message(self, *a): pass
    def do_GET(self):
        if self.path == "/api/v1/endpoints/statuses": body = b'[{"name":"door"}]'
        else: body = "\n".join(f"{n}{{{','.join(f'{k}=\"{v}\"' for k, v in l.items())}}} {x}" for n, l, x in pages()).encode()
        self.send_response(200); self.end_headers(); self.wfile.write(body)
tls = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER); tls.load_cert_chain(HERE / "cert.pem", HERE / "cert.key")
one = http.server.ThreadingHTTPServer(("0.0.0.0", 28765), Prom); one.socket = tls.wrap_socket(one.socket, server_side=True)
threading.Thread(target=one.serve_forever, daemon=True).start()
http.server.ThreadingHTTPServer(("127.0.0.1", 28766), Page).serve_forever()
