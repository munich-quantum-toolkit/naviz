#!/usr/bin/env -S uv run --script --quiet

# /// script
# dependencies = [
#   "nox>=2026.10.20",
#   "mqt-nox~=1.0.2",
# ]
# ///

"""Nox sessions."""

from __future__ import annotations

import shutil
from pathlib import Path

import mqt.nox.utils
import nox

nox.needs_version = ">=2026.10.20"
nox.options.default_venv_backend = "uv"


PYTHON_ALL_VERSIONS = ["3.11", "3.12", "3.13", "3.14", "3.15"]


@nox.session(reuse_venv=True, default=True)
def lint(session: nox.Session) -> None:
    """Run the linter."""
    mqt.nox.lint(session)


@nox.session(python=PYTHON_ALL_VERSIONS, reuse_venv=True, default=True)
def tests(session: nox.Session) -> None:
    """Run the test suite."""
    mqt.nox.utils.install(session, build_isolation=False, groups=["test"])
    session.run("pytest", *session.posargs)


@nox.session(python="3.14", reuse_venv=True)
def docs(session: nox.Session) -> None:
    """Build the docs.

    Use "--non-interactive" to avoid serving. Pass "-b linkcheck" to check links.
    """
    if shutil.which("sphinx-rustdocgen") is None:
        session.run("cargo", "install", "--locked", "sphinx-rustdocgen", external=True)
    mqt.nox.docs(session, build_isolation=False)


@nox.session(reuse_venv=True)
def stubs(session: nox.Session) -> None:
    """Generate type stubs for the Python bindings."""
    mqt.nox.utils.install(session, groups=["build"], install_args=["--no-editable"])

    python_root = Path(__file__).parent / "python"
    package_root = python_root / "mqt" / "naviz"

    session.run(
        "maturin",
        "generate-stubs",
        "--out",
        str(python_root),
    )

    pyi_files = list(package_root.glob("**/*.pyi"))

    if not pyi_files:
        session.warn("No .pyi files found")
        return

    mqt.nox.utils.format_stubs(session, pyi_files)


if __name__ == "__main__":
    nox.main()
