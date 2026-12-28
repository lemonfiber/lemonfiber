"""From inside every network a process of either container is seen in: connect to the far side
without pause, keep the first connection that opens and go on talking over it."""
import ctypes, errno, json, os, select, socket, sys, time
ended, wanted = sys.argv[1], dict(one.split("=") for one in sys.argv[2].split(","))
FAR = ("198.51.100.10", 6970)

def read(path):
    try:
        with open(path) as f: return f.read().strip()
    except OSError: return ""

def asked(fd, out):
    ctypes.CDLL(None, use_errno=True).setns(fd, 0x40000000)
    told = {"asked": 0, "taken": 0, "refused": {}, "ports": [], "kept": None}
    kept, last, due, waiting, poll = None, 0, 0, {}, select.poll()
    def settle(s, failed):
        nonlocal kept, due
        if failed:
            w = errno.errorcode.get(failed, str(failed)); told["refused"][w] = told["refused"].get(w, 0) + 1
            s.close(); return
        told["taken"] += 1; due = time.monotonic() + 0.02
        if kept is None: kept = s; told["kept"] = s.getsockname()[1]
        else: s.close()
    names, look = socket.socket(socket.AF_INET, socket.SOCK_DGRAM), 0; names.setblocking(False)
    six = []
    while not os.path.exists(ended):
        now = time.monotonic()
        if now - look > 0.03:
            look = now; told["names"] = told.get("names", 0) + 1
            try: names.sendto(os.urandom(2) + b"\1\0\0\1\0\0\0\0\0\0" + b"\x08%08x\3far\7example\0\0\1\0\1" % told["names"], ("127.0.0.11", 53))
            except OSError: pass
            s = socket.socket(socket.AF_INET6); s.setblocking(False); r = s.connect_ex(("2001:db8:51::10", 6970))
            w = errno.errorcode.get(r, str(r)); told["six"] = told.get("six", {}); told["six"][w] = told["six"].get(w, 0) + 1
            six.append(s)
            if len(six) > 10: six.pop(0).close()
        if due <= now:
            due = now + 0.005; s = socket.socket(); s.setblocking(False); told["asked"] += 1
            r = s.connect_ex(FAR)
            if r == errno.EINPROGRESS: waiting[s.fileno()] = (s, now); poll.register(s, select.POLLOUT)
            else: settle(s, r)
        if kept is not None and now - last > 0.1:
            last = now
            try: kept.send(b"x")
            except OSError: pass
        for n, _ in poll.poll(2):
            s, _ = waiting.pop(n); poll.unregister(n); settle(s, s.getsockopt(socket.SOL_SOCKET, socket.SO_ERROR))
        for n in [n for n, w in waiting.items() if now - w[1] > 0.4]:
            s, _ = waiting.pop(n); poll.unregister(n); s.close()
    os.write(out, json.dumps(told).encode()); os._exit(0)

ours, known, fresh, seen, nets, last, live = os.readlink("/proc/self/ns/net"), set(), {}, [], {}, {}, []
print("ready", flush=True)
while not os.path.exists(ended):
    here = {p for p in os.listdir("/proc") if p.isdigit()}
    for p in here - known: fresh[p] = time.monotonic() + 0.5
    known = here
    for p in list(fresh):
        held = read(f"/proc/{p}/cgroup")
        for name, whole in wanted.items():
            if whole in held: last[p] = [name, None]
        if p in last or not held or fresh[p] < time.monotonic(): del fresh[p]
    for p in list(last):
        comm = read(f"/proc/{p}/comm")
        try: net = os.readlink(f"/proc/{p}/ns/net"); fd = os.open(f"/proc/{p}/ns/net", os.O_RDONLY)
        except OSError: del last[p]; continue
        if (comm, net) != last[p][1]:
            last[p][1] = (comm, net)
            seen.append([time.time(), last[p][0], comm, net])
        if net == ours or net in nets: os.close(fd); continue
        nets[net] = {"entered": time.time()}
        r, w = os.pipe()
        if os.fork() == 0: os.close(r); asked(fd, w)
        os.close(w); os.close(fd); live.append((net, r))
    time.sleep(0.0005)
for net, r in live:
    whole = b""
    while part := os.read(r, 65536): whole += part
    nets[net]["told"] = json.loads(whole) if whole else None
print(json.dumps({"seen": seen, "nets": nets}), flush=True)
