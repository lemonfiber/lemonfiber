"""The power gone in the middle of the stack's update to 12.4, or in the middle of the undo of it, and what the next command makes of it."""
import os, signal, sys
case, films = sys.argv[1], sys.argv[2]
sys.argv = ["stack.py", "none", films]
exec(open("probe/stack.py").read().split('if sys.argv[1] == "fresh":')[0])
CUT = """systemctl stop docker.socket
systemctl kill -s SIGKILL docker containerd
pkill -9 -f '[c]ontainerd-shim'
pkill -9 -f '[j]ellyfin'
sync
sleep 5
systemctl reset-failed docker containerd
systemctl start containerd docker.socket docker
"""


def version():
    said = http(DOOR + "/System/Info/Public", timeout=5)[1]
    return said.get("Version") if isinstance(said, dict) else None


def image():
    name = container("jellyfin-1")
    return shell("docker", "inspect", name, "--format", "{{.Config.Image}} {{.State.Status}}") if name else "none"


def cut_in(args, due, within=1500):
    """`args` run and killed with everything on the machine as soon as `due` says so."""
    old = shell("docker", "inspect", container("jellyfin-1"), "--format", "{{.Id}}")
    began, reached = time.time(), None
    with open("/tmp/acting.log", "w") as log:
        acting = subprocess.Popen([TWELVE, "--json", *DIRS, *args], stdout=log, stderr=log, start_new_session=True)
        while time.time() - began < within and acting.poll() is None:
            reached = due(old)
            if reached:
                break
            time.sleep(0.02)
        if must(f"{args[0]} is under way when the power goes", bool(reached) and acting.poll() is None, open("/tmp/acting.log").read()[-3000:]):
            os.killpg(acting.pid, signal.SIGKILL)
            acting.wait()
    seen("seconds until the power goes, at", (round(time.time() - began, 1), reached))
    pathlib.Path("/tmp/cut.sh").write_text(CUT)
    shell("sudo", "sh", "/tmp/cut.sh")
    seen("Jellyfin after the power is back, nothing typed yet", (image(), version()))


def converting(old):
    name = container("jellyfin-1")
    if name and shell("docker", "inspect", name, "--format", "{{.Id}}") != old:
        applied = shell("docker", "logs", name).count("was successfully applied")
        return f"{applied} migrations applied" if applied >= 6 else None
    return None


def replaced(old):
    name = container("jellyfin-1")
    now = shell("docker", "inspect", name, "--format", "{{.Id}}") if name else "gone"
    return f"Jellyfin's container is {now[:12]}" if now != old else None


def typed(*args):
    code, said, printed = agreed(TWELVE, *args)
    must(f"{' '.join(args)[:60]} after the cut", code == 0, told(said, printed))
    print(printed[-3500:])
    seen("answers through the door after", answering())
    seen("Jellyfin now", (image(), version()))


set_up(TEN)
shelves()
seen("scan on 10.11.11: seconds", scanned(owner()[0]))
for name in PASS:
    must(f"{name} is invited", run(TEN, "invite", name)[0] == 0)
    claimed(name)
token, who = signed("ana", PASS["ana"])[1:]
for item in http(DOOR + f"/Items?userId={who}&Recursive=true&IncludeItemTypes=Movie&Limit=3", token=token)[1]["Items"]:
    http(DOOR + f"/UserPlayedItems/{item['Id']}?userId={who}", "POST", {}, token=token)
used("10.11.11")
code, said, printed = run(TWELVE, "update", "stack")
approvals = sorted({a for n in walk(said) if isinstance(n, dict) for a in n.get("approvals") or [] if isinstance(a, str)})
update = ["update", "stack", "--confirm", *(w for a in approvals for w in ("--approve", a))]
if case == "update":
    cut_in(update, converting)
    typed("up", "library")
    must("the version from before is back", version() == "10.11.11", str(version()))
    used("10.11.11 after the cut")
    standing(TWELVE, "10.11.11 after the cut")
    keeper(TWELVE, "10.11.11 after the cut")
    finish()

code, said, printed = run(TWELVE, *update)
must("the stack's update to 12.4", code == 0 and version() == "12.4.0", told(said, printed))
code, said, printed = run(TWELVE, "history")
stamp = next((n.get("at") or n.get("stamp") for n in walk(said) if isinstance(n, dict) and isinstance(n.get("update"), dict) and n["update"].get("plugin") == "jellyfin"), None)
if not must("the history offers the update to go back on", bool(stamp), printed[:1500]):
    finish()
cut_in(["undo", str(stamp)], replaced)
typed("up", "library")
seen("after the next command, the version is", version())
if version() != "10.11.11":
    code, said, printed = run(TWELVE, "undo", str(stamp))
    must("the undo, asked for again", code == 0, told(said, printed))
    seen("answers through the door after", answering())
must("the version from before is back", version() == "10.11.11", str(version()))
used("10.11.11 after the undo that was cut off")
standing(TWELVE, "10.11.11 after the undo that was cut off")
keeper(TWELVE, "10.11.11 after the undo that was cut off")
finish()
