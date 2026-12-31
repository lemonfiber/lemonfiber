"""How long 12.4 converts a used 10.11.11 on a disk that does few things a second, and how long 10.11.11 takes to start there."""
import os, time
from server import JELLYFIN_10, JELLYFIN_12, docker, seen, started
from room import ROOT, sh, told, used, watched_over

used()
disk = "/dev/" + sh("lsblk -no pkname $(df --output=source . | tail -1) | head -1")
seen("the disk, the database", (disk, sh(f"ls -la {ROOT}/config/data/jellyfin.db")))
for each in (0, 200, 80):
    for image, called in ((JELLYFIN_10, "10.11.11"), (JELLYFIN_12, "12.4")):
        sh(f"rm -rf {ROOT}/config-slow {ROOT}/cache-slow; cp -a {ROOT}/config {ROOT}/config-slow; cp -a {ROOT}/cache {ROOT}/cache-slow; sync; echo 3 | sudo tee /proc/sys/vm/drop_caches")
        held = ["--device-write-iops", f"{disk}:{each}", "--device-read-iops", f"{disk}:{each}"] if each else []
        began = time.time()
        started(image, *held, "--user", f"{os.getuid()}:{os.getgid()}", "-v", f"{ROOT}/config-slow:/config", "-v", f"{ROOT}/cache-slow:/cache", "-v", f"{ROOT}/media:/media:ro")
        ready = watched_over(began, 2400)
        seen(f"{each or 'as many as it can'} reads and writes a second: {called} answers after seconds", ready)
        docker("stop", "-t", "300", "server")
