"""Somebody's own Jellyfin 10.11.11, outside lemonfiber, and a stack told that the media server is native: what the stack does with it."""
import sys
CASE = sys.argv[1]
sys.argv = ["stack.py", "none", "6"]
exec(open("probe/stack.py").read().split('if sys.argv[1] == "fresh":')[0])
OWN, TEN_IMAGE = pathlib.Path("/tmp/own"), "docker.io/jellyfin/jellyfin:10.11.11"
PORT = 8096 if CASE == "ours" else 18096
AT = f"http://{GATEWAY}:{PORT}"


def own(path, method="GET", body=None, token=None):
    return http(AT + path, method, body, token)


def standing_alone():
    """The server of their own: an owner, two people, one with a limit, and six films."""
    for folder in ("config", "cache", "films"):
        (OWN / folder).mkdir(parents=True, exist_ok=True)
        os.chmod(OWN / folder, 0o777)
    for n in range(6):
        name = f"Own Film {n} ({1980 + n})"
        (OWN / "films" / name).mkdir()
        shell("docker", "run", "--rm", "-v", f"{OWN}/films:/films", "--entrypoint", "/usr/lib/jellyfin-ffmpeg/ffmpeg", TEN_IMAGE, "-v", "error", "-f", "lavfi", "-i", "color=c=red:s=320x180:d=5", "-c:v", "libx264", f"/films/{name}/{name}.mkv")
    shell("docker", "run", "-d", "--name", "their-own", "-p", f"0.0.0.0:{PORT}:8096", "-v", f"{OWN}/config:/config", "-v", f"{OWN}/cache:/cache", "-v", f"{OWN}/films:/films:ro", TEN_IMAGE)
    for _ in range(120):
        if own("/Startup/User")[0] == 200:
            break
        time.sleep(1)
    own("/Startup/Configuration", "POST", {"UICulture": "en-US", "MetadataCountryCode": "US", "PreferredMetadataLanguage": "en"})
    own("/Startup/User")
    own("/Startup/User", "POST", {"Name": "theirs", "Password": "their-own-test-password"})
    own("/Startup/Complete", "POST")
    token = own("/Users/AuthenticateByName", "POST", {"Username": "theirs", "Pw": "their-own-test-password"})[1]["AccessToken"]
    for name in ("carol", "dave"):
        own("/Users/New", "POST", {"Name": name, "Password": f"a-test-password-of-{name}"}, token)
    own("/Library/VirtualFolders?name=Films&collectionType=movies&paths=/films&refreshLibrary=true", "POST", {}, token)
    time.sleep(40)
    return token


def picture(token):
    """All of their server that lemonfiber could change."""
    said = {
        "version": own("/System/Info/Public")[1].get("Version"),
        "people": [(p["Name"], p["Policy"]["IsDisabled"], p["Policy"].get("MaxParentalRating")) for p in own("/Users", token=token)[1]],
        "keys": [k.get("AppName") for k in own("/Auth/Keys", token=token)[1].get("Items", [])],
        "libraries": [f["Name"] for f in own("/Library/VirtualFolders", token=token)[1]],
        "films": own("/Items?Recursive=true&IncludeItemTypes=Movie", token=token)[1].get("TotalRecordCount"),
        "network": hashlib.sha256((OWN / "config/config/network.xml").read_bytes()).hexdigest()[:12] if (OWN / "config/config/network.xml").is_file() else None,
    }
    return said


import hashlib
theirs = standing_alone()
before = picture(theirs)
seen("their own server, before", before)
(ROOT / "media").mkdir(parents=True, exist_ok=True)
if CASE == "ours":
    code, said, printed = run(TWELVE, "setup", "--yes", "--protocols", "usenet", "--data-location", str(ROOT / "media"), "--library", "docker", "--vpn", "false", "--household", "true", "--autostart", "false")
    seen("setup, with theirs on our port", code)
    print(printed[:5000])
    agreed(TWELVE, "settings", "set", f"lan-host={GATEWAY}")
    run(TWELVE, "config", "set", "LAN_BIND", GATEWAY)
    code, said, printed = agreed(TWELVE, "up", "library")
    seen("up library, with theirs on our port", code)
    print(told(said, printed))
    print(shell("docker", "ps", "-a", "--format", "{{.Names}} {{.Image}} {{.Status}} {{.Ports}}"))
    for asked in (["up", "library"], ["doctor"], ["ps"], ["migrate"]):
        done = subprocess.run([TWELVE, *DIRS, *asked], capture_output=True, text=True, timeout=1200)
        print(f"=== as somebody reads it at a terminal: lemonfiber {' '.join(asked)} -> {done.returncode}")
        print((done.stdout + done.stderr)[:5000], flush=True)
    seen("which Jellyfin answers at the port", own("/System/Info/Public")[1])
else:
    code, said, printed = run(TWELVE, "setup", "--yes", "--protocols", "usenet", "--data-location", str(ROOT / "media"), "--library", "native", "--vpn", "false", "--household", "true", "--autostart", "false")
    seen("setup with --library native, on Linux", (code, told(said, printed)[:900]))
    if code:
        code, said, printed = run(TWELVE, "setup", "--yes", "--protocols", "usenet", "--data-location", str(ROOT / "media"), "--library", "docker", "--vpn", "false", "--household", "true", "--autostart", "false")
        seen("setup with --library docker", (code, told(said, printed)[:300]))
    agreed(TWELVE, "settings", "set", f"lan-host={GATEWAY}")
    code, said, printed = run(TWELVE, "config", "set", "MEDIA_SERVER_MODE", "native")
    seen("the setting itself put on native", (code, told(said, printed)[:500]))
    code, said, printed = run(TWELVE, "settings")
    seen("every setting that names a media server", sorted({str(n.get("name") or n.get("key") or n.get("id")) for n in walk(said) if isinstance(n, dict) and re.search("media.server|jellyfin|identity", str(n.get("name") or n.get("key") or n.get("id") or ""), re.I)}))
    code, said, printed = agreed(TWELVE, "up", "library")
    seen("up library", (code, told(said, printed)[:900] if code else ""))
    print(shell("docker", "ps", "-a", "--format", "{{.Names}} {{.Image}} {{.Status}}"))
    seen("lemonfiber's own Jellyfin runs beside a native one", container("jellyfin-1"))
    code, said, printed = run(TWELVE, "ps")
    seen("how lemonfiber names the media server", [(n.get("id"), n.get("state")) for n in walk(said) if isinstance(n, dict) and "jellyfin" in str(n.get("id"))])
    code, said, printed = run(TWELVE, "seed")
    seen("seed", (code, told(said, "")[:900]))
    code, said, printed = run(TWELVE, "invite", "erin")
    seen("invite somebody", (code, told(said, printed)[:500]))
    seen("is erin on their own server", "erin" in [p["Name"] for p in own("/Users", token=theirs)[1]])
    seen("the household, as lemonfiber lists it", sorted({n["name"] for n in walk(run(TWELVE, "household")[1]) if isinstance(n, dict) and isinstance(n.get("name"), str) and "standing" in n}))
    seen("which Jellyfin answers at the door", http(DOOR + "/System/Info/Public")[1])
    status, kept, answer = seerr("carol", "a-test-password-of-carol")
    seen("carol, of their own server, signs in at Seerr", (status, str(answer)[:200]))
    standing(TWELVE, "with a native media server")
after = picture(theirs)
seen("their own server, after", after)
must("their own server is as it was", after == before, str((before, after)))
finish()
