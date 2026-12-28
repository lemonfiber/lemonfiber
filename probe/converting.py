"""A used 10.11.11 moved to 12.4 on the same data, and back: what is kept, how long it takes, what each address says meanwhile."""
import os, secrets, subprocess, sys, time
from server import JELLYFIN_10, JELLYFIN_12, Server, docker, seen, started

FILMS, SERIES, EPISODES = int(sys.argv[1]), int(sys.argv[2]), 20
OWNER, WORD, MEMBER = "owner", secrets.token_urlsafe(24), "a-password-of-ana"
ROOT = os.path.abspath("room")
KEPT = ("Id", "Name", "Type", "Path", "ProviderIds", "OfficialRating", "ProductionYear", "DateCreated", "SortName")
WATCHED = ("PlaybackPositionTicks", "PlayCount", "IsFavorite", "Played", "LastPlayedDate")


def sh(command):
    return subprocess.run(command, shell=True, capture_output=True, text=True).stdout.strip()


def shelves():
    for one in ("media/films", "media/tv", "config", "cache"):
        os.makedirs(f"{ROOT}/{one}")
    done = docker("run", "--rm", "--user", f"{os.getuid()}:{os.getgid()}", "-v", f"{ROOT}/media:/media", "--entrypoint", "/usr/lib/jellyfin-ffmpeg/ffmpeg", JELLYFIN_10,
                  "-v", "error", "-f", "lavfi", "-i", "color=c=blue:s=320x180:d=20", "-f", "lavfi", "-i", "sine=d=20", "-c:v", "libx264", "-c:a", "aac", "/media/one.mkv")
    print("ffmpeg:", done[-300:])
    ratings = ("G", "PG-13", "R")
    for n in range(FILMS):
        name = f"Film {n:05d} ({1960 + n % 60})"
        at = f"{ROOT}/media/films/{name}"
        os.makedirs(at)
        os.link(f"{ROOT}/media/one.mkv", f"{at}/{name}.mkv")
        with open(f"{at}/movie.nfo", "w") as nfo:
            nfo.write(f"<movie><title>Film {n:05d}</title><year>{1960 + n % 60}</year><mpaa>{ratings[n % 3]}</mpaa><uniqueid type=\"tmdb\" default=\"true\">{900000 + n}</uniqueid>"
                      f"<genre>Genre {n % 12}</genre><actor><name>Actor {n % 700}</name><role>One</role></actor></movie>")
    for n in range(SERIES):
        at = f"{ROOT}/media/tv/Series {n:04d}"
        os.makedirs(f"{at}/Season 01")
        with open(f"{at}/tvshow.nfo", "w") as nfo:
            nfo.write(f"<tvshow><title>Series {n:04d}</title><mpaa>TV-PG</mpaa><uniqueid type=\"tvdb\" default=\"true\">{800000 + n}</uniqueid></tvshow>")
        for e in range(1, EPISODES + 1):
            os.link(f"{ROOT}/media/one.mkv", f"{at}/Season 01/Series {n:04d} S01E{e:02d}.mkv")


def up(image, room=""):
    started(image, "--user", f"{os.getuid()}:{os.getgid()}", "-v", f"{ROOT}/config{room}:/config", "-v", f"{ROOT}/cache{room}:/cache", "-v", f"{ROOT}/media:/media:ro")


def scanned(server, most=2400):
    server.call("/Library/Refresh", "POST", token=server.key)
    began = time.time()
    time.sleep(3)
    while time.time() - began < most:
        tasks = server.call("/ScheduledTasks", token=server.key)[1]
        task = next((t for t in tasks if t.get("Key") == "RefreshLibrary"), {}) if isinstance(tasks, list) else {}
        if task.get("State") == "Idle":
            return round(time.time() - began, 1), (task.get("LastExecutionResult") or {}).get("Status")
        time.sleep(2)
    return "never finished", None


def everything(server, members):
    held = {"users": {}, "items": {}, "watched": {}, "libraries": {}}
    for user in server.call("/Users", token=server.key)[1]:
        held["users"][user["Name"]] = user
    for name, who in members.items():
        page = server.call(f"/Items?userId={who}&Recursive=true&Fields=Path,ProviderIds,DateCreated,SortName&EnableUserData=true", token=server.key, timeout=600)[1]
        for item in page["Items"]:
            held["items"][item["Id"]] = {k: item.get(k) for k in KEPT}
            held["watched"][f"{name} {item['Id']}"] = {k: (item.get("UserData") or {}).get(k) for k in WATCHED}
        held[f"visible to {name}"] = len(page["Items"])
    for folder in server.call("/Library/VirtualFolders", token=server.key)[1]:
        held["libraries"][folder["Name"]] = (folder.get("ItemId"), folder.get("Locations"), folder.get("CollectionType"))
    held["config"] = {"system": server.call("/System/Configuration", token=server.key)[1], "network": server.call("/System/Configuration/network", token=server.key)[1]}
    return held


def flat(held):
    return {k: v for k, v in held.items() if not isinstance(v, dict)} | {f"{k}.{i}": w for k, v in held.items() if isinstance(v, dict) for i, w in v.items()}


