from uptimekuma_parts import *
for arm, user, caps, env in [("root as today", None, KEPT, {}), ("user 1001, HOME=/tmp", "1001:1001", [], {"HOME": "/tmp"}), ("user 4242, HOME=/tmp", "4242:4242", [], {"HOME": "/tmp"}), ("user 1001, HOME=/tmp, NET_RAW within reach", "1001:1001", ["NET_RAW"], {"HOME": "/tmp"})]:
    at = "/tmp/kuma-" + arm.replace(" ", "-").replace(",", "").replace("/", ""); fresh(at, user.split(":")[0] if user else 1001); print("=====", arm, flush=True)
    if start(arm, NEW, user, caps, at, env): used(arm, at)
print(sh("docker", "exec", N, "sh", "-c", "ls -l $(command -v ping); getcap $(command -v ping) 2>&1; cat /proc/sys/net/ipv4/ping_group_range; ping -c1 127.0.0.1 2>&1 | tail -3", ok=False))
sh("docker", "rm", "-f", N); ended()
