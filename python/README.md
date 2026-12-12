# Python Package for NAViz

## Installation

```console
pip install mqt.naviz
```

Verify the installation:

```console
python -c "from importlib.metadata import version; print(version('mqt.naviz'))"
```

This prints the installed package version.

## Building the wheel

This package uses [`maturin`](https://github.com/PyO3/maturin) to export the
[`bindings`](./../bindings/) crate as a Python wheel. The wheel can be built
using `maturin build` or alternatively `maturin develop` for faster development
builds. For more information on [`maturin`](https://github.com/PyO3/maturin) and
the difference between the build commands, see
[`maturin`'s README](https://github.com/PyO3/maturin?tab=readme-ov-file#maturin).

## Usage

With FFmpeg on your path, export a program and its matching machine as an MP4.
You can download both files from the
[MQT QMAP example](https://mqt.readthedocs.io/projects/naviz/en/stable/usage.html#visualize-a-circuit-from-mqt-qmap).

```python
from pathlib import Path

from mqt.naviz import Repository, export_video

program = Path("rotation.naviz").read_text(encoding="utf-8")
machine = Path("rotation.namachine").read_text(encoding="utf-8")
style = Repository.styles().get("tum")
assert style is not None
export_video(program, "rotation.mp4", (1920, 1080), 60, machine, style)
```

MQT NAViz 0.4 reads native `.naviz` programs. Remove calls to
`default_import_settings` and omit `import_options` when calling `export_video`.
Use MQT NAViz 0.3.2 to replay an existing `.na` mapping.

## License

The NAViz Python package is licensed under the terms of the [MIT](./LICENSE)
license.
