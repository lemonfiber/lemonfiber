"""What a dispatch of `release.yml` from `main` may build, and the plan it builds by.

A tag's own run builds with the workflow and the configuration its commit
carries, and where that cannot build, a maintainer dispatches the workflow from
`main` naming the tag (OPS-R97). The plan job runs this from `main`'s tree, on
the runner's own Python, before the tagged tree is built:

  name TAG                     the name is exactly a release or pre-release tag;
                                 nothing else reads it first
  declares TAG CARGO           the tagged commit's workspace declares the tag's
                                 version
  runners TAG_PLAN MAIN_PLAN TAG_CARGO MAIN_CARGO
                               the tagged commit's plan, with each target's runner
                                 replaced by the one `main`'s plan names for it,
                                 refused where the two name different targets or
                                 artifacts, differ in anything else a build entry
                                 carries, or declare different `cargo-dist`
                                 versions; written to stdout

The runner image's Python has no TOML reader, so the two values read from a
`Cargo.toml` are read as the one line each is: a basic string under its table.

Usage:
  the_tag_a_dispatch_names.py name TAG
  the_tag_a_dispatch_names.py declares TAG CARGO
  the_tag_a_dispatch_names.py runners TAG_PLAN MAIN_PLAN TAG_CARGO MAIN_CARGO
  the_tag_a_dispatch_names.py --self-test
Exit 0 = holds, 1 = refused, 2 = usage error.
"""
from __future__ import annotations

import copy
import json
import pathlib
import re
import sys

RELEASE = re.compile(r"v[0-9]+\.[0-9]+\.[0-9]+", re.ASCII)
PRERELEASE = re.compile(r"v[0-9]+\.[0-9]+\.[0-9]+-[0-9A-Za-z][0-9A-Za-z.]*", re.ASCII)

VERSION_TABLE = "workspace.package"
DIST_TABLE = "workspace.metadata.dist"
DIST_VERSION = "cargo-dist-version"

TABLE = re.compile(r"\[([A-Za-z0-9_.-]+)\]")
BASIC_STRING = re.compile(r'([A-Za-z0-9_-]+)\s*=\s*"([^"\\]*)"\s*(?:#.*)?')

RUNNER = "runner"


class Refused(Exception):
    pass


def name(tag: str) -> None:
    if not (RELEASE.fullmatch(tag) or PRERELEASE.fullmatch(tag)):
        raise Refused(
            f"{tag!r} is not a release tag (v<major>.<minor>.<patch>) or a pre-release "
            "tag (the same with -<suffix>), and nothing else is built"
        )


def value(cargo: str, table: str, key: str) -> str:
    found, inside = [], False
    for line in cargo.splitlines():
        stripped = line.strip()
        header = TABLE.fullmatch(stripped)
        if header:
            inside = header.group(1) == table
            continue
        if stripped.startswith("[["):
            inside = False
            continue
        pair = BASIC_STRING.fullmatch(stripped)
        if inside and pair and pair.group(1) == key:
            found.append(pair.group(2))
    if len(found) != 1:
        raise Refused(f"[{table}] does not carry {key} as one quoted string ({len(found)} found)")
    return found[0]


def declares(tag: str, cargo: str) -> None:
    name(tag)
    declared = value(cargo, VERSION_TABLE, "version")
    if declared != tag[1:]:
        raise Refused(f"the tagged commit's workspace declares {declared}, not {tag[1:]}")


def matrix(plan: dict, whose: str) -> dict[tuple[str, ...], dict]:
    entries = ((plan.get("ci") or {}).get("github") or {}).get("artifacts_matrix") or {}
    by_targets: dict[tuple[str, ...], dict] = {}
    for entry in entries.get("include") or []:
        key = tuple(entry.get("targets") or ())
        if not key or key in by_targets:
            raise Refused(f"{whose} plan names a build entry with no targets or twice: {list(key)}")
        by_targets[key] = entry
    if not by_targets:
        raise Refused(f"{whose} plan names no build")
    return by_targets


def runners(tag_plan: dict, main_plan: dict, tag_cargo: str, main_cargo: str) -> dict:
    problems = []
    tagged, mains = value(tag_cargo, DIST_TABLE, DIST_VERSION), value(main_cargo, DIST_TABLE, DIST_VERSION)
    if tagged != mains:
        problems.append(f"the tag builds with cargo-dist {tagged} and main's workflow with {mains}")
    tag_builds, main_builds = matrix(tag_plan, "the tag's"), matrix(main_plan, "main's")
    if set(tag_builds) != set(main_builds):
        problems.append(
            f"the tag builds {sorted(tag_builds)} and main {sorted(main_builds)}"
        )
    tag_artifacts, main_artifacts = set(tag_plan.get("artifacts") or {}), set(main_plan.get("artifacts") or {})
    if not tag_artifacts or tag_artifacts != main_artifacts:
        problems.append(
            f"the tag makes {sorted(tag_artifacts)} and main {sorted(main_artifacts)}"
        )
    merged = copy.deepcopy(tag_plan)
    for entry in merged["ci"]["github"]["artifacts_matrix"]["include"]:
        key = tuple(entry["targets"])
        theirs = main_builds.get(key)
        if theirs is None:
            continue
        rest = {k: v for k, v in entry.items() if k != RUNNER}
        if rest != {k: v for k, v in theirs.items() if k != RUNNER}:
            problems.append(f"{list(key)} differs between the tag and main in more than its runner")
        entry[RUNNER] = theirs.get(RUNNER)
    if problems:
        raise Refused("; ".join(problems))
    return merged


