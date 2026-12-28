import glob, os, pty, re, select, shutil, urllib.error, urllib.request
exec(open("probe/listener.py").read().split("EVENTS =")[0])
KEPT, GONE, AGAIN, INVITED = "stays", "removed", "again", "invited"
LATER, RESET = ("later-a", "later-b"), ("reset-a", "reset-b")
WORDS = {who: f"the-{who}-persons-test-password" for who in (KEPT, GONE, AGAIN, *LATER, *RESET)}
NEWER = {who: f"the-{who}-persons-newer-test-password" for who in RESET}
OLD, NEW = "the-first-test-password", "the-second-test-password"
BARE = ssl.create_default_context(); BARE.check_hostname = False; BARE.verify_mode = ssl.CERT_NONE
def told(said, printed):
    lines = [f"{n.get('code')}: {n['summary']} {n.get('meaning', '')} {n.get('detail') or ''}" for n in walk(said) if isinstance(n, dict) and isinstance(n.get("summary"), str)]
    return " | ".join(lines)[:1500] or printed[-900:]
def must(what, answer):
    code, said, printed = answer
    held(what, code == 0, told(said, printed))
    if code: raise SystemExit(f"stopped at: {what}")
    return answer
def agreed(args):
    code, said, printed = run(args, quiet=True)
    offer = next((n[k] for n in walk(said) if isinstance(n, dict) for k in ("offer", "agreement") if isinstance(n.get(k), str)), None)
    if not offer: return code or 1, said, printed
    listed = set()
    for n in walk(said):
        if isinstance(n, dict):
            listed.update(a for a in (n.get("approvals") or []) if isinstance(a, str))
            for key in ("taking", "granting"): listed.update(o["approval"] for o in (n.get(key) or []) if isinstance(o, dict) and "approval" in o)
    return run([*args, "--offer", offer, *(w for a in sorted(listed) for w in ("--approve", a))], quiet=True)
def started_again():
    code, said, printed = run(["up", "library"], quiet=True)
    return (code, said, printed) if code == 0 else agreed(["up", "library"])
def seen(what, answer): print(f"SEEN {what}: {answer}", flush=True)
def http(url, method="GET", body=None, token=None):
    said = 'MediaBrowser Client="probe", Device="probe", DeviceId="probe", Version="1"' + (f', Token="{token}"' if token else "")
    asked = urllib.request.Request(url, method=method, data=None if body is None else json.dumps(body).encode(), headers={"Content-Type": "application/json", "Authorization": said})
    try:
        with urllib.request.urlopen(asked, timeout=20, context=BARE if url.startswith("https") else None) as got: status, text = got.status, got.read().decode()
    except urllib.error.HTTPError as why: status, text = why.code, why.read().decode()
    except OSError as why: status, text = 0, str(why)
    try: return status, json.loads(text)
    except ValueError: return status, text[:300]
def server():
    names = subprocess.check_output(["docker", "ps", "--format", "{{.Names}}"], text=True).split()
    name = next((n for n in names if "jellyfin" in n and "adapter" not in n and "guard" not in n and "fence" not in n), None)
    if not name: return None
    found = subprocess.check_output(["docker", "inspect", name, "--format", "{{range .NetworkSettings.Networks}}{{.IPAddress}} {{end}}"], text=True).split()
    return next((f"http://{ip}:8096" for ip in found if http(f"http://{ip}:8096/System/Info/Public")[0] == 200), None)
def answering():
    for _ in range(90):
        at = server()
        if at: return at
        time.sleep(2)
    subprocess.run(["docker", "ps", "-a"]); raise SystemExit("the media server never answered")
def signed(at, name, word):
    status, said = http(at + "/Users/AuthenticateByName", "POST", {"Username": name, "Pw": word})
    return status, (said.get("AccessToken") if isinstance(said, dict) else None), (said.get("User", {}).get("Id") if isinstance(said, dict) else said)
