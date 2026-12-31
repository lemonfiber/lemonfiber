"""The bundle in `core` with its Jellyfin as the catalogue checked out in `older` holds it, whose adapter switches no administrator off."""
import pathlib, shutil

ours, theirs = pathlib.Path("core/assets/plugins/bundle"), pathlib.Path("older/bundle")
shutil.rmtree(ours / "plugins/jellyfin")
shutil.copytree(theirs / "plugins/jellyfin", ours / "plugins/jellyfin")


def block(text):
    """Where the entry of Jellyfin begins and ends, its keys included."""
    start = text.rindex("[[plugin]]", 0, text.index('id           = "jellyfin"'))
    end = text.index("[[plugin]]", start + 1)
    return start, end


text, other = (ours / "bundle.toml").read_text(), (theirs / "bundle.toml").read_text()
start, end = block(text)
older = other[slice(*block(other))]
assert "643b7ae9501c13e6051b035e6757f7642f2d9159a124917e226adb5f0412daf1" in (ours / "plugins/jellyfin/plugin.toml").read_text()
(ours / "bundle.toml").write_text(text[:start] + older + text[end:])
print(older)
