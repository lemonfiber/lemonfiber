#!/usr/bin/env python3
"""The commit `release-record-kept` makes of the files the record's recipes wrote (OPS-R99).

The job that runs `just changelog` and `just contract` hands on an archive of the files
they changed. This opens it in the job that holds the release App's token, so it trusts
nothing in it: every member must be a regular file named as a file of the record or the
contract, it is unpacked with the standard library's `data` filter, and each file is
read without following a link and from inside the directory it was unpacked to. The
commit `written` names as `main` is the commit's parent only where it is the commit this
script was checked out at, so an earlier job's output never chooses the code that runs
here. What it prints is the `createCommitOnBranch` request carrying those files, which a
later step sends; this reads no token and reaches no network.

Run:  python3 scripts/the_files_a_record_commits.py --self-test
"""

from __future__ import annotations

import argparse
import base64
import io
import json
import os
import pathlib
import re
import subprocess
import sys
import tarfile
import tempfile

# A path the recipes may write: a release's file or index, or a file of the contract.
ALLOWED = re.compile(
    r"^(reference/changelog/\d+\.\d+\.\d+(\.requirements(\.[1-9]\d*)?)?\.json"
    r"|contract/[A-Za-z0-9._/-]+)$"
)

# A full commit as git names one.
COMMIT = re.compile(r"^[0-9a-f]{40}$")

# A repository under its owner, and a branch of it.
REPOSITORY = re.compile(r"^[A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+$")
BRANCH = re.compile(r"^[A-Za-z0-9._/-]+$")


def named(path: str) -> bool:
    """Whether `path` names a file of the record or the contract, and nothing beside it."""
    parts = path.split("/")
    return ALLOWED.match(path) is not None and not any(part in ("", ".", "..") for part in parts)


def held(archive: tarfile.TarFile) -> list[str]:
    """Every member's name, where each is a regular file the recipes may write."""
    names = []
    for member in archive.getmembers():
        if not member.isfile():
            raise ValueError(f"{member.name!r} is not a regular file")
        if not named(member.name):
            raise ValueError(f"{member.name!r} is neither a file of the record nor of the contract")
        names.append(member.name)
    if not names:
        raise ValueError("the archive holds no file")
    if len(set(names)) != len(names):
        raise ValueError("the archive holds a file twice")
    return names


def unpacked(archive: pathlib.Path, tree: pathlib.Path) -> dict[str, bytes]:
    """Each file the archive holds, by its path, read from where it was unpacked."""
    with tarfile.open(archive) as opened:
        names = held(opened)
        opened.extractall(tree, filter="data")
    root = tree.resolve()
    files = {}
    for name in names:
        path = tree / name
        if path.is_symlink() or not path.resolve().is_relative_to(root):
            raise ValueError(f"{name!r} is not a file inside what was unpacked")
        descriptor = os.open(path, os.O_RDONLY | os.O_NOFOLLOW)
        with os.fdopen(descriptor, "rb") as handle:
            files[name] = handle.read()
    return files


def at(checkout: pathlib.Path) -> str:
    """The commit `checkout` is at."""
    return subprocess.run(
        ["git", "-C", str(checkout), "rev-parse", "HEAD"], capture_output=True, text=True, check=True
    ).stdout.strip()


def follows(parent: str, checkout: pathlib.Path) -> str:
    """`parent`, where it is the commit `checkout` is at; the commit the written files follow."""
    if parent != at(checkout):
        raise ValueError(f"{parent!r} is not the commit these scripts were taken from")
    return parent


def request(
    repository: str, branch: str, parent: str, headline: str, body: str, files: dict[str, bytes]
) -> dict:
    """The GraphQL request committing `files` onto `branch` at `parent`."""
    for value, shape, what in (
        (repository, REPOSITORY, "a repository"),
        (branch, BRANCH, "a branch"),
        (parent, COMMIT, "a full commit"),
    ):
        if shape.match(value) is None:
            raise ValueError(f"{value!r} is not {what}")
    return {
        "query": (
            "mutation($input: CreateCommitOnBranchInput!) "
            "{ createCommitOnBranch(input: $input) { commit { oid } } }"
        ),
        "variables": {
            "input": {
                "branch": {"repositoryNameWithOwner": repository, "branchName": branch},
                "expectedHeadOid": parent,
                "message": {"headline": headline, "body": body},
                "fileChanges": {
                    "additions": [
                        {"path": path, "contents": base64.b64encode(contents).decode()}
                        for path, contents in sorted(files.items())
                    ]
                },
            }
        },
    }


