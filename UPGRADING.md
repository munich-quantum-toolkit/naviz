# Upgrade Guide

This document describes breaking changes and how to upgrade. For a complete list
of changes including minor and patch releases, please refer to the
[changelog](CHANGELOG.md).

## [Unreleased]

### Native MQT QMAP programs

MQT NAViz 0.4 requires a version 1 JSON architecture file. Older machine files
are incompatible. Open the architecture you passed to MQT QMAP and the resulting
`.naviz` program. For a saved `.na` mapping from the MQT QMAP NALAC compiler,
use **File → Import** in [MQT NAViz 0.3.2].

In Python, pass the contents of the native program to `export_video` as
`input_data`. Remove calls to `default_import_settings` and omit the
`import_options` argument.

In Rust, remove the `naviz-import` dependency. Pass native program bytes as
`Some(bytes)` in `InitOptions::input` in place of `Some((None, bytes))`.

### Rust configuration parser

The configuration lexer and parser now handle styles only. Pass architecture
bytes to `MachineConfig::from_json`. The repository uses the file stem as the
machine ID. For example, `lab.v2.json` has the ID `lab.v2`.

<!-- Version links -->

[unreleased]: https://github.com/munich-quantum-toolkit/naviz/compare/v0.3.2...HEAD

<!-- Other links -->

[MQT NAViz 0.3.2]: https://github.com/munich-quantum-toolkit/naviz/releases/tag/v0.3.2
