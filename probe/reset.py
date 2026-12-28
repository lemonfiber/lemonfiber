exec(open("probe/fresh.py").read().split("for round_ in range")[0])
import http.cookiejar as jars
SEERR, BASE = f"http://{gateway}:5055", "https://127.0.0.1:8765"
class Browser:
    def __init__(self): self.open = urllib.request.build_opener(urllib.request.HTTPCookieProcessor(jars.CookieJar()))
    def ask(self, path, method="GET", body=None):
        asked = urllib.request.Request(SEERR + path, method=method, data=None if body is None else json.dumps(body).encode(), headers={"Content-Type": "application/json"})
        try:
            with self.open.open(asked, timeout=30) as got: return got.status, json.loads(got.read() or b"null")
        except urllib.error.HTTPError as why: return why.code, why.read().decode()[:200]
        except OSError as why: return 0, str(why)
    def who(self): status, said = self.ask("/api/v1/auth/me"); return status, (said.get("displayName") if isinstance(said, dict) else None)
fresh(); print("seed", run(["seed"], quiet=True)[0]); at = answering(); closed(console(OLD)); ui = console()
def lemon(name, word):
    said = http(BASE + "/api/session", "POST", {"name": name, "password": word})
    return next((n["token"] for n in walk(said[1]) if isinstance(n, dict) and isinstance(n.get("token"), str)), None)
def let_in(token):
    try: return urllib.request.urlopen(urllib.request.Request(BASE + "/api/playing", headers={"X-Lemonfiber-Token": token or ""}), timeout=30, context=BARE).status
    except urllib.error.HTTPError as why: return why.code
def everywhere(who): return {"Jellyfin": http(at + "/Users/Me", token=who["phone"])[0], "Seerr": who["browser"].who(), "lemonfiber": let_in(who["lemon"])}
def person(name):
    member(at, name); browser = Browser(); seen(f"{name} signs in at Seerr", browser.ask("/api/v1/auth/jellyfin", "POST", {"username": name, "password": WORDS[name]})[0])
    return {"phone": signed(at, name, WORDS[name])[1], "browser": browser, "lemon": lemon(name, WORDS[name])}
stays, gone = person("stays"), person("removed")
seen("RESET before anything", everywhere(stays))
must("the reset is given", run(["reissue", "stays"], quiet=True))
seen("RESET right after the reissue", everywhere(stays)); time.sleep(75); seen("RESET a minute later", everywhere(stays))
name = named("seerr-1")
print(shell("docker", "exec", name, "sh", "-c", "find /app -maxdepth 2 -name '*api*.yml' | head; grep -hnE 'session|logout' $(find /app -maxdepth 2 -name '*api*.yml') | head -40; grep -rnE 'Session\\)' /app/dist --include=*.js | cut -c1-200 | head -20; grep -nE 'maxAge|session\\(' /app/dist/index.js | cut -c1-200 | head")[:6000])
shell("docker", "restart", name); time.sleep(45); seen("RESET the same after Seerr restarts", everywhere(stays))
must("the other is removed", agreed(["remove", "removed"])); seen("REMOVED right after", everywhere(gone))
closed(ui); cleared(); print("FAILED:", bad); sys.exit(1 if bad else 0)
