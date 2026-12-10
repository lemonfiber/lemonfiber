#!/usr/bin/env python3
"""The release record kept as files per release, each written once at its tag.

`the_record_a_release_leaves.py` reads the whole history into one record. This
keeps that record in `reference/changelog/` (`OPS-R100`): per release, `<version>.json`
holding the release and its entries, and `<version>.requirements.json` holding the
index of the requirements those entries cite. An index longer than the line cap
(`Q-R81`) is kept instead as `<version>.requirements.1.json`, `.2.json` and on, each
holding whole features in the order the release cites them. A release file longer
than the cap is refused rather than written. No file is rewritten once it is there.
What shipped in a release does not change after its tag, so neither do its files,
and a release's diff is new files rather than an edit somewhere inside a long one.

Two facts can arise after a release ships: the release is taken back, or a
requirement it cited is withdrawn from the specification. Neither edits the old
file. The next release's file carries them, as `withdraws` (version to reason) and
`withdrawn_requirements`, and a reader folds them back over the releases they
name. That is also when an operator first sees them, in the build that carries the
next record.

A release file holds the release as the record has it, and its index, for each
requirement the release cites, the feature it belongs to and the page defining it,
or that it is withdrawn. Which
releases shipped a requirement is not stored anywhere: it is read off the releases'
entries, so it cannot disagree with them.

Every file is written by one formatter: two-space indent, keys in the order the
record builds them, an array holding only strings, numbers, booleans or nulls on one
line, and an object holding only those or such arrays on one line, so each entry of
a release is one line. Reading a file and writing it again gives the same bytes.

Run:  python3 scripts/a_release_written_once.py --self-test
"""

from __future__ import annotations

import argparse
import json
import pathlib
import re
import sys
import tempfile

# A release's file name: its version, and nothing else.
NAMED = re.compile(r"^(\d+)\.(\d+)\.(\d+)\.json$")

# A release's index file name: its version, and the part's number where there are several.
INDEXED = re.compile(r"^(\d+\.\d+\.\d+)\.requirements(?:\.([1-9]\d*))?\.json$")

# The most lines a file in the record may hold (`Q-R81`).
CAP = 1000

INDENT = "  "

# What a release's file holds beside the release itself.
EXTRA = ("requirements", "withdraws", "withdrawn_requirements")


def scalar(value: object) -> bool:
    """Whether a value is written as itself rather than as a nested block."""
    return value is None or isinstance(value, (str, int, float, bool))


def flat(value: object) -> bool:
    """Whether a value is written on one line inside an object: a scalar, or an array
    of scalars."""
    return scalar(value) or (isinstance(value, list) and all(scalar(item) for item in value))


def dumps(value: object, depth: int = 0) -> str:
    """One value as a release file writes it, without the trailing newline."""
    inner = INDENT * (depth + 1)
    if isinstance(value, dict):
        if all(flat(item) for item in value.values()):
            return json.dumps(value, ensure_ascii=False)
        fields = [f"{inner}{json.dumps(key, ensure_ascii=False)}: {dumps(item, depth + 1)}" for key, item in value.items()]
        return "{\n" + ",\n".join(fields) + "\n" + INDENT * depth + "}"
    if isinstance(value, list):
        if all(scalar(item) for item in value):
            return json.dumps(value, ensure_ascii=False)
        items = [f"{inner}{dumps(item, depth + 1)}" for item in value]
        return "[\n" + ",\n".join(items) + "\n" + INDENT * depth + "]"
    return json.dumps(value, ensure_ascii=False)


def rendered(document: dict) -> str:
    """A release file's whole text."""
    return dumps(document) + "\n"


def ordered(version: str) -> tuple[int, ...]:
    """A version as the numbers it is, so 0.10.0 sorts after 0.2.0 rather than before."""
    return tuple(int(part) for part in version.split("."))


