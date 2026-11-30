"""Let a maintainer build a version tag its own run cannot build, from `main` (OPS-R97).

A tag push runs the workflow and the `cargo-dist` configuration of the tagged
commit, and a tag never moves, so a tag whose commit names a runner GitHub no
longer offers has a run that cannot build and nothing at that commit can change
it. This adds a `workflow_dispatch` naming the tag to the one pipeline:

  dispatch     the workflow takes one input, the tag
  source       before anything is built, the plan job refuses a dispatch from
                 anywhere but `main` or by anybody but a maintainer, a name that
                 is not exactly a version tag (read as an argument and held to the
                 shape before anything else uses it), a tag naming a commit `main`
                 does not hold or declaring another version, and a tag with a
                 published release (`the_tag_a_dispatch_names.py`)
  runners      the plan is the tagged commit's own, `dist host --steps=create` in
                 a worktree of it, with each target's runner taken from `main`'s
                 `dist plan`, refused where the targets, the artifacts or the
                 `cargo-dist` version differ; the plan job checks nothing else
                 out and runs only `main`'s code
  commit       every other job checks the tagged commit out, and refuses a tree
                 that is not it
  attested     each build signs a second attestation per artifact, naming the
                 tag, the tagged commit, `main`'s commit and the run
  verified     before the token that writes a release is minted, every artifact
                 is held to its checksum and to both attestations
  replaced     a draft of the tag nobody published is deleted, and a published
                 release refuses the run

A pushed tag builds as before: every step this adds runs only for a dispatch,
except that each job holds its checkout to the commit the plan names, which for a
push is the tagged commit the checkout already is.

Run from `just release-workflow`, after the other patches. Anything it cannot
find exactly once is a hard failure rather than a silent skip, and
`verify_release_workflow.py` reads the result. `--self-test` runs the steps it
wrote, as written in the workflow, against a scratch repository and a stub `gh`:
every refusal above refuses, and what a dispatch builds from the tag holds.
"""

import pathlib
import sys

import attest_the_global_artifacts as attested
import bound_release_jobs as bounds
import pin_release_actions
import scope_release_permissions as permissions
import the_commit_a_release_is_cut_from as cut_from

WORKFLOW = pathlib.Path(".github/workflows/release.yml")

PINNED = pin_release_actions.pinned_in_the_tree()
CHECKOUT = "actions/checkout@{} # {}".format(*PINNED["actions/checkout@v6"])
UPLOAD = "actions/upload-artifact@{} # {}".format(*PINNED["actions/upload-artifact@v7"])

HELPER = "scripts/the_tag_a_dispatch_names.py"
SOURCE_TYPE = "https://lemonfiber.app/attestations/release-source/v1"
SOURCE_ARTIFACT = "release-source"
DISPATCHED = "${{ github.event_name == 'workflow_dispatch' }}"
WAS_DISPATCHED = "${{ needs.plan.outputs.dispatched == 'true' }}"

DISPATCH = cut_from.TRIGGER_VERSION + """  # A maintainer builds a version tag its own run cannot build: the tagged
  # commit's tree, with this workflow and each target's runner from `main`
  # (OPS-R97, scripts/a_tag_main_builds.py).
  workflow_dispatch:
    inputs:
      tag:
        description: "The version tag to build, e.g. v0.18.0"
        required: true
        type: string
"""

OUTPUTS_GENERATED = """    outputs:
      val: ${{ steps.plan.outputs.manifest }}
      tag: ${{ !github.event.pull_request && github.ref_name || '' }}
      publishing: ${{ !github.event.pull_request }}
"""

OUTPUTS = """    outputs:
      val: ${{ steps.runners.outputs.manifest || steps.plan.outputs.manifest }}
      tag: ${{ github.event_name == 'workflow_dispatch' && steps.source.outputs.tag || github.event_name == 'push' && github.ref_name || '' }}
      publishing: ${{ !github.event.pull_request }}
      commit: ${{ github.event_name == 'workflow_dispatch' && steps.source.outputs.commit || github.event_name == 'push' && github.sha || '' }}
      main: ${{ github.event_name == 'workflow_dispatch' && github.sha || '' }}
      dispatched: ${{ github.event_name == 'workflow_dispatch' }}
"""

