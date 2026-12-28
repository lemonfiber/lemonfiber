"""What the proof needs, checked before it starts: every missing thing is named, and any of them stops the job."""
import json, os, re, shutil, socket, subprocess, sys, urllib.request

CATALOGUE = "https://raw.githubusercontent.com/lemonfiber/lemonfiber-plugins/{}/bundle/plugins/{}/plugin.toml"
missing = []


def need(what, there, seen=""):
    print(("there    " if there else "MISSING  ") + what + (f": {seen}" if seen != "" else ""), flush=True)
    if not there:
        missing.append(what)


def said(*args, within=20):
    try:
        out = subprocess.run(args, capture_output=True, text=True, timeout=within)
    except (OSError, subprocess.TimeoutExpired) as why:
        return 1, repr(why)
    return out.returncode, (out.stdout + out.stderr).strip()


settings = json.load(open("run.json"))


def built_from():
    """The commit and bundle the program of the run asked for was built from, as that run says it."""
    run = f"repos/{os.environ['GITHUB_REPOSITORY']}/actions/runs/{settings['run']}"
    code, text = said("gh", "api", run, "-q", '[.head_sha, .path, .head_branch] | join(" ")')
    if code or len(text.split()) != 3:
        return None, text[:80]
    head, path, branch = text.split()
    if (path, branch) != (".github/workflows/grafana-live.yml", "probe/grafana-live"):
        return (head, settings["bundle"]), head
    code, text = said("gh", "api", f"repos/{os.environ['GITHUB_REPOSITORY']}/contents/run.json?ref={head}",
                      "-H", "Accept: application/vnd.github.raw")
    try:
        asked = json.loads(text)
        return (None if code or asked["run"] else (asked["commit"], asked["bundle"])), text[:200]
    except (ValueError, KeyError, TypeError):
        return None, text[:80]


if settings["run"]:
    came, seen = built_from()
    need("the program is the one of the commit asked for", came == (settings["commit"], settings["bundle"]), seen)
for args in (["--version"], ["metrics", "scrape", "--help"], ["credentials", "revoke", "--help"], ["plugin", "install", "--help"]):
    code, text = said("lemonfiber", *args)
    need(f"lemonfiber {' '.join(args)}", code == 0, text.splitlines()[0][:80] if text else "")
code, text = said("docker", "info", "--format", "{{.ServerVersion}} {{.Architecture}}")
need("Docker", code == 0, text[:80])
code, text = said("docker", "compose", "version", "--short")
need("Docker Compose", code == 0, text[:80])
free = shutil.disk_usage("/").free // 2**30
need("20 GiB free before anything is cleared", free >= 20, f"{free} GiB")
for port in (80, 443, 3003, 4533, 7474, 8080, 8095, 8443, 13000, 48800, 48900):
    with socket.socket() as one:
        one.settimeout(1)
        need(f"port {port} is free", one.connect_ex(("127.0.0.1", port)) != 0)
images = [re.search(r'"(mcr\.microsoft\.com/playwright/python@sha256:[0-9a-f]{64})"', open("live/proof.py").read())[1]]
for plugin in ["grafana", *settings["services"]]:
    try:
        with urllib.request.urlopen(CATALOGUE.format(settings["bundle"], plugin), timeout=15) as answer:
            text = answer.read().decode()
    except OSError as why:
        need(f"the bundle's {plugin}", False, repr(why))
        continue
    pinned = re.findall(r'^image\s*=\s*"([^"]+)"\s*\ndigest\s*=\s*"(sha256:[0-9a-f]{64})"', text, re.M)
    need(f"the bundle's {plugin}", bool(pinned), f"{len(pinned)} images")
    images += [f"{image}@{digest}" for image, digest in pinned]
waiting = {image: subprocess.Popen(["docker", "manifest", "inspect", image], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL) for image in images}
for image, one in waiting.items():
    try:
        need(f"image {image}", one.wait(25) == 0)
    except subprocess.TimeoutExpired:
        one.kill()
        need(f"image {image}", False, "no answer in 25 seconds")
with socket.socket() as one:
    one.settimeout(5)
    need("the internet, without which 'Grafana does not reach it' says nothing", one.connect_ex(("1.1.1.1", 443)) == 0)
if missing:
    print("::error::the proof was not started. Missing: " + "; ".join(missing))
sys.exit(bool(missing))
