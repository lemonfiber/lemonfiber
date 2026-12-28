exec(open("probe/restored.py").read().split('(ROOT / "media").mkdir')[0])
EMBY = ["wiring", "fill", "identity.source", "emby-adapter", "--reason", "This house watches on Emby"]
def shell(*args): return (lambda done: (done.stdout + done.stderr).strip())(subprocess.run(args, capture_output=True, text=True))
def named(part): return next((n for n in shell("docker", "ps", "--format", "{{.Names}}").split() if n.endswith(part)), None)
def refused(when, wanted):
    code, said, printed = run(EMBY, quiet=True); words = told(said, printed); print(f"THE REFUSAL {when}:\n{printed[-1800:]}\n", flush=True)
    found = re.search(r"lemonfiber up ([a-z ]+)", printed); command = found[1].split() if found else []
    held(f"{when} the choice is refused with the start that helps", code != 0 and command == wanted, f"{code} {command} {words}")
    if command != wanted: raise SystemExit(f"stopped: {when} the refusal names {command}")
    return ["up", *command]
gateway = shell("docker", "network", "inspect", "bridge", "--format", "{{range .IPAM.Config}}{{.Gateway}} {{end}}").split()[0]
(ROOT / "media").mkdir(parents=True, exist_ok=True)
code, said, printed = run(["setup", "--yes", "--protocols", "usenet", "--data-location", str(ROOT / "media"), "--library", "docker", "--vpn", "false", "--household", "true", "--autostart", "false"], quiet=True)
seen("setup exits with", code); seen("running after setup", shell("docker", "ps", "--format", "{{.Names}}").split())
must("the household's address is set", agreed(["settings", "set", f"lan-host={gateway}"])); run(["config", "set", "LAN_BIND", gateway], quiet=True)
must("Emby is installed before any start", agreed(["plugin", "install", "emby"]))
if not named("sonarr-1"): refused("before the first start", ["library"])
code, said, printed = agreed(["up", "tv"]) if not named("sonarr-1") else (0, {}, "")
must("tv is up", (code, said, printed)); held("the first start leaves nothing out", "goes by" not in printed)
command = refused("with tv running", ["tv", "library"])
before = shell("docker", "inspect", named("sonarr-1"), "--format", "{{.Id}}")
must("the start the refusal names", agreed(command))
after = shell("docker", "inspect", named("sonarr-1") or "none", "--format", "{{.Id}} {{.State.Running}}"); held("what ran keeps running", after == f"{before} true", f"{before} {after}")
for capability in ("media.serve", "identity.source"):
    must(f"Emby is chosen for {capability}", agreed(["wiring", "fill", capability, "emby-adapter", "--reason", "This house watches on Emby"]))
must("the same start again", (lambda done: done if done[0] == 0 else agreed(command))(run(command, quiet=True))); time.sleep(20)
_, said, printed = run(["status"], quiet=True); seen("the forms that are up", [n["active_forms"] for n in walk(said) if isinstance(n, dict) and "active_forms" in n])
held("both forms are up without Jellyfin", any(n.get("active_forms") == ["tv", "library"] for n in walk(said) if isinstance(n, dict)))
def up(part): return shell("docker", "inspect", named(f"{part}-1") or "none", "--format", "{{.State.Running}}") == "true"
for part in ("navidrome", "audiobookshelf", "calibre-web-automated"): held(f"{part} runs on beside Emby", up(part))
held("Jellyfin is stopped", not up("jellyfin"))
code, said, printed = run(["wiring", "fill", "media.serve", "navidrome-adapter"], quiet=True); held("Navidrome is refused in the place of Emby", code != 0 and "WIRE-10" in printed, told(said, printed)); seen("that refusal", printed[-1500:])
_, said, _ = run(["wiring"], quiet=True)
for n in walk(said):
    if isinstance(n, dict) and n.get("by") and re.search("identity.source|media.serve", json.dumps(n)): seen("wired", json.dumps(n)[:330])
code, said, printed = run(["seed"], quiet=True); seen("the seed ends with", code)
skipped = [json.dumps(n) for n in walk(said) if isinstance(n, dict) and "connection" in n and isinstance(n.get("state"), dict) and n["state"].get("state") == "skipped"]
held("the seed skips nothing", not skipped, str(skipped)[:900])
for n in walk(said):
    if isinstance(n, dict) and "connection" in n and isinstance(n.get("state"), dict) and n["state"].get("state") in ("failed", "skipped", "refused", "unmatched"): seen("not made", json.dumps(n)[:420])
print(shell("docker", "ps", "--format", "{{.Names}} {{.Status}}"))
code, said, printed = run(["invite", "ana"], quiet=True); held("ana is invited", code == 0, told(said, printed))
ips = shell("docker", "inspect", named("emby-1") or "none", "--format", "{{range .NetworkSettings.Networks}}{{.IPAddress}} {{end}}").split()
def emby(path, body):
    for ip in ips:
        asked = urllib.request.Request(f"http://{ip}:8096{path}", method="POST", data=json.dumps(body).encode(), headers={"Content-Type": "application/json", "X-Emby-Authorization": 'Emby Client="probe", Device="probe", DeviceId="probe", Version="1"'})
        try:
            with urllib.request.urlopen(asked, timeout=20) as got: return got.status
        except urllib.error.HTTPError as why: return why.code
        except OSError: continue
    return 0
status = emby("/Users/AuthenticateByName", {"Username": "ana", "Pw": ""}); held("ana signs in on Emby", status == 200, str(status))
code, said, printed = run(["start", "jellyfin"], quiet=True); held("Jellyfin starts by its name", code == 0 and up("jellyfin"), told(said, printed))
run(["stop", "jellyfin"], quiet=True); must("bazarr stops", run(["stop", "bazarr"], quiet=True))
code, said, printed = run(["start", "sonarr"], quiet=True); held("sonarr starts by its name beside a stopped bazarr", code == 0, told(said, printed))
code, said, printed = run(["up", "library"], quiet=True); left = [n["narrowed"] for n in walk(said) if isinstance(n, dict) and n.get("narrowed")]
held("a start of library alone says what it leaves out", code == 0 and any("run lemonfiber up tv library." in one for one in left), f"{code} {left} {told(said, printed)}"); seen("what it leaves out", left)
print("FAILED:", bad); sys.exit(1 if bad else 0)
