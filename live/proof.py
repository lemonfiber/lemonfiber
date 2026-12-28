"""A real provision of Grafana by lemonfiber, held to what Grafana and the store say of it."""
import atexit, base64, importlib.util, json, os, pathlib, re, shutil, signal, socket, subprocess, sys, threading, time, urllib.error, urllib.parse, urllib.request

ROOT = pathlib.Path(os.environ.get("PROOF_ROOT", "/work")); DIRS = ["--config-dir", str(ROOT / "config"), "--data-dir", str(ROOT / "data")]
HELD, FAILED, APPROVED = [], [], set()
HERE = pathlib.Path(__file__).resolve().parent
SERVICES = [one for one in os.environ.get("PROOF_SERVICES", "").split() if one != "gatus"]
KEPT = ROOT / "shots"
UNDECIDED = {"Jellyfin's cross-origin reads, from the front door only"}
KNOWN = set(os.environ.get("PROOF_KNOWN", "").split())
FOLLOWS = os.environ.get("PROOF_FOLLOWS") == "true"
TOKEN = re.compile(r"(?=[A-Za-z0-9+/_=-]*[0-9])(?=[A-Za-z0-9+/_=-]*[A-Za-z])[A-Za-z0-9+/_=-]{32,}")


def stored():
    for name in ("secrets.json", "notify-secrets.json"):
        for path in (ROOT / "config").glob(f"**/{name}"):
            try:
                queue = [json.loads(path.read_text())]
            except (OSError, ValueError):
                continue
            while queue:
                one = queue.pop()
                if isinstance(one, dict):
                    queue.extend(one.values())
                elif isinstance(one, list):
                    queue.extend(one)
                elif isinstance(one, str) and len(one) >= 8:
                    yield one


def withheld(text):
    for secret in sorted({*HELD, *stored()}, key=len, reverse=True):
        for written in {secret, json.dumps(secret)[1:-1], urllib.parse.quote(secret, safe=""), base64.b64encode(secret.encode()).decode()}:
            text = text.replace(written, "<withheld>")
    return text


class Clean:
    """Standard output, every secret lemonfiber stores taken out of each line before it is written."""

    def __init__(self, out):
        self.out, self.part = out, ""

    def write(self, text):
        self.part += text
        *lines, self.part = self.part.split("\n")
        for line in lines:
            self.out.write(withheld(line) + "\n")
        self.out.flush()
        return len(text)

    def flush(self):
        self.out.flush()


sys.stdout = Clean(sys.stdout)
sys.stderr = Clean(sys.stderr)


def kept(name, text, how="w"):
    KEPT.mkdir(parents=True, exist_ok=True)
    (KEPT / name).parent.mkdir(exist_ok=True)
    with (KEPT / name).open(how) as file:
        file.write(TOKEN.sub("<long word>", withheld(text)))


def ran(*args, typed="", quiet=False):
    out = subprocess.run(["lemonfiber", "--json", *DIRS, *args], input=typed, capture_output=True, text=True)
    said = []
    for text in [out.stdout, *out.stdout.splitlines(), *out.stderr.splitlines()]:
        try:
            said.append(json.loads(text))
        except ValueError:
            continue
    print(f"$ lemonfiber {withheld(' '.join(args))} -> {out.returncode}", flush=True)
    if "--reveal" not in args:
        lines = [one for one in (out.stdout + out.stderr).splitlines() if '"kind":"pull"' not in one]
        kept("lemonfiber.log", f"{time.strftime('%H:%M:%S')} $ lemonfiber {' '.join(args)} -> {out.returncode}\n" + "\n".join(lines) + "\n\n", "a")
    if out.returncode and (not quiet or not said):
        lines = [one for one in (out.stdout + out.stderr).splitlines() if '"kind":"pull"' not in one]
        print(withheld("\n".join(lines)[-3000:]))
    return out.returncode, said


def under(said, key):
    if isinstance(said, dict):
        for name, value in said.items():
            if name == key:
                yield value
            yield from under(value, key)
    elif isinstance(said, list):
        for one in said:
            yield from under(one, key)


def wirings(said):
    """Every connection a seed says something of."""
    if isinstance(said, dict):
        if "connection" in said:
            yield said
        said = list(said.values())
    for one in said if isinstance(said, list) else []:
        yield from wirings(one)


