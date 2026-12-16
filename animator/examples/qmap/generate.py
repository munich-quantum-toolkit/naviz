# /// script
# requires-python = ">=3.11.5"
# dependencies = ["mqt-qmap>=3.11.1.dev0"]
#
# [tool.uv.sources.mqt-qmap]
# git = "https://github.com/munich-quantum-toolkit/qmap.git"
# rev = "157161ad3fd50691f290591ac6e185342af66b29"
# ///

"""Compile the four-atom example with MQT QMAP."""

from __future__ import annotations

from pathlib import Path

from mqt.core import load
from mqt.qmap.na.zoned import RoutingAwareCompiler, ZonedNeutralAtomArchitecture

architecture = ZonedNeutralAtomArchitecture.from_file("rotation.na-architecture.json")
compiler = RoutingAwareCompiler(architecture)
sites = [(0, 0, column) for column in (0, 2, 1, 3)]
program = compiler.compile(load("rotation.qasm"), initial_placement=sites)

Path("rotation.naviz").write_text(program, encoding="utf-8")