assert cut_from.ON_MAIN.endswith(cut_from.PLAN_INSTALL)
ON_MAIN_CHECK = cut_from.ON_MAIN[: -len(cut_from.PLAN_INSTALL)]

# The statement the second attestation makes, and the record the workflows that
# finish a draft read, written the same way everywhere it is written.
STATEMENT_ENV = """          RELEASE_TAG: ${{ needs.plan.outputs.tag }}
          BUILT: ${{ needs.plan.outputs.commit }}
          MAIN: ${{ needs.plan.outputs.main }}
          RUN: ${{ github.server_url }}/${{ github.repository }}/actions/runs/${{ github.run_id }}
"""

def statement(tag: str = "$RELEASE_TAG", commit: str = "$BUILT") -> str:
    """The shell that prints the statement, from the variables holding its parts."""
    return (
        f'jq -cn --arg tag "{tag}" --arg commit "{commit}" --arg main "$MAIN" --arg run "$RUN" '
        "'{tag: $tag, commit: $commit, main: $main, run: $run}'"
    )


STATEMENT = statement()

SOURCE = ON_MAIN_CHECK + f"""      # A dispatch names a tag, and the name is a person's: it reaches every
      # command as an argument and is held to the version-tag shape before
      # anything else reads it. The tag must name a commit `main` holds that
      # declares the tag's version, and have no published release (OPS-R97).
      - name: The tag a dispatch names
        id: source
        if: {DISPATCHED}
        env:
          NAMED: ${{{{ inputs.tag }}}}
          DISPATCHED_FROM: ${{{{ github.ref }}}}
          ACTOR: ${{{{ github.actor }}}}
          REPO: ${{{{ github.repository }}}}
          MAIN: ${{{{ github.sha }}}}
          RUN: ${{{{ github.server_url }}}}/${{{{ github.repository }}}}/actions/runs/${{{{ github.run_id }}}}
        run: |
          set -euo pipefail
          python3 {HELPER} name "$NAMED"
          if [ "$DISPATCHED_FROM" != refs/heads/main ]; then
            echo "::error::dispatched from ${{DISPATCHED_FROM}}; a tag is built only by a dispatch from refs/heads/main"
            exit 1
          fi
          role=$(gh api "repos/${{REPO}}/collaborators/${{ACTOR}}/permission" --jq .role_name)
          case "$role" in
            admin|maintain) ;;
            *) echo "::error::${{ACTOR}} holds ${{role}}, and only a maintainer builds a tag"; exit 1 ;;
          esac
          set --
          if [ "$(git rev-parse --is-shallow-repository)" = true ]; then
            set -- --unshallow
          fi
          git fetch --quiet --no-tags "$@" origin "+refs/tags/${{NAMED}}:refs/tags/${{NAMED}}"
          commit=$(git rev-parse --verify "refs/tags/${{NAMED}}^{{commit}}")
          if ! git merge-base --is-ancestor "$commit" "$MAIN"; then
            echo "::error::${{NAMED}} names ${{commit}}, which main at ${{MAIN}} does not hold"
            exit 1
          fi
          git show "${{commit}}:Cargo.toml" > "$RUNNER_TEMP/tag-Cargo.toml"
          python3 {HELPER} declares "$NAMED" "$RUNNER_TEMP/tag-Cargo.toml"
          if draft=$(gh api "repos/${{REPO}}/releases/tags/${{NAMED}}" --jq .draft 2> "$RUNNER_TEMP/release.err"); then
            if [ "$draft" != true ]; then
              echo "::error::${{NAMED}} has a published release, which is never built again"
              exit 1
            fi
          elif ! grep -q "HTTP 404" "$RUNNER_TEMP/release.err"; then
            cat "$RUNNER_TEMP/release.err"
            exit 1
          fi
          {statement("$NAMED", "$commit")} > "$RUNNER_TEMP/{SOURCE_ARTIFACT}.json"
          {{
            echo "tag=${{NAMED}}"
            echo "commit=${{commit}}"
          }} >> "$GITHUB_OUTPUT"
""" + cut_from.PLAN_INSTALL