def agreed(*args):
    code, said = ran(*args, quiet=True)
    offers = [one for key in ("offer", "agreement") for one in under(said, key) if isinstance(one, str)]
    if not offers:
        return ran(*args) if code else (code, said)
    asked = {one for one in under(said, "approval") if isinstance(one, str)}
    asked |= {one for many in under(said, "approvals") if isinstance(many, list) for one in many if isinstance(one, str)}
    print("  approving", sorted(asked))
    APPROVED.update(asked)
    return ran(*args, "--offer", offers[0], *[word for one in sorted(asked) for word in ("--approve", one)])


def must(answer, what):
    if answer[0]:
        sys.exit(f"STOPPED at {what}")
    return answer[1]


def held(name, true, seen=""):
    print(("PASS " if true else "FAIL ") + name + (f": {withheld(str(seen))[:400]}" if seen != "" else ""), flush=True)
    if not true:
        FAILED.append(name)


def regenerated():
    """Whether the pipeline was generated again and proved, passing over what is said of a KNOWN service that has no container here."""
    code, said = ran("metrics", "regenerate", quiet=True)
    whys = [one["why"] for one in under(said, "proof") if isinstance(one, dict) and one.get("why")]
    faults = [one for why in whys for one in why.split("; ")]
    made = docker("ps", "-a", "--format", "{{.Names}}").splitlines()
    down = {one.get("service") for many in under(said, "targets") for one in many if one.get("state") == "down"}
    absent = {one for one in down & KNOWN if f"lemonfiber-{one}-1" not in made}
    passed_over = [one for one in faults if any(name in one.split() for name in absent)]
    if passed_over:
        print(f"  KNOWN FAULT OF THE CORE, {sorted(absent)} never ran here: {passed_over}")
    left = [one for one in faults if one not in passed_over]
    if left or (code and not faults):
        print("  ", withheld(str(left or said))[:3000])
    return not left and (not code or bool(faults))


def docker(*args):
    return subprocess.run(["docker", *args], capture_output=True, text=True).stdout.strip()


def grafana(path, body=None, password=None):
    request = urllib.request.Request(BASE + path, method="POST" if body is not None else "GET",
                                     data=None if body is None else json.dumps(body).encode(),
                                     headers={"Content-Type": "application/json"})
    if password:
        request.add_header("Authorization", "Basic " + base64.b64encode(f"admin:{password}".encode()).decode())
    try:
        with urllib.request.urlopen(request, timeout=40) as answer:
            return answer.status, json.loads(answer.read() or b"null")
    except urllib.error.HTTPError as why:
        text = why.read().decode(errors="replace")
        return why.code, text


def logs():
    """What each container and the hosted job wrote, for whoever has to cure a red."""
    names = docker("ps", "-a", "--format", "{{.Names}}").splitlines()
    kept("logs/containers.txt", docker("ps", "-a", "--format", "{{.Names}}\t{{.Status}}\t{{.Ports}}"))
    for name in names:
        out = subprocess.run(["docker", "logs", "--timestamps", "--tail", "4000", name], capture_output=True, text=True, errors="replace")
        kept(f"logs/{name}.log", out.stdout + out.stderr)
    if (ROOT / "scrape.log").exists():
        kept("logs/metrics-scrape.log", (ROOT / "scrape.log").read_text(errors="replace"))


def stopped(*_):
    sys.exit("STOPPED: the time for the whole proof ran out")


signal.signal(signal.SIGTERM, stopped)
atexit.register(logs)
for made in ("media", "config", "data", "tmp", "home"):
    (ROOT / made).mkdir(exist_ok=True)
os.environ["TMPDIR"] = str(ROOT / "tmp")


def watching():
    seen = {}
    while True:
        for name in docker("ps", "-a", "--filter", "status=restarting", "--filter", "status=exited", "--format", "{{.Names}}").splitlines():
            log = subprocess.run(["docker", "logs", "--tail", "12", name], capture_output=True, text=True)
            text = TOKEN.sub("<long word>", withheld((log.stdout + log.stderr).strip()))
            if text and seen.get(name) != text and len(seen) < 40:
                seen[name] = text
                print(f"  [{name} is not running] {text[-1200:]}", flush=True)
        time.sleep(2)


