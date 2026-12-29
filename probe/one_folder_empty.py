"""One folder looked at again, where the library reading it held something at its last scan and where it was empty."""
import json, os, pathlib, secrets, subprocess, sys, time, urllib.error, urllib.parse, urllib.request

IMAGE = f"docker.io/jellyfin/jellyfin:{sys.argv[1]}"
ROOT = pathlib.Path("/tmp/theirs")
AT = "http://127.0.0.1:18096"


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



def episode(folder, show):
    season = ROOT / folder / f"{show} (2002)/Season 01"
    season.mkdir(parents=True)
    (season / f"{show} S01E01.mkv").write_bytes(os.urandom(2048))


def seasons(show):
    for one in held(show, "Series"):
        got = call(f"/Shows/{one}/Seasons", token=owner)[1]
        return [each.get("Name") for each in got.get("Items", [])] if isinstance(got, dict) else got
    return "no such series"


FOLDERS = {"filmsheld": "movies", "filmsempty": "movies", "seriesheld": "tvshows", "seriesempty": "tvshows"}
for folder in ("config", "cache", *(f"stack/{name}" for name in FOLDERS)):
    (ROOT / folder).mkdir(parents=True)
subprocess.run(["chmod", "-R", "777", str(ROOT)], check=True)
film("stack/filmsheld", "Alpha")
episode("stack/seriesheld", "Mike")
docker("run", "-d", "--name", "theirs", "-p", "127.0.0.1:18096:8096", "-v", f"{ROOT}/config:/config", "-v", f"{ROOT}/cache:/cache", "-v", f"{ROOT}/stack:/stack:ro", IMAGE)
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
for name, kind in FOLDERS.items():
    options = {"EnableRealtimeMonitor": False, "MetadataSavers": [], "PathInfos": [{"Path": f"/stack/{name}"}], "TypeOptions": QUIET}
    seen(f"library {name}", call("/Library/VirtualFolders?" + urllib.parse.urlencode({"name": name, "collectionType": kind, "refreshLibrary": "false"}), "POST", {"LibraryOptions": options}, owner)[0])


def scanned():
    before = scan()["last"]
    call(f"/ScheduledTasks/Running/{scan()['id']}", "POST", token=owner)
    began = time.time()
    while time.time() - began < 180 and (scan()["last"] == before or scan()["state"] != "Idle"):
        time.sleep(1)
    return scan()["last"]


def both(limit):
    return {term: appeared(term, limit, kind) for term, kind in (("Bravo", "Movie"), ("Kilo", "Series"), ("Charlie", "Movie"), ("Lima", "Series"))}


seen("their scan", scanned())
seen("held after it", {"Alpha": bool(held("Alpha")), "Mike": bool(held("Mike", "Series")), "its seasons": seasons("Mike")})
film("stack/filmsheld", "Bravo")
episode("stack/seriesheld", "Kilo")
film("stack/filmsempty", "Charlie")
episode("stack/seriesempty", "Lima")
print("--- each folder named: Bravo and Kilo beside something, Charlie and Lima in a folder that was empty", flush=True)
seen("answered", looked(*(f"/stack/{name}" for name in FOLDERS)))
time.sleep(90)
seen("after 90 s and up to 30 more each", both(30))
seen("Kilo's seasons", seasons("Kilo"))
print("--- the new entry itself named", flush=True)
seen("answered", looked("/stack/filmsempty/Charlie (2001)", "/stack/seriesempty/Lima (2002)", "/stack/seriesheld/Kilo (2002)"))
time.sleep(90)
seen("after 90 s and up to 30 more each", both(30))
seen("Kilo's seasons", seasons("Kilo"))
print("--- their own scan", flush=True)
seen("their scan", scanned())
seen("right after it", both(5))
seen("seasons", {show: seasons(show) for show in ("Kilo", "Lima")})
film("stack/filmsempty", "Delta")
seen("a second film in the folder that was empty, answered", looked("/stack/filmsempty"))
seen("Delta", appeared("Delta", 120))
print("--- what it logged of it", flush=True)
for line in docker("logs", "theirs").splitlines():
    if any(word in line for word in ("LibraryMonitor", "empty", "inaccessible", "Scan Media Library")):
        print("LOG " + line[:240], flush=True)
print("END OF MEASUREMENT", flush=True)
