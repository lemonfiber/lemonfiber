from uptimekuma_parts import *
sh("docker", "pull", "-q", NEW)
made = json.loads(sh("docker", "inspect", NEW))[0]["Config"]
print("IMAGE | entrypoint", made.get("Entrypoint"), "| command", made.get("Cmd"), "| path", [e for e in made["Env"] if e.startswith("PATH=")], flush=True)
path = next(e[5:] for e in made["Env"] if e.startswith("PATH="))
env = {"HOME": "/tmp", "PATH": "/tmp/bin:" + path}
SAYS = "ping could not be copied, so ping monitors do not work"
def copying(source): return ["sh", "-c", f"{{ mkdir -p /tmp/bin && cp {source} /tmp/bin/ping && ln -sf ping /tmp/bin/ping6 && /tmp/bin/ping -V >/dev/null; }} || {{ rm -rf /tmp/bin; echo '{SAYS}' >&2; }}; exec " + " ".join(made["Cmd"])]
command = copying("/usr/bin/ping")
print("COMMAND |", command)
MEMORY = ("--tmpfs", "/tmp:mode=1777")
PLAIN = made["Cmd"]
ARMS = [("1001, in the container's own layer", "1001:1001", (), command, True), ("1001, nothing to copy", "1001:1001", (), copying("/usr/bin/no-such-ping"), False)]
bad = []
for k, (arm, user, extra, asked, wants) in enumerate(ARMS):
    at = f"/tmp/kuma-{k}"; fresh(at, user.split(":")[0]); print("=====", arm, flush=True)
    if not start(arm, NEW, user, KEPT, at, env, extra, (), asked): bad.append((arm, "does not start")); continue
    said = script("first"); beats = {m: said.get("beat " + m) for m in ("http", "ping", "port", "real-browser")}
    pings = (beats["ping"] or [0])[0] == 1; told = SAYS in sh("docker", "logs", N, ok=False)
    print(f"ARM | {arm} | ping {'WORKS' if pings else 'FAILS'} | log says so {told} | {json.dumps(beats)[:600]} | mounted {sh('docker', 'exec', N, 'sh', '-c', 'grep -E \" /(tmp|dev/shm) \" /proc/mounts', ok=False).strip()}", flush=True)
    if wants is not None and pings != wants: bad.append((arm, "ping", pings))
    if pings == told: bad.append((arm, "the log says otherwise"))
    if [(beats[m] or [0])[0] for m in ("http", "port")] != [1, 1]: bad.append((arm, "another monitor", beats))
    if pings:
        processes(arm, N)
        for name in ("ping", "ping6"): print("BY NAME |", name, "|", sh("docker", "exec", N, "sh", "-c", f"command -v {name}; {name} -c1 {'127.0.0.1' if name == 'ping' else '::1'} 2>&1 | tail -3", ok=False).replace(chr(10), " ; "))
    sh("docker", "restart", N)
    if not until(lambda: entry()[0] == 200, 150): bad.append((arm, "is not back after a restart"))
    elif not extra or extra != ("--read-only",): kept(arm, "everything is there after a restart")
for arm, asked in (("nowhere to write, with the copy", command), ("nowhere to write, as the image starts it", PLAIN)):
    at = "/tmp/kuma-ro"; fresh(at, "1001"); run(N, NEW, "1001:1001", KEPT, [f"{at}/config:/app/data"], {"UPTIME_KUMA_DB_TYPE": "sqlite", **env}, 3001, ("--read-only",), asked)
    up = bool(until(lambda: entry()[0] == 200, 90)); state = sh("docker", "inspect", "-f", "{{.State.Status}} code {{.State.ExitCode}}", N).strip()
    print(f"READ-ONLY | {arm} | answers {up} | {state} |", [l for l in sh("docker", "logs", N, ok=False).splitlines() if "ERROR" in l or "ping could" in l or "failed" in l][:5], flush=True)
print("LENGTH |", len(command[2]))
sh("docker", "rm", "-f", N); print("== not as wanted:", bad); ended(); sys.exit(bool(bad or failed))
