"""A whole stack on 10.11.11 brought to 12.4 by the stack's own update, used by its people before and after, and the update undone."""
import http.client as cut
import glob, json, os, pathlib, re, ssl, subprocess, sys, threading, time, urllib.error, urllib.parse, urllib.request

ROOT = pathlib.Path("/tmp/lf")
TEN, TWELVE = "bin/ten", "bin/twelve"
DIRS = ["--config-dir", str(ROOT / "config"), "--data-dir", str(ROOT / "data")]
PASS = {"ana": "a-test-password-of-ana", "bob": "a-test-password-of-bob"}
FILMS = int(sys.argv[2])
ANY = ssl.create_default_context()
ANY.check_hostname, ANY.verify_mode = False, ssl.CERT_NONE
NOT = []


def seen(what, answer):
    print(f"SEEN {what}: {answer}", flush=True)


def must(what, ok, said=""):
    print(("ok   " if ok else "FAIL ") + what, "" if ok else said, flush=True)
    if not ok:
        NOT.append(what)
    return ok


def shell(*args):
    done = subprocess.run(args, capture_output=True, text=True)
    return (done.stdout + done.stderr).strip()


def walk(node):
    yield node
    for one in node.values() if isinstance(node, dict) else node if isinstance(node, list) else []:
        yield from walk(one)


def run(binary, *args, timeout=2400):
    began = time.time()
    done = subprocess.run([binary, "--json", *DIRS, *args], capture_output=True, text=True, timeout=timeout)
    said = []
    for text in (done.stdout, *done.stdout.splitlines()):
        try:
            said.append(json.loads(text))
            if text == done.stdout:
                break
        except ValueError:
            pass
    print(f"$ {' '.join(args)} -> {done.returncode} after {time.time() - began:.0f} s", flush=True)
    return done.returncode, said, done.stdout + done.stderr


def told(said, printed):
    lines = [f"{n.get('code')}: {n['summary']} {n.get('meaning', '')} {n.get('detail') or ''}" for n in walk(said) if isinstance(n, dict) and isinstance(n.get("summary"), str)]
    lines += [f"why: {n['why']}" for n in walk(said) if isinstance(n, dict) and isinstance(n.get("why"), str)]
    return (" | ".join(lines) or printed)[-3000:]


def agreed(binary, *args):
    code, said, printed = run(binary, *args)
    offer = next((n[k] for n in walk(said) if isinstance(n, dict) for k in ("offer", "agreement") if isinstance(n.get(k), str)), None)
    if not offer:
        return code, said, printed
    listed = set()
    for n in walk(said):
        if isinstance(n, dict):
            listed.update(a for a in n.get("approvals") or [] if isinstance(a, str))
            for key in ("taking", "granting"):
                listed.update(o["approval"] for o in n.get(key) or [] if isinstance(o, dict) and "approval" in o)
    return run(binary, *args, "--offer", offer, *(w for a in sorted(listed) for w in ("--approve", a)))


def http(url, method="GET", body=None, token=None, cookie=None, timeout=20, headers=None):
    sent = headers or {"Content-Type": "application/json", "Authorization": 'MediaBrowser Client="probe", Device="probe", DeviceId="probe", Version="1"' + (f', Token="{token}"' if token else "")}
    if cookie:
        sent = {**sent, "Cookie": cookie}
    asked = urllib.request.Request(url, method=method, headers=sent, data=None if body is None else json.dumps(body).encode())
    kept = None
    try:
        try:
            with urllib.request.urlopen(asked, timeout=timeout, context=ANY if url.startswith("https") else None) as got:
                status, text, kept = got.status, got.read().decode(errors="replace"), got.headers.get("Set-Cookie")
        except urllib.error.HTTPError as why:
            status, text = why.code, why.read().decode(errors="replace")
    except (OSError, cut.HTTPException) as why:
        status, text = 0, str(why)
    try:
        said = json.loads(text)
    except ValueError:
        said = text[:300]
    return (status, said, kept) if cookie is not None else (status, said)