def self_test() -> int:
    """Hold every claim this makes, against archives it builds for itself."""
    failures: list[str] = []
    parent = "0" * 40

    def archived(scratch: pathlib.Path, *members: tarfile.TarInfo, data: bytes = b"{}\n") -> pathlib.Path:
        path = scratch / f"kept-{len(list(scratch.iterdir()))}.tar"
        with tarfile.open(path, "w") as archive:
            for member in members:
                if member.isfile():
                    member.size = len(data)
                    archive.addfile(member, io.BytesIO(data))
                else:
                    archive.addfile(member)
        return path

    def file(name: str) -> tarfile.TarInfo:
        return tarfile.TarInfo(name)

    def special(name: str, kind: bytes, to: str = "") -> tarfile.TarInfo:
        member = tarfile.TarInfo(name)
        member.type = kind
        member.linkname = to
        return member

    with tempfile.TemporaryDirectory() as scratch:
        scratch = pathlib.Path(scratch)
        checkout = scratch / "checkout"
        checkout.mkdir()
        for command in (
            ["init", "--quiet"],
            [
                "-c",
                "user.name=self-test",
                "-c",
                "user.email=self-test@invalid",
                "-c",
                "commit.gpgsign=false",
                "commit",
                "--quiet",
                "--allow-empty",
                "--message",
                "main",
            ],
        ):
            subprocess.run(["git", "-C", str(checkout), *command], check=True, capture_output=True)
        main = at(checkout)
        if follows(main, checkout) != main:
            failures.append("the commit the scripts were taken from was not taken as the parent")
        for what, named_commit in {
            "a written output naming another commit": "f" * 40 if main != "f" * 40 else "e" * 40,
            "a written output naming nothing": "",
        }.items():
            try:
                follows(named_commit, checkout)
            except ValueError:
                pass
            else:
                failures.append(f"{what} was taken as the parent")

        good = archived(
            scratch,
            file("reference/changelog/0.18.0.json"),
            file("reference/changelog/0.18.0.requirements.json"),
            file("contract/web-api/examples/kinds/news.json"),
        )
        tree = scratch / "tree-good"
        files = unpacked(good, tree)
        made = request("lemonfiber/lemonfiber", "release/record", parent, "headline", "body", files)
        added = made["variables"]["input"]["fileChanges"]["additions"]
        contents = {one["path"]: base64.b64decode(one["contents"]) for one in added}
        if len(files) != 3 or len(added) != 3 or contents != dict.fromkeys(files, b"{}\n"):
            failures.append(f"a good archive did not become a commit of its files: {added}")

        refusals = {
            "a symbolic link with a record's name": [
                special("reference/changelog/0.18.0.json", tarfile.SYMTYPE, "/etc/passwd")
            ],
            "a hard link with a record's name": [
                file("contract/a.json"),
                special("reference/changelog/0.18.0.json", tarfile.LNKTYPE, "contract/a.json"),
            ],
            "a path climbing out of the contract": [file("contract/../../etc/passwd")],
            "a path naming the contract's own directory": [file("contract/./a.json")],
            "an absolute path": [file("/etc/passwd")],
            "a file outside the record and the contract": [file("scripts/evil.py")],
            "a directory": [special("contract/dir", tarfile.DIRTYPE)],
            "a file twice": [file("contract/a.json"), file("contract/a.json")],
            "nothing": [],
        }
        for what, members in refusals.items():
            try:
                unpacked(archived(scratch, *members), scratch / f"tree-{len(list(scratch.iterdir()))}")
            except (ValueError, tarfile.TarError):
                pass
            else:
                failures.append(f"{what} was taken")
        if (scratch / "etc").exists():
            failures.append("a refused archive wrote outside where it was unpacked")

        for what, arguments in {
            "a repository that is not one": ("lemonfiber", "release/record", parent),
            "a branch with a space": ("lemonfiber/lemonfiber", "release record", parent),
            "a short commit": ("lemonfiber/lemonfiber", "release/record", "abc1234"),
        }.items():
            try:
                request(*arguments, "headline", "body", files)
            except ValueError:
                pass
            else:
                failures.append(f"{what} was taken")

    for line in failures:
        print(f"self-test: {line}", file=sys.stderr)
    print("self-test: every claim holds." if not failures else "self-test: FAILED")
    return 1 if failures else 0


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--self-test", action="store_true")
    parser.add_argument("--archive", type=pathlib.Path, help="the archive the recipes' job handed on")
    parser.add_argument("--tree", type=pathlib.Path, help="an empty directory to unpack it into")
    parser.add_argument("--repository", help="owner/name the commit is made in")
    parser.add_argument("--branch", help="the branch the commit is made on")
    parser.add_argument("--parent", help="the commit `written` ran the recipes at, which the commit follows")
    parser.add_argument("--headline", help="the commit's headline")
    parser.add_argument("--body-file", type=pathlib.Path, help="a file holding the commit's body")
    arguments = parser.parse_args()
    if arguments.self_test:
        return self_test()
    needed = ("archive", "tree", "repository", "branch", "parent", "headline", "body_file")
    if any(getattr(arguments, name) is None for name in needed):
        parser.print_help()
        return 2
    try:
        parent = follows(arguments.parent, pathlib.Path(__file__).resolve().parent.parent)
        files = unpacked(arguments.archive, arguments.tree)
        made = request(
            arguments.repository,
            arguments.branch,
            parent,
            arguments.headline,
            arguments.body_file.read_text(encoding="utf-8").rstrip("\n"),
            files,
        )
    except (ValueError, OSError, tarfile.TarError, subprocess.CalledProcessError) as why:
        print(f"::error::{why}", file=sys.stderr)
        return 1
    json.dump(made, sys.stdout)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
