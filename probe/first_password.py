import concurrent.futures as cf, json, re, secrets, subprocess, threading, time, urllib.error, urllib.request
IMAGES = {"10.11.11": "docker.io/jellyfin/jellyfin@sha256:aefb67e6a7ff1debdd154a78a7bbb780fd0c873d8639210a7f6a2016ad2b35db", "12.4": "docker.io/jellyfin/jellyfin:12.4",
          "emby": "docker.io/emby/embyserver@sha256:71bbeb6916beea15ccd81c4ea85de0b5e83bce3ee8584dc66a313aef16df3a09"}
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
    keys = lambda: call("/Auth/Keys", token=KEY)[1]["Items"]
    second = lambda: next(k for k in keys() if k["AppName"] == "second")
    call("/Auth/Keys?App=second", "POST", token=KEY); time.sleep(2); one = second(); other = one["AccessToken"]
    who, word = ready("ana")
    def traces():
        shown = lambda said: said.get("Items", []) if isinstance(said, dict) else said if isinstance(said, list) else []
        logged = (lambda d: d.stdout + d.stderr)(subprocess.run(["docker", "logs", "server"], capture_output=True, text=True))
        return {"date": second().get("DateLastActivity"), "sessions as second": sum("second" in (str(x.get("Client")), str(x.get("DeviceName"))) for x in shown(call("/Sessions", token=KEY)[1])), "devices as second": sum("second" in (str(x.get("AppName")), str(x.get("Name"))) for x in shown(call("/Devices", token=KEY)[1])), "log lines naming second": logged.count("second"), "activity entries": len(shown(call("/System/ActivityLog/Entries?limit=1000", token=KEY)[1]))}
    seen("KEY its fields", sorted(k for k in one if k != "AccessToken"))
    seen("KEY traces before any use", traces())
    uses = {"info": ("/System/Info", "GET", None), "entries": ("/System/ActivityLog/Entries?limit=1", "GET", None), "an account": (f"/Users/{who}", "GET", None), "its policy": (f"/Users/{who}/Policy", "POST", user(who)["Policy"])}
    seen("KEY each use, as answered", {n: call(p, m, body, token=other)[0] for n, (p, m, body) in uses.items()})
    seen("KEY traces after them", traces()); time.sleep(200)
    seen("KEY the uses again after more than three minutes", {n: call(p, m, body, token=other)[0] for n, (p, m, body) in uses.items()}); time.sleep(3)
    seen("KEY traces after those", traces())
    dated = lambda: [x.get("DateLastActivity") for x in (lambda said: said.get("Items", []) if isinstance(said, dict) else [])(call("/Devices", token=KEY)[1]) if x.get("LastUserName") == "ana"]
    mine = signed("ana", word, "phone")[1]; first = dated(); time.sleep(200); used = call(f"/Users/{who}", token=mine, device="phone")[0]; time.sleep(3)
    seen("PERSON a token's date before and after a use, more than three minutes apart", (first, used, dated()))
    chief = next(x for x in call("/Users", token=KEY)[1] if x["Name"] == OWNER); who = chief["Id"]
    seen("OWNER as the first run made it: limits, hidden", {k: v for k, v in chief["Policy"].items() if "ogin" in k or "ock" in k or "idden" in k})
    seen("OWNER is named to anybody at the sign-in page", OWNER in str(call("/Users/Public")[1]))
    held = signed(OWNER, OWNER_WORD, "adapter")[1]
    if KIND == "jellyfin":
        answers = wrongs(OWNER, 12); one = user(who)["Policy"]
        seen("OWNER twelve wrong ones: answers, off, count, limit, right password, the open session", (sorted(set(answers)), one["IsDisabled"], one["InvalidLoginAttemptCount"], one["LoginAttemptsBeforeLockout"], signed(OWNER, OWNER_WORD, "other")[0], alive(held, who)))
    else:
        inside = subprocess.check_output(["docker", "inspect", "server", "--format", "{{range .NetworkSettings.Networks}}{{.IPAddress}}{{end}}"], text=True).strip()
        def elsewhere(word):
            said = subprocess.run(["docker", "run", "--rm", "curlimages/curl:8.11.1", "-s", "-o", "/dev/null", "-w", "%{http_code}", "-m", "20", "-X", "POST", "-H", "Content-Type: application/json", "-H", 'X-Emby-Authorization: Emby Client="other", Device="other", DeviceId="other", Version="1"', "-d", json.dumps({"Username": OWNER, "Pw": word}), f"http://{inside}:8096/Users/AuthenticateByName"], capture_output=True, text=True).stdout.strip()
            return int(said or 0)
        def opens(after):
            began = time.time()
            while time.time() - began < after:
                if signed(OWNER, OWNER_WORD, "waiting")[0] == 200: return round(time.time() - began)
                time.sleep(5)
            return f"not within {after}"
        def stood(): one = user(who); return {k: v for k, v in one["Policy"].items() if k in ("IsDisabled", "InvalidLoginAttemptCount", "LockedOutDate")} if isinstance(one, dict) and "Policy" in one else one
        seen("OWNER the right password from another address, before any wrong one", elsewhere(OWNER_WORD))
        first = [elsewhere("wrong") for _ in range(12)]
        seen("OWNER twelve wrong ones from another address: answers, then from here: right password on a new device, the open session, the key, how it stands", (first, signed(OWNER, OWNER_WORD, "fresh")[0], alive(held, who), call("/System/Info", token=KEY)[0], stood()))
        seen("OWNER the right password opens again after so many seconds, tried every five", opens(300)); seen("OWNER how it stands after that", stood())
        wrongs(OWNER, 12); time.sleep(40); wrongs(OWNER, 3)
        seen("OWNER locked again, three more wrong ones after forty seconds: opens after so many more seconds", opens(300))
        wrongs(OWNER, 12); wrote = policy(who, LockedOutDate=0, InvalidLoginAttemptCount=0)
        seen("OWNER locked, then the date taken off with the key: write, right password at once, how it stands", (wrote, signed(OWNER, OWNER_WORD, "fresh")[0], stood()))
        seen("OWNER its log", [(e["Type"], e["Date"][11:19]) for e in call("/System/ActivityLog/Entries?limit=60", token=KEY)[1].get("Items", []) if "lock" in e["Type"].lower()])
    if KIND == "emby": return
    gone = "Jellyfin.Server.Implementations.Users.InvalidAuthProvider"
    for cleared in (False, True):
        who, word = ready(f"held{cleared}"); own = user(who)["Policy"]["AuthenticationProviderId"]
        policy(who, IsDisabled=False, InvalidLoginAttemptCount=0, LoginAttemptsBeforeLockout=-1, AuthenticationProviderId=gone)
        wrongs(f"held{cleared}", 9); during = user(who)["Policy"]["InvalidLoginAttemptCount"]
        policy(who, LoginAttemptsBeforeLockout=5, AuthenticationProviderId=own, **({"InvalidLoginAttemptCount": 0} if cleared else {}))
        wrongs(f"held{cleared}", 1)
        seen(f"HELD nine wrong ones while held, lifted with the count {'cleared' if cleared else 'left'}: count while held, off after one wrong one, right password", (during, user(who)["Policy"]["IsDisabled"], signed(f"held{cleared}", word)[0]))
KIND = "jellyfin"
import inspect, re, sys, traceback
ASKED = {"emby": 19, "jellyfin": 15}
stopped, short = False, []
for VERSION in IMAGES:
    KIND = "emby" if VERSION == "emby" else "jellyfin"; ANSWERED.clear()
    try: start(); measure()
    except BaseException as why:
        stopped = True; print(f"STOPPED {VERSION}: {why!r}\n{traceback.format_exc()[-1500:]}", flush=True)
        print(subprocess.run(["docker", "logs", "--tail", "25", "server"], capture_output=True, text=True).stdout[-3000:], flush=True)
    subprocess.run(["docker", "rm", "-fv", "server"], stdout=subprocess.DEVNULL)
    print(f"ASKED {VERSION}: {ASKED[KIND]}, ANSWERED {len(ANSWERED)}, UNREACHED {UNREACHED[:3]}", flush=True)
    if len(ANSWERED) != ASKED[KIND]: short.append(VERSION)
sys.exit(1 if stopped or short or UNREACHED else 0)
