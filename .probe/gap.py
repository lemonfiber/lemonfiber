import json, os, re, subprocess, sys, time
W = "/tmp/gap"; HOME, VPN = "198.51.100.1", "203.0.113.10"
def sh(cmd, check=True):
    r = subprocess.run(cmd, shell=True, text=True, capture_output=True)
    if check and r.returncode: print("FAILED", cmd.split()[0:4], r.stdout[-1500:], r.stderr[-1500:]); sys.exit(1)
    return r.stdout.strip()
GATE, SHUT, PORT, V6, GUARD, LEGACY = False, False, 8000, False, "gluetun", False
ONES = ("qbittorrent", "transmission")
def compose(slow):
    sec = "    restart: unless-stopped\n    security_opt: [no-new-privileges:true]\n    cap_drop: [ALL]\n    pids_limit: 1024\n"
    cap = "CHOWN, DAC_OVERRIDE, FOWNER, SETGID, SETUID, KILL"
    glu = GUARD == "gluetun"
    image = "qmcgaw/gluetun@sha256:fa19cc76b2af13d57a8d3dc3066f2ada061b1c761b8aecf989b3877c0486e027" if glu else "ghcr.io/lemonfiber/wireguard@sha256:3537052f5b66816838a8a931e5e76914a45c3c3f0708c5ccf3bd1a742a646818"
    own = "/gluetun-entrypoint" if glu else "/init"
    guard = f'    entrypoint: ["/bin/sh", "-c", "sleep {slow}; exec {own}"]\n' if slow else ""
    mounts = [] if glu else ["./wg:/config"]
    if SHUT:
        mounts.append("./post-rules.txt:/iptables/post-rules.txt:ro" if glu else "./run.now:/etc/s6-overlay/s6-rc.d/init-lemonfiber-tunnel/run:ro")
        guard += '    sysctls: {net.ipv4.ip_default_ttl: "1"' + (', net.ipv6.conf.all.hop_limit: "1", net.ipv6.conf.default.hop_limit: "1"' if V6 else "") + "}\n"
    if LEGACY:
        mounts.append("./legacy:/legacy:ro")
        guard += '    environment: {PATH: "/legacy:/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin"}\n'
    if mounts: guard += "    volumes: " + json.dumps(mounts) + "\n"
    gate = f'    entrypoint: ["/gate", "{PORT if glu else 0}", "/init"]\n' if GATE else ""
    seen = ["./gate:/gate:ro"] if GATE else []
    text = f"""name: gap
services:
  gluetun:
    image: {image}
{guard}{sec}    healthcheck: {{start_period: 90s}}
    cap_add: [{cap}, NET_ADMIN]
    devices: [/dev/net/tun:/dev/net/tun]
    env_file: [{'vpn' if glu else 'wg'}.env]
    ports: ["0.0.0.0:8081:8081", "0.0.0.0:9091:9091"]
    dns: [198.51.100.10]
    networks: [own]
"""
    for one, image, config in (("qbittorrent", "qbittorrent@sha256:9bcd82a33cb07a1e22b132f3cc68bb3ac999442da8bed17728d5cf1f4b3eb5af", "config"), ("transmission", "transmission@sha256:4b6f09cc5c6664182f957b8fa2096e80e56f53cc9fde2da6ea2ea10a848fd582", "transmission")):
        text += f"""  {one}:
    image: lscr.io/linuxserver/{image}
{gate}{sec}    cap_add: [{cap}]
    environment: {{PUID: "1000", PGID: "1000", WEBUI_PORT: "8081"}}
    volumes: {json.dumps(["./data:/data", f"./{config}:/config"] + seen)}
    network_mode: service:gluetun
    depends_on: {{gluetun: {{condition: service_healthy, restart: true}}}}
"""
    six = "enable_ipv6: true, " if V6 else ""
    subnets = "{subnet: 172.31.77.0/24}" + (', {subnet: "fd77::/64"}' if V6 else "")
    open(f"{W}/compose.yml", "w").write(text + f"networks:\n  own: {{{six}ipam: {{config: [{subnets}]}}}}\n")
DC = f"docker compose -f {W}/compose.yml"
def cid(s): return sh(f"{DC} ps -aq {s}")
def lines():
    return [l.split() for l in open(f"{W}/far.log").read().splitlines()]
def up(slow):
    sh(f"{DC} down --timeout 5", False); compose(slow)
    r = subprocess.run(f"{DC} up -d --force-recreate --wait --wait-timeout 240", shell=True, text=True, capture_output=True)
    if r.returncode:
        print("UP FAILED", r.stderr[-1500:]); print(sh(f"docker logs --tail 40 {cid('gluetun')} 2>&1", False)); raise RuntimeError('up')
