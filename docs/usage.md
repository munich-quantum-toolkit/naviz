# Usage

## Standalone Application

Choose **File → Open** to open a `.naviz` program. Choose **Machines → Open** to
load its `.namachine` file. Select a style from **Styles** and press play. You
can also drop files onto the application and use the progress bar to move
through the animation. See {doc}`file_format` for the file formats.

### Visualize a circuit from MQT QMAP

Open the
{download}`four-atom program <../animator/examples/qmap/rotation.naviz>` and its
{download}`machine <../animator/examples/qmap/rotation.namachine>` in MQT NAViz.
Atoms 0 and 1 move into the entanglement zone for the first CZ gate. Atom 0
stays there while a global RY gate rotates all four atoms. Atom 2 then joins
atom 0 for the second CZ gate.

To compile the program with MQT QMAP, download the
{download}`OpenQASM circuit <../animator/examples/qmap/rotation.qasm>` and
{download}`architecture <../animator/examples/qmap/architecture.json>` into one
directory. Run the following Python code from that directory.

```python
from pathlib import Path

from mqt.core import load
from mqt.qmap.na.zoned import RoutingAwareCompiler, ZonedNeutralAtomArchitecture

architecture = ZonedNeutralAtomArchitecture.from_json_file("architecture.json")
program = RoutingAwareCompiler(architecture).compile(load("rotation.qasm"))

Path("rotation.naviz").write_text(program, encoding="utf-8")
architecture.to_namachine_file("rotation.namachine")
```

## Python Package

With FFmpeg on your path, use `export_video` to save the animation as an MP4.

```python
from pathlib import Path

from mqt.naviz import Repository, export_video

program = Path("rotation.naviz").read_text(encoding="utf-8")
machine = Path("rotation.namachine").read_text(encoding="utf-8")
style = Repository.styles().get("tum")
export_video(program, "rotation.mp4", (1920, 1080), 60, machine, style)
```
