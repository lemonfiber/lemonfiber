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
def measure():
    word = secrets.token_urlsafe(24)
    status, who = made("made", word); seen("an account made with a password in the same call", (status, short(user(who))))
    seen("... signs in with that password / with none", (signed("made", "")[0], signed("made", word)[0]))
    seen("... what the server's own log holds of it", entries(who))
    who, word = ready("own"); before = entries(who)
    seen("never signed in, password set with the key", short(user(who))); tv = signed("own", word, "tv")[1]; phone = signed("own", word, "phone")[1]
    status = call(f"/Users/{who}/Password", "POST", {"CurrentPw": word, "NewPw": "own-password-of-ana"}, token=phone, device="phone")[0]
    seen("the person changes it from their own session", status); seen("... old password / new password", (signed("own", word)[0], signed("own", "own-password-of-ana")[0]))
    seen("... the session it was changed from / another device's session", (alive(phone, who), alive(tv, who))); seen("... new entries in the log", [e for e in entries(who) if e not in before]); seen("... the account", short(user(who)))
    phone = signed("own", "own-password-of-ana", "phone")[1]
    seen("a change that names a wrong current password", (call(f"/Users/{who}/Password", "POST", {"CurrentPw": "wrong", "NewPw": "x" * 12}, token=phone, device="phone")[0], "then the old one signs in:", signed("own", "own-password-of-ana")[0]))
    who, word = ready("byname"); tv = signed("byname", word, "tv")[1]
    seen("the key sets a password with no current one", call(f"/Users/{who}/Password", "POST", {"NewPw": "set-with-the-key"}, token=KEY)[0]); seen("... old / new / the device's session", (signed("byname", word)[0], signed("byname", "set-with-the-key")[0], alive(tv, who)))
    tv = signed("byname", "set-with-the-key", "tv")[1]; seen("... ResetPassword with the key, the device's session after it", (call(f"/Users/{who}/Password", "POST", {"ResetPassword": True}, token=KEY)[0], alive(tv, who), "none signs in:", signed("byname", "")[0]))
    outcomes = []
    for n in range(8):
        who, word = ready(f"race{n}"); tokens = [signed(f"race{n}", word, f"d{i}")[1] for i in range(2)]; gate = threading.Barrier(2)
        def change(i): gate.wait(); return call(f"/Users/{who}/Password", "POST", {"CurrentPw": word, "NewPw": f"chosen-by-number-{i}"}, token=tokens[i], device=f"d{i}")[0]
        with cf.ThreadPoolExecutor(2) as pool: answers = list(pool.map(change, range(2)))
        outcomes.append((answers, [signed(f"race{n}", f"chosen-by-number-{i}")[0] for i in range(2)]))
    seen("two people change it at the same moment: answers, then which password signs in", outcomes)
    who, word = ready("locked"); tv = signed("locked", word, "tv")[1]; tries = [signed("locked", "wrong")[0] for _ in range(12)]
    seen("twelve wrong passwords, as the server ships", tries); seen("... the account, the right password, the device's session", (short(user(who)), signed("locked", word)[0], alive(tv, who)))
    who, word = ready("open"); seen("no lockout written", policy(who, LoginAttemptsBeforeLockout=-1)); tries = [signed("open", "wrong")[0] for _ in range(40)]
    seen("... forty wrong passwords, then the right one", (sorted(set(tries)), signed("open", word)[0], short(user(who))))
    began, count = time.time(), [0]
    def guess(_):
        while time.time() - began < 20: signed("open", secrets.token_hex(5)); count[0] += 1
    with cf.ThreadPoolExecutor(32) as pool: list(pool.map(guess, range(32)))
    seen("wrong passwords answered a second, 32 at once, on this runner", (round(count[0] / (time.time() - began), 1), subprocess.check_output(["nproc"], text=True).strip() + " cores", "the right one after it:", signed("open", word)[0]))
    providers = call("/Auth/Providers", token=KEY); seen("sign-in providers it lists", providers)
    who, word = ready("blocked"); tv = signed("blocked", word, "tv")[1]; own = user(who)["Policy"].get("AuthenticationProviderId")
    for provider in ("Jellyfin.Server.Implementations.Users.InvalidAuthProvider", "lemonfiber.nobody"):
        seen(f"password sign-in taken away by provider {provider}", (policy(who, AuthenticationProviderId=provider), "password:", signed("blocked", word)[0], "none:", signed("blocked", "")[0], "the device's session:", alive(tv, who), user(who)["Policy"].get("AuthenticationProviderId"), "HasPassword:", user(who).get("HasPassword")))
        seen("... the key sets a password meanwhile", (call(f"/Users/{who}/Password", "POST", {"NewPw": word}, token=KEY)[0], "the device's session:", alive(tv, who)))
        seen("... and given back", (policy(who, AuthenticationProviderId=own), "password:", signed("blocked", word, "again")[0], "the device's session:", alive(tv, who)))
        tv = signed("blocked", word, "tv")[1]
    who, word = ready("off"); tv = signed("off", word, "tv")[1]; seen("switched off, then on again", (policy(who, IsDisabled=True), "session while off:", alive(tv, who), signed("off", word)[0], policy(who, IsDisabled=False), "session after:", alive(tv, who), signed("off", word)[0]))
    who, word = ready("quick"); person = signed("quick", word, "phone")[1]
    for by, token, path in (("the person's own session", person, ""), ("the key, for the account", KEY, f"&userId={who}")):
        status, code = call("/QuickConnect/Initiate", "POST", device="tv-quick")
        if status != 200 or not isinstance(code, dict): seen("a code the television shows", (status, code)); break
        agreed = call(f"/QuickConnect/Authorize?code={code['Code']}{path}", "POST", token=token, device="phone")
        got = call("/Users/AuthenticateWithQuickConnect", "POST", {"Secret": code["Secret"]}, device="tv-quick"); television = got[1].get("AccessToken") if isinstance(got[1], dict) else None
        seen(f"a code of {len(code['Code'])} characters the television shows, approved by {by}", (agreed, "television signs in:", got[0], alive(television, who) if television else None))
    for path in ("/api-docs/openapi.json", "/openapi.json", "/openapi", "/swagger.json"):
        status, said = call(path, token=KEY)
        if status == 200 and isinstance(said, dict):
            text = json.dumps(said); names = sorted(set(re.findall(r'"([A-Za-z]*(?:Password|Expir|MustChange|Lockout|LockedOut|Pin)[A-Za-z]*)"', text)))
            seen(f"names in its own description {path} about passwords, expiry and lockout", names); break
    else: seen("its own description", "not served")
for KIND in ("jellyfin", "emby"):
    try: start(); measure()
    except Exception as why:
        import traceback; print(f"STOPPED {KIND}: {why!r}\n{traceback.format_exc()[-1500:]}", flush=True)
        print(subprocess.run(["docker", "logs", "--tail", "25", KIND], capture_output=True, text=True).stdout[-3000:], flush=True)
    subprocess.run(["docker", "rm", "-fv", KIND], stdout=subprocess.DEVNULL)