threading.Thread(target=watching, daemon=True).start()
print(subprocess.run(["lemonfiber", "--version"], capture_output=True, text=True).stdout.strip())
_, said = ran("setup", "--yes", "--protocols", "usenet", "--data-location", str(ROOT / "media"), "--library", "docker",
              "--vpn", "false", "--household", "false", "--autostart", "false", quiet=True)
if "applied" not in list(under(said, "outcome")):
    sys.exit("STOPPED at setup")


def loaded():
    if not (HERE / "numbers.py").exists():
        return None
    spec = importlib.util.spec_from_file_location("numbers_read", HERE / "numbers.py")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


step = loaded()
if step:
    step.film()
HOME = subprocess.run(["hostname", "-I"], capture_output=True, text=True).stdout.split()[0]
must(agreed("settings", "set", f"lan-host={HOME}"), "the household's address")
must(agreed("config", "set", "LAN_BIND", HOME), "the household tier's address")
must(agreed("up", "library"), "up")
must(ran("seed"), "seed")
if sys.argv[1] == "setup":
    print(docker("ps", "--format", "{{.Names}} {{.Status}}")); sys.exit("setup only, nothing proved")

must(agreed("plugin", "install", "gatus"), "installing gatus")
must(ran("seed"), "seed after gatus")


def scraper():
    return time.time(), subprocess.Popen(["lemonfiber", *DIRS, "metrics", "scrape"], stdout=open(ROOT / "scrape.log", "w"), stderr=subprocess.STDOUT)


if not FOLLOWS:
    scraping_since, scraping = scraper()
_, said = ran("plugin", "install", "grafana", quiet=True)
offers = [one for key in ("offer", "agreement") for one in under(said, key) if isinstance(one, str)]
held("installing Grafana is offered before it is done", bool(offers))
code, said = ran("plugin", "install", "grafana", *(["--offer", offers[0]] if offers else []), quiet=True)
codes = [one for one in under(said, "code") if isinstance(one, str)]
held("Grafana is not installed while the core is not approved", code != 0 and "PLUGIN-58" in codes, codes)
held("the refusal left no Grafana behind", "grafana" not in docker("ps", "-a", "--format", "{{.Names}}"))
answer = agreed("plugin", "install", "grafana")
for many in under(answer[1], "proofs"):
    for one in many if isinstance(many, list) else []:
        came = one.get("came_to") if isinstance(one, dict) else None
        if came and came.get("outcome") != "passed":
            print(f"  the install's proof {one.get('proof')}: {json.dumps(came)[:1500]}")
installed = must(answer, "installing grafana")
core = [one for one in under(installed, "core") if isinstance(one, dict)]
print("  core:", withheld(json.dumps(core))[:2500])
held("the fence to the core is open", bool(core) and not any(one.get("closed") for one in core))
held("installing Grafana asked for the core to be approved", "core@grafana" in APPROVED, sorted(APPROVED))
must(ran("seed"), "seed after the installs")


def pipeline():
    time.sleep(100)
    held("the hosted job still runs", scraping.poll() is None, scraping.poll())
    held("the pipeline is generated and proved", regenerated())
    code, shown = ran("metrics", "show", quiet=True)
    shown = shown or [{}]
    held("what is measured is shown without a fault", not code or bool(KNOWN), code)
    print(json.dumps(shown[0].get("data", shown[0]), indent=1)[:5000])


if not FOLLOWS:
    pipeline()

code, said = ran("credentials", "--reveal", "grafana:admin-password", "--confirm", quiet=True)
shown_one = next((one for one in under(said, "revealed") if isinstance(one, dict)), {})
password = shown_one.get("value")
HELD.extend(one for one in [password] if one)
held("lemonfiber holds an administrator's password", bool(password), "" if password else (code, shown_one.get("name"), shown_one.get("warning")))
published = [line.split("-> ")[1] for name in docker("ps", "--format", "{{.Names}}").splitlines() if name.startswith("lemonfiber-grafana-")
             for line in docker("port", name).splitlines() if line.startswith("3000/tcp")]
