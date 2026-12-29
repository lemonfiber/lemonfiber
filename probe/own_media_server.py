"""One throwaway server with people, a library and watched films: connected to, used, disconnected from, compared."""
import hashlib, json, os, pathlib, secrets, subprocess, sys, time, urllib.error, urllib.parse, urllib.request

TAG = sys.argv[1]
IMAGE = f"docker.io/jellyfin/jellyfin:{TAG}"
CURL = "docker.io/curlimages/curl:latest"
ROOT = pathlib.Path("/tmp/theirs")
AT = "http://127.0.0.1:18096"
VOLATILE = {"LastActivityDate", "LastLoginDate", "InvalidLoginAttemptCount"}


def seen(what, answer):
    print(f"SEEN {what}: {answer}", flush=True)


def docker(*args):
    done = subprocess.run(["docker", *args], capture_output=True, text=True)
    return done.returncode, (done.stdout + done.stderr).strip()


def call(path, method="GET", body=None, token=None, device="somebody"):
    said = f'MediaBrowser Client="probe", Device="{device}", DeviceId="{device}", Version="1"'
    headers = {"Content-Type": "application/json", "Authorization": said + (f', Token="{token}"' if token else "")}
    data = json.dumps(body).encode() if body is not None else (b"" if method == "POST" else None)
    asked = urllib.request.Request(AT + path, method=method, headers=headers, data=data)
    try:
        with urllib.request.urlopen(asked, timeout=60) as got:
            status, text = got.status, got.read()
    except urllib.error.HTTPError as why:
        status, text = why.code, why.read()
    except OSError as why:
        return 0, str(why)
    try:
        return status, json.loads(text)
    except ValueError:
        return status, text[:160].decode(errors="replace")


def signed(name, word, device):
    status, said = call("/Users/AuthenticateByName", "POST", {"Username": name, "Pw": word}, device=device)
    return status, (said.get("AccessToken") if isinstance(said, dict) else None), (said.get("User", {}).get("Id") if isinstance(said, dict) else None)


def people(token):
    return {p["Name"]: p for p in call("/Users", token=token)[1]}


def policy(token, person, **fields):
    held = call(f"/Users/{person}", token=token)[1]["Policy"]
    return call(f"/Users/{person}/Policy", "POST", {**held, **fields}, token=token)[0]


def picture(token):
    """Everything there lemonfiber could have changed, whole."""
    accounts = people(token)
    held = {"files": {}}
    for file in sorted((ROOT / "config").rglob("*.xml")):
        done = subprocess.run(["sudo", "cat", str(file)], capture_output=True)
        held["files"][str(file.relative_to(ROOT))] = hashlib.sha256(done.stdout).hexdigest()[:12]
    held["people"] = {name: {k: v for k, v in one.items() if k not in VOLATILE} for name, one in accounts.items()}
    for one in held["people"].values():
        one["Policy"] = {k: v for k, v in one["Policy"].items() if k not in VOLATILE}
    held["dates"] = {name: [one.get("LastLoginDate"), one.get("LastActivityDate")] for name, one in accounts.items()}
    for what, path in {"configuration": "/System/Configuration", "network": "/System/Configuration/network", "branding": "/Branding/Configuration", "libraries": "/Library/VirtualFolders", "plugins": "/Plugins"}.items():
        held[what] = call(path, token=token)[1]
    held["keys"] = sorted(k.get("AppName") or "" for k in call("/Auth/Keys", token=token)[1].get("Items", []))
    held["devices"] = sorted((d.get("Name") or "", d.get("LastUserName") or "") for d in call("/Devices", token=token)[1].get("Items", []))
    held["watched"] = {name: sorted((i["Name"], i["UserData"]["Played"], i["UserData"]["IsFavorite"], i["UserData"]["PlaybackPositionTicks"]) for i in call(f"/Users/{one['Id']}/Items?Recursive=true&IncludeItemTypes=Movie", token=token)[1].get("Items", [])) for name, one in accounts.items()}
    return held


def compared(what, before, after):
    for part in before:
        if before[part] == after[part]:
            seen(f"{what}: {part}", "the same")
            continue
        if isinstance(before[part], dict) and isinstance(after[part], dict):
            keys = sorted(set(before[part]) | set(after[part]))
            moved = {k: (str(before[part].get(k))[:300], str(after[part].get(k))[:300]) for k in keys if before[part].get(k) != after[part].get(k)}
        else:
            moved = (str(before[part])[:500], str(after[part])[:500])
        seen(f"{what}: {part}", f"CHANGED {moved}")