def owner(at):
    found = {}
    for path in [*glob.glob(f"{ROOT}/config/**/secrets.json", recursive=True)]:
        for name, one in (json.loads(open(path).read()).get("held") or {}).items():
            if re.search("password", name, re.I) and isinstance(one, dict): found[name] = one.get("value")
    for path in glob.glob(f"{ROOT}/config/**/.env", recursive=True):
        for line in open(path):
            name, _, value = line.strip().partition("=")
            if "PASSWORD" in name: found[name] = value.strip("'\"")
    for name, word in found.items():
        token = signed(at, "admin", word)[1] if word else None
        if token: return token
    raise SystemExit(f"no kept password signs the owner in: {sorted(found)}")
def household(at, when):
    status, people = http(at + "/Users", token=owner(at))
    listed = {one["Name"]: one["Id"] for one in people} if status == 200 else people
    seen(f"the media server's household {when}", json.dumps(listed)); return listed
def member(at, name):
    must(f"{name} is invited", run(["invite", name], quiet=True))
    status, token, who = signed(at, name, "")
    if status != 200: raise SystemExit(f"{name} could not sign in to claim the account: {status} {who}")
    done = http(f"{at}/Users/Password?userId={who}", "POST", {"CurrentPw": "", "NewPw": WORDS[name]}, token)[0]
    held(f"{name} sets a password and signs in with it", signed(at, name, WORDS[name])[0] == 200, f"{status} {done}")
def chosen(at, name, word):
    status, token, who = signed(at, name, "")
    if status == 200: status = http(f"{at}/Users/Password?userId={who}", "POST", {"CurrentPw": "", "NewPw": word}, token)[0]
    held(f"{name} sets a password of their own", signed(at, name, word)[0] == 200, str(status))
def accounts(at, when, names):
    status, people = http(at + "/Users", token=owner(at))
    if status != 200: return seen(f"the accounts {when}", (status, people))
    for one in people:
        if one["Name"] in names:
            seen(f"{one['Name']} {when}", json.dumps({"id": one["Id"], "has a password": one.get("HasPassword"), "last signed in": one.get("LastLoginDate"), "switched off": one["Policy"]["IsDisabled"]}))
    seen(f"not in the household {when}", [n for n in names if n not in {one["Name"] for one in people}])
def offers(when, ids):
    at = next((p for p in (ROOT / "config").rglob("invitations.json")), None)
    kept = json.loads(at.read_text()) if at else {}
    seen(f"what lemonfiber keeps of the offers {when}", json.dumps({name: ({k: v for k, v in kept[who].items() if k in ("offered", "lapses")} if who in kept else None) for name, who in ids.items()}))
def seeding(when):
    code, said, printed = run(["seed"], quiet=True); seen(f"a seed {when} exits with", code)
    if code: print(f"WHOLE ANSWER of the seed {when}:\n{printed[-24000:]}\nEND OF ANSWER", flush=True)
def opened(name, claim):
    door = f"http://{gateway}:8096"
    for label, base in (("the household's address, port 8096", door), ("the media server's own port 8095 on loopback", "http://127.0.0.1:8095"), ("the media server's own port 8095 on the household's address", f"http://{gateway}:8095")):
        seen(f"OPEN: signing in as {name} with no password at {label}", signed(base, name, "")[0])
    status, people = http(door + "/Users/Public"); seen("OPEN: accounts the media server lists to anybody", [one.get("Name") for one in people] if isinstance(people, list) else (status, people))
    status, token, who = signed(door, name, "")
    status, me = http(door + "/Users/Me", token=token); policy = me.get("Policy", {}) if isinstance(me, dict) else {}
    seen("OPEN: what that session may do", {k: policy.get(k) for k in ("IsAdministrator", "IsHidden", "EnableAllFolders", "EnableMediaPlayback", "EnableContentDownloading", "EnableContentDeletion", "EnableLiveTvAccess", "EnableRemoteAccess", "EnableRemoteControlOfOtherUsers", "EnableSharedDeviceControl", "LoginAttemptsBeforeLockout")})
    views = http(f"{door}/Users/{who}/Views", token=token)[1]
    seen("OPEN: libraries it sees", [one.get("Name") for one in views.get("Items", [])] if isinstance(views, dict) else views)
    seen("OPEN: Seerr signs it in with no password", http(f"http://{gateway}:5055/api/v1/auth/jellyfin", "POST", {"username": name, "password": ""})[0])
    seen("OPEN: the invited person claims it at lemonfiber's door after a stranger signed in", http("https://127.0.0.1:8765/api/session", "POST", {"name": name, "password": "a-test-password-to-claim-with", "claim": claim})[0])
    seen("OPEN: the stranger's session after that claim", http(door + "/Users/Me", token=token)[0]); seen("OPEN: no password after that claim", signed(door, name, "")[0])