GATEWAY = shell("docker", "network", "inspect", "bridge", "--format", "{{range .IPAM.Config}}{{.Gateway}} {{end}}").split()[0]
DOOR, SEERR = f"http://{GATEWAY}:8096", f"http://{GATEWAY}:5055"


def container(part):
    return next((n for n in shell("docker", "ps", "-a", "--format", "{{.Names}}").split() if n.endswith(part)), None)


def inside(service, port, path):
    """What `service` answers at its own address on the stack's network, asked from beside it."""
    network = f"container:{container(service)}"
    return shell("docker", "run", "--rm", "--network", network, "curlimages/curl:8.11.1", "-s", "--max-time", "5", "-w", " %{http_code}", f"http://127.0.0.1:{port}{path}")[-300:]


def signed(name, word):
    status, said = http(DOOR + "/Users/AuthenticateByName", "POST", {"Username": name, "Pw": word})
    return status, said.get("AccessToken") if isinstance(said, dict) else None, (said.get("User") or {}).get("Id") if isinstance(said, dict) else said


def owner():
    words = []
    for path in glob.glob(f"{ROOT}/config/**/secrets.json", recursive=True):
        words += [one.get("value") for name, one in (json.loads(open(path).read()).get("held") or {}).items() if re.search("password", name, re.I) and isinstance(one, dict)]
    for path in glob.glob(f"{ROOT}/config/**/.env", recursive=True):
        words += [line.strip().partition("=")[2].strip("'\"") for line in open(path) if "PASSWORD" in line.partition("=")[0]]
    for word in words:
        status, token, who = signed("admin", word) if word else (0, None, None)
        if token:
            return token, who
    raise SystemExit("no kept password signs the owner in")


def answering(within=600):
    began = time.time()
    while time.time() - began < within:
        if http(DOOR + "/System/Info/Public")[0] == 200 and http(DOOR + "/Users/Public")[0] == 200:
            return round(time.time() - began, 1)
        time.sleep(0.5)
    raise SystemExit("the media server never answered through the door")


def seerr_key():
    """The key lemonfiber hands Seerr, from its container's environment or its settings; never printed."""
    environment = json.loads(shell("docker", "inspect", container("seerr-1"), "--format", "{{json .Config.Env}}"))
    kept = next((one.split("=", 1)[1] for one in environment if one.startswith("API_KEY=")), "")
    for path in glob.glob(f"{ROOT}/**/seerr*/settings.json", recursive=True) if not kept else []:
        try:
            kept = kept or (json.loads(pathlib.Path(path).read_text()).get("main") or {}).get("apiKey") or ""
        except (OSError, ValueError):
            pass
    print("::add-mask::" + kept if kept else "no key of Seerr found", flush=True)
    return kept


def seerr(name, word):
    status, said, kept = http(SEERR + "/api/v1/auth/jellyfin", "POST", {"username": name, "password": word}, cookie=" ", headers={"Content-Type": "application/json"})
    return status, (kept or "").split(";")[0], said


