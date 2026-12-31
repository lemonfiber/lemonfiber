"""The update to 12.4 on data it cannot convert, or a disk it does not start on, with nothing checked before: what it does, and whether 10.11.11 comes back."""
import os, sqlite3, sys
case = sys.argv[1]
sys.argv = ["stack.py", "none", "10"]
source = open("probe/stack.py").read()
exec(source.split('if sys.argv[1] == "fresh":')[0])

if case == "disk":
    print(shell("sudo", "sh", "-c", f"mkdir -p {ROOT} && truncate -s 12G /mnt/lf.img && mkfs.ext4 -q -m 0 /mnt/lf.img && mount -o loop /mnt/lf.img {ROOT} && chown {os.getuid()}:{os.getgid()} {ROOT} && df -h {ROOT}"))


def free():
    held = os.statvfs(ROOT)
    return held.f_bavail * held.f_frsize


def houses(when):
    token, who = owner()
    seen(f"{when}: version, accounts", (http(DOOR + "/System/Info/Public")[1].get("Version"), sorted(p["Name"] for p in http(DOOR + "/Users", token=token)[1])))
    seen(f"{when}: ana signs in, bob signs in", (signed("ana", PASS["ana"])[0], signed("bob", PASS["bob"])[0]))
    page = http(DOOR + f"/Items?userId={who}&Recursive=true&IncludeItemTypes=Movie&Limit=2", token=token)[1]
    seen(f"{when}: films", page.get("TotalRecordCount") if isinstance(page, dict) else page)


set_up(TEN)
shelves()
seen("scan on 10.11.11: seconds", scanned(owner()[0]))
for name in PASS:
    must(f"{name} is invited", run(TEN, "invite", name)[0] == 0)
    claimed(name)
if case == "names":
    must("a third account", http(DOOR + "/Users/New", "POST", {"Name": "third"}, token=owner()[0])[0] == 200)
    jellyfin = container("jellyfin-1")
    shell("docker", "stop", "-t", "60", jellyfin)
    held = [p for p in shell("sudo", "find", str(ROOT), "-name", "jellyfin.db", "-not", "-path", "*backup*").splitlines()]
    seen("the database", held)
    edit = "import sqlite3,sys; c=sqlite3.connect(sys.argv[1]); print(c.execute(\"update Users set Username='Ana' where Username='third'\").rowcount); c.commit(); print([r[0] for r in c.execute('select Username from Users')])"
    owned = shell("stat", "-c", "%u:%g", held[0])
    seen("two accounts that differ in capitals", shell("sudo", "python3", "-c", edit, held[0]))
    shell("sudo", "sh", "-c", f"chown {owned} {held[0]}*")
    shell("docker", "start", jellyfin)
    answering()
else:
    left = free() - 1700 * 1024 * 1024
    seen("filled up", shell("fallocate", "-l", str(left), str(ROOT / "fill")) or "yes")
    seen("free, in MB", free() // 1048576)
houses("10.11.11 before")

code, said, printed = run(TWELVE, "update", "stack")
seen("the update, read first: exits with", (code, told(said, "")[:600]))
approvals = sorted({a for n in walk(said) if isinstance(n, dict) for a in n.get("approvals") or [] if isinstance(a, str)})
watching = Watching()
code, said, printed = run(TWELVE, "update", "stack", "--confirm", *(w for a in approvals for w in ("--approve", a)))
watching.done()
seen("the update exits with, and says", (code, told(said, printed)[:2500]))
for n in walk(said):
    if isinstance(n, dict) and n.get("plugin") == "jellyfin" and ("why" in n or "taken" in n):
        seen("what it says of Jellyfin", {k: str(n.get(k))[:900] for k in ("taken", "why", "from")})
if case == "disk":
    seen("free after it, in MB", free() // 1048576)
seen("the containers", shell("docker", "ps", "-a", "--format", "{{.Names}} {{.Status}} {{.Image}}"))
try:
    seen("the media server answers through the door after", answering(180))
    houses("after the update")
except SystemExit as why:
    seen("after the update", str(why))
standing(TWELVE, "after the update")
code, said, printed = run(TWELVE, "up", "library")
seen("a start after it", (code, told(said, printed)[:600]))
try:
    answering(180)
    houses("after a start")
except SystemExit as why:
    seen("after a start", str(why))
