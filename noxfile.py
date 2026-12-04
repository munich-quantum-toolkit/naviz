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

import mqt.nox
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
    env = {"UV_PROJECT_ENVIRONMENT": session.virtualenv.location}
    # install build and test dependencies on top of the existing environment
    session.run(
        "uv",
        "sync",
        "--inexact",
        "--only-group",
        "build",
        "--only-group",
        "test",
        env=env,
    )
    session.run(
        "uv",
        "sync",
        "--inexact",
        "--no-dev",  # do not auto-install dev dependencies
        "--no-build-isolation-package",
        "mqt-naviz",  # build the project without isolation
        env=env,
    )
    session.run(
        "uv",
        "run",
        "--no-sync",  # do not sync as everything is already installed
        "pytest",
        *session.posargs,
        env=env,
    )


@nox.session(python="3.14", reuse_venv=True)
def docs(session: nox.Session) -> None:
    """Build the docs.

    Use "--non-interactive" to avoid serving. Pass "-b linkcheck" to check links.
    """
    if shutil.which("sphinx-rustdocgen") is None:
        session.run("cargo", "install", "--locked", "sphinx-rustdocgen", external=True)
    mqt.nox.docs(session, build_isolation=False)


@nox.session(reuse_venv=True, venv_backend="uv")
def stubs(session: nox.Session) -> None:
    """Generate type stubs for Python bindings using nanobind."""
    env = {"UV_PROJECT_ENVIRONMENT": session.virtualenv.location}
    session.run(
        "uv",
        "sync",
        "--no-editable",
        "--no-dev",
        "--group",
        "build",
        env=env,
    )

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

    if shutil.which("prek") is None:
        session.install("prek")

    # Allow both 0 (no issues) and 1 as success codes for fixing up stubs
    success_codes = [0, 1]
    session.run("prek", "run", "license-tools", "--files", *pyi_files, external=True, success_codes=success_codes)
    session.run("prek", "run", "ruff-check", "--files", *pyi_files, external=True, success_codes=success_codes)
    session.run("prek", "run", "ruff-format", "--files", *pyi_files, external=True, success_codes=success_codes)

    # Run ruff-check again to ensure everything is clean
    session.run("prek", "run", "ruff-check", "--files", *pyi_files, external=True)


if __name__ == "__main__":
    nox.main()
