"""The far side: answers a tracker's announce on 6969, holds whatever connects on 6970, and
writes down when each came, from which address, and when it last said something."""
import select, socket, sys, time
out = open(sys.argv[1], "a", buffering=1)
held, doors = {}, {}
for port in (6969, 6970):
    s = socket.socket(); s.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
    s.bind(("198.51.100.10", port)); s.listen(4096); s.setblocking(False); doors[s.fileno()] = (s, port)
poll = select.epoll()
for n in doors: poll.register(n, select.EPOLLIN)
while True:
    for n, _ in poll.poll():
        if n in doors:
            s, port = doors[n]
            try: c, who = s.accept()
            except OSError: continue
            c.setblocking(False); held[c.fileno()] = (c, port, who); poll.register(c, select.EPOLLIN)
            print(f"{time.time():.4f} came {port} {who[0]} {who[1]}", file=out)
            continue
        c, port, who = held[n]
        try: said = c.recv(4096)
        except OSError: said = b""
        if said:
            print(f"{time.time():.4f} said {port} {who[0]} {who[1]}", file=out)
            if port == 6969:
                body = b"d8:intervali30e12:min intervali5e5:peers0:e"
                try: c.sendall(b"HTTP/1.0 200 OK\r\nContent-Length: %d\r\n\r\n" % len(body) + body)
                except OSError: pass
                said = b""
        if not said:
            poll.unregister(n); c.close(); del held[n]