def kept(directory: pathlib.Path) -> dict[str, dict]:
    """Every release in `directory`, by its version, its index folded back in as
    `requirements`.

    A file named for neither a release nor a release's index is refused rather than
    skipped: it is something a reader of the directory would also have to decide
    about, and the binary reads every file there. So is a release whose index is
    missing, split with a part missing, or kept inside its own file, and an index
    for no release.
    """
    held: dict[str, dict] = {}
    parts: dict[str, dict[int, dict]] = {}
    if not directory.is_dir():
        return held
    for path in sorted(directory.iterdir()):
        document = json.loads(path.read_text(encoding="utf-8")) if path.suffix == ".json" else None
        if NAMED.match(path.name) is not None:
            if "requirements" in document:
                raise ValueError(f"{path} holds its requirements: they are kept in their own index")
            held[path.name[: -len(".json")]] = document
            continue
        index = INDEXED.match(path.name)
        if index is None:
            raise ValueError(
                f"{path} is not named for a release: every file here is <version>.json "
                "or <version>.requirements[.<n>].json"
            )
        parts.setdefault(index.group(1), {})[int(index.group(2) or 0)] = document
    orphaned = sorted(parts.keys() - held.keys(), key=ordered)
    if orphaned:
        raise ValueError(f"{directory}: the index of {', '.join(orphaned)} belongs to no release here")
    for version, document in held.items():
        document["requirements"] = folded(directory, version, parts.get(version, {}))
    return held


def folded(directory: pathlib.Path, version: str, parts: dict[int, dict]) -> dict:
    """One release's index, its parts read back as one, in the order they are numbered."""
    numbered = sorted(parts)
    whole_or_parts = numbered == [0] or (len(numbered) > 1 and numbered == list(range(1, len(numbered) + 1)))
    if not whole_or_parts:
        raise ValueError(
            f"{directory / version}.json has its index as parts {numbered or 'none'}: "
            "it is one <version>.requirements.json, or two or more parts numbered from 1 "
            "with none missing"
        )
    whole: dict = {}
    for number in numbered:
        twice = whole.keys() & parts[number].keys()
        if twice:
            raise ValueError(f"{version}'s index names {', '.join(sorted(twice))} in more than one part")
        whole.update(parts[number])
    return whole


def lines(document: object) -> int:
    """How many lines the formatter writes `document` in."""
    return rendered(document).count("\n")


def indexed(version: str, requirements: dict, cap: int = CAP) -> list[dict]:
    """A release's index as the parts it is kept in: one where it is within `cap` lines,
    else whole features in the order the release cites them, each part within it."""
    if lines(requirements) <= cap:
        return [requirements]
    features: dict[str, dict] = {}
    for identifier, about in requirements.items():
        features.setdefault(about["feature"], {})[identifier] = about
    held: list[dict] = [{}]
    for feature, cited in features.items():
        if lines(cited) > cap:
            raise ValueError(
                f"{version} cites {len(cited)} requirements of {feature}, more than one file "
                f"of {cap} lines holds"
            )
        if lines({**held[-1], **cited}) > cap:
            held.append({})
        held[-1].update(cited)
    return held


def recorded_withdrawn(held: dict[str, dict]) -> tuple[set[str], set[str]]:
    """The releases and the requirements the kept files already say are withdrawn."""
    releases: set[str] = set()
    requirements: set[str] = set()
    for document in held.values():
        if document.get("withdrawn"):
            releases.add(document["version"])
        releases.update((document.get("withdraws") or {}).keys())
        requirements.update(document.get("withdrawn_requirements") or [])
        for identifier, about in (document.get("requirements") or {}).items():
            if about.get("withdrawn"):
                requirements.add(identifier)
    return releases, requirements


def cited_in(release: dict) -> list[str]:
    """Every requirement a release's entries cite, in the order they first appear."""
    named: list[str] = []
    for group in release["groups"]:
        for entry in group["entries"]:
            for identifier in entry["requirements"]:
                if identifier not in named:
                    named.append(identifier)
    return named


def snapshot(identifier: str, record: dict) -> dict:
    """What a requirement is, as the release citing it records it."""
    about = record["requirements"][identifier]
    held: dict = {"feature": about["feature"]}
    if about.get("withdrawn"):
        held["withdrawn"] = True
    else:
        held["url"] = about["url"]
    return held


