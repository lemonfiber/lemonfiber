"""What the personal link's adapter half rests on: the log read whole, a reset cut off after every step, locks, and accounts made and removed."""
import json, sys, time, traceback
from server import EMBY, JELLYFIN_10, JELLYFIN_12, Server, docker, seen, started

INVALID = "Jellyfin.Server.Implementations.Users.InvalidAuthProvider"
OLD, NEW = "the-older-one-1", "set-by-the-reset-2"
OWNER, OWNERS = "owner", "a-word-of-the-owner-0"


def guarded(what, act):
    try:
        act()
    except Exception as why:
        seen(f"FAILED {what}", f"{why!r} {traceback.format_exc()[-700:]}")


class Asking:
    def __init__(self, name, kind):
        self.name, self.kind, self.on = name, kind, Server(kind)
        self.own = None

    def say(self, what, answer):
        seen(f"{self.name}: {what}", answer)

    def tried(self, who, word):
        body = {"Username": who, "Pw": word}
        status, said = self.on.call("/Users/AuthenticateByName", "POST", body, device=f"try-{who}")
        token = said.get("AccessToken") if isinstance(said, dict) else None
        if token:
            self.on.call("/Sessions/Logout", "POST", token=token)
        return status if token or isinstance(said, dict) else (status, said)

    def opens(self, who):
        return {word or "empty": self.tried(who, word) for word in ("", OLD, NEW)}

    def held(self, who):
        policy = self.on.user(who)["Policy"]
        return {key: policy.get(key) for key in ("IsAdministrator", "IsDisabled", "AuthenticationProviderId", "InvalidLoginAttemptCount", "LoginAttemptsBeforeLockout", "LockedOutDate")}

    def policy(self, who, **fields):
        return self.on.call(f"/Users/{who}/Policy", "POST", {**self.on.user(who)["Policy"], **fields}, token=self.on.key)

    def me(self, who, token):
        return self.on.call("/Users/Me" if self.kind == "jellyfin" else f"/Users/{who}", token=token)[0]

    def entries(self, query):
        status, said = self.on.call(f"/System/ActivityLog/Entries?{query}", token=self.on.key)
        return (status, said.get("TotalRecordCount"), said.get("Items", [])) if isinstance(said, dict) else (status, said, [])


def steps(ask, state):
    """The reset as the adapter makes it, one call at a time."""
    who = state["id"]
    out = []
    if ask.kind == "jellyfin":
        if state["admin"]:
            out.append(("the right away", lambda: ask.policy(who, IsAdministrator=False)[0]))
        out.append(("own provider and off", lambda: ask.policy(who, AuthenticationProviderId=ask.own, IsDisabled=True)[0]))
        out.append(("password", lambda: ask.on.word(who, NEW)))
        out.append(("on", lambda: ask.policy(who, IsDisabled=False, InvalidLoginAttemptCount=0)[0]))
        if state["admin"]:
            out.append(("the right back", lambda: ask.policy(who, IsAdministrator=True)[0]))
    else:
        out.append(("password", lambda: ask.on.word(who, NEW)))
        out.append(("on and no lock", lambda: ask.policy(who, IsDisabled=False, InvalidLoginAttemptCount=0, LockedOutDate=0)[0]))
    return out


