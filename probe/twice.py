"""Why setup ends as it does on a clean machine, and what Seerr answers to the same title asked for or approved twice."""
import sys
sys.argv = ["stack.py", "none", "3"]
exec(open("probe/stack.py").read().split('if sys.argv[1] == "fresh":')[0])

set_up(TEN)
standing(TEN, "after setup and a seed")
code, said, printed = run(TEN, "setup", "--yes")
seen("setup asked again: exits with, says", (code, printed[-1500:]))
must("ana is invited", run(TEN, "invite", "ana")[0] == 0)
claimed("ana")
status, cookie, account = seerr("ana", PASS["ana"])
seen("ana signs in at Seerr", status)
key = next((json.loads(pathlib.Path(p).read_text())["main"]["apiKey"] for p in glob.glob(f"{ROOT}/**/seerr/settings.json", recursive=True)), None)
as_ana, as_owner = {"cookie": cookie, "headers": {"Content-Type": "application/json"}}, {"headers": {"Content-Type": "application/json", "X-Api-Key": key or ""}}


def asks(what, wish, **who):
    said = http(SEERR + "/api/v1/request", "POST", wish, **who)
    body = said[1]
    seen(what, (said[0], {k: body.get(k) for k in ("id", "status", "message")} if isinstance(body, dict) else body))
    return body.get("id") if isinstance(body, dict) else None


film, show = {"mediaType": "movie", "mediaId": 603}, {"mediaType": "tv", "mediaId": 1396}
first = asks("ana asks for a film", film, **as_ana)
asks("ana asks for it again", film, **as_ana)
asks("the owner asks for it as well", film, **as_owner)
for turn in ("approves", "approves again"):
    got = http(f"{SEERR}/api/v1/request/{first}/approve", "POST", {}, **as_owner)
    seen(f"the owner {turn}", (got[0], got[1].get("status") if isinstance(got[1], dict) else got[1]))
asks("ana asks for it once approved", film, **as_ana)
asks("ana asks for seasons 1 and 2", {**show, "seasons": [1, 2]}, **as_ana)
asks("ana asks for the same seasons again", {**show, "seasons": [1, 2]}, **as_ana)
asks("ana asks for seasons 2 and 3", {**show, "seasons": [2, 3]}, **as_ana)
mine = http(SEERR + "/api/v1/request", **as_owner)[1]
seen("requests in all", [(r["id"], r["status"], r["type"], [s["seasonNumber"] for s in r.get("seasons", [])]) for r in mine["results"]] if isinstance(mine, dict) and "results" in mine else mine)
finish()
