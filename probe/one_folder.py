"""One folder of somebody's own server looked at again: whether what is new appears, and whether a scan of theirs goes on."""
import json, os, pathlib, secrets, subprocess, sys, time, urllib.error, urllib.parse, urllib.request

IMAGE = f"docker.io/jellyfin/jellyfin:{sys.argv[1]}"
ROOT = pathlib.Path("/tmp/theirs")
AT = "http://127.0.0.1:18096"
MANY = 4000


def seen(what, answer):
    print(f"SEEN {what}: {answer}", flush=True)


def docker(*args):
    done = subprocess.run(["docker", *args], capture_output=True, text=True)
    return (done.stdout + done.stderr).strip()


def call(path, method="GET", body=None, token=None):
    said = 'MediaBrowser Client="probe", Device="probe", DeviceId="probe", Version="1"'
    headers = {"Content-Type": "application/json", "Authorization": said + (f', Token="{token}"' if token else "")}
    data = json.dumps(body).encode() if body is not None else (b"" if method == "POST" else None)
    try:
        with urllib.request.urlopen(urllib.request.Request(AT + path, method=method, headers=headers, data=data), timeout=60) as got:
            status, text = got.status, got.read()
    except urllib.error.HTTPError as why:
        status, text = why.code, why.read()
    except OSError as why:
        return 0, str(why)
    try:
        return status, json.loads(text)
    except ValueError:
        return status, text[:160].decode(errors="replace")


def film(folder, name):
    at = ROOT / folder / f"{name} (2001)"
    at.mkdir(parents=True)
    (at / f"{name} (2001).mkv").write_bytes(os.urandom(2048))


def held(term=None, kind="Movie"):
    asked = {"Recursive": "true", "IncludeItemTypes": kind, "Limit": "0" if term is None else "5"}
    if term:
        asked["searchTerm"] = term
    said = call("/Items?" + urllib.parse.urlencode(asked), token=owner)[1]
    return said.get("TotalRecordCount") if term is None else [one["Id"] for one in said.get("Items", []) if one["Name"].startswith(term)]


def scan():
    task = next(one for one in call("/ScheduledTasks", token=owner)[1] if one["Key"] == "RefreshLibrary")
    last = task.get("LastExecutionResult") or {}
    return {"id": task["Id"], "state": task["State"], "at": task.get("CurrentProgressPercentage"), "last": (last.get("Status"), last.get("StartTimeUtc"))}


def rested(limit=900):
    began = time.time()
    while time.time() - began < limit and scan()["state"] != "Idle":
        time.sleep(1)
    return round(time.time() - began), scan()["last"]


def started():
    call(f"/ScheduledTasks/Running/{scan()['id']}", "POST", token=owner)
    began = time.time()
    while time.time() - began < 30:
        now = scan()
        if now["state"] == "Running" and (now["at"] or 0) > 0:
            return now["at"]
        time.sleep(0.2)
    return f"never seen running: {scan()}"


def looked(*paths):
    return call("/Library/Media/Updated", "POST", {"Updates": [{"Path": path, "UpdateType": "Modified"} for path in paths]}, owner)[0]


def appeared(term, limit=240, kind="Movie"):
    began = time.time()
    while time.time() - began < limit:
        if held(term, kind):
            return f"after {round(time.time() - began)} s"
        time.sleep(1)
    return f"not within {limit} s"


for folder in ("config", "cache", "own", "stack/films", "stack/series", "stack/unread"):
    (ROOT / folder).mkdir(parents=True)
subprocess.run(["chmod", "-R", "777", str(ROOT)], check=True)
for number in range(MANY):
    film("own", f"Own{number:05}")
film("stack/films", "Alpha")
docker("run", "-d", "--name", "theirs", "-p", "127.0.0.1:18096:8096", "-v", f"{ROOT}/config:/config", "-v", f"{ROOT}/cache:/cache", "-v", f"{ROOT}/own:/own:ro", "-v", f"{ROOT}/stack:/stack:ro", IMAGE)
for _ in range(180):
    if call("/Startup/User")[0] == 200:
        break
    time.sleep(1)
