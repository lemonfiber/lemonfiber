from common import *
import datetime
part, parts = int(sys.argv[1]), int(sys.argv[2])
every = json.load(open("services.json"))
def when(s): return datetime.datetime.fromisoformat(s[:26].rstrip("Z") + ("" if len(s) < 27 else "")).replace(tzinfo=datetime.timezone.utc)
def look(n):
    try: return json.loads(sh("docker", "inspect", n, ok=False))[0]
    except Exception: return None
def begun(s, owner, restart, name):
    at = "/tmp/of-" + s["id"]; fresh(at, 1001); sh("sudo", "chown", f"{owner}:{owner}", f"{at}/config"); sh("sudo", "chmod", "755", f"{at}/config")
    env = dict(s["env"]); user = None
    if s["mode"] == "uid": user = "1001:1001"
    elif s["mode"] == "puid-env": env.update(PUID="1001", PGID="1001")
    elif s["ids"]: env.update({s["ids"]["uid_env"]: "1001", s["ids"]["gid_env"]: "1001"})
    mounts = [f"{at}/config:{s['config']}"] + ([f"{at}/data:/data"] if s["data"] else [])
    extra = (["--restart", "unless-stopped"] if restart else []) + (["--read-only", "--tmpfs", "/tmp"] if s["confined"] else [])
    return run(name, s["image"], user, [] if s["confined"] else KEPT, mounts, env, None, extra)
def lasted(s, owner):
    n = "timed"; sh("docker", "rm", "-f", n, ok=False); begun(s, owner, False, n); end = time.time() + 60
    while time.time() < end:
        i = look(n)
        if i and i["State"]["Status"] == "exited":
            return round((when(i["State"]["FinishedAt"]) - when(i["State"]["StartedAt"])).total_seconds(), 2), i["State"]["ExitCode"], bool((i["Config"].get("Healthcheck") or {}).get("Test"))
        time.sleep(0.3)
    i = look(n); return None, None, bool(i and (i["Config"].get("Healthcheck") or {}).get("Test"))
for k, s in enumerate(every):
    if k % parts != part: continue
    sh("docker", "pull", "-q", s["image"], ok=False)
    good, bad = lasted(s, 1001), lasted(s, 0)
    print(f"LASTED | {s['id']} | mode {s['mode']} | declared {s['health']} | image has a check {good[2]} | own directory: {'stays up' if good[0] is None else f'ends after {good[0]} s, code {good[1]}'} | root's directory: {'stays up' if bad[0] is None else f'ends after {bad[0]} s, code {bad[1]}'}", flush=True)
    failing = bad if bad[0] is not None else good
    if failing[0] is not None:
        n = "looped"; begun(s, 0 if bad[0] is not None else 1001, True, n); began, seen = time.time(), []
        while time.time() - began < 75:
            i = look(n)
            if i:
                now = (i["RestartCount"], i["State"]["Status"])
                if not seen or seen[-1][1:] != now: seen.append((round(time.time() - began, 1), *now))
            time.sleep(0.2)
        print(f"LOOPED | {s['id']} | (seconds, restarts, state) {seen}", flush=True)
    elif k % 5 == part:
        sh("docker", "stop", "timed"); i = look("timed"); print(f"STOPPED BY HAND | {s['id']} | {i['State']['Status']} code {i['State']['ExitCode']}")
        begun(s, 1001, True, "byhand"); time.sleep(8); sh("docker", "stop", "byhand"); time.sleep(12); i = look("byhand"); print(f"STOPPED BY HAND, restarted unless stopped | {s['id']} | after 12 s: {i['State']['Status']} code {i['State']['ExitCode']} restarts {i['RestartCount']}")
    sh("docker", "rm", "-f", "timed", "looped", "byhand", ok=False); sh("docker", "rmi", "-f", s["image"], ok=False)
