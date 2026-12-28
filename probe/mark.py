"""What loses its watched mark on the way to 12.4: what kind of item, and whether marks set by hand stay."""
import glob, os, sqlite3, time
from server import JELLYFIN_10, JELLYFIN_12, docker, seen
from room import ROOT, compared, everything, up, used, watched_over

server, members, page, session, before = used()
bob = members["bob"]


def asked(sql, *values):
    path = next(p for p in glob.glob(f"{ROOT}/config/data/*.db") if os.path.basename(p) == "jellyfin.db")
    with sqlite3.connect(path) as held:
        return held.execute(sql, values).fetchall()


def listed(kind):
    said = server.call(f"/Items?userId={bob}&Recursive=true&IncludeItemTypes={kind}&EnableUserData=true&Fields=ChildCount,Path", token=server.key)[1]
    return said["Items"] if isinstance(said, dict) else []


def marks(when):
    for kind in ("Series", "Season", "BoxSet", "Playlist", "Folder", "CollectionFolder", "UserView", "ManualPlaylistsFolder"):
        for one in listed(kind)[:6]:
            data = one.get("UserData") or {}
            seen(f"{when}: {kind} {one['Name']!r}", (one["Id"], data.get("Played"), data.get("UnplayedItemCount"), data.get("PlayCount"), one.get("ChildCount")))


began = time.time()
up(JELLYFIN_10)
watched_over(began)
series = listed("Series")
seen("bob ticks a whole series", server.call(f"/UserPlayedItems/{series[-1]['Id']}?userId={bob}", "POST", token=server.key)[0])
seasons = [s for s in listed("Season") if s.get("SeriesName") == series[-2]["Name"]]
seen("bob ticks one season", server.call(f"/UserPlayedItems/{seasons[0]['Id']}?userId={bob}", "POST", token=server.key)[0])
films = listed("Movie")
for film in films[-10:]:
    server.call(f"/UserPlayedItems/{film['Id']}?userId={bob}", "POST", token=server.key)
for box in listed("BoxSet"):
    seen("bob ticks a collection", server.call(f"/UserPlayedItems/{box['Id']}?userId={bob}", "POST", token=server.key)[0])
marks("10.11.11")
before = everything(server, members)
docker("stop", "-t", "120", "server")
lost = "8679D105-69EC-1298-1200-C4116DA3E90B"
seen("the item in 10.11.11's database", asked("select Type, Name, Path, IsFolder, IsVirtualItem from BaseItems where Id = ? collate nocase", lost))
seen("its children, its marks", (asked("select count(*) from BaseItems where ParentId = ? collate nocase", lost), asked("select UserId, Played, PlayCount, LastPlayedDate from UserData where ItemId = ? collate nocase", lost)))
seen("marks kept in all, and those that say played", (asked("select count(*) from UserData"), asked("select count(*) from UserData where Played = 1")))
began = time.time()
up(JELLYFIN_12)
watched_over(began)
compared("12.4", before, everything(server, members))
marks("12.4")
docker("stop", "-t", "120", "server")
seen("12.4: marks kept in all, and those that say played", (asked("select count(*) from UserData"), asked("select count(*) from UserData where Played = 1")))
