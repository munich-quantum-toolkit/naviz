<!-- Entries in each category are sorted by merge time, with the latest PRs appearing first. -->

# Changelog

All notable changes to this project will be documented in this file.

The format is based on a mixture of [Keep a Changelog] and [Common Changelog].
This project adheres to [Semantic Versioning], with the exception that minor
releases may include breaking changes.

## [Unreleased]

### Added

- ✨ Add support for storage arrays and pairs of entanglement arrays ([#711],
  [#714]) ([**@denialhaag**], [**@burgholzer**])
- ✨ Add a four-atom MQT QMAP example with a global RY, a local RZ, and two CZ
  gates ([#698]) ([**@denialhaag**], [**@burgholzer**])

### Changed

- ⚡️ Build gate animations faster for large zones and long sequences ([#714])
  ([**@burgholzer**])
- ⚡️ Expand integer trap arrays faster ([#714]) ([**@burgholzer**])
- ⚡️ Index atoms by ID for moves and local gates ([#714]) ([**@burgholzer**])
- ⚡️ Skip distant atoms when finding CZ targets ([#714]) ([**@burgholzer**])
- 🐛 Reject zone IDs that cannot be used in a program ([#714])
  ([**@burgholzer**])
- 💥 Use `f64` for playback times and speed so that long sequences of decimal
  durations no longer overflow the animation clock ([#714]) ([**@denialhaag**])
- 💥 Use one JSON architecture file for playback and for zoned compilation in
  MQT QMAP ([#714]) ([**@denialhaag**])

### Removed

- 🔥 Remove the legacy `.na` importer from the application and the Python and
  Rust APIs ([#698]) ([**@denialhaag**], [**@burgholzer**])

### Fixed

- 🐛 Include the initial height of each atom in the viewport ([#714])
  ([**@burgholzer**])
- 🐛 Enable graphics backends for video export from the standalone Python wheel
  ([#698]) ([**@denialhaag**], [**@burgholzer**])

## [0.3.2] - 2026-08-13

_📚 Refer to the [GitHub Release Notes] for previous changelogs._

<!-- Version links -->

[unreleased]: https://github.com/munich-quantum-toolkit/naviz/compare/v0.3.2...HEAD
[0.3.2]: https://github.com/munich-quantum-toolkit/naviz/releases/tag/v0.3.2

<!-- PR links (sorted by PR number in descending order) -->

[#714]: https://github.com/munich-quantum-toolkit/naviz/pull/714
[#711]: https://github.com/munich-quantum-toolkit/naviz/pull/711
[#698]: https://github.com/munich-quantum-toolkit/naviz/pull/698

<!-- Contributor -->

[**@burgholzer**]: https://github.com/burgholzer
[**@denialhaag**]: https://github.com/denialhaag

<!-- General links -->

[Keep a Changelog]: https://keepachangelog.com/en/1.1.0/
[Common Changelog]: https://common-changelog.org
[Semantic Versioning]: https://semver.org/spec/v2.0.0.html
[GitHub Release Notes]: https://github.com/munich-quantum-toolkit/naviz/releases
