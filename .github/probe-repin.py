"""repin.py PLUGINS ID SOURCE REVISION: the bundle in PLUGINS carries SOURCE as ID, by its digests"""
import pathlib, re, shutil, sys, tomllib
plugins, name, source, revision = pathlib.Path(sys.argv[1]).resolve(), sys.argv[2], pathlib.Path(sys.argv[3]).resolve(), sys.argv[4]
sys.path.insert(0, str(plugins / "registry"))
import index, keyed, tree
files = dict(tree.read(source, tree.manifest_of(source)))
copy = plugins / "bundle/plugins" / name
shutil.rmtree(copy)
for path, held in files.items():
    (copy / path).parent.mkdir(parents=True, exist_ok=True)
    (copy / path).write_bytes(held)
at = plugins / "bundle/bundle.toml"
text = at.read_text()
begin = text.index(f'id           = "{name}"\n'); end = text.index("[[plugin]]", begin)
pin = text[begin:end]
for field, value in (("revision", revision), ("manifest", index.digest(files["plugin.toml"])), ("tree", tree.digest(list(files.items())))):
    pin, count = re.subn(rf'(?m)^({field} *= )".*"$', rf'\g<1>"{value}"', pin)
    assert count == 1, field
held = next(one for one in tomllib.loads(text[:begin] + pin + text[end:])["plugin"] if one["id"] == name)
[key] = keyed.moved(held, tomllib.loads(files["plugin.toml"].decode()))
for field in ("subject", "repository"):
    pin, count = re.subn(rf'(?m)^({field} *= )".*"$', rf'\g<1>"{key[field]}"', pin)
    assert count == 1, field
at.write_text(text[:begin] + pin + text[end:])
print(pin)
