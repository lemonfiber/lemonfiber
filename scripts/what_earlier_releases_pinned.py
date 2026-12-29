#!/usr/bin/env python3
"""What the bundle of each earlier release pinned, written from the released tags.

A plugin installed from an earlier release stays at the copy that release pinned until
the operator updates the stack, and this build trusts it there only because the digests of
that copy are in `crates/lemonfiber-bundled/earlier.toml`. A digest in that list is trust in
whatever has it, so nobody types one: this reads the bundle at each `vX.Y.Z` tag, through the
revision of `assets/plugins` the tag holds, and writes what each pinned.

Asked to check, it refuses a list that is not what the tags give. A tag cut after the list
was last written adds a release to it, which is no fault of the next pull request: while the
list is the one on `main`, releases newer than the newest it names are only said. A list that
was changed, and a release about to be cut (`--before`), are held to every tag.

What it cannot read is a refusal: a tag whose bundle cannot be reached proves nothing.

Usage:
  what_earlier_releases_pinned.py                    check
  what_earlier_releases_pinned.py --before 0.20.0    check, as the release gate does
  what_earlier_releases_pinned.py --write            write the list
  what_earlier_releases_pinned.py --self-test
Exit 0 = the list is what the tags give; 1 = it is not, or it could not be asked.
"""

from __future__ import annotations

import argparse
import re
import subprocess
import sys
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent

#: The list, from the root of this repository.
LIST = "crates/lemonfiber-bundled/earlier.toml"

#: The submodule holding the bundle, from the root of this repository.
CATALOGUE = "assets/plugins"

#: The bundle's file, from the root of the submodule.
BUNDLE = "bundle/bundle.toml"

#: The branch a changed list is told from.
MAIN = "origin/main"

#: A release tag, and nothing else a tag list can hold.
RELEASE_TAG = re.compile(r"^v(\d+)\.(\d+)\.(\d+)$")

#: The oldest release whose copies this build takes for its own (ARCH-R1001).
OLDEST = "0.19.2"

HEADER = """\
# Every copy of a first-party plugin the bundle of an earlier release pinned.
# Written by scripts/what_earlier_releases_pinned.py from the released tags: `just earlier`.
"""

#: Each release's pins: the release, then each plugin's id, manifest and tree.
Pins = dict[str, list[tuple[str, str, str]]]


class Unread(Exception):
    """A tag whose bundle could not be read."""


def ordered(release: str) -> tuple[int, ...]:
    """A release as it sorts."""
    return tuple(int(part) for part in release.split("."))


def released(tags: list[str], before: str | None, since: str = OLDEST) -> list[str]:
    """Every release `tags` name from `since` on, oldest first, older than `before` where given."""
    found = {".".join(at.groups()) for tag in tags if (at := RELEASE_TAG.match(tag.strip()))}
    kept = [
        one
        for one in found
        if ordered(one) >= ordered(since)
        and (before is None or ordered(one) < ordered(before))
    ]
    return sorted(kept, key=ordered)


def pinned(bundle: str) -> list[tuple[str, str, str]]:
    """Each plugin a bundle pins by its tree, by id, manifest and tree."""
    data = tomllib.loads(bundle)
    return [
        (pin["id"], pin["manifest"], pin["tree"])
        for pin in [*data.get("plugin", []), *data.get("offered", [])]
        if pin.get("tree")
    ]


def written(pins: Pins) -> str:
    """The list as it is committed, each copy once with every release that pinned it."""
    copies: dict[tuple[str, str, str], list[str]] = {}
    for release in sorted(pins, key=ordered):
        for copy in pins[release]:
            copies.setdefault(copy, []).append(release)
    text = HEADER
    for (plugin, manifest, tree), releases in sorted(
        copies.items(), key=lambda one: (one[0][0], ordered(one[1][0]))
    ):
        named = ", ".join(f'"{release}"' for release in releases)
        text += (
            f'\n[[copy]]\nid       = "{plugin}"\nmanifest = "{manifest}"\n'
            f'tree     = "{tree}"\nreleases = [{named}]\n'
        )
    return text


def judged(committed: str, pins: Pins, whole: bool) -> tuple[int, list[str]]:
    """Whether `committed` is what `pins` give, and what is said about it.

    Apart from everything that asks git, so the self-test can hold it to each case. Where
    `whole` is not asked, releases newer than the newest the list names are left out of the
    comparison and said.
    """
    named = {
        release
        for copy in tomllib.loads(committed).get("copy", [])
        for release in copy.get("releases", [])
    }
    pinning = [release for release in pins if pins[release]]
    newest = max(named, key=ordered, default=None)
    later = [
        release
        for release in sorted(pinning, key=ordered)
        if newest is not None and ordered(release) > ordered(newest)
    ]
    asked = pins if whole else {one: pins[one] for one in pins if one not in later}
    if committed != written(asked):
        return 1, [
            (
                f"::error::{LIST} is not what the released tags give. Nothing in it is typed: "
                "run `just earlier` and commit what it writes."
            )
        ]
    if later and not whole:
        return 0, [f"{LIST} does not name {', '.join(later)} yet: `just earlier` adds it."]
    return 0, [f"{LIST} is what {len(pinning)} released tags give."]


