"""The far side: answers a tracker's announce on 6969, holds whatever connects on 6970, hears
name lookups on 53, and writes down when each came, from which address, and what said it."""
import re, select, socket, sys, time
out = open(sys.argv[1], "a", buffering=1)
held, doors, asks, poll = {}, {}, {}, select.epoll()
for family, at in ((socket.AF_INET, "198.51.100.10"), (socket.AF_INET6, "2001:db8:51::10")):
    for port in (6969, 6970):
        s = socket.socket(family); s.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
        s.bind((at, port)); s.listen(4096); s.setblocking(False); doors[s.fileno()] = (s, port); poll.register(s, select.EPOLLIN)
    s = socket.socket(family, socket.SOCK_DGRAM); s.bind((at, 53)); s.setblocking(False); asks[s.fileno()] = s; poll.register(s, select.EPOLLIN)
while True:
    for n, _ in poll.poll():
        if n in asks:
            said, who = asks[n].recvfrom(4096)
            print(f"{time.time():.4f} came 53 {who[0]} {who[1]} -", file=out); continue
        if n in doors:
            s, port = doors[n]
            try: c, who = s.accept()
            except OSError: continue
            c.setblocking(False); held[c.fileno()] = (c, port, who); poll.register(c, select.EPOLLIN)
            print(f"{time.time():.4f} came {port} {who[0]} {who[1]} -", file=out); continue
        c, port, who = held[n]
        try: said = c.recv(4096)
        except OSError: said = b""
        if said:
            agent = re.search(rb"User-Agent: ([A-Za-z]+)", said) if port == 6969 else None
            print(f"{time.time():.4f} said {port} {who[0]} {who[1]} {agent.group(1).decode() if agent else '-'}", file=out)
            if port == 6969:
                body = b"d8:intervali30e12:min intervali5e5:peers0:e"
                try: c.sendall(b"HTTP/1.0 200 OK\r\nContent-Length: %d\r\n\r\n" % len(body) + body)
                except OSError: pass
                said = b""
        if not said: poll.unregister(n); c.close(); del held[n]
