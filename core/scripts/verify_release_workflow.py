"""Check that `.github/workflows/release.yml` still carries every patch.

`dist generate` writes that file, and scripts then rewrite parts of what it
wrote: the release is left as a draft, every installer is checked against a
pinned digest, every action is pinned to a commit, the tag reaches each command
through the environment rather than as script, the token that can write a
release belongs to the one job that writes one, a release is built only from a
version tag on a commit on `main`, the shell installer it publishes refuses a
download it cannot check, and what the global build publishes is attested.
`just release-workflow` applies all of it in order.

Regenerating the file without running that recipe drops every patch at once, and
the result is a workflow that reads as normal: it builds, it signs, it publishes.
Nothing about it looks different until a release is already out.

Twenty-one claims are read from the tree, and each is a claim rather than a string:

  applied      the file carries each patch's output verbatim, comments included
  draft        every `gh release create` carries `--draft`
  installers   every step that downloads and runs a script, the steps of the
                 action dist is installed with included, pins the URL and the
                 digest, reads the digest, and checks it
  dist-installed-in-one-place
               no workflow fetches cargo-dist's installer itself, so its pins live
                 in `.github/actions/install-dist` alone
  windows-image
               every CI job on Windows runs on the image dist's config builds the
                 Windows release on, which that config names
  pins         every action is used at a commit SHA, and every action this repo
                 pins is used at the commit every other workflow here uses
  tag          every step that runs a release command reads the tag from its own
                 env, and no step pastes it into a script
  token        the jobs holding `contents: write` are exactly the jobs that
                 create a release, and the workflow grants none
  allow-dirty  `[workspace.metadata.dist]` still carries `allow-dirty = ["ci"]`
  version-tag  the release starts on a `v`-prefixed version tag and no other
  on-main      the plan job refuses a tagged commit that is not on `main`, before
                 anything is built
  installer-refuses
               the global build rewrites the shell and PowerShell installers
                 before uploading them
  global-attested
               the global build attests what it uploads, after the installer is
                 rewritten and before the upload, holding the grants that
                 signing one needs
  superseded-runs-cancel
               a pull request pushed again cancels the run it replaces, and a tag
                 is grouped by its own run so a release is never cancelled
  matrix-runs-bash
               the platform builds run a step that names no shell under bash,
                 which a Windows runner would otherwise run under PowerShell
  matrix-checks-out-as-committed
               the platform builds turn off Git's line-ending conversion before
                 they check out, so a Windows runner builds the bytes committed
  bounded      every job carries the timeout bound_release_jobs.py gives it
  dispatch     a dispatch takes one input, the tag, and before anything is built
                 the plan job holds the name to the version-tag shape before
                 anything else reads it, and refuses a dispatch from anywhere but
                 `main`, by anybody but a maintainer, of a tag on a commit `main`
                 does not hold, declaring another version, or with a published
                 release (OPS-R97)
  dispatch-builds-the-tag
               every job checks out the commit the plan names and refuses another
                 tree, and a dispatch builds by the tagged tree's plan with each
                 target on main's runner
  source-attested
               each build signs a statement of the tag and the commit a dispatch
                 built, after its provenance and before its upload
  verified-before-release
               a dispatched release is verified, checksums and both attestations,
                 before the token that writes it is minted, and replaces only a
                 draft

`--self-test` breaks each claim in turn against a copy of the real files and
fails unless that claim refuses the copy. A claim that cannot fail is not a gate.

Usage:
  verify_release_workflow.py
  verify_release_workflow.py --self-test
Exit 0 = every claim holds, 1 = at least one does not, 2 = usage error.
"""
from __future__ import annotations

import argparse
import copy
import pathlib
import re
import sys
import tomllib

import a_tag_main_builds as main_builds
import attest_the_global_artifacts as attested
import bound_release_jobs as bounds
import cancel_superseded_runs as superseded
import pin_release_actions
import scope_release_permissions as permissions
import the_commit_a_release_is_cut_from as cut_from
import the_tag_a_shell_never_sees as by_env
import verify_dist_installer as installers
import yaml

WORKFLOW = pathlib.Path(".github/workflows/release.yml")
WORKFLOWS = WORKFLOW.parent
CARGO = pathlib.Path("Cargo.toml")

# The target the Windows release is built for, and the name every copy of
# cargo-dist's installer carries.
WINDOWS_TARGET = "x86_64-pc-windows-msvc"
DIST_INSTALLER_NAME = "cargo-dist-installer"

# Each action cargo-dist writes, at the commit and version the other workflows pin it to.
PINNED = pin_release_actions.pinned_in_the_tree()

RELEASE_CREATE = "gh release create"
DOWNLOADS = ("curl ", "wget ", "Invoke-WebRequest", "iwr ", "irm ")
PIPED_INTO_A_SHELL = re.compile(r"\|\s*(sh|bash|iex|Invoke-Expression)\b")
UNSPELT_INSTALL = re.compile(r"\$\{\{\s*matrix\.install_dist")
COMMIT_SHA = re.compile(r"^[^@]+@[0-9a-f]{40}(\s|$)")


def expanded(workflow: dict, action_text: str) -> dict:
    """The workflow with each step that uses the dist action replaced by the action's steps."""
    held = (yaml.safe_load(action_text) or {}).get("runs", {}).get("steps") or []
    for spec in (workflow.get("jobs") or {}).values():
        spec["steps"] = [
            inner
            for step in spec.get("steps") or []
            for inner in (
                copy.deepcopy(held) if step.get("uses") == installers.USES_ACTION else [step]
            )
        ]
    return workflow


