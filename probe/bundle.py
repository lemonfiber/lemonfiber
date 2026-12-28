import hashlib, pathlib, re, shutil, subprocess, sys
root = pathlib.Path("assets/plugins"); sys.path.insert(0, str(root / "registry"))
import tree
def git(at, *args): return subprocess.check_output(["git", "-C", str(at), *args], text=True)
def one(pattern, text, by):
    text, n = re.subn(pattern, by, text, count=1, flags=re.S); assert n == 1, pattern
    return text
held = root / "bundle/bundle.toml"; text = held.read_text()
for line in pathlib.Path("probe/plugins.txt").read_text().split("\n"):
    if not line: continue
    plugin, commit = line.split(); at = pathlib.Path("trees") / plugin
    subprocess.run(["git", "clone", "-q", f"https://github.com/lemonfiber-plugins/{plugin}.git", str(at)], check=True)
    git(at, "checkout", "-q", commit)
    if plugin == "autobrr":
        named = at / "plugin.toml"; before = named.read_text()
        named.write_text(before.replace('id  = "tracker-keys"\n', 'id  = "tracker-keys"\nminted = true\n')); assert named.read_text() != before
    manifest = tree.manifest_of(at); files = tree.read(at, manifest)
    into = root / "bundle/plugins" / plugin; shutil.rmtree(into)
    for path, content in files:
        (into / path).parent.mkdir(parents=True, exist_ok=True); (into / path).write_bytes(content)
    head = r'(\nid +=\s"%s"\n(?:(?!\n\[).)*?\n' % re.escape(plugin)
    for field, value in (("revision", commit), ("manifest", "sha256:" + hashlib.sha256((at / "plugin.toml").read_bytes()).hexdigest()), ("tree", tree.digest(files))):
        text = one(head + field + r' +=\s)"[^"]+"', text, rf'\1"{value}"')
    adapter = next(s for s in manifest["service"] if s["id"] == f"{plugin}-adapter")
    built = git(at, "show", adapter["tag"].removeprefix("main-") + ":.github/workflows/release.yml")
    by = re.search(r"adapter-release\.yml@[0-9a-f]{40}", built)[0]
    key = r'(\nservice +=\s"%s-adapter"\n(?:(?!\n\[).)*?\n' % re.escape(plugin)
    text = one(key + r'subject +=\s)"[^"]+"', text, rf'\1"https://github.com/lemonfiber/spec/.github/workflows/{by}"')
    text = one(key + r'repository +=\s)"[^"]+"', text, rf'\1"https://github.com/lemonfiber-plugins/{plugin}"')
    print(plugin, commit[:9], len(files), "files")
held.write_text(text)
