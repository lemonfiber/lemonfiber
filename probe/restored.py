import glob, os, pty, re, select, shutil, urllib.error, urllib.request
exec(open("probe/listener.py").read().split("EVENTS =")[0])
KEPT, GONE, AGAIN, INVITED = "stays", "removed", "again", "invited"
WORDS = {who: f"the-{who}-persons-test-password" for who in (KEPT, GONE, AGAIN)}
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
for name in (KEPT, GONE, AGAIN): member(at, name)
_, said, _ = must("the invited is invited", run(["invite", INVITED], quiet=True))
join = next((n["join"] for n in walk(said) if isinstance(n, dict) and n.get("join")), "")
claim = (re.search(r"[?&]claim=([^&]+)", join) or [None, None])[1]
seen("the invitation carries a claim token", bool(claim) or [n.get("unjoinable") for n in walk(said) if isinstance(n, dict) and n.get("unjoinable")])
code, said, printed = agreed(["plugin", "install", str(pathlib.Path("probe/borrower").resolve())]); held("the borrower installs", code == 0, told(said, printed))
given = grants(); print(json.dumps(given), flush=True)
held("the borrower holds a grant", any(one.get("state") == "granted" for one in given)); seen("the borrower's container before the backup", borrowed())
seen("the operator's first password before the backup", operator(OLD)); closed(ui)
before = household(at, "before the backup")
must("the stack stops", run(["down", "--yes"], quiet=True))
closed_off = subprocess.run(["find", str(ROOT), "-not", "-readable", "-prune", "-print"], capture_output=True, text=True).stdout.split("\n")[:-1]
seen("files this user cannot read, opened for the backup", closed_off)
if closed_off: subprocess.run(["sudo", "chmod", "-R", "a+rX", *closed_off])
must("a whole backup is made", run(["backup"], quiet=True))
archive = max((p for p in (ROOT / "data").rglob("*.tar.gz")), key=lambda p: p.stat().st_mtime); print(archive.name, archive.stat().st_size, flush=True)
must("the stack starts again", started_again()); at = answering()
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
closed(ui); changed = household(at, "just before the restore")
must("the stack stops before the restore", run(["down", "--yes"], quiet=True))
code, _, said = run(["restore", str(archive)], quiet=True); print(said[-6000:], flush=True); held("the restore lands", code == 0)
if code: raise SystemExit("the restore did not land")
code, said, printed = started_again(); seen("a start after the restore exits with", (code, told(said, printed) if code else "")); at = answering()
after = household(at, "after the restore, before any member signs in or claims")
if isinstance(after, dict): seen("ids: same as at the backup", {name: before.get(name) == who for name, who in after.items()}); seen("ids: same as just before the restore", {name: changed.get(name) == who for name, who in after.items()})
seen("the member who stayed signs in", signed(at, KEPT, WORDS[KEPT])[0])
seen("the removed member signs in with the old password", signed(at, GONE, WORDS[GONE])[0])
seen("the member made again signs in with the newer password", signed(at, AGAIN, WORDS[AGAIN])[0])
seen("the member made again signs in with the older password", signed(at, AGAIN, WORDS[AGAIN].removesuffix("-made-anew"))[0])
ui = console()
seen("the operator's first password after the restore", operator(OLD)); seen("the operator's newer password after the restore", operator(NEW))
seen("the withdrawn invitation at the media server itself, with no password", signed(at, INVITED, "")[0])
if claim: seen("claiming the withdrawn invitation at lemonfiber's door after the restore", http("https://127.0.0.1:8765/api/session", "POST", {"name": INVITED, "password": "a-test-password-to-claim-with", "claim": claim})[0])
closed(ui); print(json.dumps(grants()), flush=True); seen("the borrower's container after the restore", borrowed())
seen("a seed after it exits with", run(["seed"], quiet=True)[0]); seen("the borrower's container after that seed", borrowed()); household(at, "after the seed")
print("FAILED:", bad); sys.exit(1 if bad else 0)
