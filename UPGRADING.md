# Upgrade Guide

This document describes breaking changes and how to upgrade. For a complete list
of changes including minor and patch releases, please refer to the
[changelog](CHANGELOG.md).

## [Unreleased]

### Native MQT QMAP programs

MQT NAViz 0.4 opens a native `.naviz` program with its matching `.namachine`
file. To replay a saved `.na` mapping from the MQT QMAP NALAC compiler, use
**File → Import** in [MQT NAViz 0.3.2]. To create a new mapping, compile the
original circuit with the MQT QMAP zoned compiler and open the two output files
in MQT NAViz 0.4.

If you already have a native program from MQT QMAP 3.11.0, re-export its machine
file from the original architecture with the updated zoned compiler. The earlier
exporter omitted the global rotation zone and could give CZ zones names that
differed from the program.

In Python, pass the contents of the native program to `export_video` as
`input_data`. Remove calls to `default_import_settings` and omit the
`import_options` argument.

In Rust, remove the `naviz-import` dependency. Pass native program bytes as
`Some(bytes)` in `InitOptions::input` in place of `Some((None, bytes))`.

### Rust configuration parser

`naviz-parser` now reads trap array pairs and preserves compiler calibration
values that exceed the playback range. These changes affect Rust code that
inspects individual configuration items.

- A machine file can declare a pair as `array_pair 0 { ... }` or omit its ID
  with `array_pair { ... }`. When reading `generic::ConfigItem::Map`, match
  `Some(id)` for a named block and `None` for an unnamed block.
- Use `generic::get_item_raw` to read a field with its usual overrides. To read
  every machine layout declaration in order, look up its key in
  `generic::Config.0`. A single unnamed block is a `Struct`. Repeated layout
  blocks form a `Map`.
- A value such as `rydberg_gate: 0.00012345678901234567` needs more precision
  than playback supports. The parser keeps the original decimal text. If you
  match `parser::ConfigItem` or `generic::ConfigItem` exhaustively, add a
  `DecimalLiteral` arm for these values.

<!-- Version links -->

[unreleased]: https://github.com/munich-quantum-toolkit/naviz/compare/v0.3.2...HEAD

<!-- Other links -->

[MQT NAViz 0.3.2]: https://github.com/munich-quantum-toolkit/naviz/releases/tag/v0.3.2
