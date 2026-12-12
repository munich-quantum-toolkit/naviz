# Usage

## Standalone Application

Choose **File → Open** to open a `.naviz` program. Choose **Machines → Open** to
load its `.namachine` file. Select a style from **Styles** and press play. You
can also drop files onto the application and use the progress bar to move
through the animation. See {doc}`file_format` for the file formats.

### Visualize a circuit from MQT QMAP

Download the
{download}`four-atom program <../animator/examples/qmap/rotation.naviz>` and its
{download}`machine <../animator/examples/qmap/rotation.namachine>`. Drop both
files onto MQT NAViz and press play. You can play the example without installing
MQT QMAP.

The atoms start in the order 0, 2, 1, 3 from left to right. Atoms 0 and 1 move
into the entanglement zone for a CZ gate. Atom 0 stays there while a global RY
rotates all four atoms. A local RZ rotates only atom 2. Atom 2 then joins atom 0
for the second CZ gate.

#### Compile the example

Save the {download}`Python script <../animator/examples/qmap/generate.py>`,
{download}`OpenQASM circuit <../animator/examples/qmap/rotation.qasm>` and
{download}`architecture <../animator/examples/qmap/architecture.json>` in one
directory. From that directory, run `uv run generate.py` to create the program
and machine files.

The script pins the development version from
[MQT QMAP #1271](https://github.com/munich-quantum-toolkit/qmap/pull/1271).
Building it from source requires a C++20 compiler and the Z3 development files
(4.8.15 or later). MQT QMAP 3.11.0 omits the global zone from the machine file,
so MQT NAViz cannot show the global rotation with that file.

The `native_gates` field restricts the circuit to global RY, local RZ and CZ.
Other gate sets can produce `u` instructions that MQT NAViz cannot read. The
script lists starting traps in qubit order as `(SLM ID, row, column)` tuples. It
places qubit 1 in column 2 and qubit 2 in column 1.

```{literalinclude} ../animator/examples/qmap/generate.py
:language: python
:start-at: from pathlib import Path
```

## Python Package

With FFmpeg on your path, use `export_video` to save the animation as an MP4.

```python
from pathlib import Path

from mqt.naviz import Repository, export_video

program = Path("rotation.naviz").read_text(encoding="utf-8")
machine = Path("rotation.namachine").read_text(encoding="utf-8")
style = Repository.styles().get("tum")
assert style is not None
export_video(program, "rotation.mp4", (1920, 1080), 60, machine, style)
```

## Upgrading to MQT NAViz 0.4

- To replay an existing `.na` mapping from the MQT QMAP NALAC compiler, use
  **File → Import** in MQT NAViz 0.3.2. Compiling the original circuit with the
  zoned compiler creates a new mapping. Open the resulting `.naviz` and
  `.namachine` files together in MQT NAViz 0.4.
- In Python, remove calls to `default_import_settings` and omit the
  `import_options` argument to `export_video`. Pass the contents of the `.naviz`
  file as `input_data`.
- In Rust, remove the `naviz-import` dependency. Set `InitOptions::input` to
  `Some(bytes)` for a native program instead of `Some((None, bytes))`.