def resets(ask):
    far = 4_000_000_000_000
    kinds = {
        "plain": {},
        "off": {"IsDisabled": True},
        "administrator": {"IsAdministrator": True},
        "held": {"AuthenticationProviderId": INVALID, "LoginAttemptsBeforeLockout": -1} if ask.kind == "jellyfin" else {"LockedOutDate": far},
        "held administrator": {"IsAdministrator": True, **({"AuthenticationProviderId": INVALID} if ask.kind == "jellyfin" else {"LockedOutDate": far})},
        "no password": {},
    }
    for label, fields in kinds.items():
        most = 6
        for cut in range(1, most):
            name = f"r{label[:3]}{label.count(' ')}{cut}".replace(" ", "")
            who = ask.on.made(name, None if label == "no password" else OLD)
            token = ask.on.signed(name, "" if label == "no password" else OLD, "television")[1]
            wrote = ask.policy(who, **fields) if fields else "nothing"
            state = {"id": who, "admin": bool(fields.get("IsAdministrator"))}
            todo = steps(ask, state)
            if cut > len(todo):
                break
            did = [(said, act()) for said, act in todo[:cut]]
            ask.say(f"reset {label}, cut after {cut} of {len(todo)}", {"wrote": wrote if isinstance(wrote, str) else wrote[0], "did": did, "opens": ask.opens(name), "television": ask.me(who, token) if token else "no token", "is": ask.held(who)})
            again = [(said, act()) for said, act in steps(ask, state)]
            ask.say(f"reset {label}, cut after {cut}, the same again", {"did": again, "opens": ask.opens(name), "television": ask.me(who, token) if token else "no token", "is": ask.held(who)})
    who = ask.on.made("backwards", OLD)
    if ask.kind == "jellyfin":
        ask.policy(who, AuthenticationProviderId=INVALID)
        ask.say("a password set under the provider that refuses all", (ask.on.word(who, NEW), ask.opens("backwards")))
        ask.say("switching an administrator off", (ask.policy(who, IsAdministrator=True)[0], ask.policy(who, IsDisabled=True)))
        owner = next(u["Id"] for u in ask.on.call("/Users", token=ask.on.key)[1] if u["Name"] == OWNER)
        ask.say("the right taken from the only administrator, after the other lost it", (ask.policy(who, IsAdministrator=False)[0], ask.policy(owner, IsAdministrator=False)))
        who = ask.on.made("schooldays", OLD)
        ask.say("outside its hours", (ask.policy(who, AccessSchedules=[{"DayOfWeek": day, "StartHour": 0, "EndHour": 0.01, "UserId": who} for day in ("Monday",)])[0], ask.opens("schooldays")))


def log(ask):
    began = time.time()
    who = ask.on.made("claimed", OLD)
    time.sleep(1.2)
    token = ask.on.signed("claimed", OLD, "phone")[1]
    own = ask.on.call(f"/Users/{who}/Password", "POST", {"CurrentPw": OLD, "NewPw": NEW}, token=token)[0]
    body = {"Name": "with-one", "Password": OLD}
    made = ask.on.call("/Users/New", "POST", body, token=ask.on.key)
    other = made[1].get("Id") if isinstance(made[1], dict) else None
    ask.say("made with a password in the same call", (made[0], ask.opens("with-one"), made[1].get("DateCreated") if isinstance(made[1], dict) else made[1]))
    time.sleep(1.2)
    ask.on.word(other, NEW)
    ask.say("ids", {"claimed": who, "with-one": other, "own change": own})
    ask.say("the log about them", [{k: e.get(k) for k in ("Id", "Type", "Date", "UserId", "Name", "Overview", "ShortOverview")} for e in ask.entries("limit=60&startIndex=0")[2]][:40])
    for entry in ask.entries("limit=60")[2]:
        user = entry.get("UserId")
        if "assword" in str(entry.get("Type")) and user:
            ask.say(f"who {user} is", ask.on.call(f"/Users/{user}", token=ask.on.key)[1].get("Name"))
    for n in range(115):
        one = ask.on.call("/Users/New", "POST", {"Name": f"n{n}"}, token=ask.on.key)[1]["Id"]
        ask.on.call(f"/Users/{one}", "DELETE", token=ask.on.key)
    for query in ("", "limit=200", "startIndex=0&limit=1000", "startIndex=100&limit=100", "startIndex=200&limit=100", "startIndex=5000&limit=100", "limit=0", "hasUserId=true&limit=1000"):
        status, total, items = ask.entries(query)
        dates = [e.get("Date") for e in items]
        ids = [e.get("Id") for e in items]
        ask.say(f"log asked {query or 'nothing'}", {"status": status, "total": total, "got": len(items), "newest first": dates == sorted(dates, reverse=True), "ids falling": ids == sorted(ids, reverse=True), "first": dates[:1], "last": dates[-1:], "ids": ids[:2] + ids[-2:], "the claim there": any(str(e.get("Type")).lower().replace(".", "") == "userpasswordchanged" for e in items)})
    since = time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime(began))
    late = time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime(time.time() - 1))
    for moment in (since, late):
        status, total, items = ask.entries(f"minDate={moment}&startIndex=0&limit=1000")
        ask.say(f"log since {moment}", {"status": status, "total": total, "got": len(items), "last": [e.get("Date") for e in items][-1:]})
        status, total, items = ask.entries(f"minDate={moment}&startIndex=50&limit=100")
        ask.say(f"log since {moment}, second page", {"status": status, "total": total, "got": len(items)})
    pages, seen_ids, at = 0, [], 0
    while True:
        status, total, items = ask.entries(f"startIndex={at}&limit=100")
        if not items or pages > 40:
            break
        pages, at = pages + 1, at + len(items)
        seen_ids += [e.get("Id") for e in items]
    ask.say("paged whole", {"pages": pages, "read": len(seen_ids), "apart": len(set(seen_ids)), "total": total})