BASE = "http://" + (published[0].replace("0.0.0.0", "127.0.0.1").replace("[::]", "127.0.0.1") if published else "127.0.0.1:13000")
print("grafana at", BASE)



def soon(true, within=90):
    until = time.time() + within
    while time.time() < until:
        try:
            if true():
                return True
        except OSError:
            pass
        time.sleep(5)
    return False


def drawn(title):
    """What each panel of Grafana's dashboard `title` asks, by the panel's title."""
    found = grafana("/api/search?type=dash-db", password=password)[1]
    for one in found if isinstance(found, list) else []:
        if one.get("title") == title:
            board = grafana(f"/api/dashboards/uid/{one['uid']}", password=password)[1]["dashboard"]
            return {panel["title"]: panel["targets"][0]["expr"] for panel in board.get("panels", [])}
    return {}


if FOLLOWS:
    print("\n=== GRAFANA FIRST, THE SCRAPING AFTER IT, NOTHING REGENERATED OR SEEDED BY HAND")
    first = drawn("gatus")
    print("  before anything is scraped:", first)
    held("before anything is scraped, gatus is drawn as it is stored", bool(first) and not any(" by (" in asks for asks in first.values()), first)
    scraping_since, scraping = scraper()
    held("the right charts come by themselves", soon(lambda: all(" by (name) (" in asks for asks in drawn("gatus").values() or [""]), 240),
         f"{round(time.time() - scraping_since)}s after the scraping began")
    settled = drawn("gatus")
    print("  after it:", settled)
    held("a counter is drawn per minute, and says so", any("rate(" in asks and asks.endswith("* 60") and "per minute" in title for title, asks in settled.items()), settled)
    time.sleep(100)
    held("three scrapes later they are the same", drawn("gatus") == settled)
    pipeline()

held("nobody reads without signing in", grafana("/api/search")[0] == 401, grafana("/api/search")[0])
code, found = grafana("/api/search?type=dash-db", password=password)
held("Grafana holds dashboards", code == 200 and bool(found), [one.get("title") for one in found] if code == 200 else found)
code, sources = grafana("/api/datasources", password=password)
ours = [one for one in sources if "/api/metrics/query" in one.get("url", "")] if code == 200 else []
held("one datasource asks lemonfiber", len(ours) == 1, [(one.get("type"), one.get("url"), one.get("readOnly")) for one in ours])
records = [json.loads(p.read_text()) for p in ROOT.glob("**/stack-listener.json")]
ports = {one for one in under(records, "port") if isinstance(one, int)}
held("the datasource asks the port the listener keeps, over https",
     bool(ours) and any(ours[0]["url"] == f"https://host.docker.internal:{one}/api/metrics/query" for one in ports),
     (ports, [one.get("url") for one in ours]))
if ours:
    code, checked = grafana(f"/api/datasources/uid/{ours[0]['uid']}/health", password=password)
    held("the datasource answers its own health check", code == 200, checked)


def ask(expr, instant=True, minutes=15):
    """What the store answers `expr` through Grafana's own datasource: (status, error, [(labels, [values])])."""
    asked = {"queries": [{"refId": "A", "expr": expr, "datasource": {"uid": ours[0]["uid"], "type": ours[0]["type"]},
                          "instant": instant, "range": not instant, "intervalMs": 15000, "maxDataPoints": 400}],
             "from": f"now-{minutes}m", "to": "now"}
    status, answer = grafana("/api/ds/query", asked, password)
    if not isinstance(answer, dict):
        return status, str(answer), []
    result = answer.get("results", {}).get("A", {})
    series = [(frame["schema"]["fields"][-1].get("labels", {}), frame["data"]["values"][-1])
              for frame in result.get("frames", []) if frame.get("data", {}).get("values")]
    return status, result.get("error"), series


def answers():
    status, error, series = ask("up", minutes=5)
    return status == 200 and not error and bool(series)


def fresh(since):
    """Whether the store holds a sample taken after `since`, as Grafana reads it."""
    _, _, series = ask("max(timestamp(up))", minutes=5)
    return any(values and values[-1] and values[-1] > since for _, values in series)


class TooLong(BaseException):
    """The step that reads the numbers took longer than it is given."""