def unwritten(record: dict, held: dict[str, dict]) -> dict[str, dict]:
    """The files the record has releases for and the directory does not, by version.

    The newest of them carries every withdrawal that arose after a kept file was
    written and that no kept file records yet, so it is said once and in the first
    record that can say it.
    """
    missing = [one for one in record["releases"] if one["version"] not in held]
    if not missing:
        return {}
    newest = max((one["version"] for one in missing), key=ordered)
    already_releases, already_requirements = recorded_withdrawn(held)
    written: dict[str, dict] = {}
    for release in missing:
        document = dict(release)
        document["requirements"] = {
            identifier: snapshot(identifier, record) for identifier in cited_in(release)
        }
        document["withdraws"] = {}
        document["withdrawn_requirements"] = []
        if release["version"] == newest:
            document["withdraws"] = {
                one["version"]: one["withdrawn"]
                for one in record["releases"]
                if one["version"] in held and one["withdrawn"] and one["version"] not in already_releases
            }
            document["withdrawn_requirements"] = sorted(
                identifier
                for identifier, about in record["requirements"].items()
                if about.get("withdrawn") and identifier not in already_requirements
                and any(identifier in cited_in(held[version]) for version in held)
            )
        written[release["version"]] = document
    return written


def written(version: str, document: dict, cap: int = CAP) -> dict[str, str]:
    """The files one release is kept in, by name, each as the formatter writes it."""
    release = {key: value for key, value in document.items() if key != "requirements"}
    if lines(release) > cap:
        raise ValueError(
            f"{version}.json would be {lines(release)} lines, more than the {cap} a file holds"
        )
    parts = indexed(version, document["requirements"], cap)
    files = {f"{version}.json": rendered(release)}
    if len(parts) == 1:
        files[f"{version}.requirements.json"] = rendered(parts[0])
    else:
        for number, part in enumerate(parts, start=1):
            files[f"{version}.requirements.{number}.json"] = rendered(part)
    return files


def write(record: dict, directory: pathlib.Path, cap: int = CAP) -> list[str]:
    """Write every release the directory lacks, and none it holds. What was written.

    Every file is made before any is written, so a release that cannot be kept leaves
    the directory as it was.
    """
    held = kept(directory)
    fresh = unwritten(record, held)
    files: dict[str, str] = {}
    for version, document in fresh.items():
        files.update(written(version, document, cap))
    directory.mkdir(parents=True, exist_ok=True)
    for name, text in sorted(files.items()):
        (directory / name).write_text(text, encoding="utf-8")
    return sorted(fresh, key=ordered)


def releases_of(held: dict[str, dict]) -> list[dict]:
    """The kept releases, newest first, as the record lists them."""
    return [held[version] for version in sorted(held, key=ordered, reverse=True)]


def assembled(held: dict[str, dict]) -> dict:
    """The whole record the kept files describe, as the binary folds it.

    Releases newest first, each taken back where a later file says it was; every
    requirement with its feature and page from the newest release citing it, its
    releases read off the entries, and withdrawn where a later file says it was.
    """
    releases = []
    withdraws: dict[str, str] = {}
    gone: set[str] = set()
    requirements: dict[str, dict] = {}
    for document in releases_of(held):
        for version, why in (document.get("withdraws") or {}).items():
            withdraws[version] = why
        gone.update(document.get("withdrawn_requirements") or [])
        for identifier, about in (document.get("requirements") or {}).items():
            requirements.setdefault(identifier, {**about, "shipped_in": []})
    for document in releases_of(held):
        release = {key: value for key, value in document.items() if key not in EXTRA}
        if not release["withdrawn"]:
            release["withdrawn"] = withdraws.get(release["version"])
        releases.append(release)
        for identifier in cited_in(release):
            if identifier in requirements:
                requirements[identifier]["shipped_in"].append(release["version"])
    for identifier in gone & requirements.keys():
        requirements[identifier].pop("url", None)
        requirements[identifier]["withdrawn"] = True
    return {"releases": releases, "requirements": dict(sorted(requirements.items()))}