def holds(commit: str) -> str:
    """The step after a checkout that refuses a tree other than `commit`."""
    return f"""      - name: The tree is the commit this run builds
        if: ${{{{ {commit} != '' }}}}
        env:
          BUILT: ${{{{ {commit} }}}}
        run: |
          set -euo pipefail
          held=$(git rev-parse HEAD)
          if [ "$held" != "$BUILT" ]; then
            echo "::error::the checkout is ${{held}}, and this run builds ${{BUILT}}"
            exit 1
          fi
"""


PLAN_UPLOAD = f"""      - name: "Upload dist-manifest.json"
        uses: {UPLOAD}
        with:
          name: artifacts-plan-dist-manifest
"""

RUNNERS = f"""      # A dispatch's plan job plans `main`'s tree above and reads the tagged
      # commit's as data in a worktree of its own, so it runs nothing the tag
      # carries. The plan is the tagged commit's, each target on the runner
      # `main` names for it, refused where the two differ in anything else
      # (OPS-R97).
      - name: The tag's plan on main's runners
        id: runners
        if: {DISPATCHED}
        env:
          RELEASE_TAG: ${{{{ steps.source.outputs.tag }}}}
          BUILT: ${{{{ steps.source.outputs.commit }}}}
        run: |
          set -euo pipefail
          tree="$RUNNER_TEMP/tag"
          git worktree add --quiet --detach "$tree" "$BUILT"
          if [ "$(git -C "$tree" rev-parse HEAD)" != "$BUILT" ]; then
            echo "::error::the tagged tree is not ${{BUILT}}"
            exit 1
          fi
          (cd "$tree" && dist host --steps=create "--tag=$RELEASE_TAG" --output-format=json) > "$RUNNER_TEMP/tag-plan.json"
          python3 {HELPER} runners "$RUNNER_TEMP/tag-plan.json" plan-dist-manifest.json \\
            "$tree/Cargo.toml" Cargo.toml > "$RUNNER_TEMP/plan.json"
          mv "$RUNNER_TEMP/plan.json" plan-dist-manifest.json
          echo "manifest=$(jq -c "." plan-dist-manifest.json)" >> "$GITHUB_OUTPUT"
      # What the run built from, for the workflows that finish its draft.
      - name: Record what the dispatch builds
        if: {DISPATCHED}
        uses: {UPLOAD}
        with:
          name: {SOURCE_ARTIFACT}
          path: ${{{{ runner.temp }}}}/{SOURCE_ARTIFACT}.json
""" + PLAN_UPLOAD

CHECKED_OUT = f"""      - uses: {CHECKOUT}
        with:
          persist-credentials: false
          submodules: recursive
"""

CHECKS_OUT_THE_COMMIT = f"""      - uses: {CHECKOUT}
        with:
          ref: ${{{{ needs.plan.outputs.commit }}}}
          persist-credentials: false
          submodules: recursive
{holds("needs.plan.outputs.commit")}"""

# Each job after the plan, which checks out the commit the plan names.
BUILDING_JOBS = ("build-local-artifacts", "build-global-artifacts", "host", "announce")


def attests_the_source(subject: str) -> str:
    """The steps that sign the second attestation over `subject`."""
    return f"""      # GitHub's provenance names the run, which a dispatch makes on `main`;
      # this names the tag and the commit the run built (OPS-R97).
      - name: What the dispatch built from
        if: {WAS_DISPATCHED}
        env:
{STATEMENT_ENV}        run: |
          {STATEMENT} > "$RUNNER_TEMP/{SOURCE_ARTIFACT}.json"
      - name: Attest the source
        if: {WAS_DISPATCHED}
        uses: {attested.ATTEST}
        with:
          subject-path: {subject}
          predicate-type: {SOURCE_TYPE}
          predicate-path: ${{{{ runner.temp }}}}/{SOURCE_ARTIFACT}.json
"""