def steps(workflow: dict):
    """Every step in the workflow, with the job it belongs to."""
    for job, spec in (workflow.get("jobs") or {}).items():
        for step in spec.get("steps") or []:
            yield job, step


def where(job: str, step: dict) -> str:
    return f"{job} / {step.get('name', 'an unnamed step')}"


def creates_a_release(step: dict) -> bool:
    return RELEASE_CREATE in (step.get("run") or "")


def claim_draft(workflow: dict, _cargo: dict) -> list[str]:
    problems = []
    creators = 0
    for job, step in steps(workflow):
        for line in (step.get("run") or "").splitlines():
            if RELEASE_CREATE not in line:
                continue
            creators += 1
            if "--draft" not in line:
                problems.append(
                    f"{where(job, step)} publishes the release rather than leaving "
                    f"a draft: {line.strip()}"
                )
    if not creators:
        return ["nothing here creates a release, so a tag would announce nothing"]
    return problems


def pinned_pair(step: dict) -> tuple[str | None, str | None, str | None]:
    """The URL, the digest, and the name the step reads the digest under: the one
    named for the URL, `<NAME>_SHA256` beside `<NAME>_URL`."""
    env = step.get("env") or {}
    key = next((k for k in env if k.endswith("_URL")), None)
    if key is None:
        return None, None, None
    name = key.removesuffix("_URL") + "_SHA256"
    return env[key], env.get(name), name


# What compares a download with its digest: coreutils' and perl's `--check`, and
# PowerShell's `Get-FileHash`.
CHECKS = ("--check", "Get-FileHash")


def claim_one_download(job: str, step: dict) -> list[str]:
    run = step.get("run") or ""
    spot = where(job, step)
    if PIPED_INTO_A_SHELL.search(run):
        return [
            (
                f"{spot} pipes a download into a shell, so what runs is whatever "
                "the URL serves at the moment the tag is pushed"
            )
        ]
    url, digest, name = pinned_pair(step)
    if url is None or digest is None:
        return [f"{spot} downloads and runs a script with no URL and digest in its env"]
    if installers.PINNED.get(url) != digest:
        return [f"{spot} pins {url} to a digest that is not the one recorded for it"]
    if f"${name}" not in run and f"$env:{name}" not in run:
        return [f"{spot} declares {name} and never reads it"]
    if not any(check in run for check in CHECKS):
        return [f"{spot} reads {name} and never checks anything against it"]
    return []


def claim_installers(workflow: dict, _cargo: dict) -> list[str]:
    problems = []
    reached = set()
    for job, step in steps(workflow):
        run = step.get("run") or ""
        if UNSPELT_INSTALL.search(run):
            problems.append(
                f"{where(job, step)} installs through an expression the workflow "
                "does not spell out, so what it runs cannot be read here"
            )
        elif any(tool in run for tool in DOWNLOADS):
            found = claim_one_download(job, step)
            problems.extend(found)
            if not found:
                reached.add(pinned_pair(step)[0])
    problems.extend(
        f"nothing fetches {url}, so its digest is pinned against no one"
        for url in installers.PINNED
        if url not in reached
    )
    return problems


def claim_pins(workflow: dict, _cargo: dict) -> list[str]:
    """Every action is at a commit, and every pinned one is at the commit the rest of the tree uses.

    Dependabot moves an action in every workflow at once, this one included, and
    `just release-workflow` pins from the others. So this file holding an action
    at a commit the rest of the tree does not use is a file the recipe did not
    write, and the release would run code nothing else here has agreed to.
    """
    problems = []
    for job, step in steps(workflow):
        uses = step.get("uses")
        if uses and not COMMIT_SHA.match(uses):
            problems.append(f"{where(job, step)} uses {uses}, which is not a commit")
    for ref, (sha, _) in PINNED.items():
        action = ref.split("@")[0]
        used = {
            str(step.get("uses"))
            for _, step in steps(workflow)
            if str(step.get("uses") or "").startswith(f"{action}@")
        }
        if not used:
            problems.append(
                f"{action} is no longer in the workflow, so its pin is pinning nothing"
            )
        elif used != {f"{action}@{sha}"}:
            problems.append(
                f"{action} is used at {', '.join(sorted(used))} here and at "
                f"{action}@{sha} in every other workflow, so the release would run "
                "an action the rest of the tree has moved on from"
            )
    return problems


