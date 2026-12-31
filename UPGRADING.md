# Upgrade Guide

This document describes breaking changes and how to upgrade. For a complete list
of changes including minor and patch releases, please refer to the
[changelog](CHANGELOG.md).

## [Unreleased]

### Measurements in the Rust API

The parser now accepts `measure` instructions. Existing architecture and style
files need no changes.

In Rust, handle `TimedInstruction::Measure { targets }` in exhaustive matches.
If you construct `AtomState` or `OperationConfigConfig` directly, set
`measurement` to `None` for an idle atom and `measure` to
`OperationConfigConfigConfig::default_measurement()` for the default ring.

### Native MQT QMAP programs

MQT NAViz now uses the same JSON architecture format as the zoned compilers in
MQT QMAP. Older `.namachine` files are incompatible. Open the architecture file
you passed to the compiler together with the resulting `.naviz` program. For a
saved `.na` mapping from the MQT QMAP NALAC compiler, use **File → Import** in
[MQT NAViz 0.3.2].

Rename zones whose IDs cannot be read as a single instruction identifier. For
example, use `cz_left` instead of `cz-left`. Update the targets in any saved
programs that use the old ID.

In Python, pass the program to `export_video` as `input_data` and the contents
of the architecture file as `architecture`. Use `Repository.architectures()` to
look up an architecture by ID. Remove calls to `default_import_settings` and
omit the `import_options` argument.

In Rust, remove the `naviz-import` dependency. Pass native program bytes as
`Some(bytes)` in `InitOptions::input` in place of `Some((None, bytes))`.

### Rust configuration parser

The configuration lexer and parser now handle styles only. Pass architecture
bytes to `ArchitectureConfig::from_json`. Use `InitOptions::architecture` to
select an architecture at startup. The movement speed, gate and transfer times,
and `Animator::duration()` now use `f64`. The parser preserves the interaction
radius as a `DynaFraction<u64>`. The animator compares distances and radii as
`f64` values.

The repository uses the filename without `.json` as the architecture ID. For
example, `example.json` has the ID `example`.

### Rust animation timelines

Keyframe times and durations now use `f64`. `Time` is an alias for
`OrderedFloat<f64>`, and `Keyframe::duration()` returns `f64`. If you implement
`Duration`, replace `as_f32` with `as_f64` and return an `f64` value.

<!-- Version links -->

[unreleased]: https://github.com/munich-quantum-toolkit/naviz/compare/v0.3.2...HEAD

<!-- Other links -->

[MQT NAViz 0.3.2]: https://github.com/munich-quantum-toolkit/naviz/releases/tag/v0.3.2
