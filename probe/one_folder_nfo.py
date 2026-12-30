"""One folder looked at again, with .nfo saving and look-ups on: what a report ignores and what it changes."""
import json, os, pathlib, re, secrets, subprocess, sys, time, urllib.error, urllib.parse, urllib.request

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



def shown(kind):
    said = call("/Items?" + urllib.parse.urlencode({"Recursive": "true", "IncludeItemTypes": kind, "Fields": "Path"}), token=owner)[1]
    return {one.get("Path", "?").removeprefix("/stack/"): one.get("Name") for one in said.get("Items", [])}


def everything():
    return {kind: shown(kind) for kind in ("Movie", "Series", "Season", "Episode")}


def files():
    return {str(at.relative_to(ROOT / "stack")): at.read_bytes() for at in sorted((ROOT / "stack").rglob("*")) if at.is_file()}


def changed(before, after):
    return {"new": [one for one in after if one not in before], "gone": [one for one in before if one not in after], "written": [one for one in after if one in before and after[one] != before[one]]}


def titles():
    return {name: re.findall(r"<title>(.*?)</title>", data.decode(errors="replace"))[:1] for name, data in files().items() if name.endswith(".nfo")}


def by_hand(mark):
    done = []
    for at in sorted((ROOT / "stack").rglob("*.nfo")):
        text = at.read_text()
        got = re.sub(r"<title>(.*?)</title>", lambda one: f"<title>{mark} {one.group(1)}</title>", text, count=1)
        if got != text:
            subprocess.run(["sudo", "tee", str(at)], input=got, text=True, stdout=subprocess.DEVNULL, check=True)
            done.append(str(at.relative_to(ROOT / "stack")))
    return done


def on_screen(path, name):
    one = next(each for each in call("/Items?Recursive=true&IncludeItemTypes=Movie&Fields=Path", token=owner)[1]["Items"] if path in each["Path"])
    whole = call(f"/Items/{one['Id']}", token=owner)[1]
    whole["Name"] = name
    return call(f"/Items/{one['Id']}", "POST", whole, owner)[0]


def there(path, limit):
    began = time.time()
    while time.time() - began < limit:
        if any(path in each for kind in ("Movie", "Series") for each in shown(kind)):
            return f"after {round(time.time() - began)} s"
        time.sleep(1)
    return f"not within {limit} s"


def movie(name):
    at = ROOT / "stack/films" / name
    at.mkdir(parents=True)
    (at / f"{name}.mkv").write_bytes(os.urandom(2048))
    os.chmod(at, 0o777)


def show(name):
    season = ROOT / "stack/series" / name / "Season 01"
    season.mkdir(parents=True)
    (season / f"{name} S01E01.mkv").write_bytes(os.urandom(2048))
    for at in (season, season.parent):
        os.chmod(at, 0o777)


FOLDERS = {"films": "movies", "series": "tvshows"}
for folder in ("config/config", "cache", *(f"stack/{name}" for name in FOLDERS)):
    (ROOT / folder).mkdir(parents=True)
(ROOT / "config/config/logging.json").write_text(json.dumps({"Serilog": {"MinimumLevel": {"Default": "Information", "Override": {"Microsoft": "Warning", "System": "Warning", "Emby.Server.Implementations.IO": "Debug"}}}}))
for one in ("The Matrix (1999)", "Alien (1979)"):
    movie(one)
show("Firefly (2002)")
subprocess.run(["chmod", "-R", "777", str(ROOT)], check=True)
docker("run", "-d", "--name", "theirs", "-p", "127.0.0.1:18096:8096", "-v", f"{ROOT}/config:/config", "-v", f"{ROOT}/cache:/cache", "-v", f"{ROOT}/stack:/stack", IMAGE)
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
for name, kind in FOLDERS.items():
    options = {"EnableRealtimeMonitor": False, "SaveLocalMetadata": True, "MetadataSavers": ["Nfo"], "PathInfos": [{"Path": f"/stack/{name}"}]}
    seen(f"library {name}", call("/Library/VirtualFolders?" + urllib.parse.urlencode({"name": name, "collectionType": kind, "refreshLibrary": "true"}), "POST", {"LibraryOptions": options}, owner)[0])
time.sleep(20)
seen("the first scan", rested(300))
time.sleep(120)
seen("shown at first", everything())
seen("files at first", list(files()))
seen("title changed on their screen", on_screen("The Matrix", "Changed on screen"))
time.sleep(5)
seen("titles changed by hand in files", by_hand("Byhand"))
seen("titles before", titles())
time.sleep(60)
before = files()
movie("Inception (2010)")
show("Chernobyl (2019)")
seen("ONE a report of both folders after a quiet minute", looked("/stack/films", "/stack/series"))
time.sleep(1)
seen("ONE the film", there("Inception", 200))
seen("ONE the series", there("Chernobyl", 200))
show("Breaking Bad (2008)")
seen("TWO a report straight after a series came in", looked("/stack/series"))
seen("TWO that series", there("Breaking Bad", 170))
seen("THREE the same report again", looked("/stack/series"))
seen("THREE that series", there("Breaking Bad", 170))
time.sleep(60)
seen("files changed since the hand's change", changed(before, files()))
seen("titles after the reports", titles())
seen("shown after the reports", everything())
seen("FOUR titles changed by hand once more", by_hand("Again"))
before = files()
call(f"/ScheduledTasks/Running/{scan()['id']}", "POST", token=owner)
time.sleep(5)
seen("FOUR their own whole scan", rested(300))
time.sleep(60)
seen("FOUR files changed by it", changed(before, files()))
seen("FOUR titles after it", titles())
seen("FOUR shown after it", everything())
print("--- what it logged of it", flush=True)
for line in docker("logs", "-t", "theirs").splitlines():
    if any(word in line for word in ("Ignoring change", "LibraryMonitor", "will be refreshed", "Scan Media Library")):
        print("LOG " + line[:230], flush=True)
print("END OF MEASUREMENT", flush=True)
