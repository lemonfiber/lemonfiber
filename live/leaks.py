"""Take out of a directory every file that holds a secret lemonfiber stores: leaks.py <where lemonfiber keeps its files> <directory>."""
import base64, json, pathlib, sys, urllib.parse

root, out = pathlib.Path(sys.argv[1]), pathlib.Path(sys.argv[2])


def told(node):
    if isinstance(node, dict):
        node = list(node.values())
    if isinstance(node, list):
        for one in node:
            yield from told(one)
    elif isinstance(node, str) and len(node) >= 8:
        yield node


stores = [path for name in ("secrets.json", "notify-secrets.json") for path in (root / "config").glob(f"**/{name}")]
secrets = {one for path in stores for one in told(json.loads(path.read_text()))}
written = {way.encode() for one in secrets for way in (one, json.dumps(one)[1:-1], urllib.parse.quote(one, safe=""),
                                                      base64.b64encode(one.encode()).decode())}
files = [path for path in sorted(out.rglob("*")) if path.is_file()]
leaking = [path for path in files if any(way in path.read_bytes() for way in written)]
for path in leaking:
    path.unlink()
    print(f"::error::{path.relative_to(out)} held a secret and is not uploaded")
print(f"{len(files)} files held to {len(secrets)} secrets of {len(stores)} stores, {len(leaking)} taken out")
sys.exit(3 if leaking else 0)
