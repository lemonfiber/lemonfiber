import hashlib, json, pathlib, socket, ssl, subprocess, sys, threading, time
ROOT = pathlib.Path("/tmp/lf"); BIN = "target/debug/lemonfiber"
DIRS = ["--config-dir", ROOT / "config", "--data-dir", ROOT / "data"]
bad = []
def held(what, ok, seen=""):
    print(("ok   " if ok else "FAIL ") + what, "" if ok else seen, flush=True)
    if not ok: bad.append(what)
def walk(node):
    yield node
    for one in (node.values() if isinstance(node, dict) else node if isinstance(node, list) else []):
        yield from walk(one)
def run(args, timeout=1500, quiet=False):
    done = subprocess.run([BIN, "--json", *DIRS, *args], capture_output=True, text=True, timeout=timeout)
    said = []
    try: said = json.loads(done.stdout)
    except ValueError:
        for line in done.stdout.splitlines():
            try: said.append(json.loads(line))
            except ValueError: pass
    print(f"$ {' '.join(map(str, args))} -> {done.returncode}", flush=True)
    if done.returncode and not quiet: print(done.stdout[-4000:], done.stderr[-2500:], flush=True)
    return done.returncode, said, done.stdout + done.stderr
def agreed(args):
    code, said, _ = run(args, quiet=True)
    offer = next((n[k] for n in walk(said) if isinstance(n, dict) for k in ("offer", "agreement") if isinstance(n.get(k), str)), None)
    listed = set()
    for n in walk(said):
        if isinstance(n, dict):
            listed.update(a for a in (n.get("approvals") or []) if isinstance(a, str))
            for key in ("taking", "granting"):
                listed.update(o["approval"] for o in (n.get(key) or []) if isinstance(o, dict) and "approval" in o)
    return run([*args, "--offer", offer, *(w for a in sorted(listed) for w in ("--approve", a))])
def record():
    at = next(ROOT.rglob("stack-listener.json"), None)
    return json.loads(at.read_text()) if at else {}
def asked(path, key=None, method="GET", body=None, port=None, kind="application/json"):
    port = port or record().get("port")
    words = ["docker", "run", "--rm", "--add-host", "host.docker.internal:host-gateway", "curlimages/curl:8.11.1", "-sk", "--max-time", "8", "-o", "-", "-w", "|%{http_code}", "-X", method]
    if key: words += ["-H", f"Authorization: Bearer {key}"]
    if body: words += ["-H", f"Content-Type: {kind}", "-d", body]
    said = subprocess.run([*words, f"https://host.docker.internal:{port}{path}"], capture_output=True, text=True).stdout
    body, _, status = said.rpartition("|")
    return status, body
def until(what, check, within=40):
    began = time.time()
    while time.time() - began < within:
        if check(): return held(f"{what} ({time.time() - began:.0f} s)", True)
        time.sleep(1)
    held(what, False, json.dumps(record()))
def started(*args):
    log = open(ROOT / f"{args[0]}.log", "a")
    return subprocess.Popen([BIN, *DIRS, *args], stdout=log, stderr=log)
def ended(one):
    one.terminate(); one.wait()
EVENTS = "/api/notify/events"; QUERY = "/api/metrics/query/api/v1/query?query=vector(1)"
FAILED = '{"event":"failed","name":"Severance"}'
(ROOT / "media").mkdir(parents=True, exist_ok=True)
run(["setup", "--yes", "--protocols", "usenet", "--data-location", str(ROOT / "media"), "--library", "docker", "--vpn", "false", "--household", "true", "--autostart", "false"])
gateway = subprocess.check_output(["docker", "network", "inspect", "bridge", "--format", "{{range .IPAM.Config}}{{.Gateway}} {{end}}"], text=True).split()[0]
run(["config", "set", "LAN_BIND", gateway])
held("nothing is drawn before anything needs it", not record(), json.dumps(record()))
for plugin in ("unpackerr", "sonarr"):
    code, _, said = agreed(["plugin", "install", plugin])
    held(f"{plugin} installs", code == 0)
    if plugin == "sonarr": held("the install names the command that has it served", "lemonfiber hosting install metrics" in said, said[-1500:])
drawn = record(); print(json.dumps(drawn), flush=True)
port = drawn.get("port")
held("a port from the range is drawn and the engine's gateway read", 20000 <= (port or 0) <= 32767 and drawn.get("gateway") == gateway)
held("the act alone served it, and has let go", drawn.get("by") == "act" and asked("/")[0] == "000")
code, _, said = run(["seed"], quiet=True)
held("a seed says nothing serves it once it has ended", "lemonfiber hosting install metrics" in said, said[-3000:])
keys = [p for p in ROOT.rglob("*") if p.is_file() and "events" in p.name and "key" in p.name]
print([str(p) for p in keys])
probe, digest = "a-key-of-this-probe", hashlib.sha256(b"a-key-of-this-probe").hexdigest()
env = next(ROOT.rglob("stack-listener.json")).parent
(env / "metrics-renderer.json").write_text(json.dumps({"schema": 1, "written_by": "0.1.0", "key": digest}))
telling = keys[0].read_text().strip() if keys else None
if not telling:
    telling = probe
    (env / "notify-events.json").write_text(json.dumps({"schema": 1, "written_by": "0.1.0", "keys": {"sonarr-adapter": digest}}))
