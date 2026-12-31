"""Section D of 21-accounts-that-open-without-a-password.txt, on 10.11.11, 12.4 and Emby, and over converted data."""
import secrets, time, traceback
from server import EMBY, JELLYFIN_10, JELLYFIN_12, Server, docker, seen, started

OWNER, WORD, MEMBER = "owner", secrets.token_urlsafe(24), "a-password-of-ana"
FIELDS = ("HasPassword", "HasConfiguredPassword", "LastLoginDate", "LastActivityDate")
COUNTED = ("IsDisabled", "InvalidLoginAttemptCount", "LoginAttemptsBeforeLockout", "LockedOutDate")


def short(server, who):
    one = server.user(who)
    return {k: one.get(k, "absent") for k in FIELDS} | {k: one["Policy"].get(k, "absent") for k in COUNTED}


def count(server, who):
    policy = server.user(who)["Policy"]
    return policy.get("InvalidLoginAttemptCount", "absent"), policy.get("IsDisabled"), policy.get("LockedOutDate", "absent")


def moved(server, who):
    return [(e["Type"], e.get("Date"), e.get("UserId"), e.get("Name")) for e in server.log(who)
            if "assword" in e["Type"] or "Lock" in e["Type"]]


def kinds(server, who):
    return [(e["Type"], e.get("Name")) for e in server.log(who)]


def tried(server, name, who, account):
    """One try as the operation would make it: what it answers, and everything it leaves behind."""
    before, held = short(server, who), len(kinds(server, who))
    status, token = server.signed(account, "", "opens-without")
    ended = server.call("/Sessions/Logout", "POST", token=token, device="opens-without")[0] if token else None
    dead = server.call("/Users/Me", token=token)[0] if token else None
    time.sleep(1.5)
    after = short(server, who)
    seen(f"{name}: TRY on {account}: answer, ending with its own token, that token after it", (status, ended, dead))
    seen(f"{name}: TRY on {account}: fields that differ after it", {k: (before[k], after[k]) for k in before if before[k] != after[k]})
    seen(f"{name}: TRY on {account}: entries it leaves under the account", kinds(server, who)[held:])
    listed = server.call("/Devices", token=server.key)[1]
    seen(f"{name}: TRY on {account}: its device listed after it", [d.get("LastUserName") for d in listed.get("Items", []) if d.get("Id") == "opens-without" or d.get("ReportedDeviceId") == "opens-without"] if isinstance(listed, dict) else listed)


def measured(name, image, kind):
    server = Server(kind)
    started(image)
    seen(f"{name}: version", server.answers().get("Version"))
    seen(f"{name}: first run", server.first_run(OWNER, WORD))
    bare, has = server.made("bare"), server.made("has", MEMBER)
    seen(f"{name}: D0 the account without a password, as reported", short(server, bare))
    seen(f"{name}: D0 the account with a password, as reported", short(server, has))
    tried(server, name, bare, "bare")
    tried(server, name, has, "has")
    seen(f"{name}: D1 a made-up password on the account without one, and its count", (server.signed("bare", "wrong")[0], count(server, bare)))
    seen(f"{name}: POST /Users/id/Policy, whole policy, limit five, count 0: answer, count", (server.policy(has, InvalidLoginAttemptCount=0, LoginAttemptsBeforeLockout=5), count(server, has)))
    for _ in range(3):
        server.signed("has", "wrong")
    before = count(server, has)
    server.signed("has", "")
    after = count(server, has)
    back = before[0] if isinstance(before[0], int) else 0
    wrote = server.policy(has, InvalidLoginAttemptCount=back)
    seen(f"{name}: D2 three wrong, then one empty, then the count written back to {back}: before, after, answer, now", (before, after, wrote, count(server, has)))
    wrote = server.policy(has)
    seen(f"{name}: D2 a policy written as read keeps the count", (wrote, count(server, has)))
    seen(f"{name}: D2 the right password then, and the count", (server.signed("has", MEMBER)[0], count(server, has)))
    tries = []
    for _ in range(12):
        tries.append((server.signed("has", "")[0], count(server, has)))
        if tries[-1][1][1]:
            break
    seen(f"{name}: D2 empty tries until it locks, twelve at most", tries)
    seen(f"{name}: D2 the right password after those", server.signed("has", MEMBER)[0])
    server.policy(has, IsDisabled=False, InvalidLoginAttemptCount=0)
    seen(f"{name}: D2 switched on with the count at none, then the right one", (count(server, has), server.signed("has", MEMBER)[0]))
    server.policy(bare, IsDisabled=True)
    seen(f"{name}: a switched-off account without a password, an empty one", server.signed("bare", "")[0])
    changed = server.made("changed", MEMBER)
    token = server.signed("changed", MEMBER, "own")[1]
    time.sleep(1.1)
    seen(f"{name}: D3 the person changes it", server.call(f"/Users/{changed}/Password", "POST", {"CurrentPw": MEMBER, "NewPw": "another-of-ana"}, token=token, device="own")[0])
    time.sleep(1.1)
    seen(f"{name}: D3 the key changes it", server.word(changed, "third-of-ana"))
    time.sleep(1.1)
    seen(f"{name}: D3 the key empties it", server.call(f"/Users/{changed}/Password", "POST", {"ResetPassword": True}, token=server.key)[0])
    time.sleep(1.5)
    seen(f"{name}: D3 what its log holds of it, asked by account id", moved(server, changed))
    seen(f"{name}: D3 every kind in the log", sorted({e["Type"] for e in server.log()}))


