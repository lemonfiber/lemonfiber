"""Make every installer the release workflow runs prove what it is.

`dist generate` writes three steps that fetch a script over the network and
execute it, in jobs that build and sign what people download:

  plan / Install dist                    cargo-dist's installer, piped from a
                                         GitHub release asset into `sh`
  build-local-artifacts / Install dist   the same asset, reached through
                                         `${{ matrix.install_dist.run }}` — an
                                         expression the workflow does not spell
                                         out, resolved from the plan manifest
                                         while the job runs
  build-local-artifacts / Install Rust   `https://sh.rustup.rs`, piped into `sh`

On a Windows runner the matrix step installs through cargo-dist's PowerShell
installer instead, fetched to a file and checked against its own pinned digest;
that installer checks nothing it downloads, so the binary it places is held to a
pinned digest too before anything runs it. The matrix job runs its steps under
bash, which the other patches write, unless a step names PowerShell.
Git for Windows checks text files out with CRLF line endings unless told otherwise,
and the build holds the bundled plugins to digests of their bytes as committed, so
the matrix job checks every file out as committed.

A release asset can be replaced in place and `sh.rustup.rs` serves whatever
rustup released last, so in every case the URL names the script rather than
fixing its contents: what runs is whatever those URLs serve at the moment the tag
is pushed. Each site becomes a fetch to a file, a digest check, and an execution
only if the digest matches.

Both pinned URLs are immutable. cargo-dist's is named by version; rustup's is
`rustup-init.sh` at the commit rust-lang/rustup tagged 1.29.0, which is
byte-for-byte what `sh.rustup.rs` serves and cannot be rewritten under that SHA.

Run from `just release-workflow`, after `dist generate` has overwritten the file.
A site this cannot find is a hard failure rather than a silent skip: an
unverified installer that nobody noticed is what this exists to prevent. Moving
versions means replacing the URL and the digest, which is
`curl -Ls <url> | sha256sum`.
"""

import json
import pathlib
import subprocess
import sys

WORKFLOW = pathlib.Path(".github/workflows/release.yml")

DIST_VERSION = "0.32.0"
DIST_URL = (
    "https://github.com/axodotdev/cargo-dist/releases/download/"
    f"v{DIST_VERSION}/cargo-dist-installer.sh"
)
DIST_SHA256 = "b657cf8c04a8b7bc28f39d220f7e6dd11bbd2bdb072c552262bd9ccf597261b5"

DIST_PS1_URL = (
    "https://github.com/axodotdev/cargo-dist/releases/download/"
    f"v{DIST_VERSION}/cargo-dist-installer.ps1"
)
DIST_PS1_SHA256 = "a3435e9944f1a1297add11c6a8ac1f543c14a5ea88879ee05b24ff8218d46d87"

# The binary the PowerShell installer places. That installer checks nothing it
# downloads, where the shell one checks each archive against a digest it carries, so
# the Windows runner holds what was placed to this digest before anything runs it.
DIST_EXE_SHA256 = "919e7e820ff2a05c12a27a1e6cb584602507d9573be5e77fb560d01e908f2031"

RUSTUP_URL = (
    "https://raw.githubusercontent.com/rust-lang/rustup/"
    "28d1352dbcb436d3111c3594b9e1588e94950464/rustup-init.sh"
)
RUSTUP_SHA256 = "6c30b75a75b28a96fd913a037c8581b580080b6ee9b8169a3c0feb1af7fe8caf"

# Every URL the release workflow may fetch and run, against the digest it must
# check first. Read here to patch the workflow, and by
# scripts/verify_release_workflow.py to check that the patch is still in it.
PINNED = {DIST_URL: DIST_SHA256, DIST_PS1_URL: DIST_PS1_SHA256, RUSTUP_URL: RUSTUP_SHA256}

# What `${{ matrix.install_dist.run }}` must resolve to for the replacement below
# to be the same installation. Checked against `dist plan`, not assumed.
DIST_INSTALL_RUN = f"curl --proto '=https' --tlsv1.2 -LsSf {DIST_URL} | sh"