for folder in ("config", "cache", "films"):
    (ROOT / folder).mkdir(parents=True)
    os.chmod(ROOT / folder, 0o777)
for n in range(3):
    name = f"Own Film {n} ({1990 + n})"
    (ROOT / "films" / name).mkdir()
    docker("run", "--rm", "-v", f"{ROOT}/films:/films", "--entrypoint", "/usr/lib/jellyfin-ffmpeg/ffmpeg", IMAGE, "-v", "error", "-f", "lavfi", "-i", "color=c=red:s=320x180:d=5", "-c:v", "libx264", f"/films/{name}/{name}.mkv")
seen("the server started", docker("run", "-d", "--name", "theirs", "-p", "0.0.0.0:18096:8096", "-p", "127.0.0.1:18097:8096", "-v", f"{ROOT}/config:/config", "-v", f"{ROOT}/cache:/cache", "-v", f"{ROOT}/films:/films:ro", IMAGE)[0])
for _ in range(180):
    if call("/Startup/User")[0] == 200:
        break
    time.sleep(1)
OWNERS = secrets.token_hex(16)
call("/Startup/Configuration", "POST", {"UICulture": "en-US", "MetadataCountryCode": "US", "PreferredMetadataLanguage": "en"})
call("/Startup/User")
call("/Startup/User", "POST", {"Name": "theirs", "Password": OWNERS})
seen("first run finished", call("/Startup/Complete", "POST")[0])
_, owner, owner_id = signed("theirs", OWNERS, "owners-browser")
WORDS = {name: secrets.token_hex(12) for name in ("carol", "dave")}
IDS = {}
for name, word in WORDS.items():
    IDS[name] = call("/Users/New", "POST", {"Name": name, "Password": word}, owner)[1]["Id"]
policy(owner, IDS["carol"], MaxParentalRating=13)
seen("a library made", call("/Library/VirtualFolders?name=Films&collectionType=movies&paths=/films&refreshLibrary=true", "POST", {"LibraryOptions": {}}, owner)[0])
for _ in range(60):
    films = call("/Items?Recursive=true&IncludeItemTypes=Movie", token=owner)[1].get("Items", [])
    if len(films) == 3:
        break
    time.sleep(2)
seen("films", len(films))
_, dave, _ = signed("dave", WORDS["dave"], "daves-phone")
seen("dave watched one", call(f"/Users/{IDS['dave']}/PlayedItems/{films[0]['Id']}", "POST", token=dave)[0])
seen("a key of their own", call("/Auth/Keys?app=their-own-tool", "POST", token=owner)[0])
time.sleep(20)

print("--- where it can be reached from", flush=True)
public = call("/System/Info/Public")[1]
seen("the server's id and version, from the machine", (public.get("Id"), public.get("Version")))
docker("network", "create", "open")
docker("network", "create", "--internal", "closed")
for network, port in (("open", 18096), ("open", 18097), ("closed", 18096)):
    code, said = docker("run", "--rm", "--network", network, "--add-host", "host.docker.internal:host-gateway", CURL, "-s", "-m", "8", f"http://host.docker.internal:{port}/System/Info/Public")
    seen(f"from a container on the {network} network, port {port}{' (published on 127.0.0.1 only)' if port == 18097 else ''}", (code, public["Id"] in said))

before = picture(owner)

print("--- in, by the code the owner approves", flush=True)
seen("codes switched on", call("/QuickConnect/Enabled"))
status, asked = call("/QuickConnect/Initiate", "POST", device="lemonfiber")
seen("a code asked for", (status, len(asked.get("Code", "")), sorted(asked)))
seen("in with it before it is approved", call("/Users/AuthenticateWithQuickConnect", "POST", {"Secret": asked["Secret"]}, device="lemonfiber")[0])
seen("the owner approves it", call(f"/QuickConnect/Authorize?code={asked['Code']}", "POST", token=owner, device="owners-browser"))
status, said = call("/Users/AuthenticateWithQuickConnect", "POST", {"Secret": asked["Secret"]}, device="lemonfiber")
entered = said.get("AccessToken")
seen("in with it", (status, said.get("User", {}).get("Name"), said.get("User", {}).get("Policy", {}).get("IsAdministrator")))
seen("the same code again", call("/Users/AuthenticateWithQuickConnect", "POST", {"Secret": asked["Secret"]}, device="lemonfiber")[0])
_, other = call("/QuickConnect/Initiate", "POST", device="lemonfiber-2")
call(f"/QuickConnect/Authorize?code={other['Code']}", "POST", token=dave, device="daves-phone")
status, said = call("/Users/AuthenticateWithQuickConnect", "POST", {"Secret": other["Secret"]}, device="lemonfiber-2")
seen("a code somebody who is no administrator approves", (status, said.get("User", {}).get("Policy", {}).get("IsAdministrator")))
seen("that session signed out", call("/Sessions/Logout", "POST", token=said["AccessToken"], device="lemonfiber-2")[0])

