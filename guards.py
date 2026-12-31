from common import *
key = lambda: sh("wg", "genkey").strip()
theirs, ours = key(), key(); pub = lambda k: sh("wg", "pubkey", inp=k + "\n").strip()
open("their.key", "w").write(theirs); sh("sudo", "install", "-D", "-m", "600", "their.key", "/etc/wireguard/their.key")
gw = sh("docker", "network", "inspect", "bridge", "-f", "{{(index .IPAM.Config 0).Gateway}}").strip()
for c in (f"ip link add wgt type wireguard", f"wg set wgt listen-port 51820 private-key /etc/wireguard/their.key peer {pub(ours)} allowed-ips 10.64.0.2/32", "ip addr add 10.64.0.1/24 dev wgt", "ip link set wgt up", "sysctl -qw net.ipv4.ip_forward=1", "iptables -I FORWARD -i wgt -j ACCEPT", "iptables -I FORWARD -o wgt -j ACCEPT", "iptables -t nat -A POSTROUTING -s 10.64.0.0/24 -j MASQUERADE"): sh("sudo", *c.split())
GL = "qmcgaw/gluetun@sha256:b395fc6795b153dbbbee49e30a44b3684dc111e924d4ccdf0b48d9c42a40a3f6"
WG = "ghcr.io/lemonfiber/wireguard@sha256:aaf52a2ae2af300d2ced488716c7f3fd12548a3de3c706a03798a643e74135e4"
genv = {"VPN_SERVICE_PROVIDER": "custom", "VPN_TYPE": "wireguard", "WIREGUARD_ADDRESSES": "10.64.0.2/32", "WIREGUARD_ENDPOINT_IP": gw, "WIREGUARD_ENDPOINT_PORT": "51820", "WIREGUARD_PUBLIC_KEY": pub(theirs), "WIREGUARD_PRIVATE_KEY": ours, "HEALTH_SERVER_ADDRESS": ":9999"}
wenv = {"WG_ADDRESS": "10.64.0.2/32", "WG_PEER_PUBLIC_KEY": pub(theirs), "WG_ENDPOINT": f"{gw}:51820", "WG_DNS": "1.1.1.1", "WG_ALLOWED_IPS": "0.0.0.0/0", "WG_PRIVATE_KEY": ours, "WG_PRESHARED": "off", "WG_PRESHARED_KEY": ""}
def through(name):
    return sh("docker", "run", "--rm", "--network", f"container:{name}", "curlimages/curl:8.11.1", "-sS", "-m", "8", "-o", "/dev/null", "-w", "%{http_code}", "https://1.1.1.1/", ok=False).strip()
for which, image, env, link in (("gluetun", GL, genv, "tun0"), ("wireguard", WG, wenv, None)):
    for arm, user, caps in (("root as today", None, KEPT + ["NET_ADMIN"]), ("root, NET_ADMIN alone", None, ["NET_ADMIN"]), ("user 1001, NET_ADMIN", "1001:1001", ["NET_ADMIN"]), ("user 1001, as the core writes it", "1001:1001", KEPT + ["NET_ADMIN"])):
        a = f"{which}, {arm}"; print("=====", a, flush=True); at = f"/tmp/{which}"; fresh(at, 1001)
        to = "/gluetun" if which == "gluetun" else "/config"
        print(run("guard", image, user, caps, [f"{at}/config:{to}"], env, None, ("--device", "/dev/net/tun", "--sysctl", "net.ipv4.conf.all.src_valid_mark=1")).strip()[:120])
        time.sleep(3); processes(a, "guard")
        held = ["docker", "run", "--rm", "--security-opt", "no-new-privileges:true", "--cap-drop", "ALL", "--device", "/dev/net/tun"] + [x for c in caps for x in ("--cap-add", c)] + (["--user", user] if user else [])
        print("WHAT IT MAY |", a, "|", sh(*held, "--entrypoint", "sh", image, "-c", "id -u; grep -E 'Cap(Eff|Bnd)|NoNew' /proc/self/status; iptables -P OUTPUT DROP 2>&1 && echo iptables works; ip link add probe0 type dummy 2>&1 && echo a link is made; ip tuntap add dev tun9 mode tun 2>&1 && echo a tunnel is made; ls -ln /etc/resolv.conf /dev/net/tun", ok=False).replace("\n", " ; "))
        print("IN PID 1", sh("docker", "exec", "guard", "sh", "-c", "id; grep -E 'Cap|NoNew' /proc/1/status", ok=False))
        up = until(lambda: through("guard").endswith("301") or through("guard").endswith("200"), 60)
        note(a, "a neighbour reaches the internet through the tunnel", bool(up), through("guard"))
        links = sh("docker", "exec", "guard", "sh", "-c", "ip -o link | cut -d: -f2", ok=False).split(); print("LINKS", links)
        print("RULES BY EXEC", sh("docker", "exec", "guard", "sh", "-c", "iptables -S 2>&1 | head -5", ok=False))
        if up:
            sh("sudo", "ip", "link", "set", "wgt", "down"); note(a, "nothing leaves once the tunnel is dead", not through("guard")[-3:] in ("301", "200"), through("guard"))
            sh("sudo", "ip", "link", "set", "wgt", "up"); sh("docker", "restart", "guard"); note(a, "it is back after a restart", bool(until(lambda: through("guard")[-3:] in ("301", "200"), 90)))
        print(f"OWNERS | {a}", owners(f"{at}/config")); print(sh("docker", "logs", "--tail", "25", "guard", ok=False)[-3000:].replace(ours, "KEY"))
        sh("docker", "rm", "-f", "guard")
ended()
