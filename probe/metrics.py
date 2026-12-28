import json, pathlib, subprocess, sys, time, urllib.request
ROOT = pathlib.Path("/tmp/lf"); BIN = "target/debug/lemonfiber"
OFFERS = ("offer", "agreement")
def walk(node):
    yield node
    for one in (node.values() if isinstance(node, dict) else node if isinstance(node, list) else []):
        yield from walk(one)
def run(args, timeout=1500, quiet=False):
    done = subprocess.run([BIN, "--json", "--config-dir", ROOT / "config", "--data-dir", ROOT / "data", *args], capture_output=True, text=True, timeout=timeout)
    said = []
    try: said = json.loads(done.stdout)
    except ValueError:
        for line in done.stdout.splitlines():
            try: said.append(json.loads(line))
            except ValueError: pass
    print(f"$ {' '.join(map(str, args))} -> {done.returncode}", flush=True)
    if done.returncode and not quiet:
        kept = [n for n in (said if isinstance(said, list) else [said]) if isinstance(n, dict) and n.get("kind") != "pull"]
        print(json.dumps(kept)[-5000:], done.stderr[-2500:], flush=True)
    return done.returncode, said
def agreed(args):
    code, said = run(args, quiet=True)
    offer = next((n[k] for n in walk(said) if isinstance(n, dict) for k in OFFERS if isinstance(n.get(k), str)), None)
    if not offer:
        if code: run(args)
        return code, said
    listed = set()
    for n in walk(said):
        if isinstance(n, dict):
            listed.update(a for a in (n.get("approvals") or []) if isinstance(a, str))
            for key in ("taking", "granting"):
                listed.update(o["approval"] for o in (n.get(key) or []) if isinstance(o, dict) and "approval" in o)
    return run([*args, "--offer", offer, *(w for a in sorted(listed) for w in ("--approve", a))])
def must(ran, what):
    if ran[0]: sys.exit(f"{what} failed")
    return ran[1]
(ROOT / "media").mkdir(parents=True, exist_ok=True)
run(["setup", "--yes", "--protocols", "usenet", "--data-location", str(ROOT / "media"), "--library", "docker", "--vpn", "false", "--household", "true", "--autostart", "false"])
gateway = subprocess.check_output(["docker", "network", "inspect", "bridge", "--format", "{{range .IPAM.Config}}{{.Gateway}} {{end}}"], text=True).split()[0]
must(run(["config", "set", "LAN_BIND", gateway]), "the household tier")
wanted = sys.argv[1:]
def installed():
    return {n["plugin"] for n in walk(run(["plugin", "installed"])[1]) if isinstance(n, dict) and isinstance(n.get("plugin"), str)}
for plugin in wanted:
    if plugin not in installed(): agreed(["plugin", "install", plugin])
print("installed:", sorted(installed()), "| absent:", sorted(set(wanted) - installed()), flush=True)
print(subprocess.check_output(["docker", "ps", "-a", "--format", "{{.Names}} {{.Status}} {{.Ports}}"], text=True), flush=True)
time.sleep(30)
try: subprocess.run([BIN, "--config-dir", ROOT / "config", "--data-dir", ROOT / "data", "metrics", "scrape"], timeout=170)
except subprocess.TimeoutExpired: print("scraped for 170 seconds", flush=True)
run(["metrics", "prove"])
_, said = run(["metrics", "show"])
report = next(n for n in walk(said) if isinstance(n, dict) and "targets" in n and "dashboards" in n)
print("state:", report["state"], "proof:", json.dumps(report["proof"]))
for one in report["targets"]:
    if one["state"] != "unmonitored": print(json.dumps(one))
bad = [t for t in report["targets"] if t["state"] == "down" or t.get("missing")]
empty = [(one["name"], title) for one in report["dashboards"] for title in one.get("empty", [])]
minted = subprocess.run([BIN, "--json", "--config-dir", ROOT / "config", "--data-dir", ROOT / "data", "key", "mint", "probe", "--scope", "read", "--purpose", "other"], capture_output=True, text=True)
dumped = json.JSONDecoder(); rest = minted.stdout.strip(); key = None
while rest and key is None:
    if rest[0] != "{": rest = rest.partition("\n")[2].lstrip(); continue
    one, end = dumped.raw_decode(rest); rest = rest[end:].lstrip()
    key = next((n["secret"] for n in walk(one) if isinstance(n, dict) and isinstance(n.get("secret"), str)), None)
if key is None: sys.exit("no key minted")
ui = subprocess.Popen([BIN, "--config-dir", ROOT / "config", "--data-dir", ROOT / "data", "ui", "--no-browser", "--port", "8765"], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
time.sleep(8)
def read(path):
    asked = urllib.request.Request("http://127.0.0.1:8765" + path, headers={"Authorization": f"Bearer {key}"})
    with urllib.request.urlopen(asked, timeout=60) as answer: return json.loads(answer.read())
for one in report["dashboards"]:
    said = read(f"/api/metrics/dashboards/{one['name']}?range=300")
    drawn = next(n for n in walk(said) if isinstance(n, dict) and "panels" in n)
    print(f"== {drawn['name']} ({drawn['title']})")
    for panel in drawn["panels"]:
        for series in panel["series"]:
            labels = {k: v for k, v in series["labels"].items() if k not in ("instance", "job", "__name__")}
            print(f"  {panel['query']}  {labels}  {series['points'][-1]['value'] if series['points'] else None}")
ui.terminate()
print("down or missing:", bad, "\nempty panels:", empty)
services = {t["service"] for t in report["targets"] if t["state"] == "up"}
print("up:", sorted(services))
offered = {}
for plugin in ("cross-seed", "ntfy"):
    offered[plugin] = agreed(["plugin", "install", plugin])[0]
    print(subprocess.check_output(["docker", "ps", "-a", "--format", "{{.Names}} {{.Status}}", "--filter", f"name=lemonfiber-{plugin}"], text=True), flush=True)
held = installed()
print("installed fresh:", {plugin: plugin in held for plugin in [*wanted, *offered]}, "exits:", offered, flush=True)
_, said = run(["settings"])
print("tracker keys:", [n for n in walk(said) if isinstance(n, dict) and n.get("name") == "autobrr:tracker-keys"])
sys.exit(1 if bad or empty or not all(p in held for p in [*wanted, *offered]) else 0)