def used(when, at_seerr=True):
    """What the owner and the two people can do now, each as they do it."""
    print(f"--- {when}")
    token, who = owner()
    info = http(DOOR + "/System/Info/Public")[1]
    seen(f"{when}: version", info.get("Version"))
    people = http(DOOR + "/Users", token=token)[1]
    seen(f"{when}: accounts", [(p["Name"], p.get("HasPassword"), p["Policy"]["IsDisabled"], p["Policy"].get("MaxParentalRating")) for p in people])
    count = http(DOOR + f"/Items?userId={who}&Recursive=true&IncludeItemTypes=Movie&Limit=2", token=token)[1]
    seen(f"{when}: films the owner sees", count.get("TotalRecordCount") if isinstance(count, dict) else count)
    seen(f"{when}: libraries", [(f["Name"], f.get("ItemId")) for f in http(DOOR + "/Library/VirtualFolders", token=token)[1]])
    for name, word in PASS.items():
        status, own, account = signed(name, word)
        must(f"{when}: {name} signs in through the door", status == 200, str((status, account)))
        if status != 200:
            continue
        page = http(DOOR + f"/Items?userId={account}&Recursive=true&IncludeItemTypes=Movie&Limit=3", token=own)[1]
        items = page.get("Items", []) if isinstance(page, dict) else []
        seen(f"{when}: {name} sees, and has watched", (page.get("TotalRecordCount") if isinstance(page, dict) else page, [(i["Name"], (i.get("UserData") or {}).get("Played")) for i in items]))
        if items:
            film = items[0]["Id"]
            asked = urllib.request.Request(DOOR + f"/Videos/{film}/stream?static=true", headers={"Authorization": f'MediaBrowser Client="probe", Device="probe", DeviceId="probe", Version="1", Token="{own}"', "Range": "bytes=0-99"})
            try:
                with urllib.request.urlopen(asked, timeout=20) as got:
                    seen(f"{when}: {name} plays through the door", (got.status, len(got.read())))
            except OSError as why:
                seen(f"{when}: {name} plays through the door", str(why))
            seen(f"{when}: nobody plays through the door", http(DOOR + f"/Videos/{film}/stream?static=true", headers={"Accept": "*/*"})[0])
            for how, headers in (("X-Emby-Token", {"X-Emby-Token": own}), ("X-MediaBrowser-Token", {"X-MediaBrowser-Token": own}), ("X-Emby-Authorization", {"X-Emby-Authorization": f'MediaBrowser Client="p", Device="p", DeviceId="p", Version="1", Token="{own}"'})):
                seen(f"{when}: an app that sends {how}, through the door: a list, a film", (http(DOOR + "/Items?Limit=1", headers=headers)[0], http(DOOR + f"/Videos/{film}/master.m3u8?MediaSourceId={film}", headers=headers)[0]))
            for how in ("api_key", "ApiKey"):
                seen(f"{when}: ?{how}= through the door: a list, a film", (http(DOOR + f"/Items?Limit=1&{how}={own}", headers={"Accept": "*/*"})[0], http(DOOR + f"/Videos/{film}/master.m3u8?MediaSourceId={film}&{how}={own}", headers={"Accept": "*/*"})[0]))
            seen(f"{when}: /emby/ through the door", http(DOOR + "/emby/System/Info/Public")[0])
        if not at_seerr:
            continue
        status, cookie, said = seerr(name, word)
        must(f"{when}: {name} signs in at Seerr", status == 200, str((status, said))[:500])
        if status == 200:
            made = http(SEERR + "/api/v1/request", "POST", {"mediaType": "movie", "mediaId": 603 if name == "ana" else 27205}, cookie=cookie, headers={"Content-Type": "application/json"})
            seen(f"{when}: {name} asks Seerr for a film", (made[0], str(made[1])[:300]))
            mine = http(SEERR + "/api/v1/request", cookie=cookie, headers={"Accept": "application/json"})
            seen(f"{when}: {name}'s requests", (mine[0], (mine[1].get("pageInfo") or {}).get("results") if isinstance(mine[1], dict) else mine[1]))
            seen(f"{when}: {name}'s picture at Seerr", http(SEERR + f"/avatarproxy/{account}", cookie=cookie, headers={"Accept": "*/*"})[0])
    key = seerr_key() if at_seerr else None
    if key:
        head = {"Content-Type": "application/json", "X-Api-Key": key}
        seen(f"{when}: Seerr lists Jellyfin's libraries afresh", [(s, [l.get("name") for l in b] if isinstance(b, list) else b) for s, b in [http(SEERR + "/api/v1/settings/jellyfin/library/sync", "POST", {}, headers=head)]])
        http(SEERR + "/api/v1/settings/jobs/jellyfin-full-scan/run", "POST", {}, headers=head)
        time.sleep(45)
        media = http(SEERR + "/api/v1/media?take=100&filter=allavailable", headers=head)[1]
        seen(f"{when}: titles Seerr's scan found in Jellyfin", (media.get("pageInfo") or {}).get("results") if isinstance(media, dict) else media)
        errors = [line for line in shell("docker", "logs", "--since", "3m", container("seerr-1")).splitlines() if re.search("error|warn", line, re.I)]
        seen(f"{when}: Seerr's own errors", [e[:260] for e in errors[-6:]])
    seen(f"{when}: the gate", [l[:200] for l in shell("docker", "logs", "--tail", "4", container("request-gate-1") or "none").splitlines()])


