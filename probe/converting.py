"""A used 10.11.11 moved to 12.4 on the same data, and back: what is kept, how long it takes, what each address says meanwhile."""
import time
from server import JELLYFIN_10, JELLYFIN_12, docker, seen
from room import MEMBER, ROOT, compared, everything, scanned, sh, told, up, used, watched_over

server, members, page, session, before = used()
bob = members["bob"]
seen("data on disk, database", (sh(f"du -sh {ROOT}/config"), sh(f"ls -la {ROOT}/config/data/*.db*")))
for one in ("config", "cache"):
    sh(f"cp -a {ROOT}/{one} {ROOT}/{one}-kept && cp -a {ROOT}/{one} {ROOT}/{one}-cut && cp -a {ROOT}/{one} {ROOT}/{one}-again")

print("=== 10.11.11 started again on its own data, for comparison")
began = time.time(); up(JELLYFIN_10, "-again"); seen("10.11.11 again: seconds until it answers", watched_over(began))
docker("stop", "-t", "120", "server"); sh(f"rm -rf {ROOT}/config-again {ROOT}/cache-again")

print("=== 12.4 on the data of 10.11.11")
began = time.time(); up(JELLYFIN_12); seen("12.4: seconds until it answers", watched_over(began))
told(("igration", "ackup", "[ERR]", "[FTL]", "Startup complete"), 140)
compared("right after", before, everything(server, members))
seen("the television's session, the minted key, ana, bob without a password", (server.call("/Users/Me", token=session)[0], server.call("/Users", token=server.key)[0], server.signed("ana", MEMBER)[0], server.signed("bob", "")[0]))
seen("the collection and the playlist", [(i["Name"], i["Type"], i.get("ChildCount")) for i in server.call(f"/Items?userId={bob}&Recursive=true&IncludeItemTypes=BoxSet,Playlist&Fields=ChildCount", token=server.key)[1]["Items"]])
named = f'Client="p", Device="p", DeviceId="p", Version="1", Token="{server.key}"'
for label, headers in (("X-Emby-Token", {"X-Emby-Token": server.key}), ("X-MediaBrowser-Token", {"X-MediaBrowser-Token": server.key}), ("Authorization, Token only", {"Authorization": f'MediaBrowser Token="{server.key}"'}),
                       ("X-Emby-Authorization", {"X-Emby-Authorization": "MediaBrowser " + named}), ("Authorization, Emby scheme", {"Authorization": "Emby " + named})):
    seen(f"12.4, converted: a token in {label}", server.call("/Users", headers=headers)[0])
for path in (f"/Users?api_key={server.key}", f"/Users?ApiKey={server.key}", f"/emby/Users?ApiKey={server.key}", f"/mediabrowser/Users?ApiKey={server.key}", "/emby/System/Info/Public"):
    seen("12.4, converted: " + path.replace(server.key, "KEY"), server.call(path, headers={})[0])
film = page[0]["Id"]
for path in (f"/Videos/{film}/stream?static=true", f"/emby/Videos/{film}/stream?static=true", f"/Items/{film}/Download", f"/Videos/{film}/master.m3u8?MediaSourceId={film}", f"/Items/{film}/Images/Primary", "/Branding/Splashscreen", "/Items"):
    seen("12.4, nobody asks " + path.replace(film, "ITEM"), server.call(path, headers={}, raw=True)[0])
seen("the scan 12's notes ask for: seconds, result", scanned(server))
compared("after the scan", before, everything(server, members))
docker("stop", "-t", "120", "server")

print("=== 10.11.11 on data 12.4 has converted")
began = time.time(); up(JELLYFIN_10); seen("back on converted data: seconds until it answers, or none", watched_over(began, 150))
told(("[ERR]", "[FTL]", "xception", "Startup complete"), 14)
print("=== 10.11.11 on the kept copy")
began = time.time(); up(JELLYFIN_10, "-kept"); seen("back on the copy: seconds until it answers", watched_over(began))
compared("back on the copy", before, everything(server, members))
seen("back on the copy: ana, bob, the key", (server.signed("ana", MEMBER)[0], server.signed("bob", "")[0], server.call("/Users", token=server.key)[0]))

print("=== 12.4 cut off partway, then started again")
began = time.time(); up(JELLYFIN_12, "-cut")
while time.time() - began < 600:
    said = docker("logs", "server")
    if said.count("was successfully applied") >= 12 or "Startup complete" in said:
        break
    time.sleep(0.05)
docker("kill", "server"); seen("cut after seconds, migrations applied", (round(time.time() - began, 1), docker("logs", "server").count("was successfully applied")))
began = time.time(); up(JELLYFIN_12, "-cut"); seen("started again: seconds until it answers", watched_over(began))
told(("[ERR]", "[FTL]", "Startup complete"), 14)
try:
    compared("after the cut", before, everything(server, members))
except Exception as why:
    seen("after the cut nothing could be read", repr(why))
