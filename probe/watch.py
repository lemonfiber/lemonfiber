"""Whether a Jellyfin at rest finds a film another container puts in a library it watches, and what being told of the folder does."""
import json, os, pathlib, re, subprocess, sys, time
from server import JELLYFIN_12, Server, docker, seen

WHERE, HOW, WITHIN = sys.argv[1], sys.argv[2], sys.argv[3]
ROOT = pathlib.Path("/srv/here" if WHERE == "folder" else "/mnt/served")
BEHIND = pathlib.Path("/srv/here" if WHERE == "folder" else "/srv/served")
MOST = 900
server = Server()


def log(pattern="atching|refreshed|onitor|efresher|imer|ibrary|Error|error|\\[WRN\\]|\\[ERR\\]"):
    said = docker("logs", "-t", "server")
    return [re.sub(r"\x1b\[[0-9;]*m", "", line)[11:260] for line in said.splitlines() if re.search(pattern, line)]


def running():
    return [f"{t['Name']} {t['State']}" for t in server.call("/ScheduledTasks", token=server.key)[1] if t["State"] != "Idle"]


def at_rest(folders, most=600 if sys.argv[3] != "empty" else 180):
    began, quiet = time.time(), None
    while time.time() - began < most:
        watching = {f for f in folders if any("Watching directory" in l and l.rstrip().endswith(f) for l in log("Watching directory"))}
        if not running() and (HOW == "told" or watching == set(folders)):
            quiet = quiet or time.time()
            if time.time() - quiet > 45:
                return f"at rest after {time.time() - began:.0f} s, watching {sorted(watching)}"
        else:
            quiet = None
        time.sleep(3)
    return f"NEVER AT REST: running {running()}, watching {sorted(watching)}"


def library(name, kind, folder, options):
    from urllib.parse import quote
    return server.call(f"/Library/VirtualFolders?name={name}&collectionType={kind}&paths={quote(folder, safe='')}&refreshLibrary=true", "POST", {"LibraryOptions": options}, token=server.key)[0]


def paths():
    said = server.call("/Items?Recursive=true&IncludeItemTypes=Movie,Episode,Video&Fields=Path", token=server.key)[1]
    return [i.get("Path", "") for i in said.get("Items", [])] if isinstance(said, dict) else []


def film(name, script, by_server=False):
    source = BEHIND / "downloads" / f"{name}.mkv"
    subprocess.run(["ffmpeg", "-loglevel", "error", "-y", "-f", "lavfi", "-i", "testsrc=duration=8:size=320x180:rate=5", "-c:v", "libx264", "-preset", "ultrafast", str(source)], check=True)
    os.chmod(source, 0o666)
    time.sleep(5)
    if by_server:
        subprocess.run(["sh", "-ec", f"cd {BEHIND}; {script}"], check=True)
    else:
        docker("run", "--rm", "-v", f"{ROOT}:/data", "alpine:3.22", "sh", "-ec", f"cd /data; {script}", check=True)


def linked(folder, name):
    return f'mkdir -p "{folder}/{name}"; ln "downloads/{name}.mkv" "{folder}/{name}/{name}.mkv"; touch -d "2024-01-01 00:00:00" "{folder}/{name}"'


def found(what, name, tell=None, most=MOST):
    if tell:
        seen(f"{what}: told of {tell}", server.call("/Library/Media/Updated", "POST", {"Updates": [{"Path": tell, "UpdateType": "Created"}]}, token=server.key))
    began = time.time()
    before = len(log("."))
    while time.time() - began < most:
        if any(name in path for path in paths()):
            seen(f"RESULT {what}", f"FOUND after {time.time() - began:.0f} s")
            return True
        time.sleep(3)
    seen(f"RESULT {what}", f"NOT FOUND in {most} s; running {running()}")
    print("\n".join(log(".")[before - 5:][-60:]), flush=True)
    return False


def looked_at_everything(what, name):
    seen(f"{what}: asked to look at everything", server.call("/Library/Refresh", "POST", token=server.key)[0])
    found(f"{what}: after looking at everything", name, most=180)


for folder in ("downloads", "media/movies", "media/tv"):
    (BEHIND / folder).mkdir(parents=True, exist_ok=True)