def self_test() -> int:
    """Hold every claim this makes, against records it builds for itself."""
    failures: list[str] = []

    def release(version: str, cites: list[str], withdrawn: str | None = None) -> dict:
        return {
            "version": version,
            "tag": f"v{version}",
            "released_on": None,
            "delivers": None,
            "patches": None,
            "carried": None,
            "withdrawn": withdrawn,
            "user_facing": bool(cites),
            "groups": [{"title": "New", "entries": [{"summary": f"In {version}", "requirements": cites}]}],
        }

    page = {"feature": "Clean uninstall", "url": "https://example.test/a6"}
    record = {
        "releases": [release("0.2.0", ["A6-R1", "A6-R2"]), release("0.1.0", ["A6-R1"])],
        "requirements": {"A6-R1": {**page, "shipped_in": ["0.2.0", "0.1.0"]}, "A6-R2": {**page, "shipped_in": ["0.2.0"]}},
    }

    # The formatter: scalar arrays and objects of scalars or scalar arrays on one line,
    # nesting indented, and a file read and written again is the same bytes.
    shaped = rendered(
        {
            "a": [1, "two", None, True],
            "b": [{"c": []}, {"s": "x", "r": ["A6-R1"]}],
            "d": {},
            "e": {"f": "g", "h": 1},
            "i": {"j": [{"k": 1}]},
        }
    )
    expected = (
        '{\n  "a": [1, "two", null, true],\n  "b": [\n    {"c": []},\n    {"s": "x", "r": ["A6-R1"]}\n  ],\n'
        '  "d": {},\n  "e": {"f": "g", "h": 1},\n  "i": {\n    "j": [\n      {"k": 1}\n    ]\n  }\n}\n'
    )
    if shaped != expected:
        failures.append(f"the formatter wrote {shaped!r}")
    if rendered(json.loads(shaped)) != shaped:
        failures.append("a file read and written again is not the same bytes")

    with tempfile.TemporaryDirectory() as scratch:
        directory = pathlib.Path(scratch) / "changelog"

        # Every release gets a file and an index beside it, carrying what each
        # requirement it cites is.
        if write(record, directory) != ["0.1.0", "0.2.0"]:
            failures.append("a fresh directory did not get a file per release")
        first = json.loads((directory / "0.2.0.json").read_text(encoding="utf-8"))
        index = json.loads((directory / "0.2.0.requirements.json").read_text(encoding="utf-8"))
        if "requirements" in first:
            failures.append("a release file holds its own index")
        if index != {"A6-R1": page, "A6-R2": page}:
            failures.append(f"a release's index did not carry what it cites: {index}")
        if "shipped_in" in json.dumps(index):
            failures.append("an index stores which releases shipped a requirement")
        if kept(directory)["0.2.0"]["requirements"] != index:
            failures.append("a release read back does not carry its index")
        for path in directory.iterdir():
            text = path.read_text(encoding="utf-8")
            if rendered(json.loads(text)) != text:
                failures.append(f"{path.name} is not what the formatter writes")

        # A kept file is never written again, even when the record now says more.
        before = (directory / "0.1.0.json").read_bytes()
        later = json.loads(json.dumps(record))
        later["releases"][1]["withdrawn"] = "the installer shipped a broken pin"
        later["requirements"]["A6-R2"] = {"feature": "Clean uninstall", "withdrawn": True, "shipped_in": ["0.2.0"]}
        later["releases"].insert(0, release("0.3.0", []))
        if write(later, directory) != ["0.3.0"]:
            failures.append("a kept release was written again")
        if (directory / "0.1.0.json").read_bytes() != before:
            failures.append("a kept file changed")

        # What arose since is carried by the next release, once.
        newest = json.loads((directory / "0.3.0.json").read_text(encoding="utf-8"))
        if newest["withdraws"] != {"0.1.0": "the installer shipped a broken pin"}:
            failures.append(f"a later withdrawal of a release was not carried: {newest['withdraws']}")
        if newest["withdrawn_requirements"] != ["A6-R2"]:
            failures.append(f"a later withdrawal of a requirement was not carried: {newest['withdrawn_requirements']}")
        later["releases"].insert(0, release("0.4.0", []))
        write(later, directory)
        after = json.loads((directory / "0.4.0.json").read_text(encoding="utf-8"))
        if after["withdraws"] or after["withdrawn_requirements"]:
            failures.append("a withdrawal already carried was carried again")

        # Read back whole, a later withdrawal is folded over what it names, and
        # which releases shipped a requirement is read off their entries.
        whole = assembled(kept(directory))
        taken = {one["version"]: one["withdrawn"] for one in whole["releases"]}
        if taken["0.1.0"] != "the installer shipped a broken pin" or taken["0.2.0"] is not None:
            failures.append(f"a later withdrawal was not folded back: {taken}")
        if whole["requirements"]["A6-R2"] != {"feature": "Clean uninstall", "withdrawn": True, "shipped_in": ["0.2.0"]}:
            failures.append(f"a withdrawn requirement read back wrong: {whole['requirements']['A6-R2']}")
        if whole["requirements"]["A6-R1"]["shipped_in"] != ["0.2.0", "0.1.0"]:
            failures.append("which releases shipped a requirement was not read off their entries")
        if any(key in one for one in whole["releases"] for key in EXTRA):
            failures.append("a release read back carries its file's own fields")

        # The releases read back newest first.
        if [one["version"] for one in releases_of(kept(directory))] != ["0.4.0", "0.3.0", "0.2.0", "0.1.0"]:
            failures.append("the kept releases do not read back newest first")

        # Each way a directory can stop saying one thing is refused, and the directory
        # reads again once it is put back.
        def refused(why: str, name: str, text: str | None) -> None:
            path = directory / name
            before = path.read_bytes() if path.exists() else None
            if text is None:
                path.unlink()
            else:
                path.write_text(text, encoding="utf-8")
            try:
                kept(directory)
            except ValueError:
                pass
            else:
                failures.append(f"{why} was read")
            if before is None:
                path.unlink()
            else:
                path.write_bytes(before)

        refused("a file not named for a release", "notes.json", "{}")
        refused("an index for no release", "0.9.0.requirements.json", "{}")
        refused("a release with no index", "0.2.0.requirements.json", None)
        refused("an index both whole and in parts", "0.2.0.requirements.1.json", "{}")
        refused(
            "a release holding its own index",
            "0.2.0.json",
            rendered({**first, "requirements": index}),
        )
        try:
            kept(directory)
        except ValueError as why:
            failures.append(f"a directory put back did not read: {why}")

    # An index longer than the cap is kept in parts of whole features, in the order
    # the release cites them, and reads back as the one index it was.
    def citing(version: str, features: dict[str, int]) -> dict:
        cites = [f"{feature}-R{number}" for feature, count in features.items() for number in range(1, count + 1)]
        return {
            "releases": [release(version, cites)],
            "requirements": {
                identifier: {"feature": identifier.split("-")[0], "url": f"https://example.test/{identifier}", "shipped_in": [version]}
                for identifier in cites
            },
        }

    with tempfile.TemporaryDirectory() as scratch:
        directory = pathlib.Path(scratch) / "changelog"
        wide = citing("0.5.0", {"A6": 10, "B1": 10, "C2": 10})
        write(wide, directory, cap=25)
        names = sorted(path.name for path in directory.iterdir())
        if names != ["0.5.0.json", "0.5.0.requirements.1.json", "0.5.0.requirements.2.json"]:
            failures.append(f"an index over the cap was kept as {names}")
        part = json.loads((directory / "0.5.0.requirements.1.json").read_text(encoding="utf-8"))
        if sorted({identifier.split("-")[0] for identifier in part}) != ["A6", "B1"]:
            failures.append(f"a part does not hold whole features in order: {list(part)}")
        if list(kept(directory)["0.5.0"]["requirements"]) != list(wide["requirements"]):
            failures.append("an index kept in parts does not read back whole")
        refused("an index with a part missing", "0.5.0.requirements.1.json", None)
        refused("an index in one numbered part", "0.5.0.requirements.2.json", None)

        # A feature's index or a release longer than the cap writes nothing.
        for record_, cap, what in (
            (citing("0.6.0", {"A6": 25}), 25, "a feature longer than a file"),
            (citing("0.6.0", {"A6": 1}), 10, "a release longer than a file"),
        ):
            try:
                write(record_, directory, cap=cap)
            except ValueError:
                pass
            else:
                failures.append(f"{what} was written")
            if any(path.name.startswith("0.6.0") for path in directory.iterdir()):
                failures.append(f"{what} left a file behind")

    if kept(pathlib.Path(scratch) / "absent") != {}:
        failures.append("an absent directory was not read as no releases")

    for line in failures:
        print(f"self-test: {line}", file=sys.stderr)
    print("self-test: every claim holds." if not failures else "self-test: FAILED")
    return 1 if failures else 0


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--self-test", action="store_true")
    arguments = parser.parse_args()
    if arguments.self_test:
        return self_test()
    parser.print_help()
    return 2


if __name__ == "__main__":
    raise SystemExit(main())
