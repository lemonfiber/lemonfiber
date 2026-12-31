"""An undo onto older data in which somebody administers the server who does not now, behind an adapter that switches no administrator off: refused, with nobody let in meanwhile."""
import sys
sys.argv = ["shut.py", "none", sys.argv[2]]
exec(open("probe/stack.py").read().split('if sys.argv[1] == "fresh":')[0])
OLD, OLDER = "bin/old", "aefb67e6a7ff1debdd154a78a7bbb780fd0c873d8639210a7f6a2016ad2b35db"
MINE = {"jellyfin", "jellyfin-adapter"}


def version():
    said = http(DOOR + "/System/Info/Public", timeout=5)[1]
    return said.get("Version") if isinstance(said, dict) else None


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


def person(name, word, administers=False):
    """An account the owner makes on the server itself: the older adapter takes no invitation."""
    token = owner()[0]
    status, made = http(DOOR + "/Users/New", "POST", {"Name": name, "Password": word}, token)
    must(f"{name} has an account", status == 200 and signed(name, word)[0] == 200, status)
    if administers:
        rules(made["Id"], IsAdministrator=True)


def rules(who, **changed):
    """The rules of the account `who`, changed by the owner."""
    token = owner()[0]
    held = http(f"{DOOR}/Users/{who}", token=token)[1]["Policy"]
    status = http(f"{DOOR}/Users/{who}/Policy", "POST", {**held, **changed}, token)[0]
    must(f"the server takes {changed}", status in (200, 204), status)


def account(name):
    """The account of `name`, as the server itself says it to the owner."""
    return next(one for one in http(DOOR + "/Users", token=owner()[0])[1] if one["Name"] == name)


def bea(when, word, refused, administers):
    """What the server takes of Bea, and whether she administers it, asked of the server itself."""
    status, token, who = signed("Bea", word)
    must(f"{when}: bea signs in with the password she has now", status == 200, status)
    for older in refused:
        must(f"{when}: the older password opens nothing", signed("Bea", older)[0] == 401, signed("Bea", older)[0])
    policy = account("Bea")["Policy"]
    must(f"{when}: bea {'administers' if administers else 'does not administer'} the server, as it says itself", policy["IsAdministrator"] is administers, policy["IsAdministrator"])
    must(f"{when}: her account is on", policy["IsDisabled"] is False)
    if status == 200:
        may = http(DOOR + "/ScheduledTasks", token=token)[0]
        must(f"{when}: and what an administrator alone may read answers her so", (may == 200) is administers, may)


BEFORE, NOW = "a-test-password-of-bea", "another-test-password-of-bea"
WHY = ("Bea administers jellyfin in the older data and must not come back that way", "adapter of that version does not take that from an account", "undoing this update again ends the same way, also once jellyfin was updated")
ON = "is on again, with its data, so nothing was changed"
WAY = ("Any update of jellyfin, the one named here among them, replaces the version kept and the older data kept with it", "Install the version you want with lemonfiber plugin update jellyfin and its source")

set_up(OLD)
shelves()
seen("scan on 10.11.11: seconds", scanned(owner()[0]))
for name in PASS:
    person(name, PASS[name])
person("Bea", BEFORE, administers=True)
marked("ana", 0)
used("10.11.11", at_seerr=False)
keeper(OLD, "10.11.11")
bea("10.11.11", BEFORE, (), True)

code, said, printed = run(TWELVE, "update", "stack")
approvals = sorted({a for n in walk(said) if isinstance(n, dict) for a in n.get("approvals") or [] if isinstance(a, str)})
code, said, printed = run(TWELVE, "update", "stack", "--confirm", *(w for a in approvals for w in ("--approve", a)))
must("the stack's update to 12.4", version() == "12.4.0" and code == 0, (version(), code, told(said, printed)))
print(printed[-3000:])
seen("answers through the door after", answering())
bea("12.4 after the update", BEFORE, (), True)
status, token, who = signed("Bea", BEFORE)
status = http(f"{DOOR}/Users/Password?userId={who}", "POST", {"CurrentPw": BEFORE, "NewPw": NOW}, token)[0]
must("bea takes another password", status in (200, 204), status)
rules(account("Bea")["Id"], IsAdministrator=False)
bea("12.4 before the undo", NOW, (BEFORE,), False)
used("12.4 before the undo", at_seerr=False)
keeper(TWELVE, "12.4 before the undo")
later = marked("ana", 5)
before = played("ana")
must("a film watched after the update counts", later in before and len(before) == 2, before)

code, said, printed = run(TWELVE, "history")
stamp = next((n.get("at") or n.get("stamp") for n in walk(said) if isinstance(n, dict) and isinstance(n.get("update"), dict) and n["update"].get("plugin") == "jellyfin"), None)
if not must("the history offers the update to go back on", bool(stamp), printed[:1500]):
    finish()
for turn in ("the undo", "the undo asked again"):
    watching, reach = Watching(), Reach()
    code, said, printed = run(TWELVE, "undo", str(stamp))
    reach.done()
    watching.done()
    print(printed[-4000:])
    must(f"{turn} is refused", code != 0, code)
    for words in (*WHY, ON, *WAY):
        must(f"{turn} says: {words}", words in " ".join(printed.split()), printed[-2500:])
    through = {answer[1] for _, what, answer in watching.lines if what == "door, public info" and answer[0] == 200}
    must(f"{turn}: only 12.4 ever answered the household", through and all(one[0] == "12.4.0" for one in through), through)
    seen("answers through the door after", answering())
    must(f"{turn}: 12.4 runs again", version() == "12.4.0", version())
    must(f"{turn}: with what was stored since the update", played("ana") == before, played("ana"))
    bea(f"12.4 after {turn}", NOW, (BEFORE,), False)
used("12.4 after both", at_seerr=False)
standing(TWELVE, "12.4 after both")
keeper(TWELVE, "12.4 after both")
finish()
