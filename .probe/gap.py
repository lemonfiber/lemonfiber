import json, os, re, subprocess, sys, time
W = "/tmp/gap"; HOME, VPN = "198.51.100.1", "203.0.113.10"
def sh(cmd, check=True):
    r = subprocess.run(cmd, shell=True, text=True, capture_output=True)
    if check and r.returncode: print("FAILED", cmd.split()[0:4], r.stdout[-1500:], r.stderr[-1500:]); sys.exit(1)
    return r.stdout.strip()
GATE, SIGN = False, True
def compose(slow):
    gate = '    entrypoint: ["/gate", "/init"]\n' if GATE else ''
    seen = ', "./gate:/gate:ro"' if GATE else ''
    rule = '    volumes: ["./post-rules.txt:/iptables/post-rules.txt:ro"]\n' if GATE and SIGN else ''
    held = "" if not slow else f'    entrypoint: ["/bin/sh", "-c", "sleep {slow}; exec /gluetun-entrypoint"]\n'
    sec = "    restart: unless-stopped\n    security_opt: [no-new-privileges:true]\n    cap_drop: [ALL]\n    pids_limit: 1024\n"
    cap = "CHOWN, DAC_OVERRIDE, FOWNER, SETGID, SETUID, KILL"
    open(f"{W}/compose.yml", "w").write(f"""name: gap
services:
  gluetun:
    image: qmcgaw/gluetun@sha256:fa19cc76b2af13d57a8d3dc3066f2ada061b1c761b8aecf989b3877c0486e027
{held}{rule}{sec}    cap_add: [{cap}, NET_ADMIN]
    devices: [/dev/net/tun:/dev/net/tun]
    env_file: [vpn.env]
    ports: ["127.0.0.1:8081:8081"]
    networks: [own]
  qbittorrent:
    image: lscr.io/linuxserver/qbittorrent@sha256:9bcd82a33cb07a1e22b132f3cc68bb3ac999442da8bed17728d5cf1f4b3eb5af
{gate}{sec}    cap_add: [{cap}]
    environment: {{PUID: "1000", PGID: "1000", WEBUI_PORT: "8081"}}
    volumes: ["./data:/data", "./config:/config"{seen}]
    network_mode: service:gluetun
    depends_on: {{gluetun: {{condition: service_healthy, restart: true}}}}
networks:
  own: {{ipam: {{config: [{{subnet: 172.31.77.0/24}}]}}}}
""")
DC = f"docker compose -f {W}/compose.yml"
def cid(s): return sh(f"{DC} ps -aq {s}")
def lines():
    return [l.split() for l in open(f"{W}/far.log").read().splitlines()]
def up(slow):
    compose(slow)
    r = subprocess.run(f"{DC} up -d --force-recreate --wait --wait-timeout 180", shell=True, text=True, capture_output=True)
    if r.returncode:
        print("UP FAILED", r.stderr[-1500:]); print(sh(f"docker logs --tail 60 {cid('gluetun')} 2>&1", False)); sys.exit(1)
def crash(s):
    pid = sh("docker inspect -f '{{.State.Pid}}' " + cid(s)); sh(f"sudo kill -9 {pid}")
