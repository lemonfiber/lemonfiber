"""What went over the wire around each request Jellyfin refused a session or a sign-in, no secret of it printed."""
import collections, datetime, hashlib, re, subprocess, sys

if sys.argv[1] == "follow":
    import os, time
    os.makedirs("/tmp/logs", exist_ok=True)
    held = set()
    while True:
        said = subprocess.run(["docker", "ps", "-a", "--format", "{{.ID}} {{.Names}}"], capture_output=True, text=True).stdout
        for line in said.splitlines():
            one, name = line.split(" ", 1)
            if one not in held and re.search(r"jellyfin(-adapter)?-1$", name):
                held.add(one)
                subprocess.Popen(["docker", "logs", "-f", "--timestamps", one], stdout=open(f"/tmp/logs/{int(time.time())}-{name.split('/')[-1]}-{one}", "w"), stderr=subprocess.STDOUT)
        time.sleep(0.2)

HEAD = re.compile(r"^(\d{4}-\d\d-\d\d \d\d:\d\d:\d\d\.\d+)\s.*?IP (\d+\.\d+\.\d+\.\d+)\.(\d+) > (\d+\.\d+\.\d+\.\d+)\.(\d+): .*?seq (\d+)(?::(\d+))?")
mark = lambda token: hashlib.sha256(token.encode()).hexdigest()[:6]
events, seen, asked, packet = [], set(), {}, None


def took(head, body):
    if not head:
        return
    at, src, sport, dst, dport, *seq = head
    text = "\n".join(body)
    key = (src, sport, dst, dport, *seq, len(text))
    if key in seen:
        return
    seen.add(key)
    when = datetime.datetime.fromisoformat(at)
    line = re.search(r"\b(GET|POST|DELETE|PUT) (/\S*) HTTP/1", text)
    if line:
        token = re.search(r'Token="?([0-9a-f]{20,})', text)
        device = re.search(r'DeviceId="([^"]*)"', text)
        what = f"{line[1]} {line[2].split('?')[0]}" + (f" token {mark(token[1])}" if token else "") + (f" device {device[1][:14]}" if device else "")
        asked[(src, sport, dst, dport)] = what
        events.append((when, f"{src}:{sport} -> {dst}:{dport}  {what}", None, what))
        return
    status = re.search(r"HTTP/1\.1 (\d{3})", text)
    if status:
        to = asked.get((dst, dport, src, sport), "?")
        opened = re.search(r'"AccessToken":"([0-9a-f]{20,})"', text)
        said = f"  opens {mark(opened[1])}" if opened else ""
        failure = re.search(r'"(?:kind|failure|error)":\s*"?[\w {:"-]{0,80}', text)
        events.append((when, f"{dst}:{dport} <- {src}:{sport}  {status[1]} to {to}{said}{'  ' + failure[0] if failure and sport == '8080' else ''}", int(status[1]), to))


pipe = subprocess.Popen(["sudo", "tcpdump", "-r", "/tmp/wire.pcap", "-nn", "-tttt", "-A"], stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True, errors="replace")
head, body = None, []
for line in pipe.stdout:
    found = HEAD.match(line)
    if found:
        took(head, body)
        head, body = found.groups(), []
    elif re.match(r"^\d{4}-\d\d-\d\d ", line):
        took(head, body)
        head, body = None, []
    else:
        body.append(line.rstrip("\n"))
took(head, body)
events.sort(key=lambda one: one[0])
print("events:", len(events), "statuses:", collections.Counter(one[2] for one in events if one[2]))
bad = [one[0] for one in events if one[2] in (401, 403) and (" token " in one[3] or "AuthenticateByName" in one[3])]
print("refused with a token or at a sign-in:", len(bad))
shown = -1
for turn, at in enumerate(bad[-12:]):
    print(f"==== refusal {turn}, {at}")
    for index, one in enumerate(events):
        if index > shown and -8 <= (one[0] - at).total_seconds() <= 3 and not re.search(r"/(System/Info/Public|Users/Public|health)\b", one[3]):
            shown = index
            print(one[0].time(), one[1][:230])