# What it must resolve to on a Windows runner, which installs through PowerShell.
DIST_PS1_INSTALL_RUN = f"irm {DIST_PS1_URL} | iex"

# Which installer each runner's operating system is given in place of the expression.
INSTALL_RUN = {"windows": DIST_PS1_INSTALL_RUN, "unix": DIST_INSTALL_RUN}


def fetch_and_check(indent: str, name: str, filename: str) -> str:
    """The shell that fetches one installer and refuses to run a different one.

    `sha256sum` is coreutils and `shasum` is perl; the runners the release builds
    on carry one or the other, and a container may carry either.
    """
    url = f"${name}_URL"
    digest = f"${name}_SHA256"
    return "".join(
        f"{indent}{line}\n"
        for line in (
            f'installer="$RUNNER_TEMP/{filename}"',
            f"curl --proto '=https' --tlsv1.2 -LsSf \"{url}\" -o \"$installer\"",
            "if command -v sha256sum > /dev/null 2>&1; then",
            f"  printf '%s  %s\\n' \"{digest}\" \"$installer\" \\",
            "    | sha256sum --check --strict -",
            "else",
            f"  printf '%s  %s\\n' \"{digest}\" \"$installer\" \\",
            "    | shasum -a 256 --check -",
            "fi",
        )
    )


def pinned_env(indent: str, name: str, url: str) -> str:
    """The URL and digest the step is allowed to run, where a reader can see them."""
    return (
        f"{indent}env:\n"
        f'{indent}  {name}_URL: "{url}"\n'
        f'{indent}  {name}_SHA256: "{PINNED[url]}"\n'
    )


DIST_GENERATED = (
    f"        run: \"curl --proto '=https' --tlsv1.2 -LsSf {DIST_URL} | sh\"\n"
)

DIST_VERIFIED = (
    pinned_env("        ", "DIST_INSTALLER", DIST_URL)
    + "        run: |\n"
    + "          set -euo pipefail\n"
    + fetch_and_check("          ", "DIST_INSTALLER", "dist-installer.sh")
    + '          sh "$installer"\n'
)

MATRIX_GENERATED = (
    "      - name: Install dist\n        run: ${{ matrix.install_dist.run }}\n"
)

MATRIX_VERIFIED = (
    "      - name: Install dist\n"
    "        if: ${{ runner.os != 'Windows' }}\n"
    "        shell: bash\n"
    + pinned_env("        ", "DIST_INSTALLER", DIST_URL)
    + "        run: |\n"
    + "          set -euo pipefail\n"
    + fetch_and_check("          ", "DIST_INSTALLER", "dist-installer.sh")
    + '          sh "$installer"\n'
    + "      - name: Install dist on Windows\n"
    + "        if: ${{ runner.os == 'Windows' }}\n"
    + "        shell: pwsh\n"
    + pinned_env("        ", "DIST_INSTALLER", DIST_PS1_URL)
    + f'          DIST_PLACED_SHA256: "{DIST_EXE_SHA256}"\n'
    + "        run: |\n"
    + "".join(
        f"          {line}\n" if line else "\n"
        for line in (
            "$ErrorActionPreference = 'Stop'",
            "$installer = Join-Path $env:RUNNER_TEMP 'dist-installer.ps1'",
            "Invoke-WebRequest -Uri $env:DIST_INSTALLER_URL -OutFile $installer",
            "$held = (Get-FileHash -Algorithm SHA256 -LiteralPath $installer).Hash.ToLowerInvariant()",
            "if ($held -ne $env:DIST_INSTALLER_SHA256) {",
            '  throw "$installer is $held, and the pin is $env:DIST_INSTALLER_SHA256"',
            "}",
            "& $installer",
            "$home_dir = if ($env:CARGO_HOME) { $env:CARGO_HOME } else { Join-Path $HOME '.cargo' }",
            "$placed = Join-Path $home_dir 'bin\\dist.exe'",
            "$held = (Get-FileHash -Algorithm SHA256 -LiteralPath $placed).Hash.ToLowerInvariant()",
            "if ($held -ne $env:DIST_PLACED_SHA256) {",
            '  Remove-Item -LiteralPath $placed',
            '  throw "$placed is $held, and the pin is $env:DIST_PLACED_SHA256"',
            "}",
        )
    )
)

