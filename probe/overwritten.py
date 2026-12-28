"""Whether a seed asked while Jellyfin's start-up page answers writes over the administrator's password lemonfiber keeps."""
import hashlib, sys
sys.argv = ["stack.py", "none", "0"]
exec(open("probe/stack.py").read().split('if sys.argv[1] == "fresh":')[0])


def kept():
    """What lemonfiber keeps under every name that holds a password, as digests, current and previous."""
    held = {}
    for path in glob.glob(f"{ROOT}/config/**/secrets.json", recursive=True):
        for name, one in (json.loads(open(path).read()).get("held") or {}).items():
            if re.search("password", name, re.I) and isinstance(one, dict):
                held[name] = {k: hashlib.sha256(str(v).encode()).hexdigest()[:8] for k, v in one.items() if isinstance(v, str) and len(v) > 8}
    for path in glob.glob(f"{ROOT}/config/**/.env", recursive=True):
        for line in open(path):
            name, _, value = line.strip().partition("=")
            if "PASSWORD" in name and value:
                held[name] = hashlib.sha256(value.encode()).hexdigest()[:8]
    return held


BINARY = TEN
set_up(BINARY)
before = kept()
seen("what is kept", before)
seen("the owner signs in with it", bool(owner()[0]))
jellyfin = container("jellyfin-1")
shell("docker", "restart", "-t", "20", jellyfin)
for _ in range(60):
    said = inside("jellyfin-1", 8096, "/System/Info/Public")
    if said.endswith(" 200"):
        seen("the start-up page's own words at /System/Info/Public", said)
        break
    time.sleep(0.1)
answering()
for wait in (0.0, 0.3, 0.6, 0.9, 1.2, 1.5, 2.0, 2.5, 3.0):
    shell("docker", "restart", "-t", "20", jellyfin)
    time.sleep(wait)
    code, said, printed = run(BINARY, "seed")
    now = kept()
    seen(f"a seed {wait} s after the restart: exits with, the kept passwords moved", (code, now != before))
    if now != before:
        seen("what is kept now", now)
        answering()
        try:
            owner()
            seen("the owner still signs in with a kept password", True)
        except SystemExit as why:
            seen("the owner still signs in with a kept password", str(why))
        standing(BINARY, "after it, with Jellyfin up")
        code, said, printed = run(BINARY, "household")
        seen("the household after it", (code, told(said, printed)[:900]))
        code, said, printed = run(BINARY, "invite", "ana")
        seen("an invitation after it", (code, told(said, printed)[:900]))
        code, said, printed = run(BINARY, "credentials")
        seen("what the credentials say of it", (code, [{k: str(v)[:160] for k, v in n.items()} for n in walk(said) if isinstance(n, dict) and "password" in str(n.get("name", "")).lower()][:3]))
        code, said, printed = run(BINARY, "seed")
        seen("a seed after that, with Jellyfin up: exits with", (code, [(n.get("connection"), json.dumps(n["state"])[:300]) for n in walk(said) if isinstance(n, dict) and "connection" in n and isinstance(n.get("state"), dict) and n["state"].get("state") in ("failed", "skipped", "refused")][:8]))
        break
    answering()
finish()
