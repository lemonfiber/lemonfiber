"""12.4 stopped partway through converting a used 10.11.11: cut off, and with a full disk. What the operator has then, and what the copy gives."""
import os, sys, time
from server import JELLYFIN_10, JELLYFIN_12, docker, seen
from room import MEMBER, ROOT, compared, everything, sh, told, up, used, watched_over

server, members, page, session, before = used()
CUTS = [int(n) for n in sys.argv[3].split(",")]


def copied(room):
    sh(f"rm -rf {ROOT}/config{room} {ROOT}/cache{room}; cp -a {ROOT}/config {ROOT}/config{room}; cp -a {ROOT}/cache {ROOT}/cache{room}")


def applied():
    said = docker("logs", "server")
    return said.count("was successfully applied"), "Startup complete" in said


def stands(when):
    try:
        compared(when, before, everything(server, members))
        seen(f"{when}: ana, bob, the key", (server.signed("ana", MEMBER)[0], server.signed("bob", "")[0], server.call("/Users", token=server.key)[0]))
    except Exception as why:
        seen(f"{when}: nothing could be read", repr(why)[:200])


def left(room):
    seen(f"files{room}", sh(f"ls -la {ROOT}/config{room}/data | grep -i -E 'db|backup'; ls -laR {ROOT}/config{room}/data/SQLiteBackups {ROOT}/config{room}/data/backups 2>/dev/null"))


for cut in CUTS:
    room = f"-cut{cut}"
    copied(room)
    print(f"=== cut off once {cut} migrations were applied")
    began = time.time()
    up(JELLYFIN_12, room)
    while time.time() - began < 900:
        count, whole = applied()
        if count >= cut or whole:
            break
        time.sleep(0.02)
    docker("kill", "server")
    seen(f"cut {cut}: seconds, applied, finished before the cut", (round(time.time() - began, 1), *applied()))
    left(room)
    sh(f"cp -a {ROOT}/config{room} {ROOT}/config{room}-ten; cp -a {ROOT}/cache{room} {ROOT}/cache{room}-ten")
    began = time.time()
    up(JELLYFIN_10, room + "-ten")
    ready = watched_over(began, 90)
    seen(f"cut {cut}: 10.11.11 on what is left: seconds, or none", ready)
    told(("[ERR]", "[FTL]", "xception"), 6)
    if ready:
        stands(f"cut {cut}, 10.11.11 on what is left")
    docker("stop", "-t", "60", "server")
    began = time.time()
    up(JELLYFIN_12, room)
    ready = watched_over(began, 900)
    seen(f"cut {cut}: 12.4 started again: seconds, or none", ready)
    told(("[ERR]", "[FTL]", "xception"), 8)
    if ready:
        stands(f"cut {cut}, 12.4 started again")
    docker("stop", "-t", "60", "server")

print("=== a disk with less room than 12.4 asks for, and one that fills up while it converts")
size = int(sh(f"du -sm {ROOT}/config | cut -f1")) + int(sh(f"du -sm {ROOT}/cache | cut -f1"))
for name, room_mb, filled in (("small", size + 900, False), ("filling", size + 3200, True)):
    at = f"{ROOT}/disk-{name}"
    print(sh(f"truncate -s {room_mb + 300}M {ROOT}/{name}.img && mkfs.ext4 -q -m 0 {ROOT}/{name}.img && mkdir -p {at} && sudo mount -o loop {ROOT}/{name}.img {at} && sudo chown $(id -u):$(id -g) {at} && cp -a {ROOT}/config {ROOT}/cache {at}/ && df -m {at} | tail -1"))
    began = time.time()
    docker("rm", "-f", "server")
    print(docker("run", "-d", "--name", "server", "--user", f"{os.getuid()}:{os.getgid()}", "-p", "127.0.0.1:18096:8096", "-v", f"{at}/config:/config", "-v", f"{at}/cache:/cache", "-v", f"{ROOT}/media:/media:ro", JELLYFIN_12)[:12])
    if filled:
        while time.time() - began < 120 and "insufficient" not in docker("logs", "server") and "Perform migration" not in docker("logs", "server"):
            time.sleep(0.02)
        sh(f"dd if=/dev/zero of={at}/fill bs=1M 2>/dev/null; dd if=/dev/zero of={at}/fill2 bs=1k 2>/dev/null")
        seen("filling: migrations applied when it was full, room left", (applied(), sh(f"df -k {at} | tail -1")))
    seen(f"{name} disk: 12.4 answers after seconds, or none", watched_over(began, 90))
    told(("[ERR]", "[FTL]", "insufficient", "ollback", "ackup"), 25)
    seen(f"{name} disk: the engine's word", docker("inspect", "server", "--format", "{{.State.Status}} exit {{.State.ExitCode}} restarts {{.RestartCount}}"))
    docker("stop", "-t", "60", "server")
    seen(f"{name} disk: files", sh(f"ls -la {at}/config/data | grep -i db; ls -laR {at}/config/data/SQLiteBackups 2>/dev/null | head -20"))
    sh(f"rm -f {at}/fill {at}/fill2")
    for image, called in ((JELLYFIN_10, "10.11.11"), (JELLYFIN_12, "12.4")):
        if name == "small" and image == JELLYFIN_12:
            continue
        sh(f"rm -rf {ROOT}/config-room {ROOT}/cache-room; cp -a {at}/config {ROOT}/config-room; cp -a {at}/cache {ROOT}/cache-room")
        began = time.time()
        up(image, "-room")
        ready = watched_over(began, 300)
        seen(f"{name} disk: {called} on what is left, with room: seconds, or none", ready)
        told(("[ERR]", "[FTL]"), 6)
        if ready:
            stands(f"{name} disk, {called} on what is left")
        docker("stop", "-t", "60", "server")

print("=== the copy taken before, under 10.11.11")
copied("-kept")
began = time.time()
up(JELLYFIN_10, "-kept")
seen("the copy: seconds until it answers", watched_over(began))
stands("the copy")