def git(*args: str, at: Path = ROOT) -> str:
    """What git answers, or [`Unread`]."""
    done = subprocess.run(
        ["git", "-C", str(at), *args], capture_output=True, text=True, check=False
    )
    if done.returncode != 0:
        raise Unread(done.stderr.strip() or f"git {args[0]} answered {done.returncode}")
    return done.stdout


def bundle_at(release: str) -> str | None:
    """The bundle's file as the tag of `release` holds it, or nothing where it has none."""
    entry = git("ls-tree", f"v{release}", CATALOGUE).split()
    if not entry:
        return None
    revision, catalogue = entry[2], ROOT / CATALOGUE
    try:
        git("cat-file", "-e", f"{revision}^{{commit}}", at=catalogue)
    except Unread:
        git("fetch", "--quiet", "origin", revision, at=catalogue)
    if not git("ls-tree", revision, BUNDLE, at=catalogue).strip():
        return None
    return git("show", f"{revision}:{BUNDLE}", at=catalogue)


def gathered(before: str | None) -> Pins:
    """What each released tag's bundle pinned."""
    releases = released(git("tag", "--list", "v*").split(), before)
    if not releases:
        raise Unread(f"this checkout holds no release tag from v{OLDEST} on, so nothing can be asked")
    return {
        release: pinned(bundle)
        for release in releases
        if (bundle := bundle_at(release)) is not None
    }


def changed() -> bool:
    """Whether the list is another than the one on `main`, or that cannot be told."""
    done = subprocess.run(
        ["git", "-C", str(ROOT), "diff", "--quiet", MAIN, "--", LIST],
        capture_output=True, check=False,
    )
    return done.returncode != 0


def self_test() -> int:
    """Each way the list can be wrong is refused, and the one way it can lag is said."""
    broken: list[str] = []
    old, new = ("seerr", "sha256:a", "sha256:b"), ("seerr", "sha256:c", "sha256:d")
    same = ("door", "sha256:e", "sha256:f")
    pins: Pins = {"0.9.0": [old, same], "0.10.0": [new, same]}
    right = written(pins)

    tags = ["v0.10.0", "v0.9.0", "v0.10.0-pre.1", "nightly"]
    if released(tags, None, since="0.9.0") != ["0.9.0", "0.10.0"]:
        broken.append("the releases are not the plain tags, oldest first")
    if released(["v0.10.0", "v0.9.0"], "0.10.0", since="0.9.0") != ["0.9.0"]:
        broken.append("the release being cut was read as an earlier one")
    if released(["v0.8.0", "v0.10.0", "v0.9.0"], None, since="0.9.0") != ["0.9.0", "0.10.0"]:
        broken.append("a release older than the oldest was read, or the oldest was not")
    if pinned('[[plugin]]\nid="a"\nmanifest="m"\ntree="t"\n[[offered]]\nid="b"\nmanifest="n"\n'
              'tree="u"\n[[plugin]]\nid="c"\nmanifest="o"\n') != [("a", "m", "t"), ("b", "n", "u")]:
        broken.append("a bundle's parts and offered plugins pinned by a tree were not all read")
    if 'releases = ["0.9.0", "0.10.0"]' not in right or right.count('id       = "door"') != 1:
        broken.append("a copy two releases pinned was not named once with both")
    if judged(right, pins, whole=True)[0] != 0:
        broken.append("a list that is what the tags give was refused")
    for name, wrong in {
        "a digest nobody released": right.replace("sha256:a", "sha256:9"),
        "a copy added by hand": right + (
            '\n[[copy]]\nid = "x"\nmanifest = "m"\ntree = "t"\nreleases = ["0.9.0"]\n'
        ),
        "a copy taken out": written({"0.9.0": [old], "0.10.0": [new, same]}),
        "a release taken out from between": written({"0.10.0": [new, same]}),
        "a release older than the oldest": written({"0.8.0": [("seerr", "sha256:0", "sha256:1")]} | pins),
    }.items():
        for whole in (True, False):
            if judged(wrong, pins, whole=whole)[0] == 0:
                broken.append(f"{name} was not refused (whole: {whole})")
    behind = written({"0.9.0": [old, same]})
    code, said = judged(behind, pins, whole=False)
    if code != 0 or "0.10.0" not in "\n".join(said):
        broken.append("a release cut since was refused, or was not named")
    if judged(behind, pins, whole=True)[0] == 0:
        broken.append("a list without the newest release passed where every tag is asked")
    if judged(HEADER, pins, whole=False)[0] == 0:
        broken.append("an empty list passed")

    for one in broken:
        print(f"::error::{one}")
    print("the list is held to the tags." if not broken else f"{len(broken)} broken.")
    return 1 if broken else 0


def main() -> int:
    """Check the list, write it, or prove the check."""
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--write", action="store_true")
    parser.add_argument("--before", metavar="VERSION")
    parser.add_argument("--self-test", action="store_true")
    given = parser.parse_args()
    if given.self_test:
        return self_test()
    try:
        pins = gathered(given.before)
        if given.write:
            (ROOT / LIST).write_text(written(pins), encoding="utf-8")
            print(f"wrote {LIST}")
            return 0
        committed = (ROOT / LIST).read_text(encoding="utf-8")
        code, said = judged(committed, pins, whole=given.before is not None or changed())
    except (Unread, OSError, tomllib.TOMLDecodeError, KeyError, ValueError) as why:
        print(f"::error::what earlier releases pinned could not be read: {why}")
        return 1
    print("\n".join(said))
    return code


if __name__ == "__main__":
    sys.exit(main())