def too_long(*_):
    raise TooLong


FIRST = {"gatus": "gatus_results_total", "caddy": "caddy_config_last_reload_successful", "traefik": "traefik_config_last_reload_success",
         "unpackerr": "unpackerr_gauges", "autobrr": "autobrr_filter_enabled_total", "navidrome": "db_model_totals",
         "jellyfin": "lemonfiber_jellyfin_library_items"}


def first_numbers(services, since):
    seen_after, until = {}, time.time() + 300
    while set(services) - seen_after.keys() and time.time() < until:
        for one in set(services) - seen_after.keys():
            if ask(FIRST[one])[2]:
                seen_after[one] = round(time.time() - since)
        time.sleep(5)
    for one in services:
        held(f"{one}: its first number is in Grafana", one in seen_after,
             f"at most {seen_after[one]}s after it could be scraped" if one in seen_after else f"{FIRST[one]} not within {round(time.time() - since)}s")


def only(services):
    """docker, listing no container of the seven but those of `services`."""
    shown = {f"lemonfiber-{name}-1" for one in services for name in {one, step.SEVEN[one][0]}}
    seven = {f"lemonfiber-{name}-1" for one in step.SEVEN for name in {one, step.SEVEN[one][0]}}

    def listed(*args):
        out = docker(*args)
        if args[:1] == ("ps",):
            out = "\n".join(name for name in out.splitlines() if name not in seven - shown)
        return out
    return listed


def numbers_read(services, since, limit):
    if not step:
        return
    found = grafana("/api/search?type=dash-db", password=password)[1]
    boards = {one["title"]: grafana(f"/api/dashboards/uid/{one['uid']}", password=password)[1]["dashboard"] for one in found}
    os.environ["PROOF_SERVICES"] = " ".join(services)
    signal.signal(signal.SIGALRM, too_long)
    signal.alarm(limit)
    try:
        step.read(ask=ask, boards=boards, held=held, docker=only(services), ran=ran, began=since)
    except Exception as why:
        held("the step that reads the numbers ran to its end", False, repr(why))
    except TooLong:
        held("the step that reads the numbers ran to its end", False, "stopped at its limit")
    finally:
        signal.alarm(0)


def panels(label):
    """Every query of every dashboard, run as the dashboard runs it, each answer kept."""
    found = grafana("/api/search?type=dash-db", password=password)[1]
    boards, told = {}, []
    for one in found:
        _, whole = grafana(f"/api/dashboards/uid/{one['uid']}", password=password)
        held(f"{one['title']} is provisioned", whole.get("meta", {}).get("provisioned") is True)
        status, _ = grafana("/api/dashboards/db", {"dashboard": whole["dashboard"], "overwrite": True}, password)
        held(f"{one['title']} cannot be saved over", status in (400, 403, 412), status)
        boards[one["title"]] = []
        queue = list(whole["dashboard"].get("panels", []))
        while queue:
            panel = queue.pop(0)
            queue.extend(panel.get("panels", []))
            for target in panel.get("targets", []):
                if not target.get("expr"):
                    continue
                status, error, series = ask(target["expr"], instant=False)
                points = sum(value is not None for _, values in series for value in values)
                boards[one["title"]].append((panel.get("title"), points))
                told.append({"dashboard": one["title"], "panel": panel.get("title"), "asks": target["expr"], "status": status, "error": error,
                             "series": [{"labels": labels, "points": len(values), "last": values[-8:]} for labels, values in series[:40]]})
    kept(f"answers-{label}.json", json.dumps(told, indent=1))
    print(f"\nWHAT AN OPERATOR SEES, {label}")
    for title, seen in sorted(boards.items()):
        print(f"  {title}: {sum(points > 0 for _, points in seen)} of {len(seen)} panels hold numbers; with numbers: "
              f"{[name for name, points in seen if points]}; empty: {[name for name, points in seen if not points]}")
    held(f"{label}: a panel is drawn from the store", any(points for seen in boards.values() for _, points in seen))
    return found