print("--- an account of lemonfiber's own", flush=True)
OURS = secrets.token_hex(32)
status, made = call("/Users/New", "POST", {"Name": "lemonfiber", "Password": OURS}, entered, "lemonfiber")
seen("the account made", status)
ours_id = made["Id"]
seen("made an administrator, hidden, exempt from the lock", policy(entered, ours_id, IsAdministrator=True, IsHidden=True, LoginAttemptsBeforeLockout=-1))
seen("the owner's session signed out", call("/Sessions/Logout", "POST", token=entered, device="lemonfiber")[0])
seen("the owner's session after that", call("/Users/Me", token=entered, device="lemonfiber")[0])
status, again = call("/Users/AuthenticateWithQuickConnect", "POST", {"Secret": asked["Secret"]}, device="lemonfiber-again")
seen("the approved code used once more after signing out", (status, again.get("User", {}).get("Policy", {}).get("IsAdministrator") if isinstance(again, dict) else again))
if status == 200:
    call("/Sessions/Logout", "POST", token=again["AccessToken"], device="lemonfiber-again")
seen("the owner's own browser after that", call("/Users/Me", token=owner, device="owners-browser")[0])
status, ours, _ = signed("lemonfiber", OURS, "lemonfiber")
seen("in as the account of its own", status)
seen("reads every account", call("/Users", token=ours, device="lemonfiber")[0])
for app in ("lemonfiber-gate", "lemonfiber-decline"):
    seen(f"a key made: {app}", call(f"/Auth/Keys?app={app}", "POST", token=ours, device="lemonfiber")[0])
keys = {k["AppName"]: k["AccessToken"] for k in call("/Auth/Keys", token=ours, device="lemonfiber")[1]["Items"]}
gate = keys["lemonfiber-gate"]

print("--- using it", flush=True)
for name in ("carol", "CAROL"):
    seen(f"an account made under a name that is taken ({name})", call("/Users/New", "POST", {"Name": name, "Password": secrets.token_hex(8)}, ours, "lemonfiber"))
seen("carol still signs in with her own password", signed("carol", WORDS["carol"], "carols-tv")[0])
ERINS = secrets.token_hex(16)
status, erin = call("/Users/New", "POST", {"Name": "erin", "Password": ERINS}, ours, "lemonfiber")
seen("somebody new", status)
seen("with a limit", policy(ours, erin["Id"], MaxParentalRating=13, BlockUnratedItems=["Movie"]))
status, erins, _ = signed("erin", ERINS, "erins-phone")
seen("erin signs in and sees this many (unrated ones held back)", (status, call(f"/Users/{erin['Id']}/Items?Recursive=true&IncludeItemTypes=Movie", token=erins, device="erins-phone")[1].get("TotalRecordCount")))
policy(ours, erin["Id"], BlockUnratedItems=[])
seen("and without holding them back", call(f"/Users/{erin['Id']}/Items?Recursive=true&IncludeItemTypes=Movie", token=erins, device="erins-phone")[1].get("TotalRecordCount"))
ratings = call("/Localization/ParentalRatings", token=ours, device="lemonfiber")[1]
seen("a rating as this version says it", [r for r in ratings if r.get("Name") in ("TV-PG", "PG-13")])
seen("what a key may do: accounts, keys, settings", [call(p, token=gate, device="gate")[0] for p in ("/Users", "/Auth/Keys", "/System/Configuration")])

print("--- the same folder, proved", flush=True)
mark = f".lemonfiber-{secrets.token_hex(8)}"
(ROOT / "films" / mark).mkdir()
status, listed = call(f"/Environment/DirectoryContents?path={urllib.parse.quote('/films')}&includeDirectories=true", token=ours, device="lemonfiber")
seen("the mark is seen there", (status, mark in [e.get("Name") for e in listed]))
(ROOT / "films" / mark).rmdir()
seen("a folder it does not have", call("/Environment/ValidatePath", "POST", {"Path": "/data/media/movies", "ValidateWritable": False, "IsFile": False}, ours, "lemonfiber")[0])
seen("how many films after it", call("/Items?Recursive=true&IncludeItemTypes=Movie", token=owner)[1].get("TotalRecordCount"))
during = picture(owner)
compared("while connected", before, during)

