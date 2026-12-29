"""A server of somebody's own made to answer encrypted through its own API and a folder both see, and put back."""
import hashlib, json, os, pathlib, secrets, socket, ssl, subprocess, sys, time, urllib.error, urllib.request

IMAGE = f"docker.io/jellyfin/jellyfin:{sys.argv[1]}"
ROOT = pathlib.Path("/tmp/theirs")
AT = "http://127.0.0.1:18096"


def seen(what, answer):
    print(f"SEEN {what}: {answer}", flush=True)


def docker(*args):
    done = subprocess.run(["docker", *args], capture_output=True, text=True)
    return (done.stdout + done.stderr).strip()


def call(path, method="GET", body=None, token=None, device="somebody", at=None):
    said = f'MediaBrowser Client="probe", Device="{device}", DeviceId="{device}", Version="1"'
    headers = {"Content-Type": "application/json", "Authorization": said + (f', Token="{token}"' if token else "")}
    data = json.dumps(body).encode() if body is not None else (b"" if method == "POST" else None)
    asked = urllib.request.Request((at or AT) + path, method=method, headers=headers, data=data)
    try:
        with urllib.request.urlopen(asked, timeout=20, context=ssl._create_unverified_context()) as got:
            status, text = got.status, got.read()
    except urllib.error.HTTPError as why:
        status, text = why.code, why.read()
    except OSError as why:
        return 0, str(why)
    try:
        return status, json.loads(text)
    except ValueError:
        return status, text[:160].decode(errors="replace")


def presented():
    try:
        return hashlib.sha256(ssl.PEM_cert_to_DER_cert(ssl.get_server_certificate((INSIDE, 8920), timeout=5))).hexdigest()[:12]
    except (OSError, ssl.SSLError) as why:
        return f"nothing ({type(why).__name__})"


def discovered():
    asking = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
    asking.settimeout(4)
    asking.sendto(b"Who is JellyfinServer?", (INSIDE, 7359))
    try:
        return json.loads(asking.recv(4096)).get("Address")
    except (OSError, ValueError) as why:
        return f"nothing ({type(why).__name__})"


def certificate(name, word):
    subprocess.run(["openssl", "req", "-x509", "-newkey", "rsa:2048", "-nodes", "-days", "30", "-subj", f"/CN={name}", "-keyout", "/tmp/k.pem", "-out", "/tmp/c.pem"], check=True, capture_output=True)
    subprocess.run(["openssl", "pkcs12", "-export", "-inkey", "/tmp/k.pem", "-in", "/tmp/c.pem", "-passout", f"pass:{word}", "-out", str(FILE)], check=True, capture_output=True)
    os.chmod(FILE, 0o644)
    return hashlib.sha256(ssl.PEM_cert_to_DER_cert(open("/tmp/c.pem").read())).hexdigest()[:12]


def told(token, at=None, **fields):
    held = call("/System/Configuration/network", token=token, at=at)[1]
    return call("/System/Configuration/network", "POST", {**held, **fields}, token, at=at)


def restarted(token, at=None):
    """Asked over its own API to start again: how long it answered nobody, and whether the container itself stayed."""
    before = docker("inspect", "-f", "{{.State.StartedAt}}", "theirs")
    status = call("/System/Restart", "POST", token=token, at=at)[0]
    began, down, back = time.time(), None, None
    while time.time() - began < 120:
        code, said = call("/System/Info/Public")
        up = code == 200 and isinstance(said, dict) and said.get("Version")
        if not up and down is None:
            down = time.time()
        if up and down is not None:
            back = time.time()
            break
        time.sleep(0.2)
    after = docker("inspect", "-f", "{{.State.StartedAt}} {{.State.Running}}", "theirs")
    time.sleep(2)
    return status, (round(back - down, 1) if back and down else ("never went" if down is None else "never came back")), "the same container" if after == before + " true" else after


def standing(what):
    code, said = call("/System/Info/Public")
    seen(what, {"old address": code, "says it is at": said.get("LocalAddress") if isinstance(said, dict) else said, "found on the network at": discovered(), "encrypted port presents": presented()})


for folder in ("config", "cache", "films"):
    (ROOT / folder).mkdir(parents=True)
    os.chmod(ROOT / folder, 0o777)