def scenario(name, slow, act, wait=45):
    up(slow)
    began = time.time()
    while time.time() - began < 60 and not [l for l in lines() if l[1] == "said" and l[2] == "6969" and float(l[0]) > began - 5]: time.sleep(1)
    ids = {s: cid(s) for s in ("gluetun", "qbittorrent")}
    end = f"{W}/end"; sh(f"rm -f {end}")
    ask = subprocess.Popen(["sudo", "python3", "/tmp/gap/ask.py", end, ",".join(f"{k}={v}" for k, v in ids.items())], stdout=subprocess.PIPE, text=True)
    ask.stdout.readline()
    dump = subprocess.Popen(f"sudo timeout -s INT {wait + slow + 25} tcpdump -i any -tt -n -l 'src net 172.31.77.0/24 and not dst net 172.31.77.0/24 and not dst host {VPN} and not port 6970' > {W}/dump 2>/dev/null", shell=True)
    time.sleep(3); at = time.time(); act(); time.sleep(wait + slow)
    open(end, "w").close(); got = json.loads(ask.stdout.read().strip().splitlines()[-1]); ask.wait()
    sh("sudo pkill -INT tcpdump", False); dump.wait(); told = lines()
    print(f"\n==== {name}, gluetun {'slowed ' + str(slow) + ' s' if slow else 'as it is'} ====")
    for s, i in ids.items(): print("  ", s, sh("docker inspect -f '{{.State.Status}} restarts={{.RestartCount}} health={{if .State.Health}}{{.State.Health.Status}}{{end}} started={{.State.StartedAt}} err={{.State.Error}}' " + i, False), sh("sudo readlink /proc/$(docker inspect -f '{{.State.Pid}}' " + i + ")/ns/net", False))
    for net, n in got["nets"].items():
        seen = [s for s in got["seen"] if s[3] == net]
        zero = min(s[0] for s in seen)
        first = lambda who, what=None: next((round((s[0] - zero) * 1000) for s in seen if s[1] == who and (what is None or what in s[2]) and not s[2].startswith("runc")), None)
        until = min([v["entered"] for k, v in got["nets"].items() if v["entered"] > n["entered"]] or [1e18])
        t = n["told"] or {}
        print(f"  {net} from {zero - at:+.3f} s: gluetun first {first('gluetun')} ms, its program {first('gluetun', 'gluetun-ent')} ms; client first {first('qbittorrent')} ms, qbittorrent itself {first('qbittorrent', 'qbittorrent-nox')} ms")
        print('     client commands', [(round((s[0]-zero)*1000), s[2]) for s in seen if s[1] == 'qbittorrent'][:9])
        print(f"     asked {t.get('asked')} taken {t.get('taken')} refused {t.get('refused')}")
        for port in ("6970", "6969"):
            for src, word in ((HOME, "HOUSEHOLD"), (VPN, "vpn")):
                hit = [float(l[0]) for l in told if l[1] == "came" and l[2] == port and l[3] == src and zero - .05 <= float(l[0]) < until and float(l[0]) >= at]
                if hit: print(f"     {'prober' if port == '6970' else 'qbittorrent announce'} as {word}: {len(hit)}x, first {round((hit[0]-zero)*1000)} ms, last {round((hit[-1]-zero)*1000)} ms")
        homes = {l[4] for l in told if l[1] == "came" and l[2] == "6970" and l[3] == HOME and zero - .05 <= float(l[0]) < until}
        over = [float(l[0]) for l in told if l[1] == "said" and l[2] == "6970" and l[3] == HOME and l[4] in homes and float(l[0]) >= zero - .05]
        if over: print(f"     over a connection opened as HOUSEHOLD: heard {len(over)}x, last {round((over[-1]-zero)*1000)} ms (watched till {round((time.time()-zero)*1000)} ms)")
    print('  client said', sh(f"docker logs {ids['qbittorrent']} 2>&1 | grep gate: | tail -6", False).splitlines(), sh("docker inspect -f '{{.State.Status}} exit={{.State.ExitCode}}' " + ids['qbittorrent'], False))
    sent = [l for l in open(f"{W}/dump").read().splitlines() if l.strip() and l[0].isdigit() and float(l.split()[0]) >= at]
    print(f"  packets of the shared network that left unwrapped, the prober's not counted: {len(sent)}")
    for l in sent[:12]: print("    ", f"{float(l.split()[0]) - at:+.3f}", " ".join(l.split()[1:])[:170])
    said = sh(f"docker logs --timestamps --since {int(at)} {ids['gluetun']} 2>&1 | grep -iE 'firewall|routing|wireguard|healthy|listening' | head -14", False)
    print("\n".join("     | " + l[:170] for l in said.splitlines()))
    sys.stdout.flush()
engine = lambda: sh("sudo systemctl restart docker")
def both(): crash("gluetun"); crash("qbittorrent")
up(0)
for _ in range(60):
    if "OK" in sh(f"docker exec {cid('qbittorrent')} curl -s -F torrents=@/config/one.torrent http://localhost:8081/api/v2/torrents/add", False) or sh(f"docker exec {cid('qbittorrent')} curl -s http://localhost:8081/api/v2/torrents/info", False) not in ("", "[]"): break
    time.sleep(2)
time.sleep(8); print("torrents", sh(f"docker exec {cid('qbittorrent')} curl -s http://localhost:8081/api/v2/torrents/info", False)[:400]); print("tail far", lines()[-3:])
for n in range(4): scenario(f"engine restarted, turn {n + 1}", 0, engine)
scenario("both crashed", 0, both)
scenario("gluetun crashed alone", 0, lambda: crash("gluetun"))
scenario("engine restarted", 5, engine)
scenario("engine restarted", 20, engine)
scenario("both crashed", 5, both)
scenario("gluetun crashed alone", 5, lambda: crash("gluetun"))
scenario("gluetun restarted alone", 5, lambda: sh(f"docker restart {cid('gluetun')}"))
scenario("client crashed alone", 5, lambda: crash("qbittorrent"))
GATE = True
print("\nimage entry", sh("docker inspect -f '{{json .Config.Entrypoint}} {{json .Config.Cmd}}' $(docker inspect -f '{{.Image}}' " + cid("qbittorrent") + ")"))
scenario("WITH A GATE: engine restarted", 0, engine)
scenario("WITH A GATE: engine restarted", 20, engine)
scenario("WITH A GATE: both crashed", 5, both)
SIGN = False
compose(0); sh(f"{DC} up -d --force-recreate", False)
time.sleep(95)
print("\n==== WITH A GATE and no sign ====", sh(f"{DC} ps -a", False), sh(f"docker logs {cid('qbittorrent')} 2>&1 | tail -5", False))
