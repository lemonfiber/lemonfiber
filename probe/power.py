"""The power gone while 12.4 converts inside lemonfiber's own update; or the server held back until lemonfiber's own clock runs out. What the household finds."""
import os, signal, sys
case, films = sys.argv[1], sys.argv[2]
sys.argv = ["stack.py", "none", films]
exec(open("probe/stack.py").read().split('if sys.argv[1] == "fresh":')[0])


def finds(when):
    """What the household finds, with nobody having typed anything."""
    info, users = http(DOOR + "/System/Info/Public", timeout=5), http(DOOR + "/Users/Public", timeout=5)
    seen(f"{when}: the door says", (info[0], info[1].get("Version") if isinstance(info[1], dict) else str(info[1])[:80], users[0]))
    seen(f"{when}: ana signs in", signed("ana", PASS["ana"])[0])
    name = container("jellyfin-1")
    seen(f"{when}: the container", shell("docker", "inspect", name, "--format", "{{.Config.Image}} {{.State.Status}} {{if .State.Health}}{{.State.Health.Status}}{{end}} policy {{.HostConfig.RestartPolicy.Name}} started {{.State.StartedAt}}") if name else "none")


set_up(TEN, "true" if case == "boot" else "false")
shelves()
seen("scan on 10.11.11: seconds", scanned(owner()[0]))
for name in PASS:
    must(f"{name} is invited", run(TEN, "invite", name)[0] == 0)
    claimed(name)
finds("10.11.11 before")
code, said, printed = run(TWELVE, "update", "stack")
approvals = sorted({a for n in walk(said) if isinstance(n, dict) for a in n.get("approvals") or [] if isinstance(a, str)})
log = open("/tmp/update.log", "w")
old = shell("docker", "inspect", container("jellyfin-1"), "--format", "{{.Id}}")
began = time.time()
updating = subprocess.Popen([TWELVE, "--json", *DIRS, "update", "stack", "--confirm", *(w for a in approvals for w in ("--approve", a))], stdout=log, stderr=log, start_new_session=True)
cut = None
while time.time() - began < 1500 and updating.poll() is None:
    name = container("jellyfin-1")
    if name and shell("docker", "inspect", name, "--format", "{{.Id}}") != old:
        said = shell("docker", "logs", name)
        applied = said.count("was successfully applied")
        if applied >= 6:
            cut = applied
            break
    time.sleep(0.02)
seen("seconds until the conversion was under way, migrations applied", (round(time.time() - began, 1), cut))
if case == "held":
    shell("docker", "pause", name)
    seen("the server is held still, as a slow disk would", True)
    for _ in range(80):
        if updating.poll() is not None:
            break
        state = shell("docker", "inspect", container("jellyfin-1") or name, "--format", "{{.Config.Image}} {{.State.Status}}")
        time.sleep(5)
    seen("the update ended after seconds, with", (round(time.time() - began), updating.poll(), state))
    print(open("/tmp/update.log").read()[-6000:])
    finds("after the update gave up")
else:
    os.killpg(updating.pid, signal.SIGKILL)
    pathlib.Path("/tmp/cut.sh").write_text("""systemctl stop docker.socket
systemctl kill -s SIGKILL docker containerd
pkill -9 -f '[c]ontainerd-shim'
pkill -9 -f '[j]ellyfin'
sync
sleep 5
systemctl reset-failed docker containerd
systemctl start containerd docker.socket docker
""")
    print(shell("sudo", "sh", "/tmp/cut.sh"))
    print(shell("docker", "ps", "-a", "--format", "{{.Names}} {{.Status}} {{.Image}}"))
    began = time.time()
    if case == "boot":
        seen("what starts at boot", shell("sh", "-c", "systemctl --user list-unit-files 2>/dev/null | grep -i lemon; ls ~/.config/systemd/user 2>/dev/null; grep -h ExecStart ~/.config/systemd/user/*lemon* 2>/dev/null"))
        code, said, printed = run(TWELVE, "up", "--at-boot")
        seen("the start of the boot: exits with, after seconds, says", (code, round(time.time() - began), told(said, printed)[:1200]))
    for minute in (1, 3, 5):
        time.sleep(max(0, minute * 60 - (time.time() - began)))
        finds(f"{minute} minutes after the power is back")
    name = container("jellyfin-1")
    print(shell("docker", "logs", "--tail", "25", name)[-3000:] if name else "no such container")
code, said, printed = run(TWELVE, "up", "library")
seen("the first command somebody types: exits with, says", (code, told(said, printed)[:1500]))
seen("answers through the door", (lambda: answering(240))() if code == 0 else "not asked")
finds("after that command")
