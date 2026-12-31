"""12.4 killed at many points of converting a used 10.11.11 and started again, each more than once: does it come back, and if not, what does it say."""
import re, sys, time
from server import JELLYFIN_10, JELLYFIN_12, docker, seen
from room import ROOT, sh, up, used, watched_over

server, members, page, session, before = used()
came = []
for turn in range(2):
    for cut in (2, 5, 8, 11, 14, 16, 18, 21, 26, 30):
        room = "-cut"
        sh(f"rm -rf {ROOT}/config{room} {ROOT}/cache{room}; cp -a {ROOT}/config {ROOT}/config{room}; cp -a {ROOT}/cache {ROOT}/cache{room}")
        up(JELLYFIN_12, room)
        began = time.time()
        while time.time() - began < 120:
            said = docker("logs", "server")
            if said.count("was successfully applied") >= cut or "Startup complete" in said:
                break
            time.sleep(0.01)
        docker("kill", "server")
        said = docker("logs", "server")
        applied, last = said.count("was successfully applied"), [l for l in said.splitlines() if "igration" in l][-1:]
        began = time.time()
        up(JELLYFIN_12, room)
        first = watched_over(began, 90)
        second = None
        if not first:
            seen(f"turn {turn}, cut {cut}: the last word before the cut", last)
            print(docker("logs", "server")[-5000:], flush=True)
            seen(f"turn {turn}, cut {cut}: what it is doing", docker("top", "server"))
            seen("the files", sh(f"ls -la {ROOT}/config{room}/data | grep -i db; ls -la {ROOT}/config{room}/data/SQLiteBackups"))
            docker("restart", "-t", "20", "server")
            second = watched_over(time.time(), 90)
            print("SECOND", docker("logs", "--since", "100s", "server")[-2500:], flush=True)
        came.append((turn, cut, applied, first, second))
        seen("turn, cut, applied, back after seconds, back at a second start", came[-1])
        docker("rm", "-f", "server")
seen("all", came)
