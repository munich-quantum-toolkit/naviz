# Usage

## Standalone Application

Choose **File → Open** to open native `.naviz` instructions. For legacy MQT QMAP
`.na` files, choose **File → Import → mqt na**. You can also drop files onto the
application or paste them into it. For details on the supported formats, see
{doc}`file_format`.

The machine and style can be selected from the `Machines` and `Styles` menus
respectively. These menus allow selecting a config from the loaded configs as
well as opening or importing a new config.

When the animation plays, the progress bar at the bottom of the window can be
used to seek through the visualization.

### MQT QMAP example

Download the {download}`program <../animator/examples/qmap/rotation.naviz>` and
its {download}`machine <../animator/examples/qmap/rotation.namachine>`. In MQT
NAViz, choose **File → Open** for the program and **Machines → Open** for the
machine. The first CZ acts on atoms 0 and 1. A global RY then rotates all four
atoms, including atom 0 in the entanglement zone. The second CZ acts on atoms 0
and 2.

To regenerate both files, download the
{download}`OpenQASM circuit <../animator/examples/qmap/rotation.qasm>`. The
circuit and machine come from the [MQT QMAP global rotation test]. The circuit
groups the four RY gates so the zoned compiler emits one global rotation. From
the directory containing `rotation.qasm`, run these commands in a POSIX shell
with Git, uv, and a C++20 toolchain.

```sh
git init qmap
git -C qmap fetch --depth 1 https://github.com/munich-quantum-toolkit/qmap.git 086705d7d056551572a8ed524f5d0922672bbf99
git -C qmap checkout --detach FETCH_HEAD

uv run --project qmap --locked --no-dev python - <<'PY'
from pathlib import Path

from mqt.core import load
from mqt.qmap.na.zoned import RoutingAwareCompiler, ZonedNeutralAtomArchitecture

machine = ZonedNeutralAtomArchitecture.from_json_file(
    "qmap/test/na/zoned/architectures/two_storage_arrays.json"
)
program = RoutingAwareCompiler(machine).compile(load("rotation.qasm"))
Path("rotation.naviz").write_text(program, encoding="utf-8")
machine.to_namachine_file("rotation.namachine")
PY
```

[MQT QMAP global rotation test]: https://github.com/munich-quantum-toolkit/qmap/blob/086705d7d056551572a8ed524f5d0922672bbf99/test/python/na/test_zoned.py#L78-L93

## Python Package

The Python library currently only has a simple functionality to export a
visualization as a video. An example can be seen below:

```python
from mqt.naviz import *

# Get machine and style from repository
machine = Repository.machines().get("example")
style = Repository.styles().get("tum")

# Alternatively, you can also use manual configurations
machine = "<...>"
style = "<...>"

# Render `naviz` instructions to `out.mp4` at 1080p60
export_video("<naviz instructions>", "out.mp4", (1920, 1080), 60, machine, style)

# Render `mqt na` instructions to `out.mp4` at 1080p60 with the default import options
# Alternatively, substitute the call to `default_import_settings` with your custom import settings
export_video(
    "<mqt na instructions>",
    "out.mp4",
    (1920, 1080),
    60,
    machine,
    style,
    default_import_settings("MqtNa"),
)
```
