"""How often an adapter asked five things at once is refused by a Jellyfin that just started."""
import sys, time
images, times = sys.argv[1:3], int(sys.argv[3])
sys.argv = [sys.argv[0], "none", "1"]
source = open("probe/stack.py").read()
exec(source[:source.index('if sys.argv[1] == "fresh":')])
from concurrent.futures import ThreadPoolExecutor

set_up(TEN)
old = container("jellyfin-adapter-1")
about = json.loads(shell("docker", "inspect", old))[0]
mounts = [f"{one['Source']}:{one['Destination']}" for one in about["Mounts"]]
networks = list(about["NetworkSettings"]["Networks"])
held = next(one["Source"] for one in about["Mounts"] if one["Destination"] == "/config")
key = shell("sudo", "cat", f"{held}/lemonfiber.key")
must("the adapter's key is found", bool(key) and " " not in key)
shell("docker", "stop", old)


def household(at):
    return http(f"http://{at}:8080/lemonfiber/identity.source/v1/household", "POST", {}, headers={"Authorization": f"Bearer {key}", "Content-Type": "application/json"})[0]


for image in images:
    refused, clean = 0, 0
    for turn in range(times):
        shell("docker", "rm", "-f", "probe-adapter")
        shell("docker", "restart", container("jellyfin-1"))
        run_as = ["--user", about["Config"]["User"]] if about["Config"].get("User") else []
        env = [w for one in about["Config"].get("Env") or [] for w in ("-e", one)]
        said = shell("docker", "run", "-d", "--name", "probe-adapter", "--network", networks[0], *run_as, *env, *(w for one in mounts for w in ("-v", one)), image, *(about["Config"].get("Cmd") or []))
        for one in networks[1:]:
            shell("docker", "network", "connect", one, "probe-adapter")
        began = time.time()
        while time.time() - began < 180 and http(DOOR + "/Users/Public", timeout=2)[0] != 200:
            time.sleep(0.1)
        at = next(iter(json.loads(shell("docker", "inspect", "probe-adapter"))[0]["NetworkSettings"]["Networks"].values()))["IPAddress"]
        since = time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime())
        with ThreadPoolExecutor(5) as pool:
            came = list(pool.map(household, [at] * 5))
        lines = shell("docker", "logs", "--since", since, container("jellyfin-1")).splitlines()
        signs = sum("request for admin has succeeded" in line for line in lines)
        invalid = sum("was not authenticated" in line for line in lines)
        refused += sum(one != 200 for one in came)
        clean += all(one == 200 for one in came)
        seen(f"{image[-20:]}, turn {turn}", (came, {"admin signed in": signs, "invalid token": invalid}))
        if turn == 0 and set(came) == {0}:
            print(shell("docker", "logs", "probe-adapter")[-600:], said[-200:])
    seen(f"{image}: turns with every answer, and answers refused, of {times} turns", (clean, refused))
finish()
