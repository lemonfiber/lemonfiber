"""Run the PowerShell installer a release publishes against a release served from this machine.

`release.yml` writes `lemonfiber-installer.ps1` with `dist build`, and
`the_installer_refuses_what_it_cannot_check.py` writes into it the SHA-256 of the
Windows archive, read from the `<archive>.sha256` beside it. That script's
self-test runs the check it writes, cut out of the installer. This runs the whole
installer the way the README's one-liner does, `irm <installer> | iex`, under
Windows PowerShell and under PowerShell 7, with the installer and the archive
served over HTTP from 127.0.0.1:

  places     the archive whose digest was carried is unpacked, and the binary
               placed holds the bytes that archive held
  refuses    an archive changed after its digest was carried places nothing, and
               the installer exits non-zero
  wrong      a sidecar naming another digest gives an installer that refuses the
               archive the release published
  missing    an archive with no sidecar beside the installer is refused by the
               rewrite, which leaves the installer as it was
  sees       the installer as `dist` wrote it places the changed archive, so the
               refusals above are the rewrite's and not the harness's

Windows only: the installer picks its archive by the machine's own platform.

Usage:
  the_installer_installs_offline.py <lemonfiber-installer.ps1>
Exit 0 = every claim holds, 1 = at least one does not, 2 = usage error.
"""

from __future__ import annotations

import contextlib
import functools
import hashlib
import http.server
import io
import os
import pathlib
import shutil
import subprocess
import sys
import tempfile
import threading
import zipfile
from typing import ClassVar

REWRITE = pathlib.Path(__file__).with_name("the_installer_refuses_what_it_cannot_check.py")

ARCHIVE = "lemonfiber-x86_64-pc-windows-msvc.zip"
BINARY = "lemonfiber.exe"
PUBLISHED = b"the binary the release published\n"
CHANGED = b"a binary the release never published\n"
SHELLS = ("powershell", "pwsh")
SECONDS = 120


def archive(binary: bytes) -> bytes:
    """A Windows archive as `dist` lays one out: the binary at its root."""
    held = io.BytesIO()
    with zipfile.ZipFile(held, "w", zipfile.ZIP_DEFLATED) as made:
        made.writestr(BINARY, binary)
    return held.getvalue()


class Quiet(http.server.SimpleHTTPRequestHandler):
    extensions_map: ClassVar[dict[str, str]] = {
        **http.server.SimpleHTTPRequestHandler.extensions_map,
        ".ps1": "text/plain; charset=utf-8",
    }

    def log_message(self, *_args) -> None:
        return None


@contextlib.contextmanager
def served(directory: pathlib.Path):
    """`directory` over HTTP on 127.0.0.1, at the URL this yields."""
    server = http.server.ThreadingHTTPServer(
        ("127.0.0.1", 0), functools.partial(Quiet, directory=str(directory))
    )
    thread = threading.Thread(target=server.serve_forever, daemon=True)
    thread.start()
    try:
        yield f"http://127.0.0.1:{server.server_address[1]}"
    finally:
        server.shutdown()
        server.server_close()


def rewritten(generated: pathlib.Path, where: pathlib.Path, digest: str | None) -> tuple[int, pathlib.Path]:
    """The rewrite run as the release runs it, on a copy with `digest` in a sidecar beside it."""
    where.mkdir()
    installer = where / generated.name
    shutil.copyfile(generated, installer)
    if digest is not None:
        (where / f"{ARCHIVE}.sha256").write_text(f"{digest}  {ARCHIVE}\n", encoding="utf-8")
    done = subprocess.run(
        [sys.executable, str(REWRITE), str(installer)],
        capture_output=True,
        text=True,
        check=False,
        timeout=SECONDS,
    )
    return done.returncode, installer