def left():
    n = {}
    for tables in ("iptables", "ip6tables"):
        for l in sh(f"sudo {tables} -t mangle -L FORWARD -v -x -n").splitlines():
            m = re.search(r"/\* (wrapped|all|home|six) \*/", l)
            if m: n[m.group(1)] = int(l.split()[0])
    return n["all"] - n["wrapped"] - n["home"], n["wrapped"], n["six"]
def crash(s):
    pid = sh("docker inspect -f '{{.State.Pid}}' " + cid(s)); sh(f"sudo kill -9 {pid}")
def scenario(name, slow, act, wait=25):
    try: up(slow)
    except RuntimeError: print('NOT REACHED', name, slow); return
    began = time.time()
    while time.time() - began < 60 and len({l[5] for l in lines() if l[1] == "said" and l[2] == "6969" and float(l[0]) > began - 5}) < 2: time.sleep(1)
    ids = {s: cid(s) for s in ("gluetun",) + ONES}
    end = f"{W}/end"; sh(f"rm -f {end}")
    ask = subprocess.Popen(["sudo", "python3", "/tmp/gap/ask.py", end, ",".join(f"{k}={v}" for k, v in ids.items())], stdout=subprocess.PIPE, text=True)
    ask.stdout.readline()
    dump = subprocess.Popen(f"sudo timeout -s INT {wait + slow + 25} tcpdump -i any -tt -n -l 'src net 172.31.77.0/24 and not dst net 172.31.77.0/24 and not dst host {VPN} and not port 6970' > {W}/dump 2>/dev/null", shell=True)
    time.sleep(3); was = left(); at = time.time(); act(); time.sleep(wait + slow)
    open(end, "w").close(); got = json.loads(ask.stdout.read().strip().splitlines()[-1]); ask.wait()
    sh("sudo pkill -INT tcpdump", False); dump.wait(); told = lines()
    print(f"\n==== {name}, gluetun {GUARD} {'slowed ' + str(slow) + ' s' if slow else 'as it is'}{', IPv6 on' if V6 else ''}{', on iptables-legacy' if LEGACY else ''} ====")
    for s, i in ids.items(): print("  ", s, sh("docker inspect -f '{{.State.Status}} restarts={{.RestartCount}} health={{if .State.Health}}{{.State.Health.Status}}{{end}} started={{.State.StartedAt}} err={{.State.Error}}' " + i, False), sh("sudo readlink /proc/$(docker inspect -f '{{.State.Pid}}' " + i + ")/ns/net", False))
    print('   the client reads', sh(f"docker exec {ids['qbittorrent']} grep nameserver /etc/resolv.conf", False))
    for net, n in got["nets"].items():
        seen = [s for s in got["seen"] if s[3] == net]
        zero = min(s[0] for s in seen)
        first = lambda who, what=None: next((round((s[0] - zero) * 1000) for s in seen if s[1] == who and (what is None or what in s[2]) and not s[2].startswith("runc")), None)
        until = min([v["entered"] for k, v in got["nets"].items() if v["entered"] > n["entered"]] or [1e18])
        t = n["told"] or {}
        print(f"  {net} from {zero - at:+.3f} s: gluetun first {first('gluetun')} ms, its program {first('gluetun', 'gluetun-ent')} ms; qbittorrent first {first('qbittorrent')} ms, itself {first('qbittorrent', 'qbittorrent-nox')} ms; transmission first {first('transmission')} ms, itself {first('transmission', 'transmission-da')} ms")
        print('     client commands', [(round((s[0]-zero)*1000), s[2]) for s in seen if s[1] == 'qbittorrent'][:9])
        print(f"     asked {t.get('asked')} taken {t.get('taken')} refused {t.get('refused')} over IPv6 {t.get('six')} names asked {t.get('names')}")
        homely = lambda src: src == HOME or src == "2001:db8:51::1" or src.startswith(("172.31.77.", "fd77:"))
        for kind, port, what in (("came", "6970", "prober"), ("said", "6969", "announce"), ("came", "53", "name lookup through 127.0.0.11")):
            for house in (True, False):
                for agent in sorted({l[5] for l in told if l[1] == kind and l[2] == port}):
                    hit = [float(l[0]) for l in told if l[1] == kind and l[2] == port and l[5] == agent and homely(l[3]) == house and zero - .05 <= float(l[0]) < until and float(l[0]) >= at]
                    if hit: print(f"     {what} {agent} as {'HOUSEHOLD' if house else 'vpn'}: {len(hit)}x, first {round((hit[0]-zero)*1000)} ms, last {round((hit[-1]-zero)*1000)} ms")
        homes = {l[4] for l in told if l[1] == "came" and l[2] == "6970" and l[3] == HOME and zero - .05 <= float(l[0]) < until}
        over = [float(l[0]) for l in told if l[1] == "said" and l[2] == "6970" and l[3] == HOME and l[4] in homes and float(l[0]) >= zero - .05]
        if over: print(f"     over a connection opened as HOUSEHOLD: heard {len(over)}x, last {round((over[-1]-zero)*1000)} ms (watched till {round((time.time()-zero)*1000)} ms)")
    now = left(); print(f'  FORWARDED OFF THIS MACHINE as HOUSEHOLD: {now[0] - was[0]} packets, over IPv6 {now[2] - was[2]}, wrapped in the tunnel: {now[1] - was[1]}')
    for one in ONES: print('  ', one, 'said', sh(f"docker logs {ids[one]} 2>&1 | grep gate: | tail -3", False).splitlines())
    print('   its pages, asked from the home network:', [sh(f"sudo ip netns exec lan curl -s -m 5 -o /dev/null -w %{{http_code}} http://192.168.77.1:{p}/", False) for p in (8081, 9091)])
    sent = [l for l in open(f"{W}/dump").read().splitlines() if l.strip() and l[0].isdigit() and float(l.split()[0]) >= at]
    print(f"  seen on the engine's bridge, still on this machine, each packet twice, the prober's not counted: {len(sent)}")
    for l in sent[:24]: print("    ", f"{float(l.split()[0]) - at:+.3f}", " ".join(l.split()[1:])[:170])
    said = sh(f"docker logs --timestamps --since {int(at)} {ids['gluetun']} 2>&1 | grep -iE 'firewall|routing|wireguard|healthy|listening' | head -14", False)
    print("\n".join("     | " + l[:170] for l in said.splitlines()))
    sys.stdout.flush()