def converted():
    docker("volume", "create", "converted")
    docker("volume", "create", "cached")
    data = ("-v", "converted:/config", "-v", "cached:/cache")
    old = Server()
    started(JELLYFIN_10, *data)
    old.answers()
    old.first_run(OWNER, WORD)
    bare, has, emptied, off = old.made("bare"), old.made("has", MEMBER), old.made("emptied", MEMBER), old.made("off")
    old.call(f"/Users/{emptied}/Password", "POST", {"ResetPassword": True}, token=old.key)
    old.policy(off, IsDisabled=True)
    session = old.signed("has", MEMBER, "television")[1]
    seen("converted: on 10.11.11 HasPassword of bare, has, emptied", [old.user(w)["HasPassword"] for w in (bare, has, emptied)])
    docker("stop", "-t", "60", "server")
    began = time.time()
    started(JELLYFIN_12, *data)
    seen("converted: 12.4 says", old.answers().get("Version"))
    seen("converted: seconds from the start to the first answer, with no library", round(time.time() - began, 1))
    seen("converted: HasPassword of bare, has, emptied", [old.user(w).get("HasPassword") for w in (bare, has, emptied)])
    seen("converted: D4 bare with an empty password", old.signed("bare", "")[0])
    seen("converted: D4 has with its old one, with an empty one", (old.signed("has", MEMBER)[0], old.signed("has", "")[0]))
    seen("converted: D4 emptied with an empty one, with its former one", (old.signed("emptied", "")[0], old.signed("emptied", MEMBER)[0]))
    seen("converted: D4 off with an empty one", old.signed("off", "")[0])
    seen("converted: the owner, the minted key, the television's session", (old.signed(OWNER, WORD)[0], old.call("/Users", token=old.key)[0], old.call("/Users/Me", token=session)[0]))
    seen("converted: the older entries still in the log", moved(old, has) + moved(old, emptied))


STOPPED = []


def attempted(name, measure):
    try:
        measure()
    except Exception as why:
        STOPPED.append(name)
        print(f"STOPPED {name}: {why!r}\n{traceback.format_exc()[-1500:]}", flush=True)
        print(docker("logs", "--tail", "30", "server")[-3000:], flush=True)


attempted("12.4", lambda: measured("12.4", JELLYFIN_12, "jellyfin"))
attempted("10.11.11", lambda: measured("10.11.11", JELLYFIN_10, "jellyfin"))
attempted("converted", converted)
attempted("emby", lambda: measured("emby", EMBY, "emby"))
raise SystemExit(f"never measured: {STOPPED}" if STOPPED else 0)