def compared(when, before, after):
    for name in ("users", "libraries", "config"):
        for one in before[name].keys() | after[name].keys():
            was, now = before[name].get(one), after[name].get(one)
            if was == now:
                continue
            if isinstance(was, dict) and isinstance(now, dict):
                a, b = flat(was), flat(now)
                seen(f"{when}: {name} {one} differs", {k: (a.get(k, "absent"), b.get(k, "absent")) for k in sorted(a.keys() | b.keys()) if a.get(k, "absent") != b.get(k, "absent")})
            else:
                seen(f"{when}: {name} {one} differs", (was, now))
    gone, new = before["items"].keys() - after["items"].keys(), after["items"].keys() - before["items"].keys()
    seen(f"{when}: items before, after, gone, new", (len(before["items"]), len(after["items"]), len(gone), len(new)))
    seen(f"{when}: some gone", [before["items"][i] for i in list(gone)[:3]])
    seen(f"{when}: some new", [after["items"][i] for i in list(new)[:3]])
    fields = {}
    for i in before["items"].keys() & after["items"].keys():
        for k in KEPT:
            if before["items"][i][k] != after["items"][i][k]:
                fields.setdefault(k, []).append((before["items"][i][k], after["items"][i][k]))
    seen(f"{when}: item fields that moved, how many, one of them", {k: (len(v), v[0]) for k, v in fields.items()})
    lost = {k: (v, after["watched"].get(k)) for k, v in before["watched"].items() if v != after["watched"].get(k)}
    seen(f"{when}: watched states that differ, of how many, some", (len(lost), len(before["watched"]), list(lost.items())[:4]))
    seen(f"{when}: visible to each", {k: (before[k], after.get(k)) for k in before if k.startswith("visible")})


def watched_over(began, most=3600):
    """Every address asked four times a second until the server itself answers: when each answer changed."""
    server, last, answers, ready = Server(), {}, [], None
    while time.time() - began < most:
        now = round(time.time() - began, 1)
        for path in ("/System/Info/Public", "/Users/Public", "/health", "/"):
            status, said = server.call(path, timeout=6)
            what = (status, (said.get("Version") if isinstance(said, dict) else str(said)[:60]))
            if last.get(path) != what:
                last[path] = what
                answers.append((now, path, *what))
        health = docker("inspect", "server", "--format", "{{.State.Status}} {{if .State.Health}}{{.State.Health.Status}}{{end}}")
        if last.get("engine") != health:
            last["engine"] = health
            answers.append((now, "engine", health))
        if last["/Users/Public"][0] == 200 and last["/System/Info/Public"][0] == 200:
            ready = now
            break
        if not health.startswith("running"):
            break
        time.sleep(0.25)
    for one in answers:
        seen("  after seconds", one)
    return ready


def told(words, most=40):
    lines = [line for line in docker("logs", "server").splitlines() if any(w in line for w in words)]
    for line in lines[:most]:
        print("  LOG", line[:260])
    print(f"  LOG ({len(lines)} such lines)", flush=True)


shelves()
server = Server()
up(JELLYFIN_10)
server.answers()
server.first_run(OWNER, WORD)
options = {"LibraryOptions": {"EnableInternetProviders": False, "PathInfos": [], "TypeOptions": []}}
for name, kind, at in (("Films", "movies", "films"), ("Series", "tvshows", "tv")):
    seen(f"library {name} made", server.call(f"/Library/VirtualFolders?name={name}&collectionType={kind}&paths=/media/{at}&refreshLibrary=false", "POST", options, token=server.key))
seen("scan on 10.11.11: seconds, result", scanned(server))
ana, bob = server.made("ana", MEMBER), server.made("bob")
films = next(f["ItemId"] for f in server.call("/Library/VirtualFolders", token=server.key)[1] if f["Name"] == "Films")
seen("ana held to films, thirteen and no unrated", server.policy(ana, EnableAllFolders=False, EnabledFolders=[films], MaxParentalRating=13, BlockUnratedItems=["Movie", "Series"], LoginAttemptsBeforeLockout=5))
own = server.call("/Users/Me", token=server.signed(OWNER, WORD)[1])[1]["Id"]
members = {"ana": ana, "bob": bob, "owner": own}
page = server.call(f"/Items?userId={ana}&Recursive=true&IncludeItemTypes=Movie", token=server.key)[1]["Items"]
for n, item in enumerate(page[:60]):
    server.call(f"/UserItems/{item['Id']}/UserData?userId={ana}", "POST", {"Played": n % 2 == 0, "PlayCount": n % 2 ^ 1, "PlaybackPositionTicks": 0 if n % 2 == 0 else 50000000 + n, "IsFavorite": n % 5 == 0, "LastPlayedDate": "2026-11-01T10:00:00Z"}, token=server.key)
for item in server.call(f"/Items?userId={bob}&Recursive=true&IncludeItemTypes=Episode&Limit=40", token=server.key)[1]["Items"]:
    server.call(f"/UserPlayedItems/{item['Id']}?userId={bob}", "POST", token=server.key)
seen("a collection", server.call("/Collections?name=Together&ids=" + ",".join(i["Id"] for i in page[:5]), "POST", token=server.key)[0])
seen("a playlist of bob", server.call("/Playlists", "POST", {"Name": "Evening", "Ids": [i["Id"] for i in page[:4]], "UserId": bob, "MediaType": "Video"}, token=server.key)[0])
session = server.signed("ana", MEMBER, "television")[1]
time.sleep(5)
before = everything(server, members)
seen("on 10.11.11: items, users, watched", (len(before["items"]), len(before["users"]), sum(any(v for v in w.values()) for w in before["watched"].values())))
docker("stop", "-t", "120", "server")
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