LOCAL_SUBJECT = '"target/distrib/*${{ join(matrix.targets, \', \') }}*"'
LOCAL_ATTEST = f"""      - name: Attest
        uses: {attested.ATTEST}
        with:
          subject-path: {LOCAL_SUBJECT}
"""
LOCAL_ATTESTED = LOCAL_ATTEST + attests_the_source(LOCAL_SUBJECT)

GLOBAL_ATTESTED = attested.ATTESTED + attests_the_source("${{ steps.cargo-dist.outputs.paths }}")

CLEANUP = """      - name: Cleanup
        run: |
          # Remove the granular manifests
          rm -f artifacts/*-dist-manifest.json
"""

VERIFY_ARGS = (
    '--repo "$REPO" --signer-workflow "$REPO/.github/workflows/release.yml" '
    '--source-ref refs/heads/main --source-digest "$MAIN" --deny-self-hosted-runners'
)

VERIFIED = CLEANUP + f"""      # A dispatched run's provenance names `main`, and its second attestation the
      # tag's commit. Every artifact the release would carry is one the plan
      # names, matches its checksum and carries both, before the token that writes
      # a release exists (OPS-R97). `dist` ends each checksum file with a blank
      # line, which a strict check refuses, so that line is left out.
      - name: Every artifact is what this run built from the tag
        if: {WAS_DISPATCHED}
        env:
{STATEMENT_ENV}          REPO: ${{{{ github.repository }}}}
          SOURCE_TYPE: {SOURCE_TYPE}
        run: |
          set -euo pipefail
          cd artifacts
          jq -r '.artifacts | keys[]' dist-manifest.json > "$RUNNER_TEMP/named"
          if [ ! -s "$RUNNER_TEMP/named" ]; then
            echo "::error::the manifest names no artifact"
            exit 1
          fi
          for held in *; do
            if [ "$held" != dist-manifest.json ] && ! grep -Fxq -- "$held" "$RUNNER_TEMP/named"; then
              echo "::error::${{held}} would be released and is no artifact the plan names"
              exit 1
            fi
          done
          want=$({STATEMENT})
          while IFS= read -r named; do
            if [ ! -f "$named" ]; then
              echo "::error::the plan names ${{named}}, and the run built none"
              exit 1
            fi
            case "$named" in
              *.sha256 | sha256.sum) grep -v '^$' "$named" | sha256sum --check --strict - ;;
            esac
            gh attestation verify "$named" {VERIFY_ARGS} > /dev/null
            if ! gh attestation verify "$named" {VERIFY_ARGS} --predicate-type "$SOURCE_TYPE" --format json \\
              | jq -e --argjson want "$want" 'any(.[]; .verificationResult.statement.predicate == $want)' > /dev/null; then
              echo "::error::${{named}} carries no attestation that this run built it from ${{RELEASE_TAG}} at ${{BUILT}}"
              exit 1
            fi
          done < "$RUNNER_TEMP/named"
"""

REPLACES = f"""      # A dispatch may replace a draft of the tag nobody published, and never a
      # published release (OPS-R97). Deleting a release leaves its tag.
      - name: A dispatch replaces only a draft
        if: {WAS_DISPATCHED}
        env:
          GH_TOKEN: ${{{{ steps.token.outputs.token }}}}
          RELEASE_TAG: ${{{{ needs.plan.outputs.tag }}}}
          REPO: ${{{{ github.repository }}}}
        run: |
          set -euo pipefail
          gh api --paginate "repos/${{REPO}}/releases?per_page=100" \\
            --jq '.[] | select(.tag_name == env.RELEASE_TAG) | "\\(.id) \\(.draft)"' > "$RUNNER_TEMP/held"
          if grep -q ' false$' "$RUNNER_TEMP/held"; then
            echo "::error::$RELEASE_TAG has a published release, which is never replaced"
            exit 1
          fi
          while read -r id _; do
            gh api --method DELETE "repos/${{REPO}}/releases/${{id}}"
            echo "deleted the unpublished draft ${{id}} of ${{RELEASE_TAG}}"
          done < "$RUNNER_TEMP/held"
""" + permissions.CREATES_WITH_TOKEN