held("the seed handed the curator its key", bool(keys))
def answered(who):
    held(f"{who}: an event with its key is taken", asked(EVENTS, telling, "POST", FAILED)[0] == "204", str(asked(EVENTS, telling, "POST", FAILED)))
    status, body = asked(QUERY, probe)
    held(f"{who}: a query with its key is answered", status == "200" and "success" in body, status + body)
    form = "application/x-www-form-urlencoded"; posted = asked(QUERY.split("?")[0], probe, "POST", "query=vector(1)", kind=form)
    held(f"{who}: a query posted as a form with its key is answered", posted[0] == "200" and "success" in posted[1], str(posted))
    refusals = [asked(EVENTS, None, "POST", FAILED), asked(EVENTS, "guess", "POST", FAILED), asked(EVENTS, probe, "POST", FAILED), asked(QUERY), asked(QUERY, "guess"), asked(QUERY, telling), asked(QUERY.split("?")[0], None, "POST", "query=vector(1)", kind=form)]
    held(f"{who}: without its key each path answers the same bare refusal", telling == probe or set(refusals) == {("401", "")}, str(refusals))
    nowhere = [asked(p, probe) for p in ("/", "/api/stack", "/api/session", "/api/metrics", "/index.html")]
    held(f"{who}: every other path is not there", set(nowhere) == {("404", "")}, str(nowhere))
serves = lambda: asked(QUERY, probe)[0] == "200"
job = started("metrics", "scrape")
until("the job serves it", serves); answered("job")
held("on the same port", record().get("port") == port and record().get("by") == "metrics")
ui = started("ui", "--no-browser", "--port", "8765"); time.sleep(8)
log = (ROOT / "ui.log").read_text()
held("a console beside it says who holds it", "metrics scrape" in log, log[-800:])
clear = subprocess.run(["curl", "-s", "-o", "/dev/null", "-w", "%{http_code}", "-H", "Host: host.docker.internal:8765", "-X", "POST", "http://127.0.0.1:8765" + EVENTS], capture_output=True, text=True).stdout
held("the web interface has no such door", clear == "404", clear)
ended(job)
until("the console takes over", serves); answered("console")
job = started("metrics", "scrape"); time.sleep(5)
ended(ui)
until("the job takes over once the console is closed", serves); answered("console closed")
code, said, _ = run(["doctor", "--only", "services"], quiet=True)
for one in walk(said):
    if isinstance(one, dict) and one.get("check") in ("services.core-reached", "services.alerts-waiting"): print(json.dumps(one), flush=True)
stop = time.time() + 150; counted = [0, 0]
def flood(n):
    bare = ssl.create_default_context(); bare.check_hostname = False; bare.verify_mode = ssl.CERT_NONE
    while time.time() < stop:
        try:
            raw = socket.create_connection((gateway, port), 3); raw.settimeout(8)
            if n % 4 == 0: raw.sendall(b"\x16"); raw.recv(1); continue
            with bare.wrap_socket(raw) as s:
                key = probe if n % 4 == 1 else "guess"
                s.sendall(f"GET /api/metrics/query/api/v1/query_range?query=sum(vector(1))&start=0&end=600000&step=60 HTTP/1.1\r\nHost: x\r\nAuthorization: Bearer {key}\r\nConnection: close\r\n\r\n".encode())
                counted[0 if b"200" in s.recv(20) else 1] += 1
        except OSError: pass
for n in range(200): threading.Thread(target=flood, args=(n,), daemon=True).start()
seen = []
while time.time() < stop:
    _, said, _ = run(["metrics", "show"], quiet=True)
    at = next((n["last_scrape"] for n in walk(said) if isinstance(n, dict) and n.get("last_scrape")), None)
    if at and at not in seen: seen.append(at)
    time.sleep(4)
print("flooded:", counted, "scrapes:", seen, flush=True)
from datetime import datetime
when = [datetime.fromisoformat(str(at).replace("Z", "+00:00")).timestamp() if not isinstance(at, (int, float)) else at for at in seen]
gaps = [b - a for a, b in zip(when, when[1:])]
held(f"every scrape under the flood came within 30 seconds of the last: {gaps}", len(gaps) >= 3 and max(gaps) <= 32, str(seen))
time.sleep(12); held("it answers after the flood", serves())
ended(job); time.sleep(1)
taken = socket.socket(); taken.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1); taken.bind((gateway, port)); taken.listen()
job = started("metrics", "scrape"); until("a job whose port another program holds says so and serves nothing", lambda: "another program" in (record().get("refused") or ""))
held("and draws no other", record().get("port") == port); ended(job)
run(["seed"], quiet=True)
held("a seed draws another", record().get("port") not in (None, port), json.dumps(record()))
job = started("metrics", "scrape"); until("which is served", serves); ended(job)
print((ROOT / "metrics.log").read_text()[-3000:]); print("FAILED:", bad)
sys.exit(1 if bad else 0)
