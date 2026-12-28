import collections
exec(open("probe/fresh.py").read().split("for round_ in range")[0])
ARMS = [("events", True), ("playing", True)] * 4
LOGGED = {"Serilog": {"MinimumLevel": {"Default": "Information", "Override": {"Microsoft": "Warning", "Microsoft.AspNetCore.Hosting.Diagnostics": "Information", "System": "Warning"}}, "WriteTo": [{"Name": "Console", "Args": {"outputTemplate": "[{Timestamp:HH:mm:ss.fff}] [{Level:u3}] {SourceContext}: {Message:lj}{NewLine}{Exception}"}}], "Enrich": ["FromLogContext", "WithThreadId"]}}
BASE = "https://127.0.0.1:8765"
def shown(line): return re.sub(r"[A-Za-z0-9+/_=-]{32,}", "<withheld>", re.sub(r"\?\S*", "?<withheld>", line))[:260]
def asking(path, token, body=None):
    asked = urllib.request.Request(BASE + path, method="GET" if body is None else "POST", data=None if body is None else json.dumps(body).encode(), headers={"X-Lemonfiber-Token": token, "Content-Type": "application/json"})
    try:
        with urllib.request.urlopen(asked, timeout=1500, context=BARE) as got: return got.status, json.loads(got.read())
    except urllib.error.HTTPError as why: return why.code, json.loads(why.read() or b"{}")
def paths_logged(round_):
    at = shell("sudo", "find", str(ROOT), "-path", "*jellyfin*", "-name", "system.xml").splitlines()
    held(f"{round_}: one place for Jellyfin's own settings", len(at) == 1, at)
    if len(at) != 1: return
    subprocess.run(["sudo", "tee", str(pathlib.Path(at[0]).with_name("logging.json"))], input=json.dumps(LOGGED), text=True, stdout=subprocess.DEVNULL, check=True)
    shell("docker", "restart", named("jellyfin-1")); answering()
    for _ in range(60):
        if shell("docker", "inspect", named("jellyfin-1"), "--format", "{{.State.Health.Status}}") == "healthy": break
        time.sleep(2)
def pressed(token):
    status, said = asking("/api/actions/seed", token, {})
    job = (said.get("data") or {}).get("job") if isinstance(said, dict) else None
    if not job: return status, said
    until_ = time.time() + 1200
    while time.time() < until_:
        status, said = asking(f"/api/jobs/{job}", token)
        if said.get("kind") != "job": return status, said
        time.sleep(1)
    return "never ended", said
lost, refused, judged = 0, collections.Counter(), collections.Counter()
for round_, (watched, logged) in enumerate(ARMS, 1):
    (ROOT / "media").mkdir(parents=True, exist_ok=True)
    run(["setup", "--yes", "--protocols", "usenet", "--data-location", str(ROOT / "media"), "--library", "docker", "--vpn", "false", "--household", "true", "--autostart", "false"], quiet=True)
    must("the household's address is set", agreed(["settings", "set", f"lan-host={gateway}"])); run(["config", "set", "LAN_BIND", gateway], quiet=True)
    closed(console(OLD)); ui = console()
    stop, counted = threading.Event(), {}
    listeners = [threading.Thread(target=polling, args=(stop, counted, True))]
    listeners[0].start(); must("the library is up", agreed(["up", "library"])); answering()
    if logged: paths_logged(round_)
    if watched == "playing": listeners += [threading.Thread(target=polling, args=(stop, counted, False)) for _ in range(3)]; [one.start() for one in listeners[1:]]
    token = next(n["token"] for n in walk(http(BASE + "/api/session", "POST", {"password": OLD})[1]) if isinstance(n, dict) and isinstance(n.get("token"), str))
    image = shell("docker", "inspect", named("jellyfin-adapter-1"), "--format", "{{.Config.Image}}")
    since = time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime())
    status, said = pressed(token); still = all(one.is_alive() for one in listeners)
    stop.set(); [one.join(90) for one in listeners]
    lines = [n for n in walk(said) if isinstance(n, dict) and "connection" in n and isinstance(n.get("state"), dict)]
    library = next((n["state"] for n in lines if n["connection"].startswith("Jellyfin given a library")), None)
    made = isinstance(library, dict) and library.get("state") in ("wired", "already-wired"); lost += not made
    seen(f"PRESSED {round_} {watched}{'' if logged else ', no paths logged and no restart'}: libraries at the first seed", json.dumps(library)); print("adapter", image, "| listening to the end:", still, counted, "| the job", status, said.get("kind"))
    if not lines: print(shown(json.dumps(said)[:200]), json.dumps(said)[:1500])
    for one in lines:
        if one["state"].get("state") in ("failed", "skipped", "refused"): seen(f"PRESSED {round_}: not made", json.dumps(one["state"]) + " " + one["connection"])
    said_ = shell("docker", "logs", "-t", "--since", since, named("jellyfin-1")).splitlines()
    here = collections.Counter(re.sub(r"\?.*", "", m[1]) for line in said_ for m in [re.search(r"Request finished \S+ (\w+ https?://\S+).* - 401", line)] if m)
    dead = sum("was challenged" in line for line in said_); refused.update(here)
    owned = next((n for n, line in enumerate(said_) if "Creating new access token" in line), len(said_))
    apart = {"before the administrator's account existed": 0, "just after a password change": 0, "otherwise": 0}
    for n, line in enumerate(said_):
        if not re.search(r"Request finished .* - 401", line): continue
        kind = "before the administrator's account existed" if n < owned else "just after a password change" if any(re.search(r"/Password\S* - 2|UserPasswordChanged", past) for past in said_[max(0, n - 40):n]) else "otherwise"
        apart[kind] += 1; judged[kind] += 1
        if kind != "before the administrator's account existed": print("REFUSED", kind, *(shown(past) for past in said_[max(0, n - 6):n + 1]), sep="\n    ")
    seen(f"PRESSED {round_}: answered 401, told apart", apart)
    seen(f"PRESSED {round_}: requests refused for a dead session", dead); seen(f"PRESSED {round_}: answered 401, by path", dict(here))
    word = re.compile(r"Authentication request|access token|challenged|password|Startup complete|- 401|Request finished .*(VirtualFolders|/Sessions|AuthenticateByName|/Startup|/Password|/Restart|ValidatePath)", re.I)
    print(f"--- jellyfin during the seed of round {round_}", *(shown(line) for line in said_ if word.search(line)), sep="\n", flush=True)
    closed(ui); cleared()
seen("PRESSED: installs whose first seed made no libraries", f"{lost} of {len(ARMS)}"); seen("PRESSED: answered 401 over all of them", dict(refused))
seen("PRESSED: told apart over all of them", dict(judged)); print("FAILED:", bad); sys.exit(1 if bad else 0)
