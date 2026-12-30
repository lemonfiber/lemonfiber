"""An undo onto older data in which lemonfiber's own account has another password: turned back, with nobody let in meanwhile."""
import sys
sys.argv = ["shut.py", "none", sys.argv[2]]
exec(open("probe/stack.py").read().split('if sys.argv[1] == "fresh":')[0])
OLDER, OTHER = "aefb67e6a7ff1debdd154a78a7bbb780fd0c873d8639210a7f6a2016ad2b35db", "another-password-of-this-test"
MINE = {"jellyfin", "jellyfin-adapter"}


def version():
    said = http(DOOR + "/System/Info/Public", timeout=5)[1]
    return said.get("Version") if isinstance(said, dict) else None


def held():
    """What the adapter holds of the administrator; never printed."""
    listed = shell("sudo", "find", str(ROOT), "-path", "*/config/jellyfin-adapter/upstream.json", "-type", "f").split()
    kept = json.loads(shell("sudo", "cat", listed[0]))
    print("::add-mask::" + kept["password"], flush=True)
    return kept["username"], kept["password"]


def changed(name, was, now, when):
    status, token, who = signed(name, was)
    if status == 200:
        status = http(f"{DOOR}/Users/Password?userId={who}", "POST", {"CurrentPw": was, "NewPw": now}, token)[0]
    must(f"{when}: the server takes the other password of {name}", signed(name, now)[0] == 200, str(status))
    must(f"{when}: and refuses the one it had", signed(name, was)[0] != 200)


def played(name):
    token, who = signed(name, PASS[name])[1:]
    page = http(DOOR + f"/Items?userId={who}&Recursive=true&IncludeItemTypes=Movie&Filters=IsPlayed", token=token)[1]
    return sorted(one["Name"] for one in page["Items"])


def marked(name, at):
    token, who = signed(name, PASS[name])[1:]
    item = http(DOOR + f"/Items?userId={who}&Recursive=true&IncludeItemTypes=Movie&SortBy=SortName&StartIndex={at}&Limit=1", token=token)[1]["Items"][0]
    http(DOOR + f"/UserPlayedItems/{item['Id']}?userId={who}", "POST", {}, token=token)
    return item["Name"]


class Reach:
    """Where the older media server could be reached from, each time it was seen running."""

    def __init__(self):
        self.over, self.seen, self.beside = threading.Event(), set(), set()
        self.asking = threading.Thread(target=self.ask)
        self.asking.start()

    def ask(self):
        while not self.over.is_set():
            for name in shell("docker", "ps", "--format", "{{.Names}}").split():
                try:
                    one = json.loads(shell("docker", "inspect", name))[0]
                except (ValueError, IndexError):
                    continue
                if OLDER not in one["Config"]["Image"]:
                    continue
                net = one["NetworkSettings"]
                bound = tuple(sorted({at["HostIp"] for ports in (net.get("Ports") or {}).values() for at in ports or []}))
                self.seen.add((bound, tuple(sorted(net.get("Networks") or {})), one["HostConfig"]["NetworkMode"]))
                for network in net.get("Networks") or {}:
                    try:
                        inside = json.loads(shell("docker", "network", "inspect", network))[0]["Containers"]
                    except (ValueError, IndexError, KeyError):
                        continue
                    for other in inside.values():
                        labels = shell("docker", "inspect", other["Name"], "--format", '{{index .Config.Labels "com.docker.compose.service"}}')
                        self.beside.add(labels)
            time.sleep(0.2)

    def done(self):
        self.over.set()
        self.asking.join()
        seen("the older media server ran on (addresses, networks, mode)", sorted(self.seen, key=str))
        seen("beside it on its networks", sorted(self.beside))
        must("the older media server came on", bool(self.seen))
        must("it was published on this machine alone", all(at in ("127.0.0.1", "::1") for bound, _, _ in self.seen for at in bound), self.seen)
        must("nothing but its own adapter was beside it", self.beside <= MINE, self.beside)


set_up(TEN)
shelves()
seen("scan on 10.11.11: seconds", scanned(owner()[0]))
for name in PASS:
    must(f"{name} is invited", run(TEN, "invite", name)[0] == 0)
    claimed(name)
marked("ana", 0)
used("10.11.11")
keeper(TEN, "10.11.11")
admin, word = held()
changed(admin, word, OTHER, "10.11.11, before the update")

code, said, printed = run(TWELVE, "update", "stack")
approvals = sorted({a for n in walk(said) if isinstance(n, dict) for a in n.get("approvals") or [] if isinstance(a, str)})
code, said, printed = run(TWELVE, "update", "stack", "--confirm", *(w for a in approvals for w in ("--approve", a)))
unsettled = [one for n in walk(said) if isinstance(n, dict) for one in n.get("unsettled") or [] if isinstance(one, dict)]
seen("what the update could not do while its account was refused", [(one.get("step"), one.get("why")) for one in unsettled])
must("the stack's update to 12.4", version() == "12.4.0" and code in (0, 1), (version(), code, told(said, printed)))
must("it names the gate's routes and nothing else as not done", [one.get("step") for one in unsettled] == ["The request gate's routes"], (code, unsettled))
must("and says what does them", all((one.get("remedy") or {}).get("detail") == "lemonfiber seed" for one in unsettled), unsettled)
print(printed[-3000:])
seen("answers through the door after", answering())
changed(admin, OTHER, word, "12.4, after the update")
code, said, printed = run(TWELVE, "seed")
must("seed, as the update says", code == 0, told(said, printed))
used("12.4 before the undo")
keeper(TWELVE, "12.4 after the update")
later = marked("ana", 5)
before = played("ana")
must("a film watched after the update counts", later in before and len(before) == 2, before)

code, said, printed = run(TWELVE, "history")
stamp = next((n.get("at") or n.get("stamp") for n in walk(said) if isinstance(n, dict) and isinstance(n.get("update"), dict) and n["update"].get("plugin") == "jellyfin"), None)
if not must("the history offers the update to go back on", bool(stamp), printed[:1500]):
    finish()
watching, reach = Watching(), Reach()
code, said, printed = run(TWELVE, "undo", str(stamp))
reach.done()
watching.done()
print(printed[-4000:])
must("the undo is refused", code != 0, code)
for words in ("does not open in the older data with the password lemonfiber holds for it", "undoing this update again ends the same way", "is on again, with its data, so nothing was changed", "Install the version you want with lemonfiber plugin update jellyfin and its source"):
    must(f"it says: {words}", words in " ".join(printed.split()), printed[-2500:])
through = {answer[1] for _, what, answer in watching.lines if what == "door, public info" and answer[0] == 200}
must("only 12.4 ever answered the household", through and all(one[0] == "12.4.0" for one in through), through)
seen("answers through the door after", answering())
must("12.4 runs again", version() == "12.4.0", version())
must("with what was stored since the update", played("ana") == before, played("ana"))
used("12.4 after the undo that was turned back")
standing(TWELVE, "12.4 after the undo that was turned back")
keeper(TWELVE, "12.4 after the undo that was turned back")
finish()