def claim_tag(workflow: dict, _cargo: dict) -> list[str]:
    """The tag arrives as an argument, and the release is cut against it.

    Three things rather than one, because no one of them survives a regeneration
    alone. A file that pastes the tag nowhere may also read it nowhere. A step
    may declare the env and paste the tag beside it. And a release may be cut
    against a value none of that looked at, which is the one of the three that
    would ship.

    Which steps need a tag is not asked here, and deliberately: `dist` has
    subcommands that take one and subcommands that do not, and a rule guessing
    between them from a command line is a rule that will be wrong later. The
    patch script refuses outright when any of its seven sites has moved, so a
    regeneration cannot quietly produce a file with fewer of them.
    """
    problems = []
    reading = 0
    for job, step in steps(workflow):
        run = step.get("run") or ""
        spot = where(job, step)
        named = by_env.pasted(run)
        if named:
            problems.append(
                f"{spot} pastes `{named}` into its script, so a tag carrying a "
                "`$(...)` in its name runs as this job"
            )
        handed = by_env.PASSED_AS in (step.get("env") or {})
        reads = f"${by_env.PASSED_AS}" in run
        reading += 1 if reads else 0
        if handed and not reads:
            problems.append(f"{spot} is handed the tag and never reads it")
        if reads and not handed:
            problems.append(
                f"{spot} reads {by_env.PASSED_AS} without declaring it, so what it "
                "builds depends on a name set somewhere this cannot see"
            )
        problems.extend(
            f"{spot} cuts the release against something other than "
            f"{by_env.PASSED_AS}: {line.strip()}"
            for line in run.splitlines()
            if RELEASE_CREATE in line and f"${by_env.PASSED_AS}" not in line
        )
    if not reading:
        problems.append(
            f"no step here reads {by_env.PASSED_AS}, so this claim read nothing"
        )
    outputs = ((workflow.get("jobs") or {}).get("plan") or {}).get("outputs") or {}
    if by_env.DROPPED in outputs:
        problems.append(
            f"the plan job publishes `{by_env.DROPPED}` again, an output whose only "
            "use is to be pasted into a shell"
        )
    return problems


# The exact text each patch writes into the file.
#
# Every other claim here asks what the workflow *does*. This asks whether it is
# the file the recipe produces, which is a different question and the one nobody
# was asking — so the answer had drifted: the comment above the minted token
# named `tests/release_token.rs`, deleted three releases ago, and said `dist init`
# for a regeneration that goes through `just release-workflow`. Both of those are
# instructions to whoever reads the file next.
WRITTEN = {
    "the workflow's own permission": permissions.SCOPED,
    "the host job's scope": permissions.HOST_SCOPED,
    "the minted token": permissions.MINT,
    "the release step's token": permissions.CREATES_WITH_TOKEN,
    "the plan step": by_env.PLAN_BY_ENV,
    "the local build step": by_env.LOCAL_BY_ENV,
    "the global build step": by_env.GLOBAL_BY_ENV,
    "the host step": by_env.HOST_BY_ENV,
    "the release step's tag": by_env.CREATES_BY_ENV,
    "the tag trigger": cut_from.TRIGGER_VERSION,
    "the check that the tag is on main": main_builds.ON_MAIN_CHECK,
    "the installer's rewrite and its attestation": attested.ATTESTED,
    "the global build's grants": attested.GLOBAL_JOB_MAY_ATTEST,
    "the dispatch trigger": main_builds.DISPATCH,
    "the plan job's outputs": main_builds.OUTPUTS,
    "the check of what a dispatch names": main_builds.SOURCE,
    "the tag's plan on main's runners": main_builds.RUNNERS,
    "a checkout of the commit the plan names": main_builds.CHECKS_OUT_THE_COMMIT,
    "the local build's statement of the source": main_builds.LOCAL_ATTESTED,
    "the global build's statement of the source": main_builds.GLOBAL_ATTESTED,
    "the verification before a release": main_builds.VERIFIED,
    "the draft a dispatch replaces": main_builds.REPLACES,
}


def claim_applied(_workflow: dict, _cargo: dict, text: str) -> list[str]:
    """The file carries each patch's output verbatim, comments included."""
    return [
        f"{what} is not in the file as the patch writes it, so what is committed "
        "is not what `just release-workflow` produces"
        for what, written in WRITTEN.items()
        if written not in text
    ]


def claim_token(workflow: dict, _cargo: dict) -> list[str]:
    problems = []
    granted = (workflow.get("permissions") or {}).get("contents")
    if granted != "read":
        problems.append(
            f"the workflow grants contents: {granted!r} to every job that does not "
            "scope itself"
        )
    holders = {
        job
        for job, spec in (workflow.get("jobs") or {}).items()
        if (spec.get("permissions") or {}).get("contents") == "write"
    }
    releasing = {job for job, step in steps(workflow) if creates_a_release(step)}
    if holders != releasing:
        problems.append(
            f"the token that can write a release is held by {sorted(holders)} and "
            f"used by {sorted(releasing)}"
        )

    # And that the token it is created with is one that can. `contents: write` is a
    # request the default workflow permission refuses here, so the declaration alone
    # leaves `gh release create` answering 403 at the last step of a release — after
    # every artefact is built, against a tag that cannot be moved. 0.9.0 is where
    # that was found.
    for job, step in steps(workflow):
        if not creates_a_release(step):
            continue
        with_token = (step.get("env") or {}).get("GH_TOKEN", "")
        if "steps.token.outputs.token" not in str(with_token):
            problems.append(
                f"{job} creates the release with {with_token!r}, which is the token "
                "the default workflow permission caps at read"
            )
        minting = [
            one
            for _, one in steps(workflow)
            if "create-github-app-token" in str(one.get("uses", ""))
        ]
        if not minting:
            problems.append(
                "nothing mints a token an App speaks with, so there is none to create "
                "a release with"
            )
    return problems


ANCESTRY = "git merge-base --is-ancestor"
# The one condition the ancestry check may carry: it runs on every tag push.
ON_A_TAG = "${{ github.event_name == 'push' }}"
REWRITES_THE_INSTALLER = "scripts/the_installer_refuses_what_it_cannot_check.py"

