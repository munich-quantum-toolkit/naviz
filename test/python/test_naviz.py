"""Tests for the MQT NAViz Python bindings."""

from __future__ import annotations

import json

from mqt.naviz import Repository


def test_architectures_repository_provides_example() -> None:
    """The repository includes the bundled example architecture."""
    architecture = Repository.architectures().get("example")
    assert architecture is not None
    assert json.loads(architecture)["version"] == 1


def test_styles_repository_provides_tum() -> None:
    """The bundled styles repository contains the ``tum`` style."""
    style = Repository.styles().get("tum")
    assert style is not None


def test_unknown_repository_entry_is_none() -> None:
    """An unknown ID yields ``None`` rather than raising."""
    assert Repository.architectures().get("definitely-not-an-architecture") is None