def invited(name):
    _, said, _ = must(f"{name} is invited", run(["invite", name], quiet=True))
    link = next((n["join"] for n in walk(said) if isinstance(n, dict) and n.get("join")), "")
    return (re.search(r"[?&]claim=([^&]+)", link) or [None, None])[1]
def console(word=None):
    pid, fd = pty.fork()
    args = [BIN, *map(str, DIRS), "ui", "--no-browser", "--lan", "--tls", "--port", "8765", *(["--set-password"] if word else [])]
    if pid == 0: os.execv(BIN, args)
    said, answered, until_ = "", 0, time.time() + 40
    while time.time() < until_:
        if select.select([fd], [], [], 1)[0]:
            try: said += os.read(fd, 4096).decode(errors="replace")
            except OSError: break
        elif word and answered < 3 and not re.search("password is now set", said, re.I):
            os.write(fd, (word + "\n").encode()); answered += 1; time.sleep(1)
        elif http("https://127.0.0.1:8765/")[0]: break
    held("the console is up" + (" with a password set" if word else ""), http("https://127.0.0.1:8765/")[0] != 0, said[-800:]); return pid
def closed(pid):
    os.kill(pid, 15); os.waitpid(pid, 0); time.sleep(1)
def operator(word): return http("https://127.0.0.1:8765/api/session", "POST", {"password": word})[0]
def grants():
    _, said, _ = run(["credentials"], quiet=True)
    return [one for n in walk(said) if isinstance(n, dict) for one in (n.get("grants") or []) if isinstance(one, dict) and one.get("plugin") == "borrower"]
def borrowed():
    name = next((n for n in subprocess.check_output(["docker", "ps", "-a", "--format", "{{.Names}}"], text=True).split() if "borrower" in n), None)
    if not name: return "no container"
    env = json.loads(subprocess.check_output(["docker", "inspect", name, "--format", "{{json .Config.Env}}"], text=True))
    return "holds a value" if any(one.startswith("BORROWED=") and len(one) > 9 for one in env) else "holds none in its environment"