PATCHES = (
    ("the tag trigger", cut_from.TRIGGER_VERSION, DISPATCH),
    ("the plan job's outputs", OUTPUTS_GENERATED, OUTPUTS),
    ("the check that the tag is on main", cut_from.ON_MAIN, SOURCE),
    ("the plan's upload", PLAN_UPLOAD, RUNNERS),
    ("the local build's attestation", LOCAL_ATTEST, LOCAL_ATTESTED),
    ("the global build's attestation", attested.ATTESTED, GLOBAL_ATTESTED),
    ("the host job's cleanup", CLEANUP, VERIFIED),
    ("the release step", permissions.CREATES_WITH_TOKEN, REPLACES),
)


def jobs(text: str) -> list[tuple[str, str]]:
    """The file cut into its jobs, each with its name; what comes before them is named ''."""
    cut, name, lines, inside = [], "", [], False
    for line in text.splitlines(keepends=True):
        header = bounds.JOB.match(line)
        if inside and header:
            cut.append((name, "".join(lines)))
            name, lines = header.group(1), []
        inside = inside or line == "jobs:\n"
        lines.append(line)
    cut.append((name, "".join(lines)))
    return cut


def checks_out_the_commit(text: str) -> str:
    out = []
    for name, body in jobs(text):
        if name in BUILDING_JOBS:
            if body.count(CHECKED_OUT) != 1:
                raise SystemExit(f"{WORKFLOW}: the {name} job does not check out exactly once as this patch expects")
            body = body.replace(CHECKED_OUT, CHECKS_OUT_THE_COMMIT, 1)
        out.append(body)
    return "".join(out)


def patched(text: str) -> str:
    for what, generated, _ in PATCHES:
        if text.count(generated) != 1:
            raise SystemExit(
                f"{WORKFLOW} does not carry {what} exactly once as this patch expects. "
                "cargo-dist or another patch has changed what it writes, so read the "
                "new file and decide again rather than trusting this."
            )
    for _, generated, patch in PATCHES:
        text = text.replace(generated, patch, 1)
    return checks_out_the_commit(text)


# A `gh` that answers as the case says, through the environment, and keeps what
# it was asked to delete.
GH_STUB = r"""#!/usr/bin/env bash
set -euo pipefail
case "$*" in
  *"/permission --jq .role_name"*) echo "$STUB_ROLE" ;;
  *"/releases/tags/"*)
    if [ "$STUB_RELEASE" = 404 ]; then echo "gh: Not Found (HTTP 404)" >&2; exit 1; fi
    echo "$STUB_RELEASE" ;;
  "api --paginate"*) printf '%s' "$STUB_HELD" ;;
  "api --method DELETE"*) echo "$4" >> "$STUB_DELETED" ;;
  *"--predicate-type"*) [ "$STUB_SIGNED" = yes ] || exit 1; printf '%s' "$STUB_STATEMENTS" ;;
  "attestation verify"*) [ "$STUB_SIGNED" = yes ] || exit 1 ;;
  *) echo "the stub was not told about: $*" >&2; exit 1 ;;
esac
"""


def step(workflow: dict, job: str, name: str) -> str:
    return next(s["run"] for s in workflow["jobs"][job]["steps"] if s.get("name") == name)


def git(cwd: pathlib.Path, *args: str) -> str:
    import subprocess

    return subprocess.run(
        ["git", "-c", "user.name=t", "-c", "user.email=t@t", "-c", "commit.gpgsign=false", "-c", "tag.gpgsign=false", *args],
        cwd=cwd, check=True, capture_output=True, text=True,
    ).stdout.strip()


