# /// script
# requires-python = ">=3.11.5"
# dependencies = ["mqt-qmap>=3.11.1.dev0"]
#
# [tool.uv.sources.mqt-qmap]
# git = "https://github.com/munich-quantum-toolkit/qmap.git"
# rev = "a172399b6ff1e5e65db01d59b8e81248956d005f"
# ///

"""Compile the four-atom example with MQT QMAP."""

from __future__ import annotations

from pathlib import Path

from mqt.core import load
from mqt.qmap.na.zoned import RoutingAwareCompiler, ZonedNeutralAtomArchitecture

architecture = ZonedNeutralAtomArchitecture.from_json_file("architecture.json")
compiler = RoutingAwareCompiler(architecture)
sites = [(0, 0, column) for column in (0, 2, 1, 3)]
program = compiler.compile(load("rotation.qasm"), initial_placement=sites)

Path("rotation.naviz").write_text(program, encoding="utf-8")
architecture.to_namachine_file("rotation.namachine")