(ROOT / "media").mkdir(parents=True, exist_ok=True)
run(["setup", "--yes", "--protocols", "usenet", "--data-location", str(ROOT / "media"), "--library", "docker", "--vpn", "false", "--household", "true", "--autostart", "false"], quiet=True)
gateway = subprocess.check_output(["docker", "network", "inspect", "bridge", "--format", "{{range .IPAM.Config}}{{.Gateway}} {{end}}"], text=True).split()[0]
must("the household's address is set", agreed(["settings", "set", f"lan-host={gateway}"])); run(["config", "set", "LAN_BIND", gateway])
must("the library is up", agreed(["up", "library"])); must("the curator installs", agreed(["plugin", "install", "sonarr"]))
code, said, printed = run(["seed"], quiet=True); print("seed:", code, told(said, "")[:600], flush=True)
at = answering(); closed(console(OLD)); ui = console()
opened("open-one", invited("open-one"))
claim_two = invited("open-two"); two = signed(at, "open-two", "")
seen("OPEN: a stranger sets the first password", http(f"{at}/Users/Password?userId={two[2]}", "POST", {"CurrentPw": "", "NewPw": "a-strangers-test-password"}, two[1])[0])
seen("OPEN: the invited person claims it after that", http("https://127.0.0.1:8765/api/session", "POST", {"name": "open-two", "password": "a-test-password-to-claim-with", "claim": claim_two})[0])
invited("open-three"); seen("OPEN: lemonfiber's own door with the name and no password", http("https://127.0.0.1:8765/api/session", "POST", {"name": "open-three", "password": ""})[0])
for name in (KEPT, GONE, AGAIN, *RESET): member(at, name)
for name in LATER: invited(name)
for name in RESET: must(f"{name} is given a reset", run(["reissue", name], quiet=True))
_, said, _ = must("the invited is invited", run(["invite", INVITED], quiet=True))
join = next((n["join"] for n in walk(said) if isinstance(n, dict) and n.get("join")), "")
claim = (re.search(r"[?&]claim=([^&]+)", join) or [None, None])[1]
seen("the invitation carries a claim token", bool(claim) or [n.get("unjoinable") for n in walk(said) if isinstance(n, dict) and n.get("unjoinable")])
code, said, printed = agreed(["plugin", "install", str(pathlib.Path("probe/borrower").resolve())]); held("the borrower installs", code == 0, told(said, printed))
given = grants(); print(json.dumps(given), flush=True)
held("the borrower holds a grant", any(one.get("state") == "granted" for one in given)); seen("the borrower's container before the backup", borrowed())
seen("the operator's first password before the backup", operator(OLD)); closed(ui)
before = household(at, "before the backup"); accounts(at, "at the backup", (*LATER, *RESET)); offers("at the backup", {n: before[n] for n in (*LATER, *RESET)})
must("the stack stops", run(["down", "--yes"], quiet=True))
closed_off = subprocess.run(["find", str(ROOT), "-not", "-readable", "-prune", "-print"], capture_output=True, text=True).stdout.split("\n")[:-1]
seen("files this user cannot read, opened for the backup", closed_off)
if closed_off: subprocess.run(["sudo", "chmod", "-R", "a+rX", *closed_off])
must("a whole backup is made", run(["backup"], quiet=True))
archive = max((p for p in (ROOT / "data").rglob("*.tar.gz")), key=lambda p: p.stat().st_mtime); print(archive.name, archive.stat().st_size, flush=True)
must("the stack starts again", started_again()); at = answering()
for name in LATER: chosen(at, name, WORDS[name])
for name in RESET: chosen(at, name, NEWER[name])
for name in (GONE, AGAIN, INVITED): must(f"{name} is taken out", agreed(["remove", name]))
WORDS[AGAIN] += "-made-anew"; member(at, AGAIN)
held("the removed member is refused", signed(at, GONE, WORDS[GONE])[0] != 200); held("the withdrawn invitation is refused", signed(at, INVITED, "")[0] != 200)
for one in grants():
    if one.get("state") == "granted":
        named = one.get("setting") or one.get("credential") or one.get("name")
        code, said, printed = agreed(["credentials", "revoke", "borrower", named]); held("the grant is ended", code == 0, told(said, printed))
