"""The core's metrics listener and Gatus's own page, made up: TLS on 28765, the page on 28766. `closed` turns the listener off."""
import http.server, json, os, pathlib, re, ssl, threading, time, urllib.parse
HERE = pathlib.Path(os.environ["REHEARSAL"])
KEY = (HERE / "key").read_text()
BEGAN = time.time()
WATCHED = ("Gatus", "audiobookshelf", "bazarr", "bindery", "calibre-web-automated", "gluetun", "jellyfin", "lidarr", "navidrome", "prowlarr", "radarr", "sabnzbd", "seerr", "sonarr")
DOWN = {"bindery", "gluetun"}
def pages():
    n = int((time.time() - BEGAN) // 30)
    held = []
    for at, one in enumerate(WATCHED):
        up = one not in DOWN
        labels = {"group": "", "name": "Gatus", "key": "_gatus", "type": "HTTP"} if one == "Gatus" else {
            "group": "lemonfiber", "name": f"lemonfiber:service:{one}", "key": f"lemonfiber_lemonfiber:service:{one}", "type": "HTTP"}
        held += [("gatus_results_total", {**labels, "success": str(up).lower()}, 4 + n),
                 ("gatus_results_duration_seconds", labels, round(0.004 * (at + 1), 3)),
                 ("gatus_results_endpoint_success", labels, int(up))]
    return held
def told(expr, at):
    own = {"job": "gatus", "instance": "gatus:8080"}
    if "timestamp(" in expr: return [({}, at)]
    if expr in ("up", "scrape_duration_seconds"): return [({"__name__": expr, **own}, 1)]
    by = re.search(r"by \((\w+)\)", expr)
    if by and by[1] == "job": return [({"job": one}, 0 if one == "caddy" and "(up)" in expr else 1) for one in ("caddy", "gatus", "jellyfin-adapter", "navidrome-adapter")]
    if by: return [({by[1]: labels[by[1]]}, 1 if "rate(" in expr else value) for name, labels, value in pages() if name in expr]
    if "- min_over_time" in expr: return [({}, 1)]
    return [({"__name__": name, **{k: v for k, v in labels.items() if v}, **own}, value) for name, labels, value in pages() if name in expr]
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
        if self.path == "/api/v1/endpoints/statuses": body = json.dumps([{"name": one} for one in WATCHED]).encode()
        else: body = "\n".join(f"{n}{{{','.join(f'{k}=\"{v}\"' for k, v in l.items())}}} {x}" for n, l, x in pages()).encode()
        self.send_response(200); self.end_headers(); self.wfile.write(body)
tls = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER); tls.load_cert_chain(HERE / "cert.pem", HERE / "cert.key")
one = http.server.ThreadingHTTPServer(("0.0.0.0", 28765), Prom); one.socket = tls.wrap_socket(one.socket, server_side=True)
threading.Thread(target=one.serve_forever, daemon=True).start()
http.server.ThreadingHTTPServer(("127.0.0.1", 28766), Page).serve_forever()