engine = lambda: sh("sudo systemctl restart docker")
def both(): crash("gluetun"); [crash(one) for one in ONES]
up(0)
for _ in range(60):
    if "OK" in sh(f"docker exec {cid('qbittorrent')} curl -s -F torrents=@/config/one.torrent http://localhost:8081/api/v2/torrents/add", False) or sh(f"docker exec {cid('qbittorrent')} curl -s http://localhost:8081/api/v2/torrents/info", False) not in ("", "[]"): break
    time.sleep(2)
sh(f"docker exec {cid('transmission')} transmission-remote 9091 -a /config/one.torrent", False)
time.sleep(12); print("announced", {l[5] for l in lines() if l[2] == "6969"})
scenario("AS TODAY: engine restarted", 0, engine)
scenario("AS TODAY: engine restarted", 5, engine)
V6 = True
scenario("AS TODAY: engine restarted", 5, engine)
def drop():
    sh("sudo ip -n vpn link set wg0 down"); time.sleep(20); sh("sudo ip -n vpn link set wg0 up")
for GUARD in ("gluetun", "wireguard"):
    V6 = False
    if GUARD == "wireguard":
        GATE = SHUT = False
        scenario("AS TODAY: engine restarted", 0, engine)
        scenario("AS TODAY: engine restarted", 5, engine)
    GATE, SHUT = True, False
    scenario("CLIENTS WAIT ALONE: engine restarted", 5, engine)
    scenario("CLIENTS WAIT ALONE: the guard crashed alone", 0, lambda: crash("gluetun"))
    scenario("CLIENTS WAIT ALONE: the guard crashed alone", 5, lambda: crash("gluetun"))
    scenario("CLIENTS WAIT ALONE: the guard restarted alone", 5, lambda: sh(f"docker restart {cid('gluetun')}"))
    SHUT = True
    for V6 in (False, True):
        for turn in (0, 5, 30): scenario("BOTH: engine restarted", turn, engine)
    V6 = False
    if GUARD == "gluetun":
        LEGACY = True
        scenario("BOTH: engine restarted", 5, engine)
        print("rules kept by legacy:", sh(f"docker exec {cid('gluetun')} iptables-legacy -t mangle -S 2>&1 | tail -3", False))
        LEGACY = False
    scenario("BOTH: all crashed", 5, both)
    scenario("BOTH: the guard crashed alone", 5, lambda: crash("gluetun"))
    scenario("BOTH: the clients crashed alone", 0, lambda: [crash(one) for one in ONES])
    scenario("BOTH: the tunnel drops for 20 s and comes back", 0, drop, 60)
