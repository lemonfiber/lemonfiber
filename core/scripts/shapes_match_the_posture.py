"""The image workflow runs each shape with what lemonfiber writes for it, and nothing beside.

Two artefacts describe what a privileged shape is given:

  contract/shapes.json                          generated from the shapes the manifest reads
  spec .github/workflows/first-party-image.yml  `SHAPES`, which the posture job runs an image with

The second is what proves a first-party image before it ships: a shape it grants
more than lemonfiber writes proves an image under a posture no operator runs, and
one it grants less refuses an image that would run. This holds the two to each
other, in both directions: every shape, its capabilities, its devices and whether
its devices' group goes with them.

The spec is a different repository and this one does not vendor it, so the
workflow arrives as an argument. CI checks it out beside the tree under review;
by hand it is whatever spec clone is at hand:

  python3 scripts/shapes_match_the_posture.py --spec ../spec

Reading nothing is a failure, not a pass. A workflow that stopped declaring the
table this parses would otherwise agree with any shapes at all.
"""

from __future__ import annotations

import argparse
import ast
import json
import pathlib
import sys

# The committed artefact, relative to the repository root.
ARTEFACT = pathlib.Path("contract/shapes.json")

# The workflow holding the table, relative to the spec's root.
WORKFLOW = pathlib.Path(".github/workflows/first-party-image.yml")

# The name the posture step gives its table.
TABLE = "SHAPES"


def written(root: pathlib.Path) -> dict[str, dict]:
    """Each shape lemonfiber writes, by name, as the committed artefact lists it."""
    read = json.loads((root / ARTEFACT).read_text(encoding="utf-8"))
    return {
        shape["name"]: {"grants": shape["grants"], "devices": shape["devices"], "grouped": shape["grouped"]}
        for shape in read["shapes"]
    }


def posture(spec: pathlib.Path) -> dict[str, dict] | None:
    """The table the posture step runs an image with, or nothing where no step declares one.

    The step is Python embedded in the workflow, indented under its `run`; each line is
    parsed once the block's own indentation is taken off, so a table split over lines
    reads as it does when the step runs.
    """
    text = (spec / WORKFLOW).read_text(encoding="utf-8")
    for block in text.split("<<'PY'\n")[1:]:
        lines = []
        for line in block.split("\n"):
            if line.strip() == "PY":
                break
            lines.append(line)
        indent = min((len(line) - len(line.lstrip()) for line in lines if line.strip()), default=0)
        source = "\n".join(line[indent:] for line in lines)
        try:
            tree = ast.parse(source)
        except SyntaxError:
            continue
        for node in tree.body:
            if isinstance(node, ast.Assign) and any(getattr(target, "id", "") == TABLE for target in node.targets):
                return ast.literal_eval(node.value)
    return None


def disagreements(core: dict[str, dict], held: dict[str, dict]) -> list[str]:
    """Each way the posture's table is not what lemonfiber writes."""
    found = [f"the posture runs no shape {name!r}, which lemonfiber writes" for name in sorted(core.keys() - held.keys())]
    found += [f"the posture runs a shape {name!r}, which lemonfiber does not write" for name in sorted(held.keys() - core.keys())]
    for name in sorted(core.keys() & held.keys()):
        for field, expected in core[name].items():
            if held[name].get(field) != expected:
                found.append(f"the posture gives {name} {field} {held[name].get(field)!r}, where lemonfiber writes {expected!r}")
        found += [
            f"the posture gives {name} {field}, which lemonfiber does not write"
            for field in sorted(held[name].keys() - core[name].keys())
        ]
    return found


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n", 1)[0])
    parser.add_argument("--spec", required=True, type=pathlib.Path, help="a checkout of lemonfiber/spec")
    parser.add_argument("--root", default=pathlib.Path("."), type=pathlib.Path, help="this repository's root")
    arguments = parser.parse_args()
    core = written(arguments.root)
    if not core:
        print(f"{ARTEFACT} lists no shape", file=sys.stderr)
        return 2
    held = posture(arguments.spec)
    if held is None:
        print(f"{WORKFLOW} declares no {TABLE} in any step", file=sys.stderr)
        return 2
    found = disagreements(core, held)
    for one in found:
        print(one, file=sys.stderr)
    if found:
        return 1
    print(f"the posture runs each of the {len(core)} shapes as lemonfiber writes it")
    return 0


if __name__ == "__main__":
    sys.exit(main())