# Every installer the release publishes.
INSTALLERS = ("target/distrib/lemonfiber-installer.sh", "target/distrib/lemonfiber-installer.ps1")


def claim_version_tag(workflow: dict, _cargo: dict) -> list[str]:
    # PyYAML reads the bare key `on` as the boolean true.
    triggers = workflow.get("on", workflow.get(True)) or {}
    tags = ((triggers.get("push") or {}).get("tags")) or []
    if not tags:
        return ["no tag starts the release, so a tag would build nothing"]
    return [
        f"the release starts on tags matching {pattern!r}, which is not only "
        "`v`-prefixed version tags"
        for pattern in tags
        if not str(pattern).startswith("v[0-9]")
    ]


def claim_on_main(workflow: dict, _cargo: dict) -> list[str]:
    plan = ((workflow.get("jobs") or {}).get("plan") or {}).get("steps") or []
    checks = [n for n, step in enumerate(plan) if ANCESTRY in (step.get("run") or "")]
    if not checks:
        return [
            (
                "the plan job never asks whether the tagged commit is on main, so a "
                "tag on an unmerged branch builds and drafts a release"
            )
        ]
    first_dist = next(
        (n for n, step in enumerate(plan) if "dist " in (step.get("run") or "")),
        len(plan),
    )
    step = plan[checks[0]]
    problems = []
    if checks[0] > first_dist:
        problems.append("the plan job asks whether the tag is on main after dist has run")
    if "refs/heads/main" not in (step.get("run") or ""):
        problems.append("the ancestry check does not read main")
    if step.get("continue-on-error"):
        problems.append("the ancestry check may fail without failing the job")
    if step.get("if", ON_A_TAG) != ON_A_TAG:
        problems.append(
            f"the ancestry check runs only when {step.get('if')!r}, which is not "
            "every tag push"
        )
    return problems


def claim_installer_refuses(workflow: dict, _cargo: dict) -> list[str]:
    job = ((workflow.get("jobs") or {}).get("build-global-artifacts") or {}).get("steps") or []
    rewrites = [n for n, step in enumerate(job) if REWRITES_THE_INSTALLER in (step.get("run") or "")]
    if not rewrites:
        return [
            (
                "the global build uploads the installer as `dist` wrote it, which "
                "places a download unchecked where the machine has no sha256sum"
            )
        ]
    uploads = [
        n for n, step in enumerate(job) if "upload-artifact" in str(step.get("uses") or "")
    ]
    if not uploads or rewrites[0] > uploads[0]:
        return ["the installer is rewritten after it is uploaded, so the upload is the unchecked one"]
    rewritten = job[rewrites[0]].get("run") or ""
    return [
        f"the global build uploads {installer} as `dist` wrote it"
        for installer in INSTALLERS
        if installer not in rewritten
    ]


ATTESTS = "actions/attest@"
SIGNING_GRANTS = {"attestations": "write", "id-token": "write"}


def claim_global_attested(workflow: dict, _cargo: dict) -> list[str]:
    spec = (workflow.get("jobs") or {}).get("build-global-artifacts") or {}
    job = spec.get("steps") or []
    attests = [
        n
        for n, step in enumerate(job)
        if ATTESTS in str(step.get("uses") or "") and "predicate-type" not in (step.get("with") or {})
    ]
    if not attests:
        return [
            (
                "the global build attests nothing, so the installer, the checksums and "
                "the source archive are published with no provenance"
            )
        ]
    problems = []
    rewrites = [n for n, step in enumerate(job) if REWRITES_THE_INSTALLER in (step.get("run") or "")]
    uploads = [n for n, step in enumerate(job) if "upload-artifact" in str(step.get("uses") or "")]
    if not rewrites or attests[0] < rewrites[0]:
        problems.append("the installer is attested before it is rewritten, so the attestation is of a file nobody gets")
    if not uploads or attests[0] > uploads[0]:
        problems.append("the global build uploads before it attests")
    granted = spec.get("permissions") or {}
    missing = [scope for scope, level in SIGNING_GRANTS.items() if granted.get(scope) != level]
    if missing:
        problems.append(f"the global build cannot sign an attestation without {missing}")
    return problems


ON_A_DISPATCH = main_builds.DISPATCHED
AFTER_A_DISPATCH = main_builds.WAS_DISPATCHED
NAME_CHECK = f'python3 {main_builds.HELPER} name "$NAMED"'
NAMED = "${{ inputs.tag }}"

# What the step a dispatch starts with must ask, each as the command that asks it.
REFUSALS = {
    "the ref it was dispatched from": '[ "$DISPATCHED_FROM" != refs/heads/main ]',
    "the dispatcher's role": "--jq .role_name",
    "a maintainer's roles": "admin|maintain)",
    "that main holds the tagged commit": ANCESTRY,
    "the version the tagged commit declares": f"python3 {main_builds.HELPER} declares",
    "a published release of the tag": "releases/tags/",
}


def named_step(job: list[dict], key: str, value: str) -> int | None:
    return next((n for n, step in enumerate(job) if step.get(key) == value), None)


