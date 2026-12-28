import concurrent.futures as cf, json, re, secrets, subprocess, threading, time, urllib.error, urllib.request
IMAGES = {"12.4": "docker.io/jellyfin/jellyfin:12.4"}
OWNER, OWNER_WORD = "owner", secrets.token_urlsafe(24)
ANSWERED, UNREACHED = [], []
def seen(what, answer): ANSWERED.append(what); print(f"SEEN {VERSION}: {what}: {answer}", flush=True)
def call(path, method="GET", body=None, token=None, device="probe", timeout=60):
    said = f'MediaBrowser Client="probe", Device="{device}", DeviceId="{device}", Version="1"' + (f', Token="{token}"' if token and KIND == "jellyfin" else "")
    headers = {"Content-Type": "application/json", ("Authorization" if KIND == "jellyfin" else "X-Emby-Authorization"): said if KIND == "jellyfin" else said.replace("MediaBrowser", "Emby")}
    if token and KIND == "emby": headers["X-Emby-Token"] = token
    asked = urllib.request.Request(AT + path, method=method, headers=headers, data=json.dumps(body).encode() if body is not None else (b"" if method == "POST" else None))
    try:
        with urllib.request.urlopen(asked, timeout=timeout) as got: status, text = got.status, got.read().decode()
    except urllib.error.HTTPError as why: status, text = why.code, why.read().decode()
    except OSError as why: UNREACHED.append((path, str(why))); return 0, str(why)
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
    call(f"/Users/{who}/Password", "POST", {"NewPw": word}, token=KEY)
    assert signed(name, word)[0] == 200, f"{name} does not sign in with the password it was given"
    return who, word
def start():
    global AT, KEY
    subprocess.run(["docker", "run", "-d", "--name", "server", "-p", "127.0.0.1:18096:8096", IMAGES[VERSION]], check=True, stdout=subprocess.DEVNULL)
    AT = "http://127.0.0.1:18096"; KEY = None
    for _ in range(180):
        status, said = call("/System/Info/Public")
        if status == 200 and isinstance(said, dict) and said.get("Version"): break
        time.sleep(1)
    else: raise SystemExit("the server never said its version")
    UNREACHED.clear()
    seen("version", call("/System/Info/Public")[1].get("Version"))
    for _ in range(60):
        status, said = call("/Startup/User")
        if status == 200 and isinstance(said, dict): break
        time.sleep(1)
    else: raise SystemExit("the first run never answered")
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
def log_of(who, since=None):
    got = call("/System/ActivityLog/Entries?limit=200", token=KEY)[1].get("Items", [])
    return [(e["Type"], e["Date"][11:23], e.get("Severity")) for e in reversed(got) if str(e.get("UserId")).replace("-", "") == who and e["Type"] not in ("SessionStarted", "SessionEnded")]
