"""Ask, from inside the network of each named container, for as long as it has one.

    asking.py <file that ends it> <containers as name=id,...> <targets as name=address:port,...>

Each network a process of a container is first seen in is entered at once, and every target
asked there without pause until the file is there. Prints `ready` once it looks, and at the end
one JSON document: each process seen, each network, and what every target answered in it.
"""

import ctypes
import errno
import json
import os
import select
import socket
import sys
import time

NETWORK = 0x40000000
NEVER_LONGER = 0.4
PAUSES = {"internet": 0.02}
PAUSE = 0.005
AGAIN = {"internet": 0.1, "core": 0.5}
NEW = 0.5
BESIDE = "beside"


def read(path):
    try:
        with open(path) as held:
            return held.read().strip()
    except OSError:
        return ""


def asked(entered, targets, ended, into, once):
    ctypes.CDLL(None, use_errno=True).setns(entered, NETWORK)
    told = {
        name: {"asked": 0, "taken": 0, "first": None, "last": None, "refused": {}}
        for name in targets
    }
    due = dict.fromkeys(targets, 0.0)
    waiting = {}
    poll = select.poll()

    def settled(name, began, failed):
        one = told[name]
        if failed:
            word = errno.errorcode.get(failed, str(failed))
            one["refused"][word] = one["refused"].get(word, 0) + 1
            return
        one["taken"] += 1
        one["first"] = one["first"] or time.time()
        one["last"] = time.time()
        due[name] = float("inf") if once else time.monotonic() + AGAIN.get(name, PAUSE * 4)

    while not os.path.exists(ended):
        now = time.monotonic()
        for name, target in targets.items():
            if due[name] > now:
                continue
            due[name] = now + PAUSES.get(name, PAUSE)
            asking = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
            asking.setblocking(False)
            told[name]["asked"] += 1
            came = asking.connect_ex(target)
            if came == errno.EINPROGRESS:
                waiting[asking.fileno()] = (asking, name, now)
                poll.register(asking, select.POLLOUT)
            else:
                settled(name, now, came)
                asking.close()
        for number, _ in poll.poll(2):
            asking, name, began = waiting.pop(number)
            poll.unregister(number)
            settled(name, began, asking.getsockopt(socket.SOL_SOCKET, socket.SO_ERROR))
            asking.close()
        for number in [n for n, one in waiting.items() if now - one[2] > NEVER_LONGER]:
            asking, _, _ = waiting.pop(number)
            poll.unregister(number)
            asking.close()
    with os.fdopen(into, "w") as out:
        json.dump(told, out)


def main():
    ended, containers, wanted = sys.argv[1:4]
    containers = dict(one.split("=") for one in containers.split(","))
    targets = {}
    for one in wanted.split(","):
        name, at = one.split("=")
        address, port = at.rsplit(":", 1)
        targets[name] = (address, int(port))
    ours = os.readlink("/proc/self/ns/net")
    known, fresh, unplaced, seen, networks, asking = set(), {}, {}, [], {}, []
    print("ready", flush=True)
    while not os.path.exists(ended):
        here = {one for one in os.listdir("/proc") if one.isdigit()}
        for pid in here - known:
            fresh[pid] = time.monotonic() + NEW
        known = here
        for pid in list(fresh):
            held = read(f"/proc/{pid}/cgroup")
            for name, whole in containers.items():
                if whole in held:
                    unplaced[pid] = [name, None]
            if pid in unplaced or not held or fresh[pid] < time.monotonic():
                del fresh[pid]
        for pid in list(unplaced):
            name, last = unplaced[pid]
            command = read(f"/proc/{pid}/comm")
            try:
                network = os.readlink(f"/proc/{pid}/ns/net")
                entered = os.open(f"/proc/{pid}/ns/net", os.O_RDONLY)
            except OSError:
                seen.append({"at": time.time(), "container": name, "pid": pid, "gone": True})
                del unplaced[pid]
                continue
            if (command, network) != last:
                unplaced[pid][1] = (command, network)
                seen.append(
                    {"at": time.time(), "container": name, "pid": pid, "command": command, "network": network}
                )
            if network == ours or network in networks:
                os.close(entered)
                continue
            networks[network] = {"container": name, "entered": time.time()}
            out, into = os.pipe()
            if os.fork() == 0:
                os.close(out)
                asked(entered, targets, ended, into, name == BESIDE)
                os._exit(0)
            os.close(into)
            os.close(entered)
            asking.append((network, out))
        time.sleep(0.0005)
    for network, out in asking:
        with os.fdopen(out) as told:
            whole = told.read()
        networks[network]["told"] = json.loads(whole) if whole else None
    print(json.dumps({"seen": seen, "networks": networks}), flush=True)


main()
