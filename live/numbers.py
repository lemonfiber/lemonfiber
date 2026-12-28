"""The numbers the generated dashboards hold, read twice: through Grafana, and from each service itself."""
import json, math, os, pathlib, re, time, urllib.error, urllib.request, wave

SEVEN = {
    "autobrr": ("autobrr", 9074, ("autobrr_irc_enabled_total", "autobrr_irc_connected_total", "autobrr_irc_healthy_total",
                                  "autobrr_filter_enabled_total", "autobrr_release_total", "autobrr_release_push_approved_total",
                                  "autobrr_release_push_rejected_total", "autobrr_release_push_error_total")),
    "caddy": ("caddy", 9180, ("caddy_http_requests_total", "caddy_http_requests_in_flight", "caddy_config_last_reload_successful")),
    "gatus": ("gatus", 8080, ("gatus_results_endpoint_success", "gatus_results_duration_seconds", "gatus_results_total")),
    "jellyfin": ("jellyfin-adapter", 8080, ("lemonfiber_jellyfin_streams", "lemonfiber_jellyfin_library_items")),
    "navidrome": ("navidrome-adapter", 8080, ("db_model_totals", "media_scan_last", "media_scans")),
    "traefik": ("traefik", 8082, ("traefik_entrypoint_requests_total", "traefik_open_connections", "traefik_config_last_reload_success")),
    "unpackerr": ("unpackerr", 5656, ("unpackerr_gauges", "unpackerr_counters")),
}
REQUESTS = {"caddy": "caddy_http_requests_total", "traefik": "traefik_entrypoint_requests_total"}
MEDIA = pathlib.Path("/work/media/media")
SAMPLE = re.compile(r'^([a-zA-Z_:][\w:]*)(?:\{(.*)\})?\s+(\S+)(?:\s+-?\d+)?$')
LABEL = re.compile(r'(\w+)="((?:[^"\\]|\\.)*)"')
ASKED = 20
TARGETS_OWN = ("job", "instance")


def under(node, key):
    if isinstance(node, dict) and key in node:
        yield node
    for one in node.values() if isinstance(node, dict) else node if isinstance(node, list) else []:
        yield from under(one, key)


def fetched(url):
    try:
        with urllib.request.urlopen(url, timeout=15) as answer:
            return answer.status, answer.read().decode(errors="replace")
    except urllib.error.HTTPError as why:
        return why.code, ""
    except OSError:
        return None, ""


def number(value):
    return isinstance(value, (int, float)) and math.isfinite(value)


def loopback(docker, service, port):
    for name in (f"lemonfiber-{service}-1", f"lemonfiber-{service}-fence-1"):
        for line in docker("port", name, f"{port}/tcp").splitlines():
            if line.startswith("127.0.0.1:"):
                return line
    return None


def page(docker, title):
    """Each sample the service's own page holds of its declared series: {(name, labels): value}."""
    service, port, series = SEVEN[title]
    at = loopback(docker, service, port)
    _, text = fetched(f"http://{at}/metrics") if at else (None, "")
    held = {}
    for line in text.splitlines():
        found = SAMPLE.match(line)
        if found and found[1] in series:
            held[found[1], frozenset(LABEL.findall(found[2] or ""))] = float(found[3])
    return held


def queries(board):
    waiting = list(board.get("panels", []))
    while waiting:
        panel = waiting.pop(0)
        waiting.extend(panel.get("panels", []))
        for target in panel.get("targets", []):
            if target.get("expr"):
                yield panel.get("title"), target["expr"]


def one(ask, expr):
    """The single number `expr` comes to through Grafana, or none."""
    _, error, series = ask(expr)
    value = series[0][1][-1] if not error and series and series[0][1] else None
    return value if number(value) else None


def kept_as(labels):
    """`labels` as the store keeps them: one the target sets itself stands under exported_, and an empty one is none."""
    return {(f"exported_{key}" if key in TARGETS_OWN else key, value) for key, value in labels if value}


def same(labels, shown):
    """Whether the store's series labelled `shown` is the page's labelled `labels`: every label, and no other."""
    return kept_as(labels) == {(key, value) for key, value in shown.items() if key not in (*TARGETS_OWN, "__name__")}


def differing(ask, before, after):
    """Each sample on both pages the store holds no value for between the two."""
    kept = {}
    for name in {name for name, _ in after}:
        _, _, series = ask(name)
        kept[name] = [(labels, values[-1]) for labels, values in series if values and number(values[-1])]
    wrong = []
    for (name, labels), late in after.items():
        early = before.get((name, labels))
        if early is None:
            continue
        low, high = sorted((early, late))
        slack = 1e-9 * max(1.0, abs(high))
        values = [value for shown, value in kept[name] if same(labels, shown)]
        if not any(low - slack <= value <= high + slack for value in values):
            wrong.append((name, sorted(labels), early, values, late))
    return wrong


def visited(docker, title):
    """Ask each port the proxy publishes on loopback but its metrics', ASKED times in all."""
    service, private, _ = SEVEN[title]
    ports = sorted({line.split("-> ")[1] for line in docker("port", f"lemonfiber-{service}-1").splitlines()
                    if "-> 127.0.0.1:" in line and not line.startswith(f"{private}/")})
    return sum(fetched(f"http://{ports[turn % len(ports)]}/")[0] is not None for turn in range(ASKED if ports else 0))


def counted(docker, title, name, kind, within, again=None):
    """What the service's page counts of `kind`, waited for until it is not nought."""
    until, value = time.time() + within, 0
    while time.time() < until:
        value = max([seen for (own, labels), seen in page(docker, title).items()
                     if own == name and any(which == kind for _, which in labels)], default=0)
        if value:
            break
        time.sleep(30)
        if again:
            docker("restart", again)
            time.sleep(10)
    return value


