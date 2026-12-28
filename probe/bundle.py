import hashlib, pathlib, re, subprocess, sys
root = pathlib.Path("assets/plugins"); sys.path.insert(0, str(root / "registry"))
import tree
held = root / "bundle/bundle.toml"; text = held.read_text()
for diff in sorted(pathlib.Path("probe").glob("*.diff")):
    plugin = diff.stem; at = root / "bundle/plugins" / plugin
    subprocess.run(["patch", "-p1", "-s", "-i", str(diff.resolve())], cwd=at, check=True)
    for left in at.rglob("*.orig"): left.unlink()
    manifest = "sha256:" + hashlib.sha256((at / "plugin.toml").read_bytes()).hexdigest()
    whole = tree.digest(tree.read(at, tree.manifest_of(at)))
    text, n = re.subn(r'(\nid +=\s"%s"\n(?:(?!\n\[).)*?\nmanifest +=\s)"[^"]+"(\ntree +=\s)"[^"]+"' % re.escape(plugin), rf'\1"{manifest}"\2"{whole}"', text, count=1, flags=re.S)
    print(plugin, n, manifest[:20], whole[:20]); assert n == 1
text, n = re.subn(r'(\[fence\]\nimage +=\s"[^"]+"\ntag +=\s)"[^"]+"(\ndigest +=\s)"[^"]+"', r'\1"main-3e2f65c07383"\2"sha256:f6852945a2f856b6634bcb9b876dd9d4c615d7b57ebfb63089631fdc4a240bb5"', text, count=1)
assert n == 1
held.write_text(text)
