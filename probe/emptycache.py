"""12.4 converting a copy beside an empty cache: whether everything is there afterwards, with the empty cache and with the house's own."""
from room import MEMBER, ROOT, compared, everything, sh, up, used, watched_over
from server import JELLYFIN_10, JELLYFIN_12, docker, seen
import os, time

server, members, page, session, before = used()
sh(f"cp -a {ROOT}/config {ROOT}/config-copy; mkdir -p {ROOT}/cache-copy")
seen("the cache holds, in KB and files", (sh(f"du -sk {ROOT}/cache | cut -f1"), sh(f"find {ROOT}/cache -type f | wc -l")))
docker("rm", "-f", "converting")
print(docker("run", "--name", "converting", "--network", "none", "--user", f"{os.getuid()}:{os.getgid()}", "-v", f"{ROOT}/config-copy:/config", "-v", f"{ROOT}/cache-copy:/cache", JELLYFIN_12, "--mode", "MigrateSystem")[-1500:])
seen("ends as", docker("inspect", "converting", "--format", "{{.State.Status}} exit {{.State.ExitCode}}"))
seen("the empty cache after it, files", sh(f"find {ROOT}/cache-copy -type f | wc -l"))
sh(f"cp -a {ROOT}/config-copy {ROOT}/config-own; cp -a {ROOT}/cache {ROOT}/cache-own")
for what, room in (("with the empty cache", "-copy"), ("with the house's own cache", "-own")):
    began = time.time()
    up(JELLYFIN_12, room)
    ready = watched_over(began, 120)
    said = docker("logs", "server")
    seen(f"{what}: answers after, still converted", (ready, said.count("was successfully applied")))
    if ready:
        compared(what, before, everything(server, members))
        seen(f"{what}: ana, the key, the session", (server.signed("ana", MEMBER)[0], server.call("/Users", token=server.key)[0], server.call("/Users/Me", token=session)[0]))
    docker("stop", "-t", "60", "server")