def shelves():
    at = ROOT / "media"
    for folder in at.rglob("*"):
        if folder.is_dir() and "library" in str(folder) or folder.name in ("movies", "films"):
            print("folder", folder)
    films = next((p for p in at.rglob("movies") if p.is_dir()), None)
    if not films:
        raise SystemExit("no folder for films: " + shell("find", str(at), "-maxdepth", "3"))
    work = ROOT / "work"
    work.mkdir(exist_ok=True)
    os.chmod(work, 0o777)
    shell("docker", "run", "--rm", "-v", f"{work}:/work", "--entrypoint", "/usr/lib/jellyfin-ffmpeg/ffmpeg", "docker.io/jellyfin/jellyfin:12.4", "-v", "error", "-f", "lavfi", "-i", "color=c=blue:s=320x180:d=20", "-f", "lavfi", "-i", "sine=d=20", "-c:v", "libx264", "-c:a", "aac", "/work/one.mkv")
    for n in range(FILMS):
        name = f"Film {n:05d} ({1960 + n % 60})"
        (films / name).mkdir()
        subprocess.run(["cp", str(work / "one.mkv"), str(films / name / f"{name}.mkv")], check=True)
        (films / name / "movie.nfo").write_text(f"<movie><title>Film {n:05d}</title><year>{1960 + n % 60}</year><mpaa>{('G', 'PG-13', 'R')[n % 3]}</mpaa><uniqueid type=\"tmdb\" default=\"true\">{550 + n}</uniqueid></movie>")
    seen("films put in", (str(films), FILMS))


def scanned(token, most=1500):
    http(DOOR + "/Library/Refresh", "POST", {}, token=token)
    began = time.time()
    time.sleep(5)
    while time.time() - began < most:
        tasks = http(DOOR + "/ScheduledTasks", token=token)[1]
        if any(isinstance(t, dict) and t.get("Key") == "RefreshLibrary" and t.get("State") == "Idle" for t in tasks if isinstance(tasks, list)):
            return round(time.time() - began, 1)
        time.sleep(3)
    return None


def joined(binary, name):
    """`name` invited, choosing a password on the page of the invitation; its link is never printed."""
    code, said, printed = run(binary, "invite", name)
    link = next((n["link"] for n in walk(said) if isinstance(n, dict) and isinstance(n.get("link"), str)), None)
    if not must(f"{name} is invited", code == 0 and link, told(said, "") if code else "no link was handed out"):
        raise SystemExit("nobody to go on with")
    print("::add-mask::" + link, flush=True)
    must(f"{name} is refused without a password", signed(name, "")[0] == 401)
    sent = urllib.parse.urlencode({"password": PASS[name], "again": PASS[name]}).encode()
    try:
        with urllib.request.urlopen(link, timeout=20) as page:
            opened = page.status
        with urllib.request.urlopen(link + "/password", data=sent, timeout=60) as page:
            chosen = page.status
    except OSError as why:
        opened, chosen = "refused", getattr(why, "code", type(why).__name__)
    must(f"{name} chooses a password", signed(name, PASS[name])[0] == 200, (opened, chosen))


