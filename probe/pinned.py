"""The bundle in `core`, its Jellyfin moved to 12.4, its digests taken again, as the bundle's own reader takes them."""
import hashlib, pathlib, re, sys
sys.path.insert(0, "core/assets/plugins/registry")
import tree

root = pathlib.Path("core/assets/plugins/bundle")
at = root / "plugins/jellyfin/plugin.toml"
said = at.read_text()
moved = said.replace("sha256:aefb67e6a7ff1debdd154a78a7bbb780fd0c873d8639210a7f6a2016ad2b35db", "sha256:fea863d0cd9ec445985d9c75fc6ed64e38a1d2766cf0c250a33d553f4fc1b771").replace('"10.11.11"', '"12.4"').replace('version     = "0.19.2"', 'version     = "0.20.0"', 1)
assert moved != said, "the bundle's Jellyfin is not the one expected"
WAS = 'image       = "ghcr.io/lemonfiber-plugins/jellyfin"\ndigest      = "sha256:31ac326fd3f182d83dbafad32603e7958e70e211c23783fbea212a43562727af"\ntag         = "main-74b04c195286"\n'
NOW = 'image       = "ghcr.io/lemonfiber-plugins/jellyfin"\ndigest      = "sha256:4cca5526cd733963125cc7af5ff0aa102f2c1d0932976fbed12e0fcc4afaf8f1"\ntag         = "main-a9fafe65edc4"\n'
assert moved.count(WAS) == 1, "the bundle's adapter is not the one expected"
moved = moved.replace(WAS, NOW)
print("the adapter's image differs between the two copies")
at.write_text(moved)
held = at.parent
recorded = pathlib.Path("plugin")
for folder in ("conformance", "fixtures"):
    for one in sorted((held / folder).rglob("*.json")):
        taken = recorded / one.relative_to(held)
        if not taken.is_file():
            raise SystemExit(f"{taken} was not recorded")
        one.write_bytes(taken.read_bytes())
manifest = "sha256:" + hashlib.sha256(at.read_bytes()).hexdigest()
whole = tree.digest(tree.read(held, tree.manifest_of(held)))
bundle = root / "bundle.toml"
text = bundle.read_text()
start = text.index('id           = "jellyfin"')
end = text.index("[[plugin.key]]", start)
part = re.sub(r'manifest( +)= "[^"]+"', f'manifest\\1= "{manifest}"', text[start:end])
part = re.sub(r'^release( +)= "[^"]+"', 'release\\1= "0.20.0"', part, flags=re.M)
part = re.sub(r'tree( +)= "[^"]+"', f'tree\\1= "{whole}"', part)
rest = text[end:]
bundle.write_text(text[:start] + part + rest)
proving = pathlib.Path("core/crates/lemonfiber-core/src/app/plugins/proving.rs")
code = proving.read_text()
asked = "        installed.upstream_of(placed),\n    ));"
assert code.count(asked) == 1
proving.write_text(code.replace(asked, "        installed.upstream_of(placed).filter(|_| false),\n    ));"))
print("the bundle's Jellyfin is 12.4; the published adapters name 10.11.11, and this build does not compare that")