RUSTUP_GENERATED = """\
        run: |
          if ! command -v cargo > /dev/null 2>&1; then
            curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y
            echo "$HOME/.cargo/bin" >> $GITHUB_PATH
          fi
"""

RUSTUP_VERIFIED = (
    pinned_env("        ", "RUSTUP_INIT", RUSTUP_URL)
    + "        run: |\n"
    + "          set -eu\n"
    + "          if ! command -v cargo > /dev/null 2>&1; then\n"
    + fetch_and_check("            ", "RUSTUP_INIT", "rustup-init.sh")
    + '            sh "$installer" -y\n'
    + '            echo "$HOME/.cargo/bin" >> "$GITHUB_PATH"\n'
    + "          fi\n"
)

MATRIX_SHELL_GENERATED = (
    "    runs-on: ${{ matrix.runner }}\n"
    "    container: ${{ matrix.container && matrix.container.image || null }}\n"
)

# A Windows runner runs a step with no shell under PowerShell, and the steps the other
# patches write are bash.
MATRIX_SHELL_VERIFIED = MATRIX_SHELL_GENERATED + "    defaults:\n      run:\n        shell: bash\n"

LONG_PATHS_GENERATED = (
    "      - name: enable windows longpaths\n"
    "        run: |\n"
    "          git config --global core.longpaths true\n"
)

# Git for Windows converts LF to CRLF on checkout by default, and the build compares
# the bundled plugins' bytes with the digests they are pinned to.
AS_COMMITTED = "git config --global core.autocrlf false"

LONG_PATHS_VERIFIED = (
    "      - name: enable windows longpaths, and check files out as committed\n"
    "        run: |\n"
    "          git config --global core.longpaths true\n"
    f"          {AS_COMMITTED}\n"
)

SITES = {
    "plan / Install dist": (DIST_GENERATED, DIST_VERIFIED),
    "build-local-artifacts / Install dist": (MATRIX_GENERATED, MATRIX_VERIFIED),
    "build-local-artifacts / Install Rust": (RUSTUP_GENERATED, RUSTUP_VERIFIED),
    "build-local-artifacts / its shell": (MATRIX_SHELL_GENERATED, MATRIX_SHELL_VERIFIED),
    "build-local-artifacts / its line endings": (LONG_PATHS_GENERATED, LONG_PATHS_VERIFIED),
}


def matrix_installs_what_is_pinned() -> list[str]:
    """`dist plan` is asked what the matrix expression resolves to on each runner."""
    done = subprocess.run(
        ["dist", "plan", "--output-format=json"],
        capture_output=True,
        text=True,
        check=False,
    )
    if done.returncode != 0:
        return [f"`dist plan` failed, so what the matrix installs is unknown:\n{done.stderr.strip()}"]
    try:
        plan = json.loads(done.stdout)
    except json.JSONDecodeError as why:
        return [f"`dist plan` did not answer with JSON, so nothing was read: {why}"]
    return runners_install_what_is_pinned(plan)


def runners_install_what_is_pinned(plan: dict) -> list[str]:
    """Every runner in the plan's matrix, against the installer this file pins.

    The replacement for that step names one URL and one digest. A runner whose
    entry asks for a different installer — a PowerShell one, or another version —
    would be given the wrong one silently.

    Apart from the call that produces the plan, so every way of reading one wrong
    can be put in front of it without `dist` installed.

    **A matrix with no runner in it is a refusal.** Zero entries is zero
    comparisons and an empty problem list, and what this file then prints is that
    every runner installs the pinned installer. A cargo-dist version that renames
    the key, and a configuration that produces no local artefacts, both arrive
    that way — and the other half of this file already refuses a site it cannot
    find, for the same reason.
    """
    matrix = plan.get("ci", {}).get("github", {}).get("artifacts_matrix")
    if not isinstance(matrix, dict):
        return [
            (
                "`dist plan` answered with no ci.github.artifacts_matrix, so what the "
                "matrix installs was never read"
            )
        ]
    entries = matrix.get("include") or []
    if not entries:
        return [
            (
                "`dist plan` resolved the artifacts matrix to no runner at all, so what "
                "the matrix installs was never read; a pass here would be about nothing"
            )
        ]
    problems = []
    for entry in entries:
        install = entry.get("install_dist") or {}
        runner = str(entry.get("runner"))
        family = "windows" if runner.startswith("windows") else "unix"
        if install.get("run") != INSTALL_RUN[family]:
            problems.append(
                f"{runner} installs dist with {install.get('run')!r}, "
                f"and the pin covers {INSTALL_RUN[family]!r}"
            )
    return problems


