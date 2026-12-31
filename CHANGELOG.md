<!-- Entries in each category are sorted by merge time, with the latest PRs appearing first. -->

# Changelog

All notable changes to this project will be documented in this file.

The format is based on a mixture of [Keep a Changelog] and [Common Changelog].
This project adheres to [Semantic Versioning], with the exception that minor
releases may include breaking changes.

## [Unreleased]

### Added

- ✨ Visualize measurements of individual atoms, sets of atoms, and zones
  ([#20]) ([**@denialhaag**])
- ✨ Add support for storage arrays and pairs of entanglement arrays ([#711],
  [#714]) ([**@denialhaag**], [**@burgholzer**])
- ✨ Add a four-atom MQT QMAP example with a global RY, a local RZ, and two CZ
  gates ([#698]) ([**@denialhaag**], [**@burgholzer**])

### Changed

- 💥 Use one JSON architecture file for playback and for zoned compilation in
  MQT QMAP ([#714]) ([**@denialhaag**], [**@burgholzer**])
- 💥 Use `f64` for movement speed and playback times in the Rust API ([#714],
  [#728]) ([**@denialhaag**], [**@burgholzer**])
- ⚡️ Reduce the time it takes to load large trap arrays and prepare long
  programs for playback ([#714]) ([**@burgholzer**])

### Removed

- 🔥 Remove the legacy `.na` importer from the application and the Python and
  Rust APIs ([#698]) ([**@denialhaag**], [**@burgholzer**])

### Fixed

- 🐛 Prevent playback rounding from changing gate targets and move durations
  ([#728]) ([**@denialhaag**], [**@burgholzer**])
- 🐛 Keep atoms in view at the start of playback ([#714]) ([**@burgholzer**])
- 🐛 Enable graphics backends for video export from the standalone Python wheel
  ([#698]) ([**@denialhaag**], [**@burgholzer**])

## [0.3.2] - 2026-08-13

_📚 Refer to the [GitHub Release Notes] for previous changelogs._

<!-- Version links -->

[unreleased]: https://github.com/munich-quantum-toolkit/naviz/compare/v0.3.2...HEAD
[0.3.2]: https://github.com/munich-quantum-toolkit/naviz/releases/tag/v0.3.2

<!-- PR links (sorted by PR number in descending order) -->

[#728]: https://github.com/munich-quantum-toolkit/naviz/pull/728
[#714]: https://github.com/munich-quantum-toolkit/naviz/pull/714
[#711]: https://github.com/munich-quantum-toolkit/naviz/pull/711
[#698]: https://github.com/munich-quantum-toolkit/naviz/pull/698

<!-- Issue links -->

[#20]: https://github.com/munich-quantum-toolkit/naviz/issues/20

<!-- Contributor -->

[**@burgholzer**]: https://github.com/burgholzer
[**@denialhaag**]: https://github.com/denialhaag

<!-- General links -->

[Keep a Changelog]: https://keepachangelog.com/en/1.1.0/
[Common Changelog]: https://common-changelog.org
[Semantic Versioning]: https://semver.org/spec/v2.0.0.html
[GitHub Release Notes]: https://github.com/munich-quantum-toolkit/naviz/releases