def claim_dispatch(workflow: dict, _cargo: dict) -> list[str]:
    """A dispatch takes one input, the tag, and the plan job asks everything first."""
    triggers = workflow.get("on", workflow.get(True)) or {}
    inputs = ((triggers.get("workflow_dispatch") or {}).get("inputs")) or {}
    if set(inputs) != {"tag"} or (inputs["tag"] or {}).get("type") != "string" or not inputs["tag"].get("required"):
        return [f"a dispatch takes {sorted(inputs)}, not one required string input `tag`"]
    plan = ((workflow.get("jobs") or {}).get("plan") or {}).get("steps") or []
    at = named_step(plan, "id", "source")
    if at is None:
        return ["the plan job never asks what a dispatch names, so any tag builds"]
    step, problems = plan[at], []
    run = step.get("run") or ""
    if step.get("if") != ON_A_DISPATCH or step.get("continue-on-error"):
        problems.append("the plan job's dispatch check may be skipped or fail without failing the job")
    if (step.get("env") or {}).get("NAMED") != NAMED:
        problems.append("the dispatch check does not read the tag from the input")
    first_dist = next((n for n, one in enumerate(plan) if "dist " in (one.get("run") or "")), len(plan))
    if at > first_dist:
        problems.append("the plan job asks what a dispatch names after dist has run")
    reads = [line.strip() for line in run.splitlines() if "NAMED" in line]
    if not reads or reads[0] != NAME_CHECK:
        problems.append("something reads the dispatched name before it is held to the version-tag shape")
    problems.extend(
        f"the dispatch check never asks {what}" for what, asks in REFUSALS.items() if asks not in run
    )
    return problems


def holds_the_commit(job: list[dict], commit: str) -> bool:
    checkouts = [n for n, step in enumerate(job) if "actions/checkout@" in str(step.get("uses") or "")]
    if not checkouts:
        return False
    at = checkouts[-1]
    ref = ((job[at].get("with") or {}).get("ref")) or ""
    after = job[at + 1] if at + 1 < len(job) else {}
    return ref == f"${{{{ {commit} }}}}" and (after.get("env") or {}).get("BUILT") == f"${{{{ {commit} }}}}" and "git rev-parse HEAD" in (after.get("run") or "")


def claim_dispatch_builds_the_tag(workflow: dict, _cargo: dict) -> list[str]:
    """Every job builds the commit the plan names, by the plan the tag's tree makes."""
    jobs = workflow.get("jobs") or {}
    plan_job = jobs.get("plan") or {}
    plan = plan_job.get("steps") or []
    problems = [
        f"{job} does not check out the commit the plan names and refuse another tree"
        for job in main_builds.BUILDING_JOBS
        if not holds_the_commit((jobs.get(job) or {}).get("steps") or [], "needs.plan.outputs.commit")
    ]
    runners = named_step(plan, "id", "runners")
    run = (plan[runners].get("run") or "") if runners is not None else ""
    if runners is None or plan[runners].get("if") != ON_A_DISPATCH or f"python3 {main_builds.HELPER} runners" not in run:
        problems.append("a dispatch builds on the tag's runners or main's plan, not the tag's plan on main's runners")
    elif not all(asks in run for asks in ('git worktree add --quiet --detach "$tree" "$BUILT"', '(cd "$tree" && dist host --steps=create', 'rev-parse HEAD)" != "$BUILT"')):
        problems.append("the plan job does not plan in the tagged commit's own tree")
    if any("actions/checkout@" in str(step.get("uses") or "") and (step.get("with") or {}).get("ref") for step in plan):
        problems.append("the plan job checks out another commit than the one dispatched, and runs main's code in it")
    if not str((plan_job.get("outputs") or {}).get("val", "")).startswith("${{ steps.runners.outputs.manifest ||"):
        problems.append("the builds do not take the plan a dispatch made")
    return problems


def claim_source_attested(workflow: dict, _cargo: dict) -> list[str]:
    """Each build signs the second attestation, after the first and before its upload."""
    problems = []
    for name in ("build-local-artifacts", "build-global-artifacts"):
        job = ((workflow.get("jobs") or {}).get(name) or {}).get("steps") or []
        attests = [n for n, step in enumerate(job) if ATTESTS in str(step.get("uses") or "")]
        sources = [n for n in attests if (job[n].get("with") or {}).get("predicate-type") == main_builds.SOURCE_TYPE]
        uploads = [n for n, step in enumerate(job) if "upload-artifact" in str(step.get("uses") or "")]
        if not sources or job[sources[0]].get("if") != AFTER_A_DISPATCH:
            problems.append(f"{name} signs no statement of the tag and the commit a dispatch built")
            continue
        provenance = [n for n in attests if n not in sources]
        if not provenance or not uploads or not provenance[0] < sources[0] < uploads[0]:
            problems.append(f"{name} signs the statement of the source out of order with its provenance and its upload")
        elif (job[sources[0]].get("with") or {}).get("subject-path") != (job[provenance[0]].get("with") or {}).get("subject-path"):
            problems.append(f"{name} states the source of other files than it attests the provenance of")
    return problems


