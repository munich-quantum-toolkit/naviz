# Usage

## Standalone Application

Choose **Architectures → Open** to load the architecture file (`.json`), then
**File → Open** to load the matching `.naviz` program. Playback starts
automatically. Use the progress bar to pause or move through the animation, and
**Styles** to change its appearance. See {doc}`file_format` for the file
formats.

### Visualize a circuit from MQT QMAP

Download the
{download}`architecture file <../animator/examples/qmap/rotation.json>` and the
{download}`four-atom program <../animator/examples/qmap/rotation.naviz>`. Open
the architecture first, then the program.

Atoms 0 and 1 move into the entanglement zone for a CZ gate. Atom 0 stays there
while a global RY rotates all four atoms. A local RZ rotates atom 2, which then
joins atom 0 for the second CZ gate.

To compile the example yourself, save the architecture file above, the
{download}`OpenQASM circuit <../animator/examples/qmap/rotation.qasm>`, and the
{download}`Python script <../animator/examples/qmap/generate.py>` in the same
directory and run `uv run generate.py`. The architecture declares global RY,
local RZ, and CZ as its native gates. The script places atoms 0, 2, 1, and 3
from left to right and writes the program to `rotation.naviz`.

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
architecture = Path("rotation.json").read_text(encoding="utf-8")
style = Repository.styles().get("tum")
export_video(program, "rotation.mp4", (1920, 1080), 60, architecture, style)
```
