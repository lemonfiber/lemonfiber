from common import *
I = "docker.io/louislam/uptime-kuma@sha256:"
NEW, OLD = I + "d4cc60d8f4f2b103425ae4206ddbb2f2cc8f01b3280c7b9f9b4f1a5dc9eb279e", I + "8e4b6bef96417ec98a35dc103c99cc64fc229a01e584e56d95d9004d2003c02a"
N = "kuma"
def entry(): return call("GET", "/api/entry-page")
def start(arm, image, user, caps, at, env={}, extra=(), more=(), command=()):
    print(run(N, image, user, caps, [f"{at}/config:/app/data", *more], {"UPTIME_KUMA_DB_TYPE": "sqlite", **env}, 3001, extra, command).strip()[:80])
    up = until(lambda: entry()[0] == 200 and isinstance(entry()[1], dict) and entry()[1].get("type") == "entryPage", 150)
    if not note(arm, "it starts and is healthy", bool(up), entry()): print(sh("docker", "logs", "--tail", "50", N, ok=False)[-4000:])
    return bool(up)
def script(what):
    out = sh("docker", "exec", "-i", "-w", "/app", N, "node", "-", what, inp=open("kuma.js").read(), ok=False)
    said = {}
    for l in out.splitlines():
        try: k, v = json.loads(l); said[k] = v
        except Exception: print("  SAID", l[:200])
    return said
def used(arm, at):
    said = script("first"); print("SAID", arm, json.dumps(said))
    note(arm, "it says nobody claimed it", said.get("needSetup") is True); note(arm, "its administrator is made and signs in", (said.get("setup") or {}).get("ok") and said.get("login") is True, said.get("setup"))
    for m in ("http", "ping", "port", "real-browser"): note(arm, f"it watches by {m}", (said.get("beat " + m) or [0])[0] == 1, said.get("beat " + m))
    note(arm, "a status page with an uploaded picture is kept", said.get("saveStatusPage") is True and "logo" in sh("sudo", "ls", "-ln", f"{at}/config/upload", ok=False), said.get("saveStatusPage"))
    print(f"OWNERS | {arm}", owners(f"{at}/config")); print("LOG", sh("docker", "logs", "--tail", "25", N, ok=False)[-2500:])
def kept(arm, what): s = script("again"); note(arm, what, s.get("login") is True and s.get("monitors") == 4, s)
