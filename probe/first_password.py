import concurrent.futures as cf, json, re, secrets, subprocess, threading, time, urllib.error, urllib.request
IMAGES = {v: f"docker.io/jellyfin/jellyfin:{v}" for v in ("10.11.8", "10.11.10", "12.4")} | {"10.11.11, as pinned": "docker.io/jellyfin/jellyfin@sha256:aefb67e6a7ff1debdd154a78a7bbb780fd0c873d8639210a7f6a2016ad2b35db"}
OWNER, OWNER_WORD = "owner", secrets.token_urlsafe(24)
def seen(what, answer): print(f"SEEN {VERSION}: {what}: {answer}", flush=True)
def call(path, method="GET", body=None, token=None, device="probe", timeout=60):
    said = f'MediaBrowser Client="probe", Device="{device}", DeviceId="{device}", Version="1"' + (f', Token="{token}"' if token and KIND == "jellyfin" else "")
    headers = {"Content-Type": "application/json", ("Authorization" if KIND == "jellyfin" else "X-Emby-Authorization"): said if KIND == "jellyfin" else said.replace("MediaBrowser", "Emby")}
    if token and KIND == "emby": headers["X-Emby-Token"] = token
    asked = urllib.request.Request(AT + path, method=method, headers=headers, data=json.dumps(body).encode() if body is not None else (b"" if method == "POST" else None))
    try:
        with urllib.request.urlopen(asked, timeout=timeout) as got: status, text = got.status, got.read().decode()
    except urllib.error.HTTPError as why: status, text = why.code, why.read().decode()
    except OSError as why: return 0, str(why)
    try: return status, json.loads(text)
    except ValueError: return status, text[:200]
def signed(name, word, device="probe"):
    status, said = call("/Users/AuthenticateByName", "POST", {"Username": name, "Pw": word}, device=device)
    return status, (said.get("AccessToken") if isinstance(said, dict) else None)
def user(who): return call(f"/Users/{who}", token=KEY)[1]
def alive(token, who): return call(f"/Users/{who}", token=token)[0]
def short(one): return {k: one.get(k) for k in ("HasPassword", "HasConfiguredPassword", "LastLoginDate", "LastActivityDate")} | {k: one["Policy"].get(k) for k in ("IsDisabled", "InvalidLoginAttemptCount", "LoginAttemptsBeforeLockout", "LockedOutDate", "AuthenticationProviderId")}
def policy(who, **fields): return call(f"/Users/{who}/Policy", "POST", {**user(who)["Policy"], **fields}, token=KEY)[0]
def entries(who):
    said = call("/System/ActivityLog/Entries?limit=100", token=KEY)[1]
    return [(e.get("Type"), e.get("Date")) for e in (said.get("Items", []) if isinstance(said, dict) else []) if str(e.get("UserId")).replace("-", "") == who]
def made(name, word, at_once=True):
    status, said = call("/Users/New", "POST", {"Name": name, "Password": word} if at_once else {"Name": name}, token=KEY)
    who = said["Id"]
    return status, who
def ready(name):
    word = secrets.token_urlsafe(24); _, who = made(name, word)
    call(f"/Users/{who}/Password", "POST", {"NewPw": word}, token=KEY); return who, word
def start():
    global AT, KEY
    subprocess.run(["docker", "run", "-d", "--name", "server", "-p", "127.0.0.1:18096:8096", IMAGES[VERSION]], check=True, stdout=subprocess.DEVNULL)
    AT = "http://127.0.0.1:18096"; KEY = None
    for _ in range(120):
        if call("/System/Info/Public")[0] == 200: break
        time.sleep(1)
    seen("version", call("/System/Info/Public")[1].get("Version"))
    for _ in range(60):
        if call("/Startup/User")[0] == 200: break
        time.sleep(1)
    call("/Startup/User", "POST", {"Name": OWNER, "Password": OWNER_WORD}); seen("first run completes", call("/Startup/Complete", "POST")[0])
    for _ in range(30):
        status, token = signed(OWNER, OWNER_WORD)
        if token: break
        time.sleep(1)
    seen("a key is minted", call("/Auth/Keys?App=probe", "POST", token=token)[0])
    KEY = next(k["AccessToken"] for k in call("/Auth/Keys", token=token)[1]["Items"] if k.get("AppName") == "probe")
def wrongs(name, n): return [signed(name, "wrong")[0] for _ in range(n)]
def said(what): return sum(what in line for line in (lambda d: d.stdout + d.stderr)(subprocess.run(["docker", "logs", "server"], capture_output=True, text=True)).splitlines())
def stands(who, name, word, token=None):
    one = user(who); return {"switched off": one["Policy"]["IsDisabled"], "count": one["Policy"]["InvalidLoginAttemptCount"], "limit": one["Policy"]["LoginAttemptsBeforeLockout"], "right password": signed(name, word)[0], "open session": alive(token, who) if token else None}
def measure():
    who, word = ready("written"); seen("the limit our adapter writes, and what the server gives back", (policy(who, InvalidLoginAttemptCount=0, LoginAttemptsBeforeLockout=5), user(who)["Policy"]["LoginAttemptsBeforeLockout"]))
    tv = signed("written", word, "tv")[1]; tries = wrongs("written", 8)
    seen("LOCK a member at a limit of five, eight wrong passwords", (tries, "its log says it switches them off:", said("Disabling user"), stands(who, "written", word, tv)))
    who, word = ready("never"); policy(who, LoginAttemptsBeforeLockout=5); seen("LOCK somebody never signed in, eight wrong ones", (wrongs("never", 8), stands(who, "never", word)))
    who, word = ready("between"); policy(who, LoginAttemptsBeforeLockout=5); wrongs("between", 4); right = signed("between", word)[0]; count = user(who)["Policy"]["InvalidLoginAttemptCount"]
    seen("LOCK four wrong, one right, the count after it, four wrong again", (right, count, wrongs("between", 4), stands(who, "between", word)))
    who, word = ready("chief"); policy(who, LoginAttemptsBeforeLockout=5, IsAdministrator=True); seen("LOCK an administrator, eight wrong ones", (wrongs("chief", 8), stands(who, "chief", word)))
    who, word = ready("exactly"); policy(who, LoginAttemptsBeforeLockout=5); steps = []
    for n in range(1, 7): wrongs("exactly", 1); now = user(who)["Policy"]; steps.append((n, now["InvalidLoginAttemptCount"], now["IsDisabled"]))
    seen("LOCK one by one: tries, the count kept, switched off", steps)
    seen("LOCK switched on again as reissue does it", (policy(who, IsDisabled=False, InvalidLoginAttemptCount=0), stands(who, "exactly", word)))
    who, word = ready("crowd"); before = said("Error processing request")
    with cf.ThreadPoolExecutor(16) as pool: answers = list(pool.map(lambda i: signed("crowd", word, f"d{i % 8}")[0], range(160)))
    seen("CROWD 160 right sign-ins on one account, 16 at once: answers and errors in its log", ({a: answers.count(a) for a in set(answers)}, said("Error processing request") - before, "concurrency errors:", said("DbUpdateConcurrency")))
KIND = "jellyfin"
for VERSION in IMAGES:
    try: start(); measure()
    except Exception as why:
        import traceback; print(f"STOPPED {VERSION}: {why!r}\n{traceback.format_exc()[-1500:]}", flush=True)
        print(subprocess.run(["docker", "logs", "--tail", "25", "server"], capture_output=True, text=True).stdout[-3000:], flush=True)
    subprocess.run(["docker", "rm", "-fv", "server"], stdout=subprocess.DEVNULL)