def read(path: str) -> str:
    return pathlib.Path(path).read_text(encoding="utf-8")


PLAN = {
    "artifacts": {"a.tar.xz": {}, "a.tar.xz.sha256": {}, "source.tar.gz": {}},
    "ci": {
        "github": {
            "artifacts_matrix": {
                "include": [
                    {"targets": ["aarch64-apple-darwin"], "runner": "macos-14", "dist_args": "--target=a"},
                    {"targets": ["x86_64-unknown-linux-gnu"], "runner": "ubuntu-22.04", "dist_args": "--target=b"},
                ]
            }
        }
    },
}

CARGO = """[workspace.package]
version = "0.18.0"

[workspace.metadata.dist]
# The preferred dist version
cargo-dist-version = "0.32.0"
targets = ["aarch64-apple-darwin"]

[profile.dev]
version = "9.9.9"
"""


def on_main(plan: dict) -> dict:
    moved = copy.deepcopy(plan)
    moved["ci"]["github"]["artifacts_matrix"]["include"][0]["runner"] = "macos-15"
    return moved


def refuses(call) -> bool:
    try:
        call()
    except Refused:
        return True
    return False


def self_test() -> int:
    main_plan = on_main(PLAN)
    merged = runners(PLAN, main_plan, CARGO, CARGO)
    changed = copy.deepcopy(main_plan)
    changed["ci"]["github"]["artifacts_matrix"]["include"][1]["dist_args"] = "--target=c"
    fewer = copy.deepcopy(main_plan)
    del fewer["ci"]["github"]["artifacts_matrix"]["include"][1]
    other_artifacts = copy.deepcopy(main_plan)
    other_artifacts["artifacts"]["b.tar.xz"] = {}
    cases = {
        "a release tag is a name": not refuses(lambda: name("v0.18.0")),
        "a pre-release tag is a name": not refuses(lambda: name("v0.19.0-rc.1")),
        "a branch is refused": refuses(lambda: name("main")),
        "no v is refused": refuses(lambda: name("0.18.0")),
        "a trailing newline is refused": refuses(lambda: name("v0.18.0\n")),
        "a substitution is refused": refuses(lambda: name("v0.18.0-$(id)")),
        "a path is refused": refuses(lambda: name("v0.18.0/../x")),
        "a ref is refused": refuses(lambda: name("refs/tags/v0.18.0")),
        "the declared version holds": not refuses(lambda: declares("v0.18.0", CARGO)),
        "another version is refused": refuses(lambda: declares("v0.18.1", CARGO)),
        "a version in another table is not read": refuses(lambda: declares("v9.9.9", CARGO)),
        "no version is refused": refuses(lambda: declares("v0.18.0", "[workspace]\n")),
        "main's runner replaces the tag's": merged["ci"]["github"]["artifacts_matrix"]["include"][0][RUNNER] == "macos-15",
        "nothing but the runner moves": {k: v for k, v in merged.items() if k != "ci"} == {k: v for k, v in PLAN.items() if k != "ci"},
        "the tag's plan is not edited in place": PLAN["ci"]["github"]["artifacts_matrix"]["include"][0][RUNNER] == "macos-14",
        "another cargo-dist is refused": refuses(lambda: runners(PLAN, main_plan, CARGO, CARGO.replace("0.32.0", "0.33.0"))),
        "another target set is refused": refuses(lambda: runners(PLAN, fewer, CARGO, CARGO)),
        "other artifacts are refused": refuses(lambda: runners(PLAN, other_artifacts, CARGO, CARGO)),
        "another build argument is refused": refuses(lambda: runners(PLAN, changed, CARGO, CARGO)),
        "an empty plan is refused": refuses(lambda: runners({}, {}, CARGO, CARGO)),
    }
    try:
        import tomllib
    except ImportError:
        pass
    else:
        parsed = tomllib.loads(CARGO)
        cases["the line reader reads what a TOML reader reads"] = (
            value(CARGO, DIST_TABLE, DIST_VERSION) == parsed["workspace"]["metadata"]["dist"][DIST_VERSION]
            and value(CARGO, VERSION_TABLE, "version") == parsed["workspace"]["package"]["version"]
        )
    for what, held in cases.items():
        print(f"  {'ok  ' if held else 'FAIL'}  {what}")
    failed = [what for what, held in cases.items() if not held]
    for what in failed:
        print(f"::error::{what} does not hold")
    return 1 if failed else 0


def main(argv: list[str]) -> int:
    try:
        if argv == ["--self-test"]:
            return self_test()
        if len(argv) == 2 and argv[0] == "name":
            name(argv[1])
        elif len(argv) == 3 and argv[0] == "declares":
            declares(argv[1], read(argv[2]))
        elif len(argv) == 5 and argv[0] == "runners":
            merged = runners(json.loads(read(argv[1])), json.loads(read(argv[2])), read(argv[3]), read(argv[4]))
            print(json.dumps(merged, sort_keys=True))
        else:
            print(__doc__, file=sys.stderr)
            return 2
    except Refused as why:
        print(f"::error::{why}")
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1:]))