def claim_verified_before_release(workflow: dict, _cargo: dict) -> list[str]:
    """A dispatched release is verified before the token exists, and replaces only a draft."""
    host = (workflow.get("jobs") or {}).get("host") or {}
    job = host.get("steps") or []
    problems = []
    if (host.get("permissions") or {}).get("attestations") != "read":
        problems.append("the host job cannot read the attestations it verifies")
    mint = named_step(job, "id", "token")
    verify = next((n for n, step in enumerate(job) if "gh attestation verify" in (step.get("run") or "")), None)
    if verify is None or mint is None or verify > mint or job[verify].get("if") != AFTER_A_DISPATCH:
        problems.append("a dispatched release is written without its artifacts verified first")
    else:
        run = job[verify].get("run") or ""
        problems.extend(
            f"the verification never asks {what}"
            for what, asks in {
                "for the provenance from main's commit": '--source-ref refs/heads/main --source-digest "$MAIN"',
                "for the statement of the source": '--predicate-type "$SOURCE_TYPE"',
                "that it names this run's tag and commit": "--argjson want",
                "each checksum": "sha256sum --check --strict",
                "that nothing unplanned ships": "would be released and is no artifact",
            }.items()
            if asks not in run
        )
    creates = next((n for n, step in enumerate(job) if creates_a_release(step)), None)
    replaces = next((n for n, step in enumerate(job) if "--method DELETE" in (step.get("run") or "")), None)
    if replaces is None or creates is None or not (mint or 0) < replaces < creates or job[replaces].get("if") != AFTER_A_DISPATCH:
        problems.append("a dispatch does not clear an unpublished draft before it writes one")
    elif "' false$'" not in (job[replaces].get("run") or ""):
        problems.append("a dispatch would replace a published release")
    return problems


def claim_allow_dirty(_workflow: dict, cargo: dict) -> list[str]:
    dist = cargo.get("workspace", {}).get("metadata", {}).get("dist", {})
    if "ci" in (dist.get("allow-dirty") or []):
        return []
    return [
        (
            'Cargo.toml no longer carries allow-dirty = ["ci"], so cargo-dist\'s '
            "up-to-date check fails CI on the patched workflow"
        )
    ]


def claim_bounded(workflow: dict, _cargo: dict) -> list[str]:
    jobs = workflow.get("jobs") or {}
    return [
        f"{job} runs with no timeout of {bound} minutes, so a hung build holds a runner for six hours"
        for job, bound in bounds.BOUNDS.items()
        if (jobs.get(job) or {}).get("timeout-minutes") != bound
    ] + [
        f"{job} is a job bound_release_jobs.py does not bound"
        for job in jobs
        if job not in bounds.BOUNDS
    ]


def claim_superseded_runs_cancel(workflow: dict, _cargo: dict) -> list[str]:
    grouped = workflow.get("concurrency") or {}
    wanted = yaml.safe_load(superseded.CONCURRENCY)["concurrency"]
    if grouped == wanted:
        return []
    return [
        (
            "the workflow's concurrency group is not the one that cancels a pull "
            f"request's superseded run and never a tag's: found {grouped!r}"
        )
    ]


def claim_matrix_checks_out_as_committed(workflow: dict, _cargo: dict) -> list[str]:
    job = (workflow.get("jobs") or {}).get("build-local-artifacts") or {}
    for step in job.get("steps") or []:
        if str(step.get("uses", "")).startswith("actions/checkout@"):
            break
        if installers.AS_COMMITTED in (step.get("run") or ""):
            return []
    return [
        (
            "build-local-artifacts checks out with Git's line-ending conversion left as "
            "the runner sets it, which on Windows rewrites what the build holds to digests"
        )
    ]


def claim_matrix_runs_bash(workflow: dict, _cargo: dict) -> list[str]:
    job = (workflow.get("jobs") or {}).get("build-local-artifacts") or {}
    shell = ((job.get("defaults") or {}).get("run") or {}).get("shell")
    if shell == "bash":
        return []
    return [
        (
            "build-local-artifacts runs a step that names no shell under the runner's "
            f"default ({shell!r} is set), which on Windows is PowerShell, and its steps are bash"
        )
    ]


def claim_dist_installed_in_one_place(_workflow: dict, _cargo: dict, text: str) -> list[str]:
    """No workflow carries a copy of the pins the dist action holds."""
    found = [WORKFLOW.name] if DIST_INSTALLER_NAME in text else []
    found.extend(
        path.name
        for path in sorted(WORKFLOWS.glob("*.yml"))
        if path != WORKFLOW and DIST_INSTALLER_NAME in path.read_text(encoding="utf-8")
    )
    return [
        f"{name} fetches cargo-dist's installer itself, so its pins are a second copy "
        f"of what {installers.ACTION} holds"
        for name in found
    ]


def claim_windows_image(_workflow: dict, cargo: dict) -> list[str]:
    """Every CI job on Windows runs on the image the Windows release is built on."""
    dist = cargo.get("workspace", {}).get("metadata", {}).get("dist", {})
    runner = (dist.get("github-custom-runners") or {}).get(WINDOWS_TARGET)
    if not runner:
        return [
            (
                f"[workspace.metadata.dist] github-custom-runners names no runner for "
                f"{WINDOWS_TARGET}, so the release builds on whichever image dist defaults to"
            )
        ]
    problems = []
    held = 0
    for path in sorted(WORKFLOWS.glob("*.yml")):
        if path == WORKFLOW:
            continue
        jobs = (yaml.safe_load(path.read_text(encoding="utf-8")) or {}).get("jobs") or {}
        for job, spec in jobs.items():
            image = str(spec.get("runs-on", ""))
            if not image.startswith("windows"):
                continue
            held += 1
            if image != runner:
                problems.append(
                    f"{path.name} / {job} runs on {image}, and the release builds "
                    f"{WINDOWS_TARGET} on {runner}"
                )
    if not held:
        problems.append("no CI job runs on Windows, so this claim read nothing")
    return problems


