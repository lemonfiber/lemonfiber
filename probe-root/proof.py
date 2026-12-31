"""A setup, a start and what follows it, by whoever runs this, and what each came to."""
import hashlib, json, os, pathlib, re, subprocess, sys, time
BIN = os.environ["LEMONFIBER"]; ROOT = pathlib.Path("/work"); FAILED = []; LOCATION = ROOT / os.environ.get("LOCATION", "media")
DIRS = ["--config-dir", str(ROOT / "config"), "--data-dir", str(ROOT / "data")]
STACK = ROOT / "data/lemonfiber/stack"
def ran(*args, quiet=False):
    out = subprocess.run([BIN, "--json", *DIRS, *args], input="", capture_output=True, text=True)
    said = []
    for text in [out.stdout, *out.stdout.splitlines()]:
        try: said.append(json.loads(text))
        except ValueError: pass
    print(f"$ {BIN} {' '.join(args)} -> {out.returncode}", flush=True)
    if out.returncode and not quiet:
        print("\n".join(l for l in (out.stdout + out.stderr).splitlines() if '"kind":"pull"' not in l)[-3000:], flush=True)
    return out.returncode, said
def under(said, key):
    if isinstance(said, dict):
        for name, value in said.items():
            if name == key: yield value
            yield from under(value, key)
    elif isinstance(said, list):
        for one in said: yield from under(one, key)
def agreed(*args):
    code, said = ran(*args, quiet=True)
    offers = [o for k in ("offer", "agreement") for o in under(said, k) if isinstance(o, str)]
    if not offers: return ran(*args) if code else (code, said)
    asked = {o for o in under(said, "approval") if isinstance(o, str)}
    asked |= {o for many in under(said, "approvals") if isinstance(many, list) for o in many if isinstance(o, str)}
    return ran(*args, "--offer", offers[0], *[w for o in sorted(asked) for w in ("--approve", o)])
def held(name, true, seen=""):
    print(("PASS " if true else "FAIL ") + name + (f": {str(seen)[:700]}" if seen != "" else ""), flush=True)
    if not true: FAILED.append(name)
def plain(*args):
    out = subprocess.run([BIN, *DIRS, *args], input="", capture_output=True, text=True); return out.stdout + out.stderr
def docker(*args): return subprocess.run(["docker", *args], capture_output=True, text=True).stdout.strip()
def standing(when):
    time.sleep(25)
    rows = [l.split("\t") for l in docker("ps", "-a", "--format", "{{.Names}}\t{{.State}}\t{{.Status}}").splitlines()]
    down = [r for r in rows if r[1] != "running" or "unhealthy" in r[2]]
    held(f"{when}: every container runs", bool(rows) and not down, down or len(rows))
def outside():
    return {str(p): (p.lstat().st_uid, p.lstat().st_gid, p.lstat().st_mode, hashlib.sha256(p.read_bytes()).hexdigest() if p.is_file() else "")
            for p in [pathlib.Path("/srv/kept"), *sorted(pathlib.Path("/srv/kept").rglob("*"))]}
for made in ("config", "data", "tmp", "home"): (ROOT / made).mkdir(exist_ok=True)
os.environ["TMPDIR"] = str(ROOT / "tmp")
print("runs as", os.getuid(), subprocess.run([BIN, "--version"], capture_output=True, text=True).stdout.strip())
if not (ROOT / "config/lemonfiber/.env").exists():
    _, said = ran("setup", "--yes", "--protocols", "usenet", "--data-location", str(LOCATION), "--library", "docker",
                  "--vpn", "false", "--household", "false", "--autostart", "false", quiet=True)
    held("setup applied", "applied" in list(under(said, "outcome")))
    one = os.stat(LOCATION); held("the data location is whose it should be", BIN.endswith("before") or one.st_uid == (0 if LOCATION.name == "was-there" else 1000), (one.st_uid, one.st_gid))
code, said = agreed("up", "library")
if sys.argv[1] == "refused":
    held("the start is refused, naming why and what to do", code != 0 and "(userns-remap)" in json.dumps(said) and "daemon.json" in json.dumps(said), code)
    print(plain("up", "library")[-3000:]); print("FAILED: " + "; ".join(FAILED) if FAILED else "EVERY CHECK PASSED"); sys.exit(bool(FAILED))
