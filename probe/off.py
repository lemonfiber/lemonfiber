"""Whether an account that is switched off counts wrong passwords, and whether it writes a new lock in the log."""
import secrets, time
from server import EMBY, JELLYFIN_10, JELLYFIN_12, Server, seen, started

WORD, MEMBER = secrets.token_urlsafe(24), "a-password-of-ana"


def stands(server, who):
    policy = server.user(who)["Policy"]
    locks = [(e["Type"], e["Date"]) for e in server.log() if "lock" in e["Type"].lower()]
    return {"count": policy["InvalidLoginAttemptCount"], "off": policy["IsDisabled"], "locked": policy.get("LockedOutDate"), "locks in the whole log": locks}


for name, image, kind in (("12.4", JELLYFIN_12, "jellyfin"), ("emby", EMBY, "emby"), ("10.11.11", JELLYFIN_10, "jellyfin")):
    server = Server(kind)
    started(image)
    seen(f"{name}: version", server.answers()["Version"])
    server.first_run("owner", WORD)
    who = server.made("clean", MEMBER)
    server.policy(who, LoginAttemptsBeforeLockout=5)
    seen(f"{name}: CLEAN switched off with the count at none", (server.policy(who, IsDisabled=True, InvalidLoginAttemptCount=0), stands(server, who)))
    answers = [server.signed("clean", "wrong")[0] for _ in range(10)]
    time.sleep(1.5)
    seen(f"{name}: CLEAN after ten wrong ones", (answers, stands(server, who)))
    seen(f"{name}: CLEAN the right one, and after it", (server.signed("clean", MEMBER)[0], stands(server, who)))
    who = server.made("locked", MEMBER)
    server.policy(who, LoginAttemptsBeforeLockout=5)
    for _ in range(12):
        server.signed("locked", "wrong")
    time.sleep(1.5)
    seen(f"{name}: LOCKED by wrong ones", stands(server, who))
    seen(f"{name}: LOCKED then switched off with the count at none", (server.policy(who, IsDisabled=True, InvalidLoginAttemptCount=0), stands(server, who)))
    answers = [server.signed("locked", "wrong")[0] for _ in range(10)]
    time.sleep(1.5)
    seen(f"{name}: LOCKED after ten more", (answers, stands(server, who)))
