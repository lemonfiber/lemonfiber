exec(open("probe/restored.py").read().split('(ROOT / "media").mkdir')[0])
gateway = subprocess.check_output(["docker", "network", "inspect", "bridge", "--format", "{{range .IPAM.Config}}{{.Gateway}} {{end}}"], text=True).split()[0]
DOOR, ROUNDS = f"http://{gateway}:8096", 8
def shell(*args): return (lambda done: (done.stdout + done.stderr).strip())(subprocess.run(args, capture_output=True, text=True))
def named(part): return next((n for n in shell("docker", "ps", "--format", "{{.Names}}").split() if n.endswith(part)), None)
def fresh():
    (ROOT / "media").mkdir(parents=True, exist_ok=True)
    run(["setup", "--yes", "--protocols", "usenet", "--data-location", str(ROOT / "media"), "--library", "docker", "--vpn", "false", "--household", "true", "--autostart", "false"], quiet=True)
    must("the household's address is set", agreed(["settings", "set", f"lan-host={gateway}"])); run(["config", "set", "LAN_BIND", gateway], quiet=True)
    must("the library is up", agreed(["up", "library"]))
def cleared():
    run(["down", "--yes"], quiet=True)
    for kind, listed in (("container", ["ps", "-aq"]), ("volume", ["volume", "ls", "-q"])):
        found = shell("docker", *listed).split()
        if found: subprocess.run(["docker", kind, "rm", "-f", *found], capture_output=True)
    subprocess.run(["sudo", "rm", "-rf", str(ROOT)], check=True)
def polling(stop, counted, listening):
    base = "https://127.0.0.1:8765"
    status, said = http(base + "/api/session", "POST", {"password": OLD})
    token = next((v for n in walk(said) if isinstance(n, dict) for k, v in n.items() if k in ("token", "session") and isinstance(v, str)), None)
    if not token: counted[f"sign-in {status} without a token: {sorted(said) if isinstance(said, dict) else said}"] = 1; return
    if listening:
        asked = urllib.request.Request(base + "/api/events", headers={"X-Lemonfiber-Token": token, "Accept": "text/event-stream"})
        try:
            with urllib.request.urlopen(asked, timeout=60, context=BARE) as got:
                counted[f"events {got.status}"] = 1
                while not stop.is_set():
                    line = got.readline().decode(errors="replace")
                    if not line: break
                    if line.startswith("event:"): counted[line.strip()] = counted.get(line.strip(), 0) + 1
        except OSError as why: counted[f"events: {why}"] = 1
        return
    while not stop.is_set():
        asked = urllib.request.Request(base + "/api/playing", headers={"X-Lemonfiber-Token": token})
        try: said = str(urllib.request.urlopen(asked, timeout=30, context=BARE).status)
        except OSError as why: said = str(why)
        counted[said] = counted.get(said, 0) + 1
        time.sleep(0.2)
def seeded(round_, watched):
    ui = None; stop, counted, asking = threading.Event(), {}, []
    if watched:
        closed(console(OLD)); ui = console()
        asking = [threading.Thread(target=polling, args=(stop, counted, watched == "events")) for _ in range(1 if watched == "events" else 3)]
        for one in asking: one.start()
    if asking: time.sleep(3)
    since = time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime())
    code, said, _ = run(["seed"], quiet=True)
    stop.set(); [one.join(90) for one in asking]
    lines = [n for n in walk(said) if isinstance(n, dict) and "connection" in n and isinstance(n.get("state"), dict)]
    library = next((n["state"] for n in lines if n["connection"].startswith("Jellyfin given a library")), None)
    seen(f"FRESH {round_}: the console asked meanwhile", (watched, counted) if watched else "no console")
    seen(f"FRESH {round_}: first seed exits with", code); seen(f"FRESH {round_}: Jellyfin given a library", json.dumps(library))
    for one in lines:
        if one["state"].get("state") in ("failed", "skipped", "refused"): seen(f"FRESH {round_}: not made", json.dumps(one["state"]) + " " + one["connection"])
    words = re.compile(r"Authentication|access token|denied|Startup complete|401|Error processing")
    print(f"--- jellyfin during the first seed of round {round_}")
    for line in shell("docker", "logs", "-t", "--since", since, named("jellyfin-1")).splitlines():
        if words.search(line): print(re.sub(r"[A-Fa-f0-9]{32}", "<withheld>", line)[:300])
    print(f"--- jellyfin-adapter during it\n{shell('docker', 'logs', '-t', '--since', since, named('jellyfin-adapter-1'))[-3000:]}", flush=True)
    return ui
def twice(at):
    word = owner_word(at); first = signed(at, "admin", word)[1]
    alone = http(at + "/Library/VirtualFolders", token=first)[0]; second = signed(at, "admin", word)[1]
    seen("TWICE: the first token before a second sign-in from the same device", alone)
    seen("TWICE: the first token after it", http(at + "/Library/VirtualFolders", token=first)[0]); seen("TWICE: the second token", http(at + "/Library/VirtualFolders", token=second)[0])
def owner_word(at):
    for path in glob.glob(f"{ROOT}/config/**/secrets.json", recursive=True):
        for name, one in (json.loads(open(path).read()).get("held") or {}).items():
            if re.search("password", name, re.I) and isinstance(one, dict) and signed(at, "admin", one.get("value") or "")[1]: return one["value"]
    for path in glob.glob(f"{ROOT}/config/**/.env", recursive=True):
        for line in open(path):
            name, _, value = line.strip().partition("=")
            if "PASSWORD" in name and signed(at, "admin", value.strip("'\""))[1]: return value.strip("'\"")
    raise SystemExit("no kept password signs the owner in")
def doors(when, at):
    door = named("door-1"); fence = named("door-fence-1")
    seen(f"DOOR {when}", {"8096 public info": http(DOOR + "/System/Info/Public")[0], "8096 users": http(DOOR + "/Users/Public")[0], "jellyfin itself": http(at + "/System/Info/Public")[0]})
    print(shell("curl", "-si", "--max-time", "10", DOOR + "/System/Info/Public")[:500])
    print("in the door's own network:", shell("docker", "run", "--rm", "--network", f"container:{door}", "curlimages/curl:8.11.1", "-s", "--max-time", "8", "-o", "/dev/null", "-w", "%{http_code} from %{remote_ip} error '%{errormsg}'", "http://jellyfin:8096/System/Info/Public")[-300:])
    for one in (door, fence, named("jellyfin-1")): print(one, shell("docker", "inspect", one, "--format", "started {{.State.StartedAt}} mode {{.HostConfig.NetworkMode}} {{range $k,$v := .NetworkSettings.Networks}}{{$k}}={{$v.IPAddress}} {{end}}"))
    print("door says:", shell("docker", "logs", "-t", "--tail", "15", door)[:1500], flush=True)
for round_ in range(1, ROUNDS + 1):
    fresh(); ui = seeded(round_, (None, "events", "playing")[(round_ - 1) % 3]); at = answering()
    doors(f"{round_} right after the seed", at)
    if round_ == 1:
        print(shell("docker", "ps", "-a", "--format", "{{.Names}} {{.Status}}")); twice(at)
        for wait in range(1, 7): time.sleep(10); doors(f"{round_} {wait * 10} s later", at)
        closed(console(OLD)); ui = console(); opened("open-one", invited("open-one")); doors(f"{round_} after an open invitation", at)
        run(["up", "library"], quiet=True); at = answering(); doors(f"{round_} after another up", at); opened("open-two", invited("open-two"))
    if ui: closed(ui)
    cleared()
print("FAILED:", bad); sys.exit(1 if bad else 0)