class Watching:
    """Every place that waits for the media server, asked over and over while it moves."""

    def __init__(self):
        self.over, self.began, self.lines, self.last = threading.Event(), time.time(), [], {}
        self.asking = threading.Thread(target=self.ask)
        self.asking.start()

    def note(self, what, answer):
        if self.last.get(what) != answer:
            self.last[what] = answer
            self.lines.append((round(time.time() - self.began, 1), what, answer))

    def ask(self):
        while not self.over.is_set():
            status, said = http(DOOR + "/System/Info/Public", timeout=4)
            self.note("door, public info", (status, (said.get("Version"), said.get("StartupWizardCompleted")) if isinstance(said, dict) else str(said)[:40]))
            self.note("door, /Users/Public", http(DOOR + "/Users/Public", timeout=4)[0])
            self.note("Seerr, its own settings", http(SEERR + "/api/v1/status", timeout=4)[0])
            for one in ("jellyfin-1", "jellyfin-adapter-1", "door-1", "seerr-1", "decline-1", "request-gate-1"):
                name = container(one)
                self.note("engine, " + one, shell("docker", "inspect", name, "--format", "{{.State.Status}} {{if .State.Health}}{{.State.Health.Status}}{{end}} {{.Config.Image}}")[:90] if name else "none")
            adapter = container("jellyfin-adapter-1")
            if adapter:
                self.note("adapter, its health", subprocess.run(["docker", "exec", adapter, "/jellyfin-adapter", "health"], capture_output=True).returncode)
            time.sleep(0.4)

    def done(self):
        self.over.set()
        self.asking.join()
        ended, off, since = round(time.time() - self.began, 1), [], None
        for at, what, answer in self.lines:
            if what != "door, public info":
                continue
            if answer[0] != 200 and since is None:
                since = at
            if answer[0] == 200 and since is not None:
                off.append((since, at, round(at - since, 1)))
                since = None
        if since is not None:
            off.append((since, "not back when it ended", round(ended - since, 1)))
        seen("  the door did not answer (from, to, seconds), of so many seconds in all", (off, ended))
        seen("  images Jellyfin ran on, in turn", [(at, answer) for at, what, answer in self.lines if what == "engine, jellyfin-1"])
        for one in self.lines:
            seen("  after seconds", one)


def keeper(binary, when):
    """Whether the adapter still holds the administrator's credential, whether Jellyfin takes it, and whether lemonfiber gets through; none of it printed."""
    listed = shell("sudo", "find", str(ROOT), "-path", "*/config/jellyfin-adapter/upstream.json", "-type", "f").split()
    if not must(f"{when}: the adapter's credential is there", len(listed) == 1, listed):
        return
    held = json.loads(shell("sudo", "cat", listed[0]) or "{}")
    must(f"{when}: Jellyfin takes the credential the adapter holds", signed(held.get("username"), held.get("password"))[0] == 200)
    code, said, printed = run(binary, "household")
    names = {n.get("name") for n in walk(said) if isinstance(n, dict)}
    must(f"{when}: lemonfiber reads the household through the adapter", code == 0 and "ana" in names, told(said, "")[:800])
    seen(f"{when}: the adapter runs on", shell("docker", "inspect", container("jellyfin-adapter-1"), "--format", "{{.Config.Image}} {{.State.Status}}"))


def standing(binary, when):
    code, said, printed = run(binary, "doctor")
    failed = [(n.get("check"), n.get("service"), (n.get("verdict") or {}).get("outcome"), str(n.get("summary") or n.get("detail") or (n.get("verdict") or {}))[:200]) for n in walk(said) if isinstance(n, dict) and isinstance(n.get("verdict"), dict) and n["verdict"].get("outcome") in ("fail", "warn")]
    seen(f"{when}: what the doctor says is wrong", (code, failed))


def set_up(binary, autostart="false"):
    (ROOT / "media").mkdir(parents=True, exist_ok=True)
    code, said, printed = run(binary, "setup", "--yes", "--protocols", "usenet", "--data-location", str(ROOT / "media"), "--library", "docker", "--vpn", "false", "--household", "true", "--autostart", autostart)
    offered = any(isinstance(n, dict) and isinstance(n.get("offer"), str) and n.get("installing") for n in walk(said))
    must("setup, done or ending on an offer to install its parts", code == 0 or offered, printed[-6000:])
    code, said, printed = agreed(binary, "settings", "set", f"lan-host={GATEWAY}")
    must("the household's address", code == 0, told(said, printed))
    run(binary, "config", "set", "LAN_BIND", GATEWAY)
    code, said, printed = agreed(binary, "up", "library")
    if not must("the library is up", code == 0, told(said, printed)):
        raise SystemExit("no stack")
    code, said, printed = run(binary, "seed")
    seen("the seed exits with", (code, told(said, "")[:900]))
    if code:
        wrong = [(n.get("connection"), json.dumps(n["state"])[:400]) for n in walk(said) if isinstance(n, dict) and "connection" in n and isinstance(n.get("state"), dict) and n["state"].get("state") in ("failed", "skipped", "refused")]
        seen("what the seed did not make", wrong)
    seen("the media server answers through the door after", answering())