def self_test() -> int:
    """Run the steps this writes, as written, against a scratch repository and a stub `gh`."""
    import json
    import os
    import shutil
    import subprocess
    import tempfile

    import yaml

    workflow = yaml.safe_load(WORKFLOW.read_text(encoding="utf-8"))
    source = step(workflow, "plan", "The tag a dispatch names")
    holds_run = step(workflow, "build-local-artifacts", "The tree is the commit this run builds")
    replaces = step(workflow, "host", "A dispatch replaces only a draft")
    verifies = step(workflow, "host", "Every artifact is what this run built from the tag")
    helper = pathlib.Path(HELPER).resolve()
    results: dict[str, bool] = {}
    with tempfile.TemporaryDirectory() as scratch:
        root = pathlib.Path(scratch)
        origin, work, bin_dir, temp = root / "origin", root / "work", root / "bin", root / "temp"
        for d in (origin, bin_dir, temp):
            d.mkdir()
        (bin_dir / "gh").write_text(GH_STUB)
        (bin_dir / "gh").chmod(0o755)
        git(origin, "init", "-q", "-b", "main")
        (origin / "Cargo.toml").write_text('[workspace.package]\nversion = "0.18.0"\n')
        git(origin, "add", "-A")
        git(origin, "commit", "-qm", "tagged")
        tagged = git(origin, "rev-parse", "HEAD")
        git(origin, "tag", "-a", "v0.18.0", "-m", "v0.18.0")
        git(origin, "tag", "-a", "v0.18.9", "-m", "declares 0.18.0")
        git(origin, "checkout", "-qb", "side")
        (origin / "Cargo.toml").write_text('[workspace.package]\nversion = "0.18.1"\n')
        git(origin, "commit", "-qam", "never merged")
        git(origin, "tag", "-a", "v0.18.1", "-m", "v0.18.1")
        git(origin, "checkout", "-q", "main")
        (origin / "README").write_text("main moved on\n")
        git(origin, "add", "-A")
        git(origin, "commit", "-qm", "main")
        main_commit = git(origin, "rev-parse", "HEAD")
        git(root, "clone", "-q", "--no-tags", str(origin), str(work))
        (work / "scripts").mkdir()
        shutil.copy(helper, work / "scripts" / helper.name)

        def run(script: str, cwd: pathlib.Path, **env: str) -> tuple[int, str]:
            output = temp / "output"
            output.write_text("")
            base = {
                "PATH": f"{bin_dir}{os.pathsep}{os.environ['PATH']}",
                "HOME": os.environ.get("HOME", scratch),
                "RUNNER_TEMP": str(temp),
                "GITHUB_OUTPUT": str(output),
                "STUB_DELETED": str(temp / "deleted"),
            }
            done = subprocess.run(["bash", "-e", "-c", script], cwd=cwd, env={**base, **env}, capture_output=True, text=True)
            return done.returncode, output.read_text()

        dispatch = {
            "NAMED": "v0.18.0", "DISPATCHED_FROM": "refs/heads/main", "ACTOR": "someone", "REPO": "o/r",
            "MAIN": main_commit, "RUN": "https://x/o/r/actions/runs/1", "STUB_ROLE": "maintain", "STUB_RELEASE": "404",
        }
        code, out = run(source, work, **dispatch)
        results["a maintainer's dispatch of a tag on main is built"] = code == 0 and f"commit={tagged}" in out and "tag=v0.18.0" in out
        statement = json.loads((temp / f"{SOURCE_ARTIFACT}.json").read_text()) if code == 0 else {}
        results["the record names the tag, its commit, main and the run"] = statement == {
            "tag": "v0.18.0", "commit": tagged, "main": main_commit, "run": "https://x/o/r/actions/runs/1",
        }
        results["an unpublished draft does not refuse it"] = run(source, work, **{**dispatch, "STUB_RELEASE": "true"})[0] == 0
        for what, change in {
            "a dispatch from a branch": {"DISPATCHED_FROM": "refs/heads/feature"},
            "a dispatch by a writer": {"STUB_ROLE": "write"},
            "a name that is not a version tag": {"NAMED": "main"},
            "a name carrying a substitution": {"NAMED": "v0.18.0$(touch pwned)"},
            "a tag on a commit main does not hold": {"NAMED": "v0.18.1"},
            "a tag whose commit declares another version": {"NAMED": "v0.18.9"},
            "a tag with a published release": {"STUB_RELEASE": "false"},
            "a tag that does not exist": {"NAMED": "v0.17.9"},
        }.items():
            code, out = run(source, work, **{**dispatch, **change})
            results[f"{what} is refused"] = code != 0 and out == ""
        results["nothing a name carries runs"] = not (work / "pwned").exists()

        results["the tree the plan names holds"] = run(holds_run, work, BUILT=git(work, "rev-parse", "HEAD"))[0] == 0
        results["another tree is refused"] = run(holds_run, work, BUILT=tagged)[0] != 0

        (temp / "deleted").write_text("")
        held = {"RELEASE_TAG": "v0.18.0", "REPO": "o/r", "GH_TOKEN": "t"}
        code, _ = run(replaces, work, **held, STUB_HELD="7 true\n8 true\n")
        results["each unpublished draft is deleted"] = code == 0 and (temp / "deleted").read_text().split() == [
            "repos/o/r/releases/7", "repos/o/r/releases/8",
        ]
        (temp / "deleted").write_text("")
        code, _ = run(replaces, work, **held, STUB_HELD="7 true\n9 false\n")
        results["a published release is never replaced"] = code != 0 and (temp / "deleted").read_text() == ""

        artifacts = work / "artifacts"
        artifacts.mkdir()
        (artifacts / "a.tar.xz").write_text("built\n")
        digest = subprocess.run(["shasum", "-a", "256", str(artifacts / "a.tar.xz")], capture_output=True, text=True).stdout.split()[0]
        (artifacts / "a.tar.xz.sha256").write_text(f"{digest} *a.tar.xz\n\n")
        (artifacts / "sha256.sum").write_text(f"{digest} *a.tar.xz\n\n")
        (artifacts / "dist-manifest.json").write_text(
            json.dumps({"artifacts": {"a.tar.xz": {}, "a.tar.xz.sha256": {}, "sha256.sum": {}}})
        )
        want = {"tag": "v0.18.0", "commit": tagged, "main": main_commit, "run": "https://x/o/r/actions/runs/1"}
        made = {
            "RELEASE_TAG": "v0.18.0", "BUILT": tagged, "MAIN": main_commit, "RUN": want["run"], "REPO": "o/r",
            "SOURCE_TYPE": SOURCE_TYPE, "STUB_SIGNED": "yes",
            "STUB_STATEMENTS": json.dumps([{"verificationResult": {"statement": {"predicate": want}}}]),
        }
        shasum = shutil.which("sha256sum")
        if shasum is None:
            (bin_dir / "sha256sum").write_text('#!/usr/bin/env bash\nexec shasum -a 256 "$@"\n')
            (bin_dir / "sha256sum").chmod(0o755)
        results["what this run built from the tag is released"] = run(verifies, work, **made)[0] == 0
        other = {**want, "commit": main_commit}
        for what, change in {
            "an artifact stating another commit": {"STUB_STATEMENTS": json.dumps([{"verificationResult": {"statement": {"predicate": other}}}])},
            "an artifact with no attestation": {"STUB_SIGNED": "no"},
        }.items():
            results[f"{what} is refused"] = run(verifies, work, **{**made, **change})[0] != 0
        (artifacts / "unplanned").write_text("x\n")
        results["an artifact the plan does not name is refused"] = run(verifies, work, **made)[0] != 0
        (artifacts / "unplanned").unlink()
        (artifacts / "a.tar.xz").write_text("altered\n")
        results["an artifact off its checksum is refused"] = run(verifies, work, **made)[0] != 0

    for what, held_ in results.items():
        print(f"  {'ok  ' if held_ else 'FAIL'}  {what}")
    failed = [what for what, held_ in results.items() if not held_]
    for what in failed:
        print(f"::error::{what} does not hold")
    return 1 if failed else 0


def main() -> int:
    if sys.argv[1:] == ["--self-test"]:
        return self_test()
    if not WORKFLOW.is_file():
        print(f"{WORKFLOW} is not there; run `dist generate` first.", file=sys.stderr)
        return 1
    WORKFLOW.write_text(patched(WORKFLOW.read_text(encoding="utf-8")), encoding="utf-8")
    print("release.yml: a maintainer may build a version tag from main, and only as it was tagged")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