FOLDER = ROOT / "films" / f".lemonfiber-{secrets.token_hex(6)}"
FOLDER.mkdir()
FILE = FOLDER / "server.p12"
THERE = f"/films/{FOLDER.name}/server.p12"
docker("run", "-d", "--name", "theirs", "-p", "0.0.0.0:18096:8096", "-v", f"{ROOT}/config:/config", "-v", f"{ROOT}/cache:/cache", "-v", f"{ROOT}/films:/films:ro", IMAGE)
for _ in range(180):
    if call("/Startup/User")[0] == 200:
        break
    time.sleep(1)
INSIDE = docker("inspect", "-f", "{{range .NetworkSettings.Networks}}{{.IPAddress}}{{end}}", "theirs")
OWNERS = secrets.token_hex(16)
call("/Startup/Configuration", "POST", {"UICulture": "en-US", "MetadataCountryCode": "US", "PreferredMetadataLanguage": "en"})
call("/Startup/User")
call("/Startup/User", "POST", {"Name": "theirs", "Password": OWNERS})
call("/Startup/Complete", "POST")
owner = call("/Users/AuthenticateByName", "POST", {"Username": "theirs", "Pw": OWNERS}, device="owners-tv")[1]["AccessToken"]
time.sleep(5)
kept = call("/System/Configuration/network", token=owner)[1]
seen("network settings before", {k: kept.get(k) for k in ("EnableHttps", "RequireHttps", "CertificatePath", "InternalHttpsPort", "PublishedServerUriBySubnet")})
standing("before")

_, asked = call("/QuickConnect/Initiate", "POST", device="lemonfiber")
call(f"/QuickConnect/Authorize?code={asked['Code']}", "POST", token=owner, device="owners-tv")
ours = call("/Users/AuthenticateWithQuickConnect", "POST", {"Secret": asked["Secret"]}, device="lemonfiber")[1]["AccessToken"]

print("--- what goes wrong first", flush=True)
seen("told a file that is not there", told(ours, EnableHttps=True, CertificatePath="/films/not-there.p12"))
seen("what it kept of that", {k: call("/System/Configuration/network", token=owner)[1].get(k) for k in ("EnableHttps", "CertificatePath")})
call("/System/Configuration/network", "POST", kept, owner)
word = secrets.token_hex(16)
first = certificate("first", word)
seen("told the file with a wrong password", told(ours, EnableHttps=True, CertificatePath=THERE, CertificatePassword="wrong")[0])
seen("started again", restarted(ours))
standing("with a file it cannot open")

print("--- encrypted", flush=True)
seen("told the file and its password", told(ours, EnableHttps=True, RequireHttps=False, CertificatePath=THERE, CertificatePassword=word)[0])
seen("started again", restarted(ours))
standing(f"with the first certificate ({first})")
over = f"https://{INSIDE}:8920"
seen("the approved code's secret after a restart", call("/Users/AuthenticateWithQuickConnect", "POST", {"Secret": asked["Secret"]}, device="listener")[0])
seen("the session from before the restart", call("/Users/Me", token=ours, device="lemonfiber", at=over)[0])
seen("the owner's television, still signed in at the old address", call("/Users/Me", token=owner, device="owners-tv")[0])

print("--- a second certificate, whose password only crossed encrypted", flush=True)
word = secrets.token_hex(16)
second = certificate("second", word)
seen("told its password", told(ours, at=over, CertificatePassword=word)[0])
seen("started again", restarted(ours, at=over))
standing(f"with the second certificate ({second})")
seen("the first session ended", call("/Sessions/Logout", "POST", token=ours, device="lemonfiber", at=over)[0])
seen("that session after it", call("/Users/Me", token=ours, device="listener")[0])

print("--- where others are sent", flush=True)
seen("told to say its old address", told(owner, PublishedServerUriBySubnet=[f"all={AT}"])[0])
seen("started again", restarted(owner))
standing("saying its old address")

print("--- the folder goes away", flush=True)
moved = FOLDER.with_name("away")
FOLDER.rename(moved)
seen("started again", restarted(owner))
standing("without the file")
moved.rename(FOLDER)

print("--- put back", flush=True)
seen("its own settings given back", call("/System/Configuration/network", "POST", kept, owner)[0])
seen("started again", restarted(owner))
standing("after")
seen("the network settings are what they were", call("/System/Configuration/network", token=owner)[1] == kept)
print("END OF MEASUREMENT", flush=True)
