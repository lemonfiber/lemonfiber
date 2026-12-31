"""12.4 on a used 10.11.11's data, its old ways to sign in switched on again: which come back, whether it lasts, and what stays gone."""
import time
from server import JELLYFIN_12, docker, seen
from room import MEMBER, compared, everything, up, used, watched_over

server, members, page, session, before = used()
ITEM = next(iter(before["items"]))


def ways(when):
    token = server.signed("ana", MEMBER)[1]
    said = 'MediaBrowser Client="probe", Device="legacy", DeviceId="legacy", Version="1"'
    asked = {
        "Authorization: MediaBrowser": ("", {"Authorization": f'{said}, Token="{token}"'}),
        "Authorization: Emby": ("", {"Authorization": f'{said}, Token="{token}"'.replace("MediaBrowser", "Emby", 1)}),
        "X-Emby-Authorization": ("", {"X-Emby-Authorization": f'{said}, Token="{token}"'}),
        "X-Emby-Token": ("", {"X-Emby-Token": token}),
        "X-MediaBrowser-Token": ("", {"X-MediaBrowser-Token": token}),
        "?api_key=": (f"?api_key={token}", {}),
        "?ApiKey=": (f"?ApiKey={token}", {}),
    }
    for way, (query, headers) in asked.items():
        seen(f"{when}: {way}", server.call(f"/Users/Me{query}", headers=headers)[0])
    signing = {"X-Emby-Authorization": said, "Content-Type": "application/json"}
    seen(f"{when}: signing in with X-Emby-Authorization alone", server.call("/Users/AuthenticateByName", "POST", {"Username": "ana", "Pw": MEMBER}, headers=signing)[0])
    for prefix in ("/emby", "/mediabrowser"):
        seen(f"{when}: {prefix}/System/Info/Public", server.call(f"{prefix}/System/Info/Public")[0])


def held():
    return server.call("/System/Configuration", token=server.key)[1]


ways("10.11.11")
docker("stop", "-t", "60", "server")
began = time.time()
up(JELLYFIN_12)
seen("12.4 answers after", watched_over(began, 120))
seen("the setting after the conversion", held().get("EnableLegacyAuthorization"))
ways("12.4 as converted")
seen("put back to true", server.call("/System/Configuration", "POST", {**held(), "EnableLegacyAuthorization": True}, token=server.key)[0])
ways("12.4 with it put back")
for turn in ("restarted", "restarted again"):
    docker("restart", "-t", "60", "server")
    watched_over(time.time(), 120)
    seen(f"12.4 {turn}: the setting", held().get("EnableLegacyAuthorization"))
ways("12.4 with it put back, restarted")
said = docker("logs", "server")
seen("its log warns of the setting", [l[:300] for l in said.splitlines() if "egacy" in l][-3:])
seen("its log holds a token from an address", any(w in said for w in ("api_key=", "ApiKey=")))
