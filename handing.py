from common import *
import collections
# 1. The commands, on data both services wrote as root, with second names of files outside.
ABS = "ghcr.io/advplyr/audiobookshelf@sha256:2a75a62a6f03133ec03a9464f925269fb97c9ccc2d044a469641d79297cf10ed"
KUMA = "docker.io/louislam/uptime-kuma@sha256:d4cc60d8f4f2b103425ae4206ddbb2f2cc8f01b3280c7b9f9b4f1a5dc9eb279e"
U = "1001"
def listing(dirs): return f"sudo find {' '.join(dirs)} -xdev ! -type d -links +1 ! -uid {U} -print"
def giving(dirs): return rf"sudo find {' '.join(dirs)} -xdev ! -uid {U} \( -type d -o -links 1 \) -execdir chown -h {U}:{U} {{}} +"
def stat(p): return sh("sudo", "stat", "-c", "%u:%g %h", p).strip()
def left(dirs): return [l for l in sh("sudo", "find", *dirs, "!", "-uid", U, ok=False).splitlines() if l]
for which, image, mounts, env, port, ready in (
    ("audiobookshelf", ABS, {"config": "/config", "metadata": "/metadata"}, {}, 80, lambda: call("GET", "/healthcheck")[0] == 200),
    ("uptime-kuma", KUMA, {"config": "/app/data"}, {"UPTIME_KUMA_DB_TYPE": "sqlite"}, 3001, lambda: isinstance(call("GET", "/api/entry-page")[1], dict))):
    print("=====", which, flush=True)
    at = f"/tmp/it's {which}"; fresh(at, U); outside = f"/tmp/outside-{which}"
    sh("sudo", "rm", "-rf", outside); sh("sudo", "mkdir", outside)
    start = lambda user, caps: run("one", image, user, caps, [f"{at}/{a}:{b}" for a, b in mounts.items()], env, port)
    start(None, KEPT); note(which, "it runs as root", bool(until(ready, 150))); sh("docker", "stop", "one")
    for name in ("shadow", "sudoers"):
        sh("sudo", "sh", "-c", f"echo secret > {outside}/{name}; chmod 600 {outside}/{name}")
    sh("sudo", "ln", f"{outside}/shadow", f"{at}/config/a second name")
    sh("sudo", "ln", "-s", f"{outside}/sudoers", f"{at}/config/a link")
    sh("sudo", "ln", "-s", outside, f"{at}/config/a link to a directory")
    sh("sudo", "mkdir", f"{at}/config/mounted"); sh("sudo", "mount", "-t", "tmpfs", "tmpfs", f"{at}/config/mounted"); sh("sudo", "touch", f"{at}/config/mounted/elsewhere")
    before = {p: stat(p) for p in (outside, f"{outside}/shadow", f"{outside}/sudoers", f"{at}/config/mounted/elsewhere")}
    dirs = ["'" + f"{at}/{a}".replace("'", "'\\''") + "'" for a in mounts]
    print("TYPED", listing(dirs)); named = sh("bash", "-c", listing(dirs)); print("SAID", named)
    note(which, "the file with a second name is listed, and it alone", named.strip().splitlines() == [f"{at}/config/a second name"], named)
    print("OWNERS BEFORE", collections.Counter(sh("sudo", "find", *[f"{at}/{a}" for a in mounts], "-xdev", "-printf", "%U:%G\n").split()))
    print("TYPED", giving(dirs)); print("SAID", sh("bash", "-c", giving(dirs)))
    after = {p: stat(p) for p in before}
    note(which, "nothing outside changed owner, through a second name, a link or a mount", before == after, (before, after))
    note(which, "the links themselves are the user's", sh("sudo", "stat", "-c", "%u", f"{at}/config/a link").strip() == U)
    still = left([f"{at}/{a}" for a in mounts])
    note(which, "nothing else is left", set(still) <= {f"{at}/config/a second name", f"{at}/config/mounted", f"{at}/config/mounted/elsewhere"}, still)
    sh("sudo", "umount", f"{at}/config/mounted")
    start(f"{U}:{U}", []); note(which, "it runs as the user then", bool(until(ready, 150)), sh("docker", "logs", "--tail", "5", "one", ok=False))
    sh("docker", "rm", "-f", "one")
# 2. What the engine says of one that ends with code 0, restarted as lemonfiber's project asks.
print("===== exit code 0", flush=True)
at = "/tmp/zero"; fresh(at, U)
run("one", KUMA, None, KEPT, [f"{at}/config:/app/data"], {"UPTIME_KUMA_DB_TYPE": "sqlite"}, 3001); until(lambda: isinstance(call("GET", "/api/entry-page")[1], dict), 150); sh("docker", "rm", "-f", "one")
run("one", KUMA, f"{U}:{U}", [], [f"{at}/config:/app/data"], {"UPTIME_KUMA_DB_TYPE": "sqlite"}, 3001, ("--restart", "unless-stopped"))
seen, began = [], time.time()
while time.time() - began < 150:
    s = sh("docker", "ps", "-a", "--filter", "name=^one$", "--format", "{{.State}} | {{.Status}}").strip()
    if not seen or seen[-1][1] != s: seen.append((round(time.time() - began, 1), s))
    time.sleep(0.5)
for t, s in seen: print("STATE", t, s)
# 3. What a restart of the engine makes of each.
def states(when):
    for n in ("one", "byhand", "well", "handloop"): print("AROUND A RESTART |", when, "|", n, "|", sh("docker", "inspect", "-f", "{{.State.Status}} code {{.State.ExitCode}} restarts {{.RestartCount}} policy {{.HostConfig.RestartPolicy.Name}}", n, ok=False).strip(), flush=True)
for n in ("byhand", "well"):
    fresh(f"/tmp/{n}", U); sh("docker", "rm", "-f", n, ok=False); sh("docker", "run", "-d", "--name", n, "--restart", "unless-stopped", "--user", f"{U}:{U}", "-v", f"/tmp/{n}/config:/app/data", "-e", "UPTIME_KUMA_DB_TYPE=sqlite", KUMA)
fresh("/tmp/handloop", U); sh("sudo", "cp", "-a", f"{at}/config/.", "/tmp/handloop/config/")
sh("docker", "run", "-d", "--name", "handloop", "--restart", "unless-stopped", "--user", f"{U}:{U}", "-v", "/tmp/handloop/config:/app/data", "-e", "UPTIME_KUMA_DB_TYPE=sqlite", KUMA)
time.sleep(30); sh("docker", "stop", "byhand"); sh("docker", "stop", "handloop"); time.sleep(3); states("before")
sh("sudo", "systemctl", "restart", "docker"); time.sleep(4); states("4 s after"); time.sleep(40); states("44 s after")
sh("docker", "rm", "-f", "byhand", "well", "handloop")
print("RESTARTS", sh("docker", "inspect", "-f", "{{.RestartCount}} exit {{.State.ExitCode}}", "one")); sh("docker", "rm", "-f", "one")
ended()
