"""How often the doctor calls the administrator's password refused while Jellyfin takes it, with Jellyfin and its adapter just started."""
import sys, time
binary, times = sys.argv[3], int(sys.argv[4])
sys.argv = [sys.argv[0], "none", "1"]
source = open("probe/stack.py").read()
exec(source[:source.index('if sys.argv[1] == "fresh":')])
import datetime

if not container("jellyfin-1"):
    set_up(binary)
came, denied, ended = {}, 0, 0
for turn in range(times):
    shell("docker", "restart", container("jellyfin-1"), container("jellyfin-adapter-1"))
    began = time.time()
    while time.time() - began < 180:
        well = subprocess.run(["docker", "exec", container("jellyfin-adapter-1"), "/jellyfin-adapter", "health"], capture_output=True).returncode == 0
        if well and http(DOOR + "/Users/Public", timeout=2)[0] == 200:
            break
        time.sleep(0.1)
    since = datetime.datetime.now(datetime.timezone.utc).isoformat()
    code, said, printed = run(binary, "doctor")
    one = next((n for n in walk(said) if isinstance(n, dict) and n.get("check") == "credentials.jellyfin"), {})
    outcome = (one.get("verdict") or {}).get("outcome")
    lines = shell("docker", "logs", "--since", since, container("jellyfin-1")).splitlines()
    signs = sum("request for admin has succeeded" in line for line in lines)
    no = sum("request for admin has been denied" in line for line in lines)
    invalid = sum("Invalid token" in line for line in lines)
    came[outcome] = came.get(outcome, 0) + 1
    seen(f"{binary}, turn {turn}", (outcome, {"admin signed in": signs, "admin denied": no, "invalid token": invalid}))
    if outcome == "fail":
        print("\n".join(re.sub(r"[A-Za-z0-9+/]{24,}", "<withheld>", line)[:220] for line in lines[:40]))
seen(f"{binary}: outcomes over {times}", came)
