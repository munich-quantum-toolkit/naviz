"""Tests for the MQT NAViz Python bindings."""

from __future__ import annotations

from mqt.naviz import Repository


def test_machines_repository_provides_example() -> None:
    """The bundled machines repository contains the ``example`` machine."""
    machine = Repository.machines().get("example")
    assert machine is not None


def test_styles_repository_provides_tum() -> None:
    """The bundled styles repository contains the ``tum`` style."""
    style = Repository.styles().get("tum")
    assert style is not None


def test_unknown_repository_entry_is_none() -> None:
    """An unknown ID yields ``None`` rather than raising."""
    assert Repository.machines().get("definitely-not-a-machine") is None
