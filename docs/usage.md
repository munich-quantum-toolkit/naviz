# Usage

## Standalone Application

Choose **File → Open** to open a `.naviz` program. Choose **Machines → Open** to
load its `.namachine` file. Select a style from **Styles** and press play. You
can also drop files onto the application and use the progress bar to move
through the animation. See {doc}`file_format` for the file formats.

### Visualize a circuit from MQT QMAP

This four-atom circuit applies a CZ to atoms 0 and 1, rotates all four atoms
about the Y axis, then applies a CZ to atoms 0 and 2. Open the
{download}`program <../animator/examples/qmap/rotation.naviz>` and
{download}`machine <../animator/examples/qmap/rotation.namachine>` to watch atom
0 stay in the entanglement zone between the two CZ gates.

To compile the example with MQT QMAP, save the
{download}`circuit <../animator/examples/qmap/rotation.qasm>` and
{download}`architecture <../animator/examples/qmap/architecture.json>` in the
same directory and run the following Python code there.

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