def removed(ask):
    who = ask.on.made("leaving", OLD)
    token = ask.on.signed("leaving", OLD, "phone")[1]
    first = ask.on.call(f"/Users/{who}", "DELETE", token=ask.on.key, raw=True)
    again = ask.on.call(f"/Users/{who}", "DELETE", token=ask.on.key, raw=True)
    ask.say("DELETE /Users/{id}, twice", (first, again))
    ask.say("after it", {"session": ask.me(who, token), "opens": ask.opens("leaving"), "read": ask.on.call(f"/Users/{who}", token=ask.on.key)[0]})
    ask.say("a name taken already", (ask.on.made("twin", OLD), ask.on.call("/Users/New", "POST", {"Name": "TWIN"}, token=ask.on.key)))


def locks(ask):
    ask.say("providers", ask.on.call("/Auth/Providers", token=ask.on.key))
    who = ask.on.made("states", OLD)
    ask.say("a fresh account", ask.on.user(who))
    ask.say("a provider nobody has", (ask.policy(who, AuthenticationProviderId="own"), ask.held(who), ask.opens("states")))
    if ask.kind == "jellyfin":
        return
    ask.policy(who, AuthenticationProviderId=ask.own)
    now = int(time.time() * 1000)
    for label, fields in {
        "off": {"IsDisabled": True, "LockedOutDate": 0},
        "locked just now": {"IsDisabled": False, "LockedOutDate": now},
        "locked an hour ago": {"IsDisabled": False, "LockedOutDate": now - 3_600_000},
        "locked in a hundred years": {"IsDisabled": False, "LockedOutDate": now + 3_155_760_000_000},
        "off and locked": {"IsDisabled": True, "LockedOutDate": now},
        "off, lock cleared": {"IsDisabled": True, "LockedOutDate": 0},
    }.items():
        wrote = ask.policy(who, **fields)[0]
        ask.say(f"answers when {label}", (wrote, {"right": ask.on.call("/Users/AuthenticateByName", "POST", {"Username": "states", "Pw": OLD}, raw=True), "wrong": ask.on.call("/Users/AuthenticateByName", "POST", {"Username": "states", "Pw": "no"}, raw=True)}, ask.held(who)))
    ask.policy(who, IsDisabled=True, LockedOutDate=0, InvalidLoginAttemptCount=0)
    ask.say("off, ten wrong ones", ([ask.tried("states", "no") for _ in range(11)], ask.held(who)))
    ask.say("only the lock taken off", (ask.policy(who, LockedOutDate=0)[0], ask.opens("states"), ask.held(who)))
    off = ask.on.made("model")
    ask.policy(off, IsDisabled=True, IsHidden=True)
    for body in ({"Name": "born-off-1", "Policy": {"IsDisabled": True}}, {"Name": "born-off-2", "CopyFromUserId": off, "UserCopyOptions": ["UserPolicy"]}, {"Name": "born-off-3", "CopyFromUserId": off, "UserCopyOptions": "UserPolicy"}):
        status, said = ask.on.call("/Users/New", "POST", body, token=ask.on.key)
        policy = said.get("Policy", {}) if isinstance(said, dict) else said
        ask.say(f"made switched off: {json.dumps(body)}", (status, {k: policy.get(k) for k in ("IsDisabled", "IsHidden", "IsAdministrator")} if isinstance(policy, dict) else policy, ask.opens(body["Name"])))
    ask.say("the owner's password by the wrong ones", ([ask.tried(OWNER, "no") for _ in range(6)], ask.on.call("/Users/AuthenticateByName", "POST", {"Username": OWNER, "Pw": OWNERS}, raw=True)[0], ask.on.call("/Users", token=ask.on.key)[0]))


def measured(name, image, kind):
    ask = Asking(name, kind)
    started(image)
    ask.say("version", ask.on.answers().get("Version"))
    ask.on.first_run(OWNER, OWNERS)
    ask.own = next(p["Id"] for p in ask.on.call("/Auth/Providers", token=ask.on.key)[1] if "Default" in p["Id"])
    for part in (log, removed, resets, locks):
        guarded(part.__name__, lambda: part(ask))


NAMES = {"jellyfin-10": ("10.11.11", JELLYFIN_10, "jellyfin"), "jellyfin-12": ("12.4", JELLYFIN_12, "jellyfin"), "emby": ("emby", EMBY, "emby")}
if __name__ == "__main__":
    measured(*NAMES[sys.argv[1]])