def measure():
    print(subprocess.check_output(["docker", "inspect", "server", "--format", "{{index .Image}} {{.Config.Image}}"], text=True).strip(), subprocess.run(["docker", "inspect", IMAGES[VERSION], "--format", "{{.RepoDigests}}"], capture_output=True, text=True).stdout.strip())
    word = secrets.token_urlsafe(24); status, who = made("made", word)
    seen("made with a password in one call", (status, "with none:", signed("made", "")[0], short(user(who)), "log:", log_of(who), "right:", signed("made", word)[0]))
    who, word = ready("own"); tv = signed("own", word, "tv")[1]; phone = signed("own", word, "phone")[1]
    seen("the person changes it: answer, a wrong current one, old, new, this session, the television", (call(f"/Users/{who}/Password", "POST", {"CurrentPw": word, "NewPw": "own-password-of-ana"}, token=phone, device="phone")[0], call(f"/Users/{who}/Password", "POST", {"CurrentPw": "wrong", "NewPw": "x" * 12}, token=phone, device="phone")[0], signed("own", word)[0], signed("own", "own-password-of-ana")[0], alive(phone, who), alive(tv, who)))
    tv = signed("own", "own-password-of-ana", "tv")[1]
    seen("the key sets one: answer, old, new, the television", (call(f"/Users/{who}/Password", "POST", {"NewPw": "set-with-the-key"}, token=KEY)[0], signed("own", "own-password-of-ana")[0], signed("own", "set-with-the-key")[0], alive(tv, who)))
    tv = signed("own", "set-with-the-key", "tv")[1]; seen("ResetPassword: answer, the television, with none", (call(f"/Users/{who}/Password", "POST", {"ResetPassword": True}, token=KEY)[0], alive(tv, who), signed("own", "")[0]))
    outcomes = []
    for n in range(8):
        who, word = ready(f"race{n}"); tokens = [signed(f"race{n}", word, f"d{i}")[1] for i in range(2)]; gate = threading.Barrier(2)
        def change(i): gate.wait(); return call(f"/Users/{who}/Password", "POST", {"CurrentPw": word, "NewPw": f"chosen-by-number-{i}"}, token=tokens[i], device=f"d{i}")[0]
        with cf.ThreadPoolExecutor(2) as pool: answers = list(pool.map(change, range(2)))
        outcomes.append((answers, [signed(f"race{n}", f"chosen-by-number-{i}")[0] for i in range(2)]))
    seen("two at once: answers, then which signs in", outcomes)
    gone = "Jellyfin.Server.Implementations.Users.InvalidAuthProvider"; who, word = ready("code"); tv = signed("code", word, "tv")[1]; own = user(who)["Policy"]["AuthenticationProviderId"]
    seen("CODE ended by the provider: write, password, none, the television, provider now", (policy(who, AuthenticationProviderId=gone, LoginAttemptsBeforeLockout=-1), signed("code", word)[0], signed("code", "")[0], alive(tv, who), user(who)["Policy"]["AuthenticationProviderId"]))
    seen("CODE twelve wrong ones after it: answers, switched off, the television", (sorted(set(wrongs("code", 12))), user(who)["Policy"]["IsDisabled"], alive(tv, who)))
    seen("CODE the television plays on after a minute", (time.sleep(60), alive(tv, who))[1])
    seen("CODE given back for a claim: write, password, set as the person, the television after it", (policy(who, AuthenticationProviderId=own), (s2 := signed("code", word, "claim"))[0], call(f"/Users/{who}/Password", "POST", {"CurrentPw": word, "NewPw": "chosen-with-the-link"}, token=s2[1], device="claim")[0], alive(tv, who), signed("code", "chosen-with-the-link")[0]))
    status, code = call("/QuickConnect/Initiate", "POST", device="tv-quick"); seen("a code the television shows, approved by the person", (status, call(f"/QuickConnect/Authorize?code={code['Code']}", "POST", token=signed("code", "chosen-with-the-link", "phone")[1], device="phone")[0], call("/Users/AuthenticateWithQuickConnect", "POST", {"Secret": code["Secret"]}, device="tv-quick")[0]) if status == 200 else (status, code))
    who, word = ready("locked"); policy(who, LoginAttemptsBeforeLockout=5); tv = signed("locked", word, "tv")[1]; wrongs("locked", 5)
    seen("LOCKED at five: the account, its log", (stands(who, "locked", word, tv), log_of(who)))
    seen("LOCKED switched on alone, count left: write, count", (policy(who, IsDisabled=False), user(who)["Policy"]["InvalidLoginAttemptCount"]))
    seen("LOCKED ... then one wrong one: switched off, count", (wrongs("locked", 1), user(who)["Policy"]["IsDisabled"], user(who)["Policy"]["InvalidLoginAttemptCount"], log_of(who)[-4:]))
    seen("LOCKED switched on with the count at none: write, then four wrong, still on, right, the old television session", (policy(who, IsDisabled=False, InvalidLoginAttemptCount=0), wrongs("locked", 4), user(who)["Policy"]["IsDisabled"], signed("locked", word)[0], alive(tv, who)))
    who, word = ready("operator"); policy(who, LoginAttemptsBeforeLockout=5); policy(who, IsDisabled=True); before = user(who)["Policy"]["InvalidLoginAttemptCount"]
    seen("SWITCHED OFF by the operator: eight wrong ones after it, count before and after, its log", (wrongs("operator", 8), before, user(who)["Policy"]["InvalidLoginAttemptCount"], log_of(who)))
    who, word = ready("both"); policy(who, LoginAttemptsBeforeLockout=5); wrongs("both", 5); policy(who, IsDisabled=False); time.sleep(1.2); policy(who, IsDisabled=True)
    seen("LOCKED, then switched on and off by the operator: count, its log", (user(who)["Policy"]["InvalidLoginAttemptCount"], log_of(who)))
    who, word = ready("again"); policy(who, LoginAttemptsBeforeLockout=5); wrongs("again", 5); policy(who, IsDisabled=True)
    seen("LOCKED, then written off again while it was off: count, its log", (user(who)["Policy"]["InvalidLoginAttemptCount"], log_of(who)))
    who, word = ready("mostly"); policy(who, LoginAttemptsBeforeLockout=5); wrongs("mostly", 4); policy(who, IsDisabled=True); seen("FOUR wrong ones, then switched off by the operator: count, its log", (user(who)["Policy"]["InvalidLoginAttemptCount"], log_of(who)))
    def looked(since): return [(e["Type"], str(e["UserId"]).replace("-", "") in LOCKED) for e in call(f"/System/ActivityLog/Entries?type=UserLockedOut&minDate={since}", token=KEY)[1].get("Items", [])]
    LOCKED, found = set(), []
    for n in range(10):
        who, word = ready(f"look{n}"); policy(who, LoginAttemptsBeforeLockout=5); LOCKED.add(who); since = time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime(time.time() - 1)); time.sleep(1.5)
        answers = wrongs(f"look{n}", 7); began = time.time(); one = looked(since); found.append((answers, len(one), all(b for _, b in one), round(time.time() - began, 3)))
    seen("LOOK right after the refused sign-in, only lock entries asked for: answers, entries found, all ours, seconds", found)
    seen("LOOK the right password on a locked account answers", signed("look0", word)[0])
    who, word = ready("current"); policy(who, LoginAttemptsBeforeLockout=5); mine = signed("current", word, "phone")[1]
    seen("WRONG CURRENT PASSWORD six times in a change: answers, off, count, log", ([call(f"/Users/{who}/Password", "POST", {"CurrentPw": "wrong", "NewPw": "x" * 12}, token=mine, device="phone")[0] for _ in range(6)], user(who)["Policy"]["IsDisabled"], user(who)["Policy"]["InvalidLoginAttemptCount"], log_of(who)[-2:]))
    who, word = ready("tried"); policy(who, LoginAttemptsBeforeLockout=5); wrongs("tried", 2); before = user(who)
    answer = signed("tried", "")[0]; after = user(who); wrote = policy(who, InvalidLoginAttemptCount=after["Policy"]["InvalidLoginAttemptCount"] - 1); last = user(who)
    seen("TRY with no password on an account that has one: answer, count before, after, written back; anything else changed", (answer, before["Policy"]["InvalidLoginAttemptCount"], after["Policy"]["InvalidLoginAttemptCount"], wrote, last["Policy"]["InvalidLoginAttemptCount"], [k for k in before if before[k] != last.get(k)], signed("tried", word)[0]))
    status, who = made("none", "", False); before = user(who); answer, held = signed("none", "")[0:2]; after = user(who)
    seen("TRY on an account made with none: made, answer, what it changed, the session ended", (status, answer, [k for k in before if before[k] != after.get(k)], call("/Sessions/Logout", "POST", token=held)[0] if answer == 200 else None, alive(held, who) if answer == 200 else None))
    status, who = made("chief", secrets.token_urlsafe(24)); word = "the-chief-has-this-one"; call(f"/Users/{who}/Password", "POST", {"NewPw": word}, token=KEY)
    policy(who, IsAdministrator=True, LoginAttemptsBeforeLockout=5); wrongs("chief", 5); locked = user(who)["Policy"]
    held = policy(who, IsDisabled=False, InvalidLoginAttemptCount=0, LoginAttemptsBeforeLockout=-1, AuthenticationProviderId=gone); during = signed("chief", word)[0]; lifted = policy(who, LoginAttemptsBeforeLockout=5, AuthenticationProviderId=locked["AuthenticationProviderId"])
    seen("ADMINISTRATOR locked, held, lifted: off, write, right password meanwhile, write, right password after, still administrator", (locked["IsDisabled"], held, during, lifted, signed("chief", word)[0], user(who)["Policy"]["IsAdministrator"]))
    call("/Auth/Keys?App=second", "POST", token=KEY); second = lambda: next(k for k in call("/Auth/Keys", token=KEY)[1]["Items"] if k["AppName"] == "second")
    dates = [second().get("DateLastActivity")]; other = second()["AccessToken"]
    for _ in range(3): call("/System/ActivityLog/Entries?limit=1", token=other); dates.append(second().get("DateLastActivity")); time.sleep(70)
    seen("KEY last used, before and after each of three uses 70 s apart", dates)
    whole = call("/System/ActivityLog/Entries?limit=500", token=KEY)[1]; seen("every kind its log holds, and one lock entry whole", (sorted({e["Type"] for e in whole["Items"]}), next((e for e in whole["Items"] if "Lock" in e["Type"]), None)))
    seen("the clock the entry is dated by, against ours", (next((e["Date"] for e in whole["Items"]), None), time.strftime("%H:%M:%S", time.gmtime())))
    began, count = time.time(), [0]; who, word = ready("open"); policy(who, LoginAttemptsBeforeLockout=-1)
    def guess(_):
        while time.time() - began < 20: signed("open", secrets.token_hex(5)); count[0] += 1
    with cf.ThreadPoolExecutor(32) as pool: list(pool.map(guess, range(32)))
    seen("wrong passwords answered a second, 32 at once, no lock", round(count[0] / (time.time() - began), 1))
KIND = "jellyfin"
import inspect, re, sys, traceback
ASKED = len(re.findall(r"(?<!def )\bseen\(", inspect.getsource(start) + inspect.getsource(measure)))
stopped = False
for VERSION in IMAGES:
    try: start(); measure()
    except BaseException as why:
        stopped = True; print(f"STOPPED {VERSION}: {why!r}\n{traceback.format_exc()[-1500:]}", flush=True)
        print(subprocess.run(["docker", "logs", "--tail", "25", "server"], capture_output=True, text=True).stdout[-3000:], flush=True)
    subprocess.run(["docker", "rm", "-fv", "server"], stdout=subprocess.DEVNULL)
print(f"ASKED {ASKED}, ANSWERED {len(ANSWERED)}, UNREACHED {UNREACHED[:5]}")
sys.exit(1 if stopped or len(ANSWERED) != ASKED * len(IMAGES) or UNREACHED else 0)