subprocess.run(["chmod", "-R", "a+rwX", str(BEHIND)], check=True)
config = pathlib.Path("/tmp/config/config")
config.mkdir(parents=True, exist_ok=True)
(config / "logging.json").write_text(json.dumps({"Serilog": {"MinimumLevel": {"Default": "Information", "Override": {"Microsoft": "Warning", "System": "Warning", "Emby.Server.Implementations.IO": "Debug"}}, "WriteTo": [{"Name": "Console", "Args": {"outputTemplate": "[{Timestamp:HH:mm:ss}] [{Level:u3}] {SourceContext}: {Message:lj}{NewLine}{Exception}"}}]}}))
for folder in ("movies", "tv"):
    at = BEHIND / "media" / folder
    if WITHIN == "marked":
        (at / ".lemonfiber").write_text("Kept by lemonfiber.\n")
    if WITHIN == "filled" and folder == "movies":
        film("Intolerance (1916)", linked("media/movies", "Intolerance (1916)"), by_server=True)
docker("run", "-d", "--name", "server", "-p", "127.0.0.1:18096:8096", "-v", "/tmp/config:/config", "-v", f"{ROOT}:/data", JELLYFIN_12, check=True)
seen("version", server.answers().get("Version"))
server.first_run("owner", "a-word-of-the-owner-0")
seen("mount", subprocess.run(["findmnt", "-n", "-T", str(ROOT)], capture_output=True, text=True).stdout.strip())

on = {"EnableRealtimeMonitor": True} if HOW != "told" else {}
folders = ["/data/media/movies"] + (["/data/media/tv"] if HOW == "several" else [])
seen("library", library("Movies", "movies", folders[0], on))
if HOW == "several":
    seen("library", library("Shows", "tvshows", folders[1], on))
seen("rest", at_rest(folders))
seen("skipped as empty", log("inaccessible or empty"))
seen("held", paths())

if HOW == "told":
    film("Nosferatu (1922)", linked("media/movies", "Nosferatu (1922)"))
    if not found("told at rest, hard link from another container", "Nosferatu", tell="/data/media/movies/Nosferatu (1922)"):
        looked_at_everything("told at rest", "Nosferatu")
    film("Metropolis (1927)", linked("media/movies", "Metropolis (1927)"), by_server=True)
    if not found("told at rest, put there on the server itself", "Metropolis", tell="/data/media/movies/Metropolis (1927)"):
        looked_at_everything("told, on the server itself", "Metropolis")
    film("Safety Last! (1923)", linked("media/movies", "Safety Last! (1923)"))
    if not found("told of the library's folder instead", "Safety Last", tell="/data/media/movies"):
        looked_at_everything("told of the library's folder", "Safety Last")
else:
    film("Nosferatu (1922)", linked("media/movies", "Nosferatu (1922)"))
    if not found("the first film, hard link from another container", "Nosferatu"):
        looked_at_everything("the first film", "Nosferatu")
        seen("rest", at_rest(folders))
    film("Metropolis (1927)", linked("media/movies", "Metropolis (1927)"))
    if not found("the second film, beside the first", "Metropolis"):
        looked_at_everything("the second film", "Metropolis")
    if HOW == "several":
        show = "Dragnet (1951)"
        episode = f'mkdir -p "media/tv/{show}/Season 01"; ln "downloads/{show}.mkv" "media/tv/{show}/Season 01/{show} - S01E01.mkv"'
        film(show, episode)
        if not found("an episode in the other library", "Dragnet"):
            looked_at_everything("an episode", "Dragnet")
    seen("asked to look at everything", server.call("/Library/Refresh", "POST", token=server.key)[0])
    time.sleep(5)
    seen("rest after a scan", at_rest(folders))
    seen("watching, by the log", log("Watching directory|Stopping directory"))
    film("Safety Last! (1923)", linked("media/movies", "Safety Last! (1923)"))
    if not found("a film after a scan", "Safety Last"):
        looked_at_everything("a film after a scan", "Safety Last")
seen("what the marker became", paths())
print("\n".join(log()[-160:]), flush=True)
