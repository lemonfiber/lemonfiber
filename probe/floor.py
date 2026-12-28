"""Whether each media server starts on a disk with little left: new, and again after it ran with room."""
import os, sys, time
from server import EMBY, JELLYFIN_10, docker, seen
from room import sh

AT = os.path.abspath("small")
ASKS = {"emby": (EMBY, "/emby/System/Info/Public", ["-e", f"UID={os.getuid()}", "-e", f"GID={os.getgid()}"]), "jellyfin": (JELLYFIN_10, "/System/Info/Public", ["--user", f"{os.getuid()}:{os.getgid()}"])}


def left(most):
    sh(f"rm -f {AT}/filler")
    free = int(sh(f"df -m --output=avail {AT} | tail -1"))
    if free > most:
        sh(f"fallocate -l {free - most}M {AT}/filler")
    return int(sh(f"df -m --output=avail {AT} | tail -1"))


def answers(path, most=90):
    began = time.time()
    while time.time() - began < most:
        code = sh(f"curl -s -o /dev/null -m 3 -w '%{{http_code}}' http://127.0.0.1:18096{path}")
        if code == "200":
            return round(time.time() - began, 1)
        time.sleep(0.5)
    return None


def begun(kind, room):
    image, path, given = ASKS[kind]
    docker("rm", "-f", "small")
    os.makedirs(f"{AT}/{room}", exist_ok=True)
    print(docker("run", "-d", "--name", "small", "--network", "bridge", "-p", "127.0.0.1:18096:8096", *given, "-v", f"{AT}/{room}:/config", image)[-200:])
    return path


def judged(what, path):
    ready = answers(path)
    seen(f"{what}: answers after seconds, stands as", (ready, docker("inspect", "small", "--format", "{{.State.Status}} exit {{.State.ExitCode}} restarts {{.RestartCount}}")))
    if ready is None:
        print("LOG " + "\nLOG ".join(docker("logs", "small").splitlines()[-25:]), flush=True)
    seen(f"{what}: free after it, in MB", sh(f"df -m --output=avail {AT} | tail -1"))


print(sh(f"truncate -s 6000M small.img && mkfs.ext4 -q -m 0 small.img && mkdir -p {AT} && sudo mount -o loop small.img {AT} && sudo chown $(id -u):$(id -g) {AT} && df -m {AT}"))
for kind in ("emby", "jellyfin"):
    left(5000)
    judged(f"{kind}, with room", begun(kind, f"{kind}-used"))
    docker("stop", "-t", "60", "small")
    for most in (1500, 300, 50):
        seen(f"{kind}: free before a restart of a used one, in MB", left(most))
        docker("start", "small")
        judged(f"{kind}, used, {most} MB", ASKS[kind][1])
        docker("stop", "-t", "60", "small")
    for most in (1500, 300):
        left(5000)
        seen(f"{kind}: free before a new one, in MB", left(most))
        judged(f"{kind}, new, {most} MB", begun(kind, f"{kind}-new-{most}"))
        docker("stop", "-t", "60", "small")