OWNERS = secrets.token_hex(16)
call("/Startup/Configuration", "POST", {"UICulture": "en-US", "MetadataCountryCode": "US", "PreferredMetadataLanguage": "en"})
call("/Startup/User")
call("/Startup/User", "POST", {"Name": "theirs", "Password": OWNERS})
call("/Startup/Complete", "POST")
owner = call("/Users/AuthenticateByName", "POST", {"Username": "theirs", "Pw": OWNERS})[1]["AccessToken"]
seen("version", call("/System/Info/Public")[1].get("Version"))
rested()
QUIET = [{"Type": kind, "MetadataFetchers": [], "ImageFetchers": []} for kind in ("Movie", "Series", "Season", "Episode")]
for name, kind, path in (("Own", "movies", "/own"), ("Films", "movies", "/stack/films"), ("Series", "tvshows", "/stack/series")):
    options = {"EnableRealtimeMonitor": False, "MetadataSavers": [], "PathInfos": [{"Path": path}], "TypeOptions": QUIET}
    seen(f"library {name}", call("/Library/VirtualFolders?" + urllib.parse.urlencode({"name": name, "collectionType": kind, "refreshLibrary": "false"}), "POST", {"LibraryOptions": options}, owner)[0])
seen("its own first scan began at", started())
seen("and rested", rested())
seen("films held", held())
seen("Alpha there", bool(held("Alpha")))

print("--- something new, nobody says so", flush=True)
film("stack/films", "Bravo")
seen("Bravo within 60 s", appeared("Bravo", 60))

print("--- the folder named", flush=True)
before = scan()["last"]
seen("answered", looked("/stack/films"))
seen("Bravo", appeared("Bravo"))
seen("a whole scan was started for it", scan()["last"] != before or scan()["state"] != "Idle")

print("--- a series, the folder named", flush=True)
season = ROOT / "stack/series/Kilo (2002)/Season 01"
season.mkdir(parents=True)
(season / "Kilo S01E01.mkv").write_bytes(os.urandom(2048))
seen("answered", looked("/stack/series"))
seen("Kilo", appeared("Kilo", kind="Series"))
for wait in (0, 60):
    time.sleep(wait)
    for one in held("Kilo", "Series"):
        got = call(f"/Shows/{one}/Seasons", token=owner)[1]
        seen(f"its seasons {wait} s later", [each.get("Name") for each in got.get("Items", [])] if isinstance(got, dict) else got)

print("--- while a scan of theirs runs", flush=True)
for number in range(MANY, 2 * MANY):
    film("own", f"Own{number:05}")
seen("their scan is at", started())
film("stack/films", "Charlie")
seen("answered", looked("/stack/films"))
marks = []
for _ in range(20):
    now = scan()
    marks.append((now["state"], round(now["at"] or 0, 1)))
    if now["state"] == "Idle":
        break
    time.sleep(6)
seen("their scan after it, every 6 s", marks)
seen("Charlie", appeared("Charlie"))
seen("their scan rested", rested())
seen("films held", held())

print("--- the control: the whole library asked for while a scan runs", flush=True)
for number in range(2 * MANY, 3 * MANY):
    film("own", f"Own{number:05}")
seen("their scan is at", started())
seen("answered", call("/Library/Refresh", "POST", token=owner)[0])
time.sleep(3)
seen("their scan now", scan())
seen("rested", rested())

print("--- a folder in none of their libraries", flush=True)
film("stack/unread", "Delta")
before = (held(), held(kind="Series"), scan()["last"], call("/Library/VirtualFolders", token=owner)[1])
seen("a folder in no library, answered", looked("/stack/unread"))
seen("a folder it cannot see, answered", looked("/nowhere/at/all"))
seen("Delta within 120 s", appeared("Delta", 120))
after = (held(), held(kind="Series"), scan()["last"], call("/Library/VirtualFolders", token=owner)[1])
seen("films, series, scan and libraries as before", before == after)
print("--- what it logged of it", flush=True)
for line in docker("logs", "theirs").splitlines():
    if any(word in line for word in ("[ERR]", "LibraryMonitor", "FileRefresher", "Scan Media Library")):
        print("LOG " + line[:220], flush=True)
print("END OF MEASUREMENT", flush=True)
