"""A first run cut off between its steps and asked again, and what a library's options come to, on one version of Jellyfin."""
import json, subprocess, sys, time, urllib.error, urllib.request
tag = sys.argv[1]
AT = "http://127.0.0.1:18096"
WHO = 'MediaBrowser Client="probe", Device="probe", DeviceId="probe", Version="1"'


def ask(path, method="GET", body=None, token=None):
    request = urllib.request.Request(AT + path, method=method, data=None if body is None else json.dumps(body).encode(),
                                     headers={"Content-Type": "application/json", "Authorization": WHO + (f', Token="{token}"' if token else "")})
    try:
        with urllib.request.urlopen(request, timeout=20) as got:
            status, text = got.status, got.read().decode(errors="replace")
    except urllib.error.HTTPError as why:
        status, text = why.code, why.read().decode(errors="replace")
    except OSError as why:
        status, text = 0, str(why)
    try:
        return status, json.loads(text)
    except ValueError:
        return status, text[:120]


def seen(what, answer):
    print(f"SEEN {tag}: {what}: {answer}", flush=True)


def sign(password):
    status, said = ask("/Users/AuthenticateByName", "POST", {"Username": "admin", "Pw": password})
    return status, said.get("AccessToken") if isinstance(said, dict) else None


subprocess.run(["docker", "run", "-d", "--name", "first", "-p", "127.0.0.1:18096:8096", f"docker.io/jellyfin/jellyfin:{tag}"], check=True, capture_output=True)
began = time.time()
early = []
while time.time() - began < 180:
    status = ask("/Startup/User")[0]
    if not early or early[-1][1] != status:
        early.append((round(time.time() - began, 1), status))
    if status == 200:
        break
    time.sleep(0.1)
seen("/Startup/User while it starts (seconds, status)", early)
seen("/Users/Public before the first run", ask("/Users/Public"))
seen("first POST /Startup/User", ask("/Startup/User", "POST", {"Name": "admin", "Password": "one"})[0])
seen("GET /Startup/User after it", ask("/Startup/User"))
seen("the same POST again", ask("/Startup/User", "POST", {"Name": "admin", "Password": "one"})[0])
seen("a POST with another password", ask("/Startup/User", "POST", {"Name": "admin", "Password": "two"})[0])
for word in ("one", "two", "wrong"):
    seen(f"signing in with '{word}' before the first run is finished", sign(word)[0])
seen("StartupWizardCompleted", ask("/System/Info/Public")[1].get("StartupWizardCompleted"))
subprocess.run(["docker", "restart", "first"], check=True, capture_output=True)
for _ in range(180):
    if ask("/Startup/User")[0] in (200, 401, 403):
        break
    time.sleep(1)
seen("after a restart: the same POST", ask("/Startup/User", "POST", {"Name": "admin", "Password": "one"})[0])
seen("after a restart: signing in", [sign(word)[0] for word in ("one", "two")])
seen("POST /Startup/Complete", ask("/Startup/Complete", "POST")[0])
seen("POST /Startup/Complete again", ask("/Startup/Complete", "POST")[0])
token = sign("one")[1] or sign("two")[1]
seen("signs in after it", bool(token))
subprocess.run(["docker", "exec", "first", "mkdir", "-p", "/films/a", "/films/b"], check=True)
for name, options in (("a", {}), ("b", {"EnableRealtimeMonitor": True})):
    seen(f"library {name}", ask(f"/Library/VirtualFolders?name={name}&collectionType=movies&paths=/films/{name}&refreshLibrary=false", "POST", {"LibraryOptions": options}, token)[0])
made = {f["Name"]: f.get("LibraryOptions") or {} for f in ask("/Library/VirtualFolders", token=token)[1]}
a, b = made.get("a", {}), made.get("b", {})
seen("options that differ between {} and EnableRealtimeMonitor alone", {k: (a.get(k), b.get(k)) for k in sorted({*a, *b}) if a.get(k) != b.get(k)})
