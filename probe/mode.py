"""12.4's own mode that converts and ends: whether it does everything, how each kind of ending reads, and what is left after a cut."""
import glob, os, re, sqlite3, time
from server import JELLYFIN_10, JELLYFIN_12, docker, seen
from room import MEMBER, ROOT, compared, everything, sh, up, used, watched_over

server, members, page, session, before = used()
WORKED = ("was successfully applied", "Perform migration", "Error while starting server", "[FTL]", "ptimiz", "SQLite Error", "nsufficient")


def fresh(room):
    sh(f"rm -rf {ROOT}/config{room} {ROOT}/cache{room}; cp -a {ROOT}/config {ROOT}/config{room}; cp -a {ROOT}/cache {ROOT}/cache{room}")


def begun(at, cache):
    docker("rm", "-f", "converting")
    docker("run", "-d", "--name", "converting", "--network", "none", "--restart", "no", "--user", f"{os.getuid()}:{os.getgid()}", "-v", f"{at}:/config", "-v", f"{cache}:/cache", JELLYFIN_12, "--mode", "MigrateSystem", check=True)
    return time.time()


def ended(what, began, most=600):
    while time.time() - began < most and docker("inspect", "converting", "--format", "{{.State.Status}}") == "running":
        time.sleep(0.1)
    state = docker("inspect", "converting", "--format", "{{.State.Status}} exit {{.State.ExitCode}}")
    said = docker("logs", "converting")
    seen(f"{what}: ends as, after seconds", (state, round(time.time() - began, 1)))
    seen(f"{what}: in its log", {w: said.count(w) for w in WORKED})
    print("LOG " + "\nLOG ".join(said.splitlines()[-14:]), flush=True)
    return state, said


def kept(room):
    return sh(f"ls -la {ROOT}/config{room}/data | grep -i 'jellyfin.db'; ls {ROOT}/config{room}/data/SQLiteBackups 2>/dev/null")


def ordinary(what, room, judged=True):
    began = time.time()
    up(JELLYFIN_12, room)
    ready = watched_over(began, 120)
    said = docker("logs", "server")
    seen(f"{what}: an ordinary start: seconds, migrations it still applied, performed", (ready, said.count("was successfully applied"), said.count("Perform migration")))
    if ready and judged:
        compared(what, before, everything(server, members))
        seen(f"{what}: ana, bob, the key, the session", (server.signed("ana", MEMBER)[0], server.signed("bob", "")[0], server.call("/Users", token=server.key)[0], server.call("/Users/Me", token=session)[0]))
    docker("stop", "-t", "60", "server")


print("=== a good end")
fresh("-good")
ended("good", begun(f"{ROOT}/config-good", f"{ROOT}/cache-good"))
seen("good: files", kept("-good"))
ended("good, asked once more", begun(f"{ROOT}/config-good", f"{ROOT}/cache-good"))
ordinary("good", "-good")

print("=== two names that clash")
fresh("-pair")
with sqlite3.connect(f"{ROOT}/config-pair/data/jellyfin.db") as held:
    held.execute("update Users set Username = 'Ana' where Username = 'bob'")
ended("clash", begun(f"{ROOT}/config-pair", f"{ROOT}/cache-pair"))
seen("clash: files", kept("-pair"))
ended("clash, asked once more", begun(f"{ROOT}/config-pair", f"{ROOT}/cache-pair"))

print("=== too little room")
size = int(sh(f"du -sm {ROOT}/config | cut -f1")) + int(sh(f"du -sm {ROOT}/cache | cut -f1"))
at = f"{ROOT}/disk"
print(sh(f"truncate -s {size + 1200}M {ROOT}/disk.img && mkfs.ext4 -q -m 0 {ROOT}/disk.img && mkdir -p {at} && sudo mount -o loop {ROOT}/disk.img {at} && sudo chown $(id -u):$(id -g) {at} && cp -a {ROOT}/config {ROOT}/cache {at}/ && df -m {at} | tail -1"))
ended("no room", begun(f"{at}/config", f"{at}/cache"))

print("=== a database that cannot be read, one that is not there, a directory it may not write")
fresh("-torn")
sh(f"dd if=/dev/urandom of={ROOT}/config-torn/data/jellyfin.db bs=4096 seek=20 count=200 conv=notrunc")
ended("torn", begun(f"{ROOT}/config-torn", f"{ROOT}/cache-torn"))
fresh("-shut")
sh(f"chmod -R a-w {ROOT}/config-shut/data")
ended("shut", begun(f"{ROOT}/config-shut", f"{ROOT}/cache-shut"))
sh(f"chmod -R u+w {ROOT}/config-shut/data")

print("=== asked to stop in the middle, and killed at ten points")
for cut, how in [(12, "stop"), *((n, "kill") for n in (2, 5, 8, 11, 14, 16, 18, 21, 26, 30))]:
    fresh("-cut")
    began = begun(f"{ROOT}/config-cut", f"{ROOT}/cache-cut")
    while time.time() - began < 120 and docker("inspect", "converting", "--format", "{{.State.Status}}") == "running" and docker("logs", "converting").count("was successfully applied") < cut:
        time.sleep(0.01)
    docker(how, "converting")
    ended(f"{how} at {cut}", began)
    state, said = ended(f"{how} at {cut}, begun again", begun(f"{ROOT}/config-cut", f"{ROOT}/cache-cut"), 120)
    if state.startswith("running"):
        seen(f"{how} at {cut}, begun again: still running, what it does", docker("top", "converting"))
        docker("kill", "converting")
    else:
        ordinary(f"{how} at {cut}, begun again", "-cut")
    fresh("-back")
    began = time.time()
    up(JELLYFIN_10, "-back")
    ready = watched_over(began, 120)
    after = everything(server, members) if ready else {}
    seen(f"{how} at {cut}: 10.11.11 on the kept copy: seconds, all the same", (ready, ready and after["items"] == before["items"] and after["watched"] == before["watched"] and after["users"].keys() == before["users"].keys()))
    docker("stop", "-t", "60", "server")
