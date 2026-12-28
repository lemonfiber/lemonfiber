import concurrent.futures as cf, json, re, secrets, subprocess, threading, time, urllib.error, urllib.request
IMAGES = {
    "jellyfin": "docker.io/jellyfin/jellyfin@sha256:aefb67e6a7ff1debdd154a78a7bbb780fd0c873d8639210a7f6a2016ad2b35db",
    "emby": "docker.io/emby/embyserver@sha256:71bbeb6916beea15ccd81c4ea85de0b5e83bce3ee8584dc66a313aef16df3a09",
}
OWNER, OWNER_WORD = "owner", secrets.token_urlsafe(24)
def seen(what, answer): print(f"SEEN {KIND}: {what}: {answer}", flush=True)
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
    subprocess.run(["docker", "run", "-d", "--name", KIND, "-p", "127.0.0.1:18096:8096", IMAGES[KIND]], check=True, stdout=subprocess.DEVNULL)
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
def measure():
    now = lambda: int(time.time() * 1000)
    if KIND == "jellyfin":
        gone = "Jellyfin.Server.Implementations.Users.InvalidAuthProvider"
        who, word = ready("after"); tv = signed("after", word, "tv")[1]
        seen("code used, password sign-in taken away, lockout at five", policy(who, AuthenticationProviderId=gone, LoginAttemptsBeforeLockout=5))
        seen("... twelve more wrong passwords, the account, the television", (wrongs("after", 12), short(user(who)), alive(tv, who)))
        who, word = ready("after2"); tv = signed("after2", word, "tv")[1]; policy(who, AuthenticationProviderId=gone, LoginAttemptsBeforeLockout=-1)
        seen("the same with no lockout", (wrongs("after2", 12), short(user(who)), alive(tv, who)))
        seen("... the television changes the password itself, knowing the code", (call(f"/Users/{who}/Password", "POST", {"CurrentPw": word, "NewPw": "from-the-television"}, token=tv, device="tv")[0], user(who)["Policy"]["AuthenticationProviderId"], signed("after2", "from-the-television")[0]))
        status, code = call("/QuickConnect/Initiate", "POST", device="tv2"); agreed = call(f"/QuickConnect/Authorize?code={code['Code']}&userId={who}", "POST", token=KEY); seen("... another device let in by its own code meanwhile", (agreed, call("/Users/AuthenticateWithQuickConnect", "POST", {"Secret": code["Secret"]}, device="tv2")[0]))
        who, word = ready("five"); tv = signed("five", word, "tv")[1]; policy(who, LoginAttemptsBeforeLockout=5)
        seen("lockout at five without the code used: wrong ones, right one, the account, the television", (wrongs("five", 6), signed("five", word)[0], short(user(who)), alive(tv, who)))
        return
    who, word = ready("lasting"); tv = signed("lasting", word, "tv")[1]
    for ahead in (0, 48, 24 * 365 * 100):
        seen(f"locked out written {ahead} hours ahead", (policy(who, LockedOutDate=now() + ahead * 3600 * 1000), "right password:", signed("lasting", word)[0], "the device's session:", alive(tv, who), user(who)["Policy"].get("LockedOutDate")))
    seen("... written back to none", (policy(who, LockedOutDate=0), signed("lasting", word)[0], alive(tv, who)))
    who, word = ready("waits"); wrongs("waits", 11); began = time.time(); left = signed("waits", word)[0]
    while left != 200 and time.time() - began < 900: time.sleep(15); left = signed("waits", word)[0]
    seen("after ten wrong ones the right one works again after, seconds", (round(time.time() - began), left))
    people = [ready(f"many{n}") for n in range(40)]; began = time.time()
    with cf.ThreadPoolExecutor(32) as pool: answers = list(pool.map(lambda i: signed(f"many{i % 40}", "wrong")[0], range(320)))
    seen("wrong passwords answered a second where nobody is locked out", (round(320 / (time.time() - began)), sorted(set(answers))))
    who, word = ready("header"); asked = urllib.request.Request(AT + f"/Users/{who}", headers={"Authorization": f'MediaBrowser Client="d", Device="d", DeviceId="d", Version="1", Token="{KEY}"'})
    try: status = urllib.request.urlopen(asked).status
    except urllib.error.HTTPError as why: status = why.code
    seen("the key in the header the decline service sends", status)
    for path in ("/System/ActivityLog/Entries?limit=50",): seen("the kinds of entry its log holds", sorted({e.get("Type") for e in call(path, token=KEY)[1].get("Items", [])}))
    status, said = call("/Users/New", "POST", {"Name": "gap"}, token=KEY); who = said["Id"]; stranger = signed("gap", "")[1]
    seen("a stranger in between the making and the password: in, and after it", (alive(stranger, who), call(f"/Users/{who}/Password", "POST", {"NewPw": secrets.token_urlsafe(24)}, token=KEY)[0], alive(stranger, who), signed("gap", "")[0]))
for KIND in ("jellyfin", "emby"):
    try: start(); measure()
    except Exception as why:
        import traceback; print(f"STOPPED {KIND}: {why!r}\n{traceback.format_exc()[-1500:]}", flush=True)
        print(subprocess.run(["docker", "logs", "--tail", "25", KIND], capture_output=True, text=True).stdout[-3000:], flush=True)
    subprocess.run(["docker", "rm", "-fv", KIND], stdout=subprocess.DEVNULL)