def installs(shell: str, installer: pathlib.Path, served_archive: bytes, into: pathlib.Path) -> tuple[int, bytes | None]:
    """The exit code of `irm <installer> | iex` with `served_archive` as the release's
    archive, and the bytes of the binary it placed in `into`, if any."""
    with tempfile.TemporaryDirectory() as scratch:
        release = pathlib.Path(scratch)
        shutil.copyfile(installer, release / installer.name)
        (release / ARCHIVE).write_bytes(served_archive)
        with served(release) as url:
            env = {
                **os.environ,
                "LEMONFIBER_DOWNLOAD_URL": url,
                "LEMONFIBER_UNMANAGED_INSTALL": str(into),
                "LEMONFIBER_NO_MODIFY_PATH": "1",
            }
            done = subprocess.run(
                [shell, "-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", f"irm {url}/{installer.name} | iex"],
                env=env,
                capture_output=True,
                text=True,
                check=False,
                timeout=SECONDS,
            )
    placed = into / BINARY
    if done.returncode != 0:
        print(done.stdout + done.stderr, file=sys.stderr)
    return done.returncode, placed.read_bytes() if placed.is_file() else None


def proofs(generated: pathlib.Path, scratch: pathlib.Path) -> list[str]:
    published, changed = archive(PUBLISHED), archive(CHANGED)
    digest = hashlib.sha256(published).hexdigest()
    problems = []

    code, carrying = rewritten(generated, scratch / "carrying", digest)
    if code != 0:
        return [f"the rewrite refused an installer with the archive's digest beside it (exit {code})"]
    code, naming_another = rewritten(generated, scratch / "naming-another", hashlib.sha256(changed).hexdigest())
    if code != 0:
        return [f"the rewrite refused an installer with a digest beside it (exit {code})"]

    code, missing = rewritten(generated, scratch / "missing", None)
    if code == 0:
        problems.append("missing: the rewrite carried a digest into an installer with no sidecar beside it")
    if missing.read_bytes() != generated.read_bytes():
        problems.append("missing: the rewrite changed an installer it refused")

    for shell in SHELLS:
        if shutil.which(shell) is None:
            problems.append(f"there is no {shell} here, so nothing was run under it")
            continue
        code, placed = installs(shell, carrying, published, scratch / f"places-{shell}")
        if code != 0 or placed != PUBLISHED:
            problems.append(f"places ({shell}): exit {code}, and the binary placed is not the one the archive held")
        code, placed = installs(shell, carrying, changed, scratch / f"refuses-{shell}")
        if code == 0 or placed is not None:
            problems.append(f"refuses ({shell}): an archive changed after its digest was carried exited {code} and placed {placed!r}")
        code, placed = installs(shell, naming_another, published, scratch / f"wrong-{shell}")
        if code == 0 or placed is not None:
            problems.append(f"wrong ({shell}): an installer carrying another digest exited {code} and placed {placed!r}")
        code, placed = installs(shell, generated, changed, scratch / f"sees-{shell}")
        if code != 0 or placed != CHANGED:
            problems.append(
                f"sees ({shell}): the installer as generated did not place the changed archive "
                f"(exit {code}), so this harness cannot tell a refusal from a fault of its own"
            )
    return problems


def main(argv: list[str]) -> int:
    if len(argv) != 2 or argv[1].startswith("--"):
        print(__doc__.strip().splitlines()[-3], file=sys.stderr)
        return 2
    generated = pathlib.Path(argv[1])
    if not generated.is_file():
        print(f"::error::no installer at {generated}", file=sys.stderr)
        return 1
    if os.name != "nt":
        print("::error::the installer picks its archive by this machine's platform, and this is not Windows; nothing was run", file=sys.stderr)
        return 1
    with tempfile.TemporaryDirectory() as scratch:
        problems = proofs(generated, pathlib.Path(scratch))
    for problem in problems:
        print(f"::error::{problem}", file=sys.stderr)
    if problems:
        return 1
    print(f"{generated}: places the archive it carries the digest of, and nothing else, under {' and '.join(SHELLS)}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv))
