exec(open("probe/fresh.py").read().split("for round_ in range")[0])
def emby(path, token=None, method="GET", body=None, device="probe"):
    headers = {"Content-Type": "application/json", "X-Emby-Authorization": f'Emby Client="probe", Device="{device}", DeviceId="{device}", Version="1"', **({"X-Emby-Token": token} if token else {})}
    asked = urllib.request.Request(AT + path, method=method, headers=headers, data=json.dumps(body).encode() if body is not None else None)
    try:
        with urllib.request.urlopen(asked, timeout=20) as got: status, text = got.status, got.read().decode()
    except urllib.error.HTTPError as why: status, text = why.code, why.read().decode()
    except OSError as why: return 0, str(why)
    try: return status, json.loads(text)
    except ValueError: return status, text[:200]
(ROOT / "media").mkdir(parents=True, exist_ok=True)
run(["setup", "--yes", "--protocols", "usenet", "--data-location", str(ROOT / "media"), "--library", "docker", "--vpn", "false", "--household", "true", "--autostart", "false"], quiet=True)
must("the household's address is set", agreed(["settings", "set", f"lan-host={gateway}"])); run(["config", "set", "LAN_BIND", gateway], quiet=True)
must("the library is up", agreed(["up", "library"]))
code, said, printed = run(["seed"], quiet=True); seen("EMBY the seed on Jellyfin first exits with", code)
must("Emby is installed", agreed(["plugin", "install", "emby"]))
def chosen(capability):
    done = agreed(["wiring", "fill", capability, "emby-adapter", "--reason", "This house watches on Emby"]); seen(f"EMBY chosen for {capability}", [str(part)[:600] for part in done] if isinstance(done, tuple) else str(done)[:600])
for capability in ("media.serve", "identity.source"): chosen(capability)
code, said, printed = run(["up", "library"], quiet=True); seen("EMBY the library up again exits with", (code, told(said, printed)))
if code:
    code, said, printed = agreed(["up", "library"]); seen("EMBY the same with its offer agreed to exits with", (code, told(said, printed) if code else ""))
time.sleep(20)
_, said, _ = run(["wiring"], quiet=True)
for n in walk(said):
    if isinstance(n, dict) and n.get("by") and re.search("identity.source|media.serve|invite.decline", json.dumps(n)): seen("EMBY wired", json.dumps(n)[:330])
code, said, printed = run(["seed"], quiet=True); seen("EMBY the seed exits with", code)
def amiss(said): return [json.dumps(n)[:700] for n in walk(said) if isinstance(n, dict) and "connection" in n and ((n.get("state") or {}).get("state") not in ("wired", "already", "unmatched", "restarted") or (n.get("severity") or {}).get("severity") != "informational")]
for one in amiss(said): seen("EMBY the seed, a line that is not in order", one)
if code and not amiss(said): seen("EMBY the seed gave no such line; its end", told(said, printed))
code, said, printed = run(["seed"], quiet=True); seen("EMBY a second seed exits with", code)
for one in amiss(said): seen("EMBY the second seed, a line that is not in order", one)
for n in walk(said):
    if isinstance(n, dict) and "connection" in n and re.search("decline|emby", json.dumps(n), re.I): seen("EMBY the seed says", json.dumps(n)[:420])
print(shell("docker", "ps", "--format", "{{.Names}} {{.Status}}"))
name = named("decline-1"); seen("EMBY the decline service runs", name)
if name:
    seen("EMBY its environment names", [v for v in json.loads(shell("docker", "inspect", name, "--format", "{{json .Config.Env}}")) if "DECLINE" in v or "JELLYFIN" in v])
    seen("EMBY its health, with the key it holds", http(f"http://{gateway}:5056/health")); fence = named("decline-fence-1") or name
    seen("EMBY its networks", shell("docker", "inspect", fence, "--format", "{{range $k,$v := .NetworkSettings.Networks}}{{$k}} {{end}}"))
    seen("EMBY what the name it is built to ask resolves to, from its own network", shell("docker", "run", "--rm", "--network", f"container:{name}", "curlimages/curl:8.11.1", "-sk", "--max-time", "6", "-o", "/dev/null", "-w", "%{http_code} from %{remote_ip} %{errormsg}", "https://jellyfin:8920/System/Info/Public")[-160:])
code, said, printed = run(["invite", "ana"], quiet=True); seen("EMBY the invitation exits with", (code, told(said, printed) if code else ""))
made = next((n for n in walk(said) if isinstance(n, dict) and "decline" in n and "address" in n), {})
seen("EMBY the invitation carries", {k: (bool(made.get(k)) if k in ("decline", "join") else made.get(k)) for k in ("address", "decline", "join", "unjoinable", "standing")})
AT = next((f"http://{ip}:8096" for ip in shell("docker", "inspect", named("emby-1"), "--format", "{{range .NetworkSettings.Networks}}{{.IPAddress}} {{end}}").split()), None)
seen("EMBY the name with no password signs in", emby("/Users/AuthenticateByName", None, "POST", {"Username": "ana", "Pw": ""})[0])
if made.get("decline"):
    page = shell("curl", "-s", "--max-time", "10", made["decline"]); seen("EMBY the page", re.sub(r"<[^>]+>|\s+", " ", page.split("<main>")[-1])[:300])
    page = shell("curl", "-s", "--max-time", "20", "-X", "POST", made["decline"]); seen("EMBY after declining", re.sub(r"<[^>]+>|\s+", " ", page.split("<main>")[-1])[:300])
    seen("EMBY the name with no password after that", emby("/Users/AuthenticateByName", None, "POST", {"Username": "ana", "Pw": ""}, "again")[0])
if name: print("decline says:", shell("docker", "logs", "--tail", "30", name)[-2500:])
_, said, _ = run(["household"], quiet=True); seen("EMBY how lemonfiber lists them", [{k: n.get(k) for k in ("name", "standing", "claimed")} for n in walk(said) if isinstance(n, dict) and n.get("name") == "ana"])
code, said, _ = run(["doctor"], quiet=True)
for n in walk(said):
    if isinstance(n, dict) and "declin" in json.dumps(n).lower() and ("check" in n or "id" in n) and len(json.dumps(n)) < 900: seen("EMBY the doctor says", json.dumps(n)[:500])
code, said, printed = agreed(["remove", "ana"]); seen("EMBY taking ana back by hand exits with", (code, told(said, printed) if code else ""))
seen("EMBY the name with no password after that", emby("/Users/AuthenticateByName", None, "POST", {"Username": "ana", "Pw": ""}, "third")[0])
print("FAILED:", bad); sys.exit(1 if bad else 0)