def film():
    """One film, there before the library that holds it is made, since only a scan finds it."""
    at = MEDIA / "movies" / "Probe Numbers (2020)"
    at.mkdir(parents=True, exist_ok=True)
    (at / "Probe Numbers (2020).mkv").write_bytes(b"\x1a\x45\xdf\xa3" + bytes(4096))


def given(title, ask, held, docker):
    """Something for the service to count, and whether it did."""
    if title == "navidrome":
        at = MEDIA / "music" / "Probe" / "Numbers"
        at.mkdir(parents=True, exist_ok=True)
        with wave.open(str(at / "one.wav"), "wb") as track:
            track.setnchannels(1); track.setsampwidth(2); track.setframerate(8000)
            track.writeframes(b"\0\0" * 8000)
        docker("restart", "lemonfiber-navidrome-1")
        tracks = counted(docker, title, "db_model_totals", "media", 300)
        held("navidrome counts the one track put in its library", tracks == 1, tracks)
    elif title == "jellyfin":
        films = counted(docker, title, "lemonfiber_jellyfin_library_items", "film", 420, "lemonfiber-jellyfin-adapter-1")
        held("jellyfin counts the one film put in its library", films == 1, films)
    elif title in REQUESTS:
        total = f"sum({REQUESTS[title]})"
        before = one(ask, total) or 0
        answered = visited(docker, title)
        until, after = time.time() + 180, before
        while after < before + answered and time.time() < until:
            time.sleep(20)
            after = one(ask, total) or 0
        held(f"{title} was asked {answered} times and the store counts them", answered > 0 and after >= before + answered, (before, after))
    else:
        print(f"  {title}: this step gives it nothing to count")


def judged(title, ask, boards, held, docker, began):
    """The service's dashboard, panel by panel, and the store against its own page."""
    _, _, series = SEVEN[title]
    board = boards.get(title)
    held(f"{title} has a dashboard", board is not None, sorted(boards) if board is None else "")
    asked = list(queries(board or {}))
    undrawn = [name for name in series if not any(re.search(rf"\b{name}\b", expr) for _, expr in asked)]
    held(f"{title}: every declared series is on its dashboard", not undrawn, undrawn)
    before = page(docker, title)
    time.sleep(75)
    empty = []
    for panel, expr in asked:
        status, error, drawn = ask(expr, instant=False)
        points = [value for _, values in drawn for value in values if number(value)]
        last = [values[-1] for _, values in drawn if values and number(values[-1])]
        print(f"  {title} / {panel}: {len(drawn)} series, {len(points)} points, last {last[:6]}")
        if status != 200 or error or not points:
            empty.append((panel, status, error))
    held(f"{title}: every panel holds numbers", bool(asked) and not empty, empty)
    now, wrong = {}, []
    for _ in range(4):
        now = page(docker, title)
        wrong = differing(ask, before, now)
        if now and not wrong:
            break
        before = now
        time.sleep(75)
    silent = [name for name in series if not any(own == name for own, _ in now)]
    held(f"{title}: its own page holds every declared series", bool(now) and not silent, silent)
    held(f"{title}: Grafana shows what its own page says, {len(now)} samples", bool(now) and not wrong, wrong)
    told = {}
    for name in series:
        low, high = (one(ask, f"{side}({side}_over_time({name}[30m]))") for side in ("min", "max"))
        moved = one(ask, f"max(max_over_time({name}[30m]) - min_over_time({name}[30m]))")
        first = one(ask, f"min(min_over_time(timestamp({name})[30m:5s]))")
        told[name] = {"moved": bool(moved), "lowest": low, "highest": high,
                      "first_after_s": round(first - began) if first and began else first}
    if title == "gatus":
        status, text = fetched(f"http://{loopback(docker, 'gatus', 8080)}/api/v1/endpoints/statuses")
        if status == 200:
            watched = len(json.loads(text))
            _, _, shown = ask("gatus_results_endpoint_success")
            held("gatus: one result for each service it watches", watched > 0 and len(shown) == watched, (watched, len(shown)))
        else:
            print("  gatus does not list what it watches without signing in:", status)
    return told


def summed(told, absent):
    """What was read of each service, said also where the time ran out before the last."""
    print("NUMBERS PER SERVICE")
    for title, series in told.items():
        for name, seen in series.items():
            print(f"  {title} {name}: {json.dumps(seen)}")
    print("NOT IN THIS RUN:", absent or "none")
    print("NOT READ TO THE END:", [title for title in SEVEN if title not in told and title not in absent] or "none")


def read(ask, boards, held, docker, ran, began=None):
    running = set(docker("ps", "--format", "{{.Names}}").splitlines())
    _, said = ran("metrics", "show")
    sharing = {one["service"] for report in under(said, "targets") for one in report["targets"]
               if isinstance(one, dict) and one.get("state") != "unmonitored"}
    print("the core reads:", sorted(sharing))
    told, absent = {}, []
    try:
        for title, (service, _, _) in SEVEN.items():
            if f"lemonfiber-{service}-1" not in running or not {title, service} & sharing:
                absent.append(title)
                continue
            try:
                given(title, ask, held, docker)
                told[title] = judged(title, ask, boards, held, docker, began)
            except Exception as why:
                held(f"{title}: its numbers were read to the end", False, repr(why))
    finally:
        summed(told, absent)
    held("a service of the seven shares its numbers", bool(told))
    if "traefik" in os.environ.get("PROOF_SERVICES", "").split():
        held("all seven share their numbers", not absent, absent)