def planned(*runners: str) -> dict:
    """A plan shaped as `dist` writes one, with these runners installing the pin."""
    return {
        "ci": {
            "github": {
                "artifacts_matrix": {
                    "include": [
                        {
                            "runner": runner,
                            "install_dist": {
                                "run": INSTALL_RUN[
                                    "windows" if runner.startswith("windows") else "unix"
                                ]
                            },
                        }
                        for runner in runners
                    ]
                }
            }
        }
    }


def self_test() -> int:
    """Drive the matrix reading with each way it can answer about nothing.

    The property worth proving is not that a wrong installer is named. It is that
    a plan this cannot read never comes back empty-handed and happy — which is the
    only state in which an unverified installer reaches a release.
    """
    broken: list[str] = []

    if runners_install_what_is_pinned(planned("ubuntu-latest", "macos-14", "windows-2022")):
        broken.append("a plan whose every runner installs the pin was refused")

    crossed = planned("windows-2022", "ubuntu-latest")
    entries = crossed["ci"]["github"]["artifacts_matrix"]["include"]
    entries[0]["install_dist"], entries[1]["install_dist"] = (
        entries[1]["install_dist"],
        entries[0]["install_dist"],
    )
    said = runners_install_what_is_pinned(crossed)
    if len(said) != 2:
        broken.append("a runner given the other operating system's installer was not named")

    for name, plan in (
        ("an empty plan", {}),
        ("a plan with no matrix", {"ci": {"github": {}}}),
        ("a matrix with no include", {"ci": {"github": {"artifacts_matrix": {}}}}),
        ("a matrix including nobody", planned()),
    ):
        if not runners_install_what_is_pinned(plan):
            broken.append(f"{name} was read as every runner installing the pin")

    off = planned("ubuntu-latest")
    off["ci"]["github"]["artifacts_matrix"]["include"][0]["install_dist"]["run"] = "curl | sh"
    said = runners_install_what_is_pinned(off)
    if not said or "ubuntu-latest" not in said[0]:
        broken.append("a runner installing something else was not named")

    for line in broken:
        print(f"::error::{line}", file=sys.stderr)
    if broken:
        print(f"::error::self-test: {len(broken)} claim(s) this makes are not true", file=sys.stderr)
        return 1
    print(
        "self-test: a plan with no matrix, no include and no runner are each refused, "
        "and a runner installing something other than the pin is named."
    )
    return 0


def main() -> int:
    if "--self-test" in sys.argv[1:]:
        return self_test()
    if not WORKFLOW.is_file():
        print(f"{WORKFLOW} is not there; run `dist generate` first.", file=sys.stderr)
        return 1

    problems = matrix_installs_what_is_pinned()
    text = WORKFLOW.read_text(encoding="utf-8")
    missing = [name for name, (generated, _) in SITES.items() if generated not in text]
    if missing:
        problems.append(
            "these installer steps are not in the generated workflow as this "
            "expects them, so cargo-dist has changed what it writes and the "
            "replacements below are no longer the same installation: "
            + ", ".join(missing)
        )

    if problems:
        for problem in problems:
            print(problem, file=sys.stderr)
        return 1

    for generated, verified in SITES.values():
        text = text.replace(generated, verified)
    WORKFLOW.write_text(text, encoding="utf-8")
    print(f"patched {len(SITES)} sites in {WORKFLOW}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
