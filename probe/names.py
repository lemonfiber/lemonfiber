"""Which names 12.4 calls equal, and what is left where two accounts of a 10.11.11 are."""
import glob, os, sqlite3, time
from server import JELLYFIN_10, JELLYFIN_12, Server, docker, seen
import room
from room import ROOT, sh, told, up, watched_over

PAIRS = [("ana", "Ana"), ("rené", "RENÉ"), ("straße", "STRASSE"), ("ıda", "Ida"), ("ſam", "Sam"), ("οδός", "ΟΔΌΣ"), ("ǆo", "ǅo"), ("jose\u0301", "josé")]


def database(at=""):
    return next(p for p in glob.glob(f"{ROOT}/config{at}/data/*.db") if "jellyfin" in os.path.basename(p))


def asked(sql, *values, at=""):
    with sqlite3.connect(database(at)) as held:
        return held.execute(sql, values).fetchall()


for one in ("media/films", "media/tv", "config", "cache"):
    os.makedirs(f"{ROOT}/{one}")
server = Server()
up(JELLYFIN_10)
server.answers()
server.first_run("owner", room.WORD)
for first, second in PAIRS:
    both = [server.call("/Users/New", "POST", {"Name": name}, token=server.key)[0] for name in (first, second)]
    seen(f"10.11.11 makes {first!r} and then {second!r}", both)
docker("stop", "-t", "60", "server")
seen("10.11.11 holds", [row[0] for row in asked("select Username from Users")])
sh(f"cp -a {ROOT}/config {ROOT}/config-pair; cp -a {ROOT}/cache {ROOT}/cache-pair; cp -a {ROOT}/config {ROOT}/config-kept; cp -a {ROOT}/cache {ROOT}/cache-kept")

print("=== what 12.4 makes of each name")
began = time.time()
up(JELLYFIN_12)
ready = watched_over(began, 120)
seen("12.4 on those names: seconds, or none", ready)
told(("[ERR]", "[FTL]", "UNIQUE"), 10)
docker("stop", "-t", "60", "server")
if ready:
    for name, normal in asked("select Username, NormalizedUsername from Users"):
        seen(f"12.4 keeps {name!r} as", repr(normal))

print("=== two accounts whose names differ only in capitals")
with sqlite3.connect(database("-pair")) as held:
    held.execute("update Users set Username = 'OWNER2' where Username = 'ana'")
    held.execute("update Users set Username = 'Owner2' where Username = 'rené'")
seen("the pair", [row[0] for row in asked("select Username from Users where lower(Username) = 'owner2'", at="-pair")])
for turn in ("first", "second"):
    began = time.time()
    up(JELLYFIN_12, "-pair")
    seen(f"the pair, 12.4, {turn} start: seconds, or none", watched_over(began, 90))
    told(("[ERR]", "[FTL]", "UNIQUE", "ollback", "estor"), 25)
    seen(f"the pair, 12.4, {turn} start: the engine's word", docker("inspect", "server", "--format", "{{.State.Status}} exit {{.State.ExitCode}}"))
    seen(f"the pair, 12.4, {turn} start: /Users/Public, /health", (server.call("/Users/Public")[0], server.call("/health", raw=True)))
    docker("stop", "-t", "60", "server")
for at in ("-pair", "-kept"):
    began = time.time()
    up(JELLYFIN_10, at)
    seen(f"10.11.11 on {at}: seconds, or none", watched_over(began, 90))
    seen(f"10.11.11 on {at}: /Users/Public, the owner", (server.call("/Users/Public")[0], server.signed("owner", room.WORD)[0]))
    docker("stop", "-t", "60", "server")
