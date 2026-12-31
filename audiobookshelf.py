from common import *
I = "ghcr.io/advplyr/audiobookshelf@sha256:"
NEW, OLD = I + "2a75a62a6f03133ec03a9464f925269fb97c9ccc2d044a469641d79297cf10ed", I + "60064c23f32fd9099fd39e82c5132c51701d1221135bbca04cd099b589e1edc3"
WHO = {"username": "keeper", "password": "a-long-test-pass"}
N = "abs"
def start(arm, image, user, caps, at):
    print(run(N, image, user, caps, [f"{at}/config:/config", f"{at}/metadata:/metadata", f"{at}/data:/data"], {}, 80).strip()[:80])
    up = until(lambda: call("GET", "/healthcheck")[0] == 200, 90)
    if not note(arm, "it starts and is healthy", bool(up)): print(sh("docker", "logs", "--tail", "40", N, ok=False))
    return bool(up)
def token():
    c, b = call("POST", "/login", WHO)
    return (b["user"].get("accessToken") or b["user"].get("token")) if c == 200 else None
def items(t, lib):
    c, b = call("GET", f"/api/libraries/{lib}/items", token=t)
    return b.get("total", 0) if c == 200 else -1
def book(at, uid, author, title):
    d = f"{at}/data/audiobooks/{author}/{title}"
    sh("sudo", "mkdir", "-p", d); sh("sudo", "cp", "/tmp/book.mp3", f"{d}/{title}.mp3"); sh("sudo", "chown", "-R", f"{uid}:{uid}", f"{at}/data")
def used(arm, at, uid):
    c, b = call("GET", "/status"); note(arm, "it says nobody claimed it", c == 200 and b.get("isInit") is False, b)
    c, b = call("POST", "/init", {"newRoot": WHO}); note(arm, "its root account is made", c == 200, (c, b))
    t = token(); note(arm, "that account signs in", bool(t))
    if not t: return None
    book(at, uid, "Anna", "First")
    c, b = call("POST", "/api/libraries", {"name": "Books", "folders": [{"fullPath": "/data/audiobooks"}], "mediaType": "book", "provider": "audible"}, t)
    note(arm, "a library is made", c == 200, (c, str(b)[:200]))
    if c != 200: return None
    lib, folder = b["id"], b["folders"][0]["id"]
    call("POST", f"/api/libraries/{lib}/scan?force=1", {}, t)
    note(arm, "a scan finds the file and reads it", bool(until(lambda: items(t, lib) == 1, 60)), items(t, lib))
    edge = uuid.uuid4().hex; parts = b""
    for k, v in (("title", "Second"), ("author", "Ben"), ("library", lib), ("folder", folder)):
        parts += f'--{edge}\r\nContent-Disposition: form-data; name="{k}"\r\n\r\n{v}\r\n'.encode()
    parts += f'--{edge}\r\nContent-Disposition: form-data; name="0"; filename="Second.mp3"\r\nContent-Type: audio/mpeg\r\n\r\n'.encode() + open("/tmp/book.mp3", "rb").read() + f"\r\n--{edge}--\r\n".encode()
    c, b = call("POST", "/api/upload", raw=parts, kind=f"multipart/form-data; boundary={edge}", token=t)
    note(arm, "an upload is taken", c == 200, (c, b))
    call("POST", f"/api/libraries/{lib}/scan?force=1", {}, t)
    note(arm, "the uploaded book is in the library", bool(until(lambda: items(t, lib) == 2, 60)), items(t, lib))
    c, b = call("GET", f"/api/libraries/{lib}/items", token=t); item = b["results"][0]["id"]
    c, b = call("POST", f"/api/items/{item}/play", {"deviceInfo": {"clientVersion": "1"}, "forceTranscode": True, "supportedMimeTypes": []}, t)
    note(arm, "a title is made ready to play", c == 200, (c, str(b)[:160]))
    if c == 200:
        ready = until(lambda: [f for f in sh("sudo", "find", f"{at}/metadata/streams", "-name", "*.ts", ok=False).splitlines() if f.endswith(".ts")], 40)
        note(arm, "it writes the converted sound", bool(ready), len(ready or []))
    c, b = call("POST", f"/api/tools/item/{item}/embed-metadata", {}, t); note(arm, "it takes the order to write into the audio file", c == 200, (c, b))
    time.sleep(8); print("LOG", sh("docker", "logs", "--tail", "12", N, ok=False)[-1500:])
    c, b = call("POST", "/api/backups", {}, t)
    made = [f for f in sh("sudo", "find", f"{at}/metadata/backups", "-name", "*.audiobookshelf", ok=False).splitlines()]
    note(arm, "its own backup is made", c == 200 and len(made) == 1, (c, made))
    if c == 200 and b.get("backups"):
        c, _ = call("GET", f"/api/backups/{b['backups'][0]['id']}/apply", token=t); time.sleep(5)
        note(arm, "its own backup is put back", c == 200 and items(token(), lib) == 2, c)
    print(f"OWNERS | {arm} | config", owners(f"{at}/config")); print(f"OWNERS | {arm} | metadata", owners(f"{at}/metadata")); print(f"OWNERS | {arm} | data", owners(f"{at}/data"))
    return lib
def kept(arm, what, lib):
    t = until(token, 30); note(arm, what, bool(t) and items(t, lib) == 2, t and items(t, lib))
sh("docker", "run", "--rm", "-v", "/tmp:/out", "--entrypoint", "ffmpeg", NEW, "-loglevel", "error", "-f", "lavfi", "-i", "sine=duration=30", "-metadata", "title=First", "-y", "/out/book.mp3")
for arm, user, uid, caps in [("root as today", None, 1001, KEPT), ("user 1001", "1001:1001", 1001, []), ("user 4242", "4242:4242", 4242, [])]:
    at = "/tmp/abs-" + arm.replace(" ", "-"); fresh(at, uid)
    print("=====", arm, flush=True)
    if not start(arm, OLD, user, caps, at): continue
    processes(arm, N); lib = used(arm + ", version before", at, uid)
    if not lib: continue
    sh("docker", "restart", N); until(lambda: call("GET", "/healthcheck")[0] == 200, 60); kept(arm, "everything is there after a restart", lib)
    if start(arm + ", updated", NEW, user, caps, at): kept(arm, "everything is there after the update", lib)
    if user: 
        fresh(at, uid)
        if start(arm + ", new on the newest", NEW, user, caps, at): used(arm + ", newest", at, uid)
    else: rooted, rootlib = at, lib
print("===== what root wrote, then as the user", flush=True)
sh("sudo", "chown", "1001:1001", f"{rooted}/config", f"{rooted}/metadata")
arm = "root's data, user 1001, owners left"
if start(arm, NEW, "1001:1001", [], rooted): kept(arm, "everything is there", rootlib)
print("STATUS", call("GET", "/status")); processes(arm, N); print(sh("docker", "logs", "--tail", "40", N, ok=False)[-3500:])
sh("docker", "rm", "-f", N); sh("sudo", "chown", "-hR", "1001:1001", f"{rooted}/config", f"{rooted}/metadata", f"{rooted}/data")
arm = "root's data, user 1001, owners changed"
if start(arm, NEW, "1001:1001", [], rooted): kept(arm, "everything is there", rootlib)
sh("docker", "rm", "-f", N); ended()
