"""What every measurement shares: one throwaway media server, spoken to directly."""
import http.client, json, subprocess, time, urllib.error, urllib.request

JELLYFIN_10 = "docker.io/jellyfin/jellyfin@sha256:aefb67e6a7ff1debdd154a78a7bbb780fd0c873d8639210a7f6a2016ad2b35db"
JELLYFIN_12 = "docker.io/jellyfin/jellyfin@sha256:fea863d0cd9ec445985d9c75fc6ed64e38a1d2766cf0c250a33d553f4fc1b771"
EMBY = "docker.io/emby/embyserver@sha256:71bbeb6916beea15ccd81c4ea85de0b5e83bce3ee8584dc66a313aef16df3a09"
AT = "http://127.0.0.1:18096"


def seen(what, answer):
    print(f"SEEN {what}: {answer}", flush=True)


def docker(*args, check=False):
    done = subprocess.run(["docker", *args], capture_output=True, text=True, check=check)
    return (done.stdout + done.stderr).strip()


class Server:
    def __init__(self, kind="jellyfin"):
        self.kind, self.key = kind, None

    def call(self, path, method="GET", body=None, token=None, device="probe", timeout=60, headers=None, raw=False):
        scheme = "MediaBrowser" if self.kind == "jellyfin" else "Emby"
        said = f'{scheme} Client="probe", Device="{device}", DeviceId="{device}", Version="1"'
        sent = {"Content-Type": "application/json"}
        if self.kind == "jellyfin":
            sent["Authorization"] = said + (f', Token="{token}"' if token else "")
        else:
            sent["X-Emby-Authorization"] = said
            if token:
                sent["X-Emby-Token"] = token
        if headers is not None:
            sent = headers
        data = json.dumps(body).encode() if body is not None else (b"" if method == "POST" else None)
        asked = urllib.request.Request(AT + path, method=method, headers=sent, data=data)
        try:
            try:
                with urllib.request.urlopen(asked, timeout=timeout) as got:
                    status, text = got.status, got.read()
            except urllib.error.HTTPError as why:
                status, text = why.code, why.read()
        except (OSError, ValueError, http.client.HTTPException) as why:
            return 0, str(why)
        if raw:
            return status, text
        try:
            return status, json.loads(text)
        except ValueError:
            return status, text[:200].decode(errors="replace")

    def signed(self, name, word, device="probe"):
        status, said = self.call("/Users/AuthenticateByName", "POST", {"Username": name, "Pw": word}, device=device)
        return status, said.get("AccessToken") if isinstance(said, dict) else None

    def user(self, who):
        return self.call(f"/Users/{who}", token=self.key)[1]

    def policy(self, who, **fields):
        return self.call(f"/Users/{who}/Policy", "POST", {**self.user(who)["Policy"], **fields}, token=self.key)[0]

    def made(self, name, word=None):
        who = self.call("/Users/New", "POST", {"Name": name}, token=self.key)[1]["Id"]
        if word:
            self.word(who, word)
        return who

    def word(self, who, word):
        return self.call(f"/Users/{who}/Password", "POST", {"NewPw": word}, token=self.key)[0]

    def log(self, who=None):
        said = self.call("/System/ActivityLog/Entries?limit=500", token=self.key)[1]
        items = said.get("Items", []) if isinstance(said, dict) else []
        return [e for e in reversed(items) if who is None or str(e.get("UserId")).replace("-", "") == who]

    def answers(self, most=180):
        for _ in range(most * 4):
            status, said = self.call("/System/Info/Public", timeout=5)
            if status == 200 and isinstance(said, dict) and said.get("Version") and self.call("/Users/Public", timeout=5)[0] == 200:
                return said
            time.sleep(0.25)
        raise SystemExit("the server never answered\n" + docker("logs", "--tail", "60", "server"))

    def first_run(self, name, word):
        for _ in range(120):
            if self.call("/Startup/User")[0] == 200:
                break
            time.sleep(1)
        self.call("/Startup/User", "POST", {"Name": name, "Password": word})
        done = self.call("/Startup/Complete", "POST")[0]
        for _ in range(60):
            token = self.signed(name, word)[1]
            if token:
                break
            time.sleep(1)
        if not token and self.kind == "emby":
            token = self.signed(name, "")[1]
        self.call("/Auth/Keys?App=probe", "POST", token=token)
        keys = self.call("/Auth/Keys", token=token)[1]["Items"]
        self.key = next(k["AccessToken"] for k in keys if k.get("AppName") == "probe")
        return done


def started(image, *more):
    docker("rm", "-f", "server")
    docker("run", "-d", "--name", "server", "-p", "127.0.0.1:18096:8096", *more, image, check=True)