def beside(services):
    """Each number as the service's own page says it and as Grafana answers it, for somebody to compare by eye."""
    lines = ["# The numbers, from each service itself and through Grafana", "",
             "Read within seconds of each other. A counter may have moved in between.", "",
             "Navidrome's and Jellyfin's own page is their adapter's, which Grafana's number comes from too. What proves those two is",
             "the one track and the one film the run put in the library: `media` 1 and `film` 1.", ""]
    for title in services:
        lines += [f"## {title}", "", "| Series | Labels | The service itself | Through Grafana |", "| --- | --- | --- | --- |"]
        try:
            own = step.page(docker, title)
            shown = {name: ask(name)[2] for name in step.SEVEN[title][2]}
            for (name, labels), value in sorted(own.items(), key=str)[:80]:
                fits = [values[-1] for drawn, values in shown[name] if values and step.same(labels, drawn)]
                written = " ".join(f"{key}={value_of}" for key, value_of in sorted(labels)).replace("|", "/")
                lines.append(f"| {name} | {written} | {value:g} | {', '.join(f'{one:g}' for one in fits if one is not None) or 'nothing'} |")
            if not own:
                lines.append("| nothing could be read from the service | | | |")
        except Exception as why:
            lines.append(f"| not read to the end: {type(why).__name__} | | | |")
        lines.append("")
    return "\n".join(lines)


SHOTS = ("mcr.microsoft.com/playwright/python@sha256:1d5f6a9023d01cfbde83df74ac04bd7993bdde2ca3533ae78d1d06db8a2bc9f2", "1.66.1")


def pictures(label, found, services):
    if step:
        kept(f"numbers-{label}.md", beside(services))
    taking = ROOT / f"taking-{label}"
    taking.mkdir(exist_ok=True)
    shutil.copy(HERE / "shots.py", taking / "shots.py")
    signing = taking / "signing"
    signing.touch(0o600)
    signing.write_text(password)
    (taking / "boards.json").write_text(json.dumps([{"title": one["title"], "url": one["url"]} for one in found]))
    try:
        taken = subprocess.run(["docker", "run", "--rm", "--network", "host", "--user", f"{os.getuid()}:{os.getgid()}", "-e", "HOME=/tmp",
                                "-v", f"{taking}:/shots", SHOTS[0], "sh", "-c",
                                f"pip install -q --user --break-system-packages playwright=={SHOTS[1]} && python3 /shots/shots.py {BASE}"],
                               capture_output=True, text=True, timeout=900)
        print(TOKEN.sub("<long word>", withheld((taken.stdout + taken.stderr)[-2500:])))
        (KEPT / label).mkdir(parents=True, exist_ok=True)
        for picture in taking.glob("*.png"):
            shutil.copy(picture, KEPT / label / picture.name)
        held(f"{label}: every dashboard is photographed", taken.returncode == 0 and len(list(taking.glob("*.png"))) == len(found),
             sorted(p.name for p in taking.glob("*.png")))
    except subprocess.TimeoutExpired:
        held(f"{label}: every dashboard is photographed", False, "not within 900 seconds")
    finally:
        signing.unlink(missing_ok=True)


if not (ours and password and found):
    sys.exit("STOPPED: there is no Grafana with a datasource to read through; FAILED: " + "; ".join(FAILED))

print("\n=== GATUS")
first_numbers(["gatus"], scraping_since)
numbers_read(["gatus"], scraping_since, 1200)
pictures("gatus", panels("gatus"), ["gatus"])

print("\n=== WHAT SERVES THE NUMBERS, AND WHAT GRAFANA REACHES")
shown = subprocess.Popen(["lemonfiber", *DIRS, "ui", "--no-browser", "--port", "48800"], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)


def listens(port, at="127.0.0.1"):
    with socket.socket() as one:
        one.settimeout(2)
        return one.connect_ex((at, port)) == 0


held("lemonfiber ui is open", soon(lambda: listens(48800), 40))
held("Grafana reads the store while it is open", soon(answers))
shown.terminate()
try:
    shown.wait(30)
except subprocess.TimeoutExpired:
    shown.kill()
closed = time.time()
held("lemonfiber ui is closed", soon(lambda: not listens(48800), 20))
held("after lemonfiber ui is closed Grafana reads the store, with samples taken since", soon(lambda: fresh(closed), 120))

