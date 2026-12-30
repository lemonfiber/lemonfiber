"""The contract page lists the core's own settings, each as the core declares it.

  contract/core-settings.json   generated from the settings the core declares
  spec 20-architecture/contracts/web-api-settings.md   the page's closed list of them

The page is read strictly. Its table has four columns, and a row this cannot read is
reported rather than passed over:

  | Core setting | What it holds | Takes | Where none is recorded |

`Takes` lists each word in backticks and the whole numbers as `1 to 168`, separated by
commas, or says `a form of its own`. The last column holds the default in backticks, or
says `nothing`.

A setting only the page lists is named and passes, since a page is merged before the core
that declares what it lists. With `--release` it fails, so no version is tagged with one.

The spec is a different repository, so the page arrives as an argument:

  python3 scripts/settings_match_the_contract.py --spec ../spec
"""

from __future__ import annotations

import argparse
import json
import pathlib
import re
import sys

DECLARED = pathlib.Path("contract/core-settings.json")
PAGE = pathlib.Path("20-architecture/contracts/web-api-settings.md")

COLUMNS = ["Core setting", "What it holds", "Takes", "Where none is recorded"]
OWN_FORM = "a form of its own"
NOTHING = "nothing"

QUOTED = re.compile(r"^`([^`]+)`$")
NUMBERS = re.compile(r"^\d+ to \d+$")

# What a setting is held to: everything it takes, and what it holds where none is recorded.
Setting = tuple[frozenset[str], str | None]


def cells(line: str) -> list[str]:
    """The cells of one row of a table."""
    return [cell.strip() for cell in line.strip().strip("|").split("|")]


def taken(cell: str) -> frozenset[str] | None:
    """Everything the `Takes` cell lists, or none where it is not written as one."""
    if cell == OWN_FORM:
        return frozenset()
    found = set()
    for part in cell.split(","):
        quoted = QUOTED.match(part.strip())
        if quoted:
            found.add(quoted.group(1))
        elif NUMBERS.match(part.strip()):
            found.add(part.strip())
        else:
            return None
    return frozenset(found)


def listed(text: str) -> tuple[dict[str, Setting], list[str]]:
    """Every setting the page's table lists, and each row that cannot be read."""
    lines = iter(text.splitlines())
    if not any(cells(line) == COLUMNS for line in lines):
        return {}, [f"{PAGE} has no table with the columns {', '.join(COLUMNS)}"]
    next(lines, None)
    found: dict[str, Setting] = {}
    problems = []
    for line in lines:
        if not line.startswith("|"):
            break
        row = cells(line)
        name = QUOTED.match(row[0])
        takes = taken(row[2]) if len(row) == len(COLUMNS) else None
        unset = QUOTED.match(row[-1])
        if name is None or takes is None or not (unset or row[-1] == NOTHING):
            problems.append(f"{PAGE}: this row cannot be read: {line}")
        elif name.group(1) in found:
            problems.append(f"{PAGE} lists {name.group(1)} twice")
        else:
            found[name.group(1)] = (takes, unset.group(1) if unset else None)
    return found, problems


def declared(text: str) -> dict[str, Setting]:
    """Every setting the core declares."""
    return {
        one["name"]: (frozenset(one["takes"]), one["unset"]) for one in json.loads(text)
    }


def differing(core: dict[str, Setting], page: dict[str, Setting]) -> list[str]:
    """Each setting the page does not list, and what differs of each that both have."""
    problems = [
        f"the core declares {name} and {PAGE} does not list it"
        for name in sorted(core.keys() - page.keys())
    ]
    for name in sorted(core.keys() & page.keys()):
        for what, ours, theirs in (
            ("takes", said(core[name][0]), said(page[name][0])),
            (
                "holds, where none is recorded,",
                core[name][1] or NOTHING,
                page[name][1] or NOTHING,
            ),
        ):
            if ours != theirs:
                problems.append(
                    f"{name} {what} {ours} in the core and {theirs} on {PAGE}"
                )
    return problems


def undeclared(core: dict[str, Setting], page: dict[str, Setting]) -> list[str]:
    """Each setting the page lists and the core does not declare."""
    return [
        f"{PAGE} lists {name} and the core does not declare it"
        for name in sorted(page.keys() - core.keys())
    ]


def said(takes: frozenset[str]) -> str:
    """What a setting takes, in words."""
    return ", ".join(sorted(takes)) or OWN_FORM


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--spec", type=pathlib.Path, default=pathlib.Path(".spec-canonical")
    )
    parser.add_argument("--repo", type=pathlib.Path, default=pathlib.Path("."))
    parser.add_argument(
        "--release",
        action="store_true",
        help="fail for a setting only the page lists, as a release does",
    )
    args = parser.parse_args()

    core = declared((args.repo / DECLARED).read_text(encoding="utf-8"))
    page, problems = listed((args.spec / PAGE).read_text(encoding="utf-8"))
    if not core:
        problems.append(f"{DECLARED} lists no setting")
    if page or not problems:
        problems += differing(core, page)
    ahead = undeclared(core, page)
    if args.release:
        problems += ahead
    else:
        for one in ahead:
            print(f"::warning::{one}")
    for problem in problems:
        print(f"::error::{problem}", file=sys.stderr)
    if problems:
        return 1
    print(f"the page lists all {len(core)} settings of the core as they are declared")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