def unpinned(workflow_text: str) -> str:
    """One action put back on the moving tag `dist generate` reaches it by."""
    ref, (sha, version) = next(iter(PINNED.items()))
    action = ref.split("@")[0]
    return workflow_text.replace(f"uses: {action}@{sha} # {version}", f"uses: {ref}")


def bumped(workflow_text: str) -> str:
    """One action moved to another commit, the way a bump bot moves it."""
    ref, (sha, version) = next(iter(PINNED.items()))
    action = ref.split("@")[0]
    return workflow_text.replace(
        f"uses: {action}@{sha} # {version}", f"uses: {action}@{'f' * 40} # {version}"
    )


CLAIMS = {
    "applied": claim_applied,
    "draft": claim_draft,
    "installers": claim_installers,
    "installers-on-windows": claim_installers,
    "pins": claim_pins,
    "pins-at-the-recorded-commit": claim_pins,
    "tag": claim_tag,
    "tag-inside-a-format": claim_tag,
    "token": claim_token,
    "token-can-write": claim_token,
    "allow-dirty": claim_allow_dirty,
    "version-tag": claim_version_tag,
    "on-main": claim_on_main,
    "on-main-behind-a-condition": claim_on_main,
    "installer-refuses": claim_installer_refuses,
    "installer-refuses-on-windows": claim_installer_refuses,
    "global-attested": claim_global_attested,
    "global-attested-with-grants": claim_global_attested,
    "superseded-runs-cancel": claim_superseded_runs_cancel,
    "bounded": claim_bounded,
    "matrix-runs-bash": claim_matrix_runs_bash,
    "matrix-checks-out-as-committed": claim_matrix_checks_out_as_committed,
    "dispatch": claim_dispatch,
    "dispatch-names-a-version-tag-first": claim_dispatch,
    "dispatch-builds-the-tag": claim_dispatch_builds_the_tag,
    "dispatch-plans-on-mains-runners": claim_dispatch_builds_the_tag,
    "source-attested": claim_source_attested,
    "source-attested-globally": claim_source_attested,
    "verified-before-release": claim_verified_before_release,
    "replaces-only-a-draft": claim_verified_before_release,
    "installers-checked-in-the-action": claim_installers,
    "dist-installed-in-one-place": claim_dist_installed_in_one_place,
    "windows-image": claim_windows_image,
    "windows-image-moved": claim_windows_image,
}

# Claims that read the file rather than the parsed workflow. YAML drops comments,
# and two of the things a patch writes are comments.
READS_THE_TEXT = frozenset({claim_applied, claim_dist_installed_in_one_place})

# Each claim, and the smallest edit to the tree that takes it away. The edits are
# the patches run backwards, taken from the scripts that apply them.
BREAKS = {
    "applied": lambda w, c: (
        w.replace(permissions.MINT, ""),
        c,
    ),
    "draft": lambda w, c: (w.replace(f"{RELEASE_CREATE} --draft ", f"{RELEASE_CREATE} "), c),
    "installers": lambda w, c: (
        w.replace(installers.DIST_VERIFIED, installers.DIST_GENERATED),
        c,
    ),
    "pins": lambda w, c: (unpinned(w), c),
    "pins-at-the-recorded-commit": lambda w, c: (bumped(w), c),
    "tag": lambda w, c: (w.replace(by_env.HOST_BY_ENV, by_env.HOST_GENERATED), c),
    # The same claim against the plan step, whose expression wraps the tag in a
    # `format('… {0}', …)`. The brace in `{0}` is why: a first version of the
    # reader stopped at it and passed the widest-reaching site of the five.
    "tag-inside-a-format": lambda w, c: (
        w.replace(by_env.PLAN_BY_ENV, by_env.PLAN_GENERATED),
        c,
    ),
    "token": lambda w, c: (w.replace(permissions.HOST_SCOPED, permissions.HOST), c),
    "token-can-write": lambda w, c: (
        w.replace(permissions.CREATES_WITH_TOKEN, permissions.CREATES),
        c,
    ),
    "allow-dirty": lambda w, c: (w, c.replace('allow-dirty = ["ci"]\n', "")),
    "version-tag": lambda w, c: (
        w.replace(cut_from.TRIGGER_VERSION, cut_from.TRIGGER_GENERATED),
        c,
    ),
    "on-main": lambda w, c: (w.replace(main_builds.ON_MAIN_CHECK, ""), c),
    # Still in the file, and never run: the shape a check takes when it is
    # switched off rather than removed.
    "on-main-behind-a-condition": lambda w, c: (
        w.replace(
            f"      - name: The tagged commit is on main\n        if: {ON_A_TAG}\n",
            "      - name: The tagged commit is on main\n        if: ${{ false }}\n",
        ),
        c,
    ),
    "installer-refuses": lambda w, c: (
        w.replace(attested.ATTESTED, cut_from.GLOBAL_BUILT),
        c,
    ),
    "global-attested": lambda w, c: (w.replace(attested.ATTESTED, cut_from.INSTALLER_REFUSES), c),
    "global-attested-with-grants": lambda w, c: (
        w.replace(attested.GLOBAL_JOB_MAY_ATTEST, attested.GLOBAL_JOB),
        c,
    ),
    "superseded-runs-cancel": lambda w, c: (w.replace(superseded.GROUPED, superseded.SCOPED), c),
    "bounded": lambda w, c: (w.replace("    timeout-minutes: 120\n", "", 1), c),
    "installer-refuses-on-windows": lambda w, c: (w.replace(" target/distrib/lemonfiber-installer.ps1", ""), c),
    "matrix-runs-bash": lambda w, c: (
        w.replace(installers.MATRIX_SHELL_VERIFIED, installers.MATRIX_SHELL_GENERATED),
        c,
    ),
    "matrix-checks-out-as-committed": lambda w, c: (
        w.replace(installers.LONG_PATHS_VERIFIED, installers.LONG_PATHS_GENERATED),
        c,
    ),
    "dispatch": lambda w, c: (w.replace(main_builds.SOURCE, cut_from.ON_MAIN), c),
    "dispatch-names-a-version-tag-first": lambda w, c: (w.replace(f"          {NAME_CHECK}\n", ""), c),
    "dispatch-builds-the-tag": lambda w, c: (
        w.replace(main_builds.CHECKS_OUT_THE_COMMIT, main_builds.CHECKED_OUT, 1),
        c,
    ),
    "dispatch-plans-on-mains-runners": lambda w, c: (w.replace(main_builds.RUNNERS, main_builds.PLAN_UPLOAD), c),
    "source-attested": lambda w, c: (w.replace(main_builds.LOCAL_ATTESTED, main_builds.LOCAL_ATTEST), c),
    "source-attested-globally": lambda w, c: (w.replace(main_builds.GLOBAL_ATTESTED, attested.ATTESTED), c),
    "verified-before-release": lambda w, c: (w.replace(main_builds.VERIFIED, main_builds.CLEANUP), c),
    "replaces-only-a-draft": lambda w, c: (w.replace(main_builds.REPLACES, permissions.CREATES_WITH_TOKEN), c),
    "dist-installed-in-one-place": lambda w, c: (
        w.replace(installers.DIST_VERIFIED, installers.DIST_GENERATED, 1),
        c,
    ),
    "windows-image": lambda w, c: (w, re.sub(rf', {WINDOWS_TARGET} = "[^"]*"', "", c)),
    "windows-image-moved": lambda w, c: (w, re.sub(rf'({WINDOWS_TARGET} = ")[^"]*"', r'\1windows-0"', c)),
}