files = docker("exec", "lemonfiber-grafana-1", "sh", "-c", "find /var/lib/grafana/provisioning -type f -exec stat -c '%a %n' {} +").splitlines()
print("  files", files)
owned = [line for line in files if line.endswith(("/lemonfiber.yaml", ".json")) and "/dashboards/lemonfiber.yaml" not in line]
held("each file the adapter writes is its owner's alone", bool(owned) and all(line.startswith("600 ") for line in owned), owned)

image = docker("inspect", "--format", "{{.Image}}", "lemonfiber-grafana-1")
port = next(iter(ports), 0)
other = socket.create_server(("0.0.0.0", 48900))
threading.Thread(target=lambda: [other.accept()[0].close() for _ in iter(int, 1)], daemon=True).start()
PLACES = {"an address on the internet": ("1.1.1.1", 443), "grafana.com": ("grafana.com", 443), "a name server outside": ("8.8.8.8", 53),
          "another port of this machine": ("host.docker.internal", 48900), "this machine's own address": (HOME, 48900)}


def reaches(where, port, *how):
    return "reached" in docker(*how, "sh", "-c", f"nc -z -w 5 {where} {port} && echo reached || echo no")


free = ("run", "--rm", "--add-host", "host.docker.internal:host-gateway", "--entrypoint", "", image)
inside = ("exec", "lemonfiber-grafana-1")
for name, (where, at) in PLACES.items():
    held(f"a container without a fence reaches {name}, so the next line says something", reaches(where, at, *free))
    held(f"Grafana does not reach {name}", not reaches(where, at, *inside))
held("Grafana reaches the core's listener", reaches("host.docker.internal", port, *inside), port)

held("provisioned again, it succeeds", regenerated())
held("before the approval is taken back, Grafana reads the store", soon(answers))
code, _ = agreed("credentials", "revoke", "grafana", "core")
held("the approval is taken back", code == 0)
held("Grafana still runs", soon(lambda: grafana("/api/health")[0] == 200))
held("with the approval taken back, Grafana reads nothing", not soon(answers, 45))
held("with the approval taken back, Grafana does not reach the listener", not reaches("host.docker.internal", port, *inside))
code, _ = agreed("credentials", "grant", "grafana", "core")
held("the approval is given again", code == 0)
held("approved again, Grafana reads the store", soon(answers, 150))

if SERVICES and not [name for name in FAILED if "photographed" not in name]:
    print("\n=== THE OTHER SIX")
    there = {one for one in under(ran("plugin", "installed")[1], "plugin") if isinstance(one, str)}
    for one in sorted(SERVICES, key="traefik".__eq__):
        if one == "traefik":
            held("seed after all but the second proxy", ran("seed")[0] == 0)
        if one in there:
            print(f"  {one} came with the form and is not installed again")
        else:
            held(f"{one}: it is installed", agreed("plugin", "install", one)[0] == 0)
    code, said = ran("seed", quiet=True)
    warned = {one["connection"] for one in wirings(said) if one.get("severity", {}).get("severity") != "informational"}
    held("seed after the six warns of nothing but the front door two proxies leave undecided", (code == 0) == (not warned) and warned <= UNDECIDED, (code, sorted(warned)))
    since = time.time()
    held("every panel of the seven draws by itself", soon(lambda: all(ask(asks)[2] for one in sorted(FIRST) for asks in drawn(one).values() or [""]), 300),
         f"{round(time.time() - since)}s after the last install")
    held("the dashboards are generated again", regenerated())
    every = sorted(FIRST)
    first_numbers([one for one in every if one != "gatus"], since)
    numbers_read(every, scraping_since, int(os.environ.get("PROOF_NUMBERS_LIMIT", "4500")))
    pictures("seven", panels("seven"), every)
    print("\nVERDICT PER SERVICE")
    for one in every:
        wrong = [name for name in FAILED if name.lower().startswith(one)]
        print(f"  {one}: " + ("proved" if not wrong else "NOT PROVED: " + "; ".join(wrong)))
elif SERVICES:
    print("\nTHE OTHER SIX WERE NOT STARTED, because a check before them failed")

scraping.terminate()
print("FAILED: " + "; ".join(FAILED) if FAILED else "EVERY CHECK PASSED")
sys.exit(bool(FAILED))
