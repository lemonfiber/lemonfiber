"""How much disk 12.4 uses while it converts a used 10.11.11, and how much it keeps."""
import os, threading, time
from server import JELLYFIN_12, docker, seen
from room import ROOT, sh, told, up, used, watched_over


def held(at):
    total = 0
    for folder, _, files in os.walk(f"{ROOT}/{at}"):
        for one in files:
            try:
                total += os.stat(f"{folder}/{one}").st_blocks * 512
            except OSError:
                pass
    return total


def mb(size):
    return round(size / 1048576, 1)


used()
docker("stop", "-t", "120", "server")
before = {at: held(at) for at in ("config", "cache", "config/data")}
seen("before: config, cache, data, in MB", {at: mb(size) for at, size in before.items()})
seen("before: the database's files", sh(f"ls -la {ROOT}/config/data/*.db*"))
most, over = {"config": [0, 0.0], "cache": [0, 0.0]}, threading.Event()


def watch():
    while not over.is_set():
        for at, top in most.items():
            now = held(at)
            if now > top[0]:
                top[0], top[1] = now, time.time() - began
        time.sleep(0.05)


began = time.time()
watching = threading.Thread(target=watch)
watching.start()
up(JELLYFIN_12)
seen("12.4: seconds until it answers", watched_over(began, 1800))
over.set()
watching.join()
for at, (top, when) in most.items():
    seen(f"{at}: the most it held at once, over what was there, in MB; after seconds", (mb(top - before[at]), round(when, 1)))
docker("stop", "-t", "120", "server")
for at in most:
    seen(f"{at}: over what was there afterwards, in MB", mb(held(at) - before[at]))
seen("after: the database's files", sh(f"ls -la {ROOT}/config/data/*.db* {ROOT}/config/data/SQLiteBackups 2>/dev/null"))
told(("ackup", "successfully checked"), 12)