def finish():
    print("NOT:", NOT)
    raise SystemExit(1 if NOT else 0)


if sys.argv[1] == "fresh":
    set_up(TWELVE)
    shelves()
    seen("scan: seconds", scanned(owner()[0]))
    for name in PASS:
        joined(TWELVE, name)
    code, said, printed = run(TWELVE, "invite", "open")
    seen("fresh 12.4: an open invitation, as the household lists it", (code, [n for n in walk(run(TWELVE, "household")[1]) if isinstance(n, dict) and n.get("name") == "open"][:2]))
    used("fresh 12.4")
    standing(TWELVE, "fresh 12.4")
    code, said, printed = run(TWELVE, "seed")
    seen("fresh 12.4: a second seed exits with", (code, told(said, "")[:600]))
    finish()

set_up(TEN)
shelves()
seen("scan on 10.11.11: seconds", scanned(owner()[0]))
for name in PASS:
    joined(TEN, name)
seen("an invitation left open", run(TEN, "invite", "open")[0])
token, who = signed("ana", PASS["ana"])[1:]
for item in http(DOOR + f"/Items?userId={who}&Recursive=true&IncludeItemTypes=Movie&Limit=3", token=token)[1]["Items"]:
    http(DOOR + f"/UserPlayedItems/{item['Id']}?userId={who}", "POST", {}, token=token)
used("10.11.11")
standing(TEN, "10.11.11")
keeper(TEN, "10.11.11")

code, said, printed = run(TWELVE, "up", "library")
seen("the next lemonfiber starts the same stack", (code, told(said, printed)[:600] if code else ""))
code, said, printed = run(TWELVE, "update", "stack")
moves = [n for n in walk(said) if isinstance(n, dict) and n.get("plugin") and n.get("from")]
seen("the update, read first", (code, [{k: m.get(k) for k in ("plugin", "from", "to", "because", "irreversible", "approvals", "stops")} for m in moves]))
print(printed[:6000])
approvals = sorted({a for n in walk(said) if isinstance(n, dict) for a in n.get("approvals") or [] if isinstance(a, str)})
seen("approvals the update asks for", approvals)
watching = Watching()
code, said, printed = run(TWELVE, "update", "stack", "--confirm", *(w for a in approvals for w in ("--approve", a)))
watching.done()
must("the stack's update to 12.4", code == 0, told(said, printed))
print(printed[-5000:])
seen("the media server answers through the door after", answering())
used("12.4 after the update")
standing(TWELVE, "12.4 after the update")
keeper(TWELVE, "12.4 after the update")
code, said, printed = run(TWELVE, "seed")
seen("12.4 after the update: a seed exits with", (code, told(said, "")[:600]))
seen("12.4 after the update: the household", [{k: n.get(k) for k in ("name", "standing", "claimed", "state")} for n in walk(run(TWELVE, "household")[1]) if isinstance(n, dict) and n.get("name") in ("ana", "bob", "open")])

code, said, printed = run(TWELVE, "history")
stamp = next((n.get("at") or n.get("stamp") for n in walk(said) if isinstance(n, dict) and isinstance(n.get("update"), dict) and n["update"].get("plugin") == "jellyfin"), None)
seen("the update the history offers to go back on", stamp or printed[:1500])
if stamp:
    watching = Watching()
    code, said, printed = run(TWELVE, "undo", str(stamp))
    watching.done()
    must("the update is undone", code == 0, told(said, printed))
    print(printed[-4000:])
    seen("the media server answers through the door after", answering())
    used("10.11.11 after the undo")
    standing(TWELVE, "10.11.11 after the undo")
    keeper(TWELVE, "10.11.11 after the undo")
finish()
