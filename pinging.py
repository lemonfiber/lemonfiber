from uptimekuma_parts import *
X = "pinger"
def inside(*a): return sh("docker", "exec", X, *a, ok=False).strip()
def idle(user, caps, extra=(), mounts=()):
    a = ["docker", "run", "-d", "--name", X, "--entrypoint", "sleep", "--security-opt", "no-new-privileges:true", "--cap-drop", "ALL"]
    sh("docker", "rm", "-f", X, ok=False)
    for c in caps: a += ["--cap-add", c]
    if user: a += ["--user", user]
    for m in mounts: a += ["-v", m]
    sh(*a, *extra, NEW, "600")
# 1. What the image's ping is, and what is written on the file itself.
idle(None, KEPT)
where = inside("sh", "-c", 'readlink -f "$(command -v ping)"'); pid = sh("docker", "inspect", "-f", "{{.State.Pid}}", X).strip()
print("PING FILE |", where, "|", inside("ls", "-ln", where))
print("PING FILE | its own capability |", sh("sudo", "python3", "-c", f"import os\nfor n in os.listxattr('/proc/{pid}/root{where}'): print(n, os.getxattr('/proc/{pid}/root{where}', n).hex())", ok=False).strip() or "none")
print("PING FILE | what Uptime Kuma calls |", inside("sh", "-c", "grep -rn 'bin/ping\\|\"ping\"' /app/node_modules/@louislam/ping/lib /app/server/util-server.js 2>/dev/null | head -8"))
os.makedirs("/tmp/plain", exist_ok=True)
data = subprocess.run(["docker", "exec", X, "cat", where], stdout=subprocess.PIPE).stdout
open("/tmp/plain/ping", "wb").write(data); os.chmod("/tmp/plain/ping", 0o755); print("PING FILE | bytes copied without it |", len(data))
# 2. The file as it is beside the same bytes without its capability, over the sysctl.
ranges = [("as Docker sets it", None), ("closed", "1 0"), ("the service's group alone", "1001 1001"), ("everybody", "0 2147483647")]
for user, caps in [(None, KEPT), ("1001:1001", []), ("1001:1001", ["NET_RAW"])]:
    for name, r in ranges:
        idle(user, caps, ["--sysctl", f"net.ipv4.ping_group_range={r}"] if r else [], ["/tmp/plain:/plain:ro"])
        has = inside("cat", "/proc/sys/net/ipv4/ping_group_range")
        for label, binary in [("the image's own", where), ("without its capability", "/plain/ping")]:
            out = inside("sh", "-c", f"{binary} -c 3 -i 1 127.0.0.1 >/tmp/said 2>&1 & p=$!; sleep 1; echo SOCKETS icmp $(tail -n +2 /proc/net/icmp | wc -l) raw $(tail -n +2 /proc/net/raw | wc -l); wait $p; echo CODE $?; tail -4 /tmp/said")
            print(f"PING | user {user or 'root'} | caps {caps or 'none'} | sysctl {name} ({has}) | {label} | {'ANSWERED' if ' 0% packet loss' in out else 'NOT'} | {' ; '.join(out.splitlines())[:330]}", flush=True)
sh("docker", "rm", "-f", X, ok=False)
# 3. Uptime Kuma's own monitor on what may cure it.
for arm, extra, mounts in [("user 1001, the service's group in the range", ["--sysctl", "net.ipv4.ping_group_range=1001 1001"], []), ("user 1001, ping without its capability", [], [f"/tmp/plain/ping:{where}:ro"]), ("user 1001, both", ["--sysctl", "net.ipv4.ping_group_range=1001 1001"], [f"/tmp/plain/ping:{where}:ro"])]:
    at = "/tmp/kuma-ping"; fresh(at, 1001); print("=====", arm, flush=True)
    if start(arm, NEW, "1001:1001", [], at, {"HOME": "/tmp"}, extra, mounts): used(arm, at)
sh("docker", "rm", "-f", N); ended()