print("--- if the owner ends it by hand", flush=True)
status, second = call("/Users/New", "POST", {"Name": "second", "Password": "x" * 40}, ours, "lemonfiber")
policy(ours, second["Id"], IsAdministrator=True)
_, seconds, _ = signed("second", "x" * 40, "second-device")
call("/Auth/Keys?app=made-by-second", "POST", token=seconds, device="second-device")
theirs = {k["AppName"]: k["AccessToken"] for k in call("/Auth/Keys", token=ours, device="lemonfiber")[1]["Items"]}["made-by-second"]
seen("switched off while an administrator", policy(owner, second["Id"], IsDisabled=True))
seen("made an ordinary account, then switched off", (policy(owner, second["Id"], IsAdministrator=False), policy(owner, second["Id"], IsDisabled=True)))
seen("its session, and a key it made, once it is switched off", (call("/Users", token=seconds, device="second-device")[0], call("/Users", token=theirs, device="k")[0]))
seen("removed by the owner", call(f"/Users/{second['Id']}", "DELETE", token=owner)[0])
seen("a key it made, once it is removed", call("/Users", token=theirs, device="k")[0])
seen("that key taken away", call(f"/Auth/Keys/{theirs}", "DELETE", token=owner)[0])

print("--- disconnecting", flush=True)
seen("erin removed", call(f"/Users/{erin['Id']}", "DELETE", token=ours, device="lemonfiber")[0])
for app in ("lemonfiber-gate", "lemonfiber-decline"):
    seen(f"key taken away: {app}", call(f"/Auth/Keys/{keys[app]}", "DELETE", token=ours, device="lemonfiber")[0])
seen("the gate's key after that", call("/Users", token=gate, device="gate")[0])
seen("its own account removed by itself", call(f"/Users/{ours_id}", "DELETE", token=ours, device="lemonfiber"))
seen("its session after that", call("/Users", token=ours, device="lemonfiber")[0])
seen("signing in after that", signed("lemonfiber", OURS, "lemonfiber")[0])
time.sleep(5)
after = picture(owner)
compared("afterwards", before, after)
log = call("/System/ActivityLog/Entries?limit=200", token=owner)[1].get("Items", [])
seen("what its own log keeps of us", sorted({e.get("Type") + ": " + (e.get("Name") or "") for e in log if any(n in (e.get("Name") or "") for n in ("lemonfiber", "erin", "second"))}))
seen("the people who were there still sign in", [signed(n, w, f"{n}-again")[0] for n, w in {"theirs": OWNERS, **WORDS}.items()])

print("--- guessing", flush=True)
seen("six wrong passwords for dave", [signed("dave", "wrong", "stranger")[0] for _ in range(6)])
seen("dave's own password after that", signed("dave", WORDS["dave"], "daves-phone")[0])

print("--- encrypted, with a certificate made for it", flush=True)
import ssl
for command in (["openssl", "req", "-x509", "-newkey", "rsa:2048", "-nodes", "-days", "30", "-subj", "/CN=media", "-keyout", "/tmp/k.pem", "-out", "/tmp/c.pem"], ["openssl", "pkcs12", "-export", "-inkey", "/tmp/k.pem", "-in", "/tmp/c.pem", "-passout", "pass:", "-out", "/tmp/internal.p12"], ["sudo", "install", "-m", "644", "/tmp/internal.p12", str(ROOT / "config/internal.p12")]):
    subprocess.run(command, check=True, capture_output=True)
network = call("/System/Configuration/network", token=owner)[1]
seen("told to serve it", call("/System/Configuration/network", "POST", {**network, "EnableHttps": True, "CertificatePath": "/config/internal.p12", "CertificatePassword": ""}, owner)[0])
docker("restart", "theirs")
for _ in range(90):
    if isinstance(call("/System/Info/Public")[1], dict):
        break
    time.sleep(1)
inside = docker("inspect", "-f", "{{range .NetworkSettings.Networks}}{{.IPAddress}}{{end}}", "theirs")[1]
want = hashlib.sha256(ssl.PEM_cert_to_DER_cert(open("/tmp/c.pem").read())).hexdigest()
for _ in range(60):
    try:
        ssl.get_server_certificate((inside, 8920))
        break
    except OSError:
        time.sleep(1)
try:
    got = hashlib.sha256(ssl.PEM_cert_to_DER_cert(ssl.get_server_certificate((inside, 8920)))).hexdigest()
except OSError as why:
    got = str(why)
seen("it presents that certificate at 8920", got == want or got)
print("END OF MEASUREMENT", flush=True)