# Claims the dist action carries, and the smallest edit to the action that takes each away.
ACTION_BREAKS = {
    "installers-on-windows": lambda a: a.replace("Get-FileHash", "Get-Item"),
    "installers-checked-in-the-action": lambda a: a.replace("--check", "--status"),
}


def report(objections: list[str], line: str) -> None:
    print(f"  {'FAIL' if objections else 'ok  '}  {line}")


def read() -> tuple[str, str, str]:
    for path in (WORKFLOW, CARGO, installers.ACTION):
        if not path.is_file():
            sys.exit(f"::error::{path} is not there; run this from the repository root")
    return (
        WORKFLOW.read_text(encoding="utf-8"),
        CARGO.read_text(encoding="utf-8"),
        installers.ACTION.read_text(encoding="utf-8"),
    )


def judge(workflow_text: str, cargo_text: str, name: str, action_text: str) -> list[str]:
    workflow = expanded(yaml.safe_load(workflow_text), action_text)
    cargo = tomllib.loads(cargo_text)
    claim = CLAIMS[name]
    if claim in READS_THE_TEXT:
        return claim(workflow, cargo, workflow_text)
    return claim(workflow, cargo)


def self_test() -> int:
    workflow_text, cargo_text, action_text = read()
    tree = (workflow_text, cargo_text, action_text)
    trees = {
        name: (*break_it(workflow_text, cargo_text), action_text)
        for name, break_it in BREAKS.items()
    }
    trees.update(
        {
            name: (workflow_text, cargo_text, break_it(action_text))
            for name, break_it in ACTION_BREAKS.items()
        }
    )
    problems: list[str] = []
    for name, (broken_workflow, broken_cargo, broken_action) in trees.items():
        if (broken_workflow, broken_cargo, broken_action) == tree:
            problems.append(
                f"nothing in the tree matches the edit that takes {name} away, so "
                "the claim is being tested against an unbroken file"
            )
            report(problems[-1:], f"{name} refuses a tree that has lost it")
            continue
        refused = judge(broken_workflow, broken_cargo, name, broken_action)
        found = [] if refused else [f"{name} accepts a tree that has lost it"]
        report(found, f"{name} refuses a tree that has lost it")
        problems.extend(found)

    for problem in problems:
        print(f"::error::{problem}")
    if problems:
        print("\nA claim that cannot fail is not a gate.")
        return 1
    print(f"\nall {len(trees)} claims refuse what they exist to refuse")
    return 0


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--self-test", action="store_true")
    if ap.parse_args().self_test:
        return self_test()

    workflow_text, cargo_text, action_text = read()
    problems = []
    for name in CLAIMS:
        found = judge(workflow_text, cargo_text, name, action_text)
        report(found, name)
        problems.extend(f"{name}: {p}" for p in found)

    for problem in problems:
        print(f"::error::{problem}")
    if problems:
        print(f"\nRun `just release-workflow`; never edit {WORKFLOW} by hand.")
        return 1
    print(f"\n{WORKFLOW} carries all {len(CLAIMS)} patches")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