print(json.dumps(grants()), flush=True); seen("the borrower's container after the revoke", borrowed())
closed(console(NEW)); ui = console()
held("the new password signs in and the first does not", operator(NEW) == 200 and operator(OLD) != 200)
if claim: seen("claiming the withdrawn invitation at lemonfiber's door before the restore", http("https://127.0.0.1:8765/api/session", "POST", {"name": INVITED, "password": "a-test-password-to-claim-with", "claim": claim})[0])
closed(ui); seeding("just before the restore"); changed = household(at, "just before the restore"); accounts(at, "just before the restore", (*LATER, *RESET))
must("the stack stops before the restore", run(["down", "--yes"], quiet=True))
code, _, said = run(["restore", str(archive)], quiet=True); print(said[-6000:], flush=True); held("the restore lands", code == 0)
if code: raise SystemExit("the restore did not land")
code, said, printed = started_again(); seen("a start after the restore exits with", (code, told(said, printed) if code else "")); at = answering()
after = household(at, "after the restore, before any member signs in or claims")
if isinstance(after, dict): seen("ids: same as at the backup", {name: before.get(name) == who for name, who in after.items()}); seen("ids: same as just before the restore", {name: changed.get(name) == who for name, who in after.items()})
accounts(at, "after the restore", (*LATER, *RESET)); offers("after the restore", {n: before[n] for n in (*LATER, *RESET)})
for name in LATER: seen(f"{name}, invited at the backup and claimed since, signs in with their own password", signed(at, name, WORDS[name])[0])
for name in RESET: seen(f"{name}, reset at the backup and set since, signs in with the password set since", signed(at, name, NEWER[name])[0]); seen(f"{name} signs in with the password from before the reset", signed(at, name, WORDS[name])[0])
seen("anybody signs in as later-b with no password", signed(at, "later-b", "")[0]); seen("anybody signs in as reset-b with no password", signed(at, "reset-b", "")[0])
seen("the member who stayed signs in", signed(at, KEPT, WORDS[KEPT])[0])
seen("the removed member signs in with the old password", signed(at, GONE, WORDS[GONE])[0])
seen("the member made again signs in with the newer password", signed(at, AGAIN, WORDS[AGAIN])[0])
seen("the member made again signs in with the older password", signed(at, AGAIN, WORDS[AGAIN].removesuffix("-made-anew"))[0])
ui = console()
seen("the operator's first password after the restore", operator(OLD)); seen("the operator's newer password after the restore", operator(NEW))
seen("the withdrawn invitation at the media server itself, with no password", signed(at, INVITED, "")[0])
if claim: seen("claiming the withdrawn invitation at lemonfiber's door after the restore", http("https://127.0.0.1:8765/api/session", "POST", {"name": INVITED, "password": "a-test-password-to-claim-with", "claim": claim})[0])
closed(ui); print(json.dumps(grants()), flush=True); seen("the borrower's container after the restore", borrowed())
seeding("after the restore"); seen("the borrower's container after that seed", borrowed())
table = next((p for p in (ROOT / "data").rglob("config/decline/invitations.json")), None)
if table:
    subprocess.run(["sudo", sys.executable, "-c", "import json,sys,time;p=sys.argv[1];t=json.load(open(p));names=sys.argv[2].split(',');[one.update(lapses=int(time.time())-60) for one in t['invitations'] if one['name'] in names];open(p,'w').write(json.dumps(t))", str(table), ",".join((*LATER, *RESET))])
    told_now = json.loads(subprocess.check_output(["sudo", "cat", str(table)], text=True))
    seen("whose window the decline service was told is over", [one["name"] for one in told_now["invitations"] if one["lapses"] < time.time()])
    time.sleep(170); accounts(at, "once their 48 hours are over", (*LATER, *RESET))
    lapsed = subprocess.run(["sudo", "cat", str(table.with_name("lapses.json"))], capture_output=True, text=True).stdout
    seen("what the decline service did", [{k: one.get(k) for k in ("name", "outcome")} for one in json.loads(lapsed or "{}").get("lapses", [])])
else: seen("the decline service's table", "not found")
_, said, _ = run(["household"], quiet=True)
seen("how lemonfiber lists them then", [{k: v for k, v in n.items() if k in ("name", "standing", "state", "claimed", "status")} for n in walk(said) if isinstance(n, dict) and n.get("name") in (*LATER, *RESET)])
seeding("a second time after the restore"); household(at, "at the end")
print("FAILED:", bad); sys.exit(1 if bad else 0)