held("up", code == 0, code)
standing("after up")
if sys.argv[1] in ("all", "after"):
    here = subprocess.run(["hostname", "-I"], capture_output=True, text=True).stdout.split()[0]
    code, _ = agreed("settings", "set", f"lan-host={here}"); held("an address is set", code == 0, code)
    code, _ = ran("seed"); said = plain("seed"); held("seed", code == 0, code); print("\n".join(l for l in said.splitlines() if not l.strip().startswith("✓"))[-4000:])
    print("doctor:", "\n".join(l for l in plain("doctor").splitlines() if re.search("Service access|write to the data|chown|configured yet", l)))
    code, _ = agreed("config", "set", "TZ", "Europe/Paris"); held("a setting is changed", code == 0, code)
    code, _ = agreed("restart", "library"); held("restart", code == 0, code); standing("after a restart")
    secret = [p for p in (STACK / "config").rglob("*") if p.name in ("lemonfiber.key", "upstream.json", "events.key", "request.key")]
    held("each secret file is its owner's alone, and no secret file is root's", bool(secret) and all(p.stat().st_mode & 0o077 == 0 and p.stat().st_uid != 0 for p in secret),
         [(str(p.relative_to(STACK)), p.stat().st_uid, oct(p.stat().st_mode)) for p in secret])
if sys.argv[1] == "all":
    kept = pathlib.Path("/srv/kept"); (kept / "data").mkdir(); (kept / "outside").write_text("theirs"); (kept / "data/deeper").write_text("theirs too")
    before = outside(); ran("down")
    link = STACK / "mounts/caddy/data"; aside = STACK / "mounts/caddy/aside"
    link.rename(aside); link.symlink_to(kept / "data")
    code, _ = agreed("up", "library"); held("a mounted directory that is a link refuses the start", code != 0, code)
    link.unlink(); aside.rename(link)
    adapter = STACK / "config/caddy-adapter"; key = adapter / "lemonfiber.key"; moved = key.read_bytes()
    os.chown(adapter, 0, 0); key.unlink(); key.symlink_to(kept / "outside")
    code, _ = agreed("up", "library"); held("a file lemonfiber made that is now a link refuses the start", code != 0, code)
    key.unlink(); key.write_bytes(moved); os.chmod(key, 0o600)
    held("nothing outside changed owner, mode or content", outside() == before, outside())
    code, _ = agreed("up", "library"); held("up again with the links gone", code == 0, code)
    held("what was root's again is given back", adapter.stat().st_uid == 1000 and key.stat().st_uid == 1000, (adapter.stat().st_uid, key.stat().st_uid))
    standing("after the links")
    uploads = STACK / "mounts/trackarr/uploads"; print("before Trackarr's start:", uploads, uploads.exists() and uploads.stat().st_uid)
    code, _ = agreed("up", "search"); held("up search", code == 0, code)
    code, _ = agreed("settings", "set", "trackarr:announce-url=http://localhost:6969/announce"); held("Trackarr is given its address", code == 0, code)
    code, _ = agreed("up", "search"); held("up search again", code == 0, code); standing("after up search")
    rows = [l for l in docker("ps", "-a", "--format", "{{.Names}} {{.Status}}").splitlines() if "trackarr" in l]
    held("Trackarr itself was started", any("lemonfiber-trackarr-1 Up" in l for l in rows), rows)
    held("Trackarr's uploads are its user's", uploads.exists() and uploads.stat().st_uid == 1000, uploads.exists() and uploads.stat().st_uid)
    wrote = subprocess.run(["docker", "exec", "lemonfiber-trackarr-1", "sh", "-c", "id -u; touch /app/public/uploads/probe && rm /app/public/uploads/probe && echo written"], capture_output=True, text=True)
    held("Trackarr writes in its uploads", "written" in wrote.stdout, wrote.stdout + wrote.stderr)
if sys.argv[1] == "kept":
    said = plain("doctor"); held("the doctor names the command for a data location that was there", f"chown -R 1000:1000 '{LOCATION}'" in said or f"chown -R 1000:1000 {LOCATION}" in said,
        "\n".join(l for l in said.splitlines() if re.search("Service access|write to the data|chown", l)))
    held("a data location that was there stays the operator's", LOCATION.stat().st_uid == 0, LOCATION.stat().st_uid)
    print("in it:", [(p.name, p.stat().st_uid) for p in LOCATION.rglob("*")][:20])
print("FAILED: " + "; ".join(FAILED) if FAILED else "EVERY CHECK PASSED"); sys.exit(bool(FAILED))
