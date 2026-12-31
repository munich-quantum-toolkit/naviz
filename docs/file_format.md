# File Format

## Types

| Type                   | Description                                                  | Examples                          |
| ---------------------- | ------------------------------------------------------------ | --------------------------------- |
| `number`               | Decimal                                                      | `42`, `0.2`, `-1.8`               |
| `id`                   | Alphanumeric or `_` identifier; Must not only contain digits | `zone0`, `Foo`, `atom_99`         |
| `percentage`           | Relative number; specified as percentage                     | `5%`, `-4%`, `3.8%`               |
| `color`                | Hex-color in `#RRGGBBAA` format; alpha is optional           | `#1eb69dcc`, `#ac52f6`            |
| `string`               | A string; Must be enclosed in double-quotes                  | `"Hello World!"`, `"Some string"` |
| `tuple(<a>, <b>, ...)` | A tuple; element-types are specified in parentheses          | `(5, 2)`                          |
| `set(<type>)`          | A set; element-type is specified in parentheses              | `{ atom0, atom1 }`                |
| `regex`                | A regex; Must be enclosed in `^`, `$`                        | `^atom.*$`, `^Foo:Bar$`           |
| `boolean`              | A boolean (`true`/`false`) value                             | `true`, `false`                   |

### Type Aliases

| Alias      | Type                    | Description                                                            |
| ---------- | ----------------------- | ---------------------------------------------------------------------- |
| `position` | `tuple(number, number)` | A position                                                             |
| `target`   | `id \| set(target)`     | A target (i.e., a zone, an atom, or a set containing multiple targets) |
| `time`     | `number`                | A time or a [relative time](#automatic-time-relative-time)             |

## Architecture Configuration

MQT NAViz and the zoned compilers in MQT QMAP use the same JSON architecture
file. The architecture ID is the filename without the `.json` extension. For
example, `rotation.json` has the ID `rotation`. The `name` field sets the
display name.

```{literalinclude} ../animator/examples/qmap/rotation.json
:language: json
```

The following fields control playback.

- `movement.max_speed` sets the maximum speed for moves with constant jerk.
- `time` gives the durations of `load`, `store`, `ry`, `rz`, and `cz`.
- `distance.interaction` sets the inclusive interaction radius for CZ gates.
- `time.unit` and `distance.unit` specify the units. MQT QMAP uses `us` and
  `um`. Speed uses distance per unit of time.

Each entry in `zones` gives a target `id` and inclusive bounds `from` and `to`.
Choose a zone ID that the program can use as one identifier. Start with a letter
or `_` and use only ASCII letters, digits and `_`. The parser reads the prefixes
`true` and `false` as Boolean values. Each position is an `[x, y]` pair. A CZ
targets atoms in the specified zones that have another targeted atom within the
interaction radius.

### Trap Arrays

Use `storage` for storage arrays and `array_pairs` for pairs of equally sized
entanglement arrays. Traps at matching row and column indices form a CZ pair.
Array IDs must be unique nonnegative integers. Array-pair IDs are optional and
must be unique when supplied. Array order affects placement in MQT QMAP.

The position of site `(row, column)` is the origin plus
`(column * spacing.x, row * spacing.y)`. Both spacings must be positive. MQT
NAViz generates trap IDs of the form `trap<ID>_<row>_<column>` and a `global`
rotation zone. The zone covers all arrays and individual traps. It extends one
spacing beyond the last site of each array. Omit the explicit `global` zone when
you use arrays.

For playback, you can also list individual traps in `traps`, for example
`[{"id": "trap0", "position": [0, 0]}]`. If the file contains only individual
traps, declare each zone explicitly. MQT QMAP's zoned compilers require arrays
and zones with `"role": "cz"`.

MQT NAViz ignores compiler settings such as `native_gates`, `aods`,
`operation_duration`, `operation_fidelity`, and `qubit_spec`. Hardware
calibration does not set playback times.

## Visual Configuration

Visual configuration can be specified in a `.nastyle`-file. It contains the
following blocks:

### Display Name

A human-readable name for the style can be set in the `name`-field.

```text
name: <string> // Name of the style
```

### Atoms

The `atom`-block allows specifying settings regarding the appearance of atoms.

```text
atom {
    trapped {
        color: <color> // Color of a trapped atom
    }
    shuttling {
        color: <color> // Color of a shuttling atom
    }
    legend {
        name {
            <regex>: <string> // Display a text over all atoms whose ID matches the key-regex; the displayed text is the replacement from the value
            // Example to display all ids: `^.*$: "$0"`
        }
        font {
            family: <string> // Font-Family of the text on the atoms
            size: <number> // Size of the text on the atoms
            color: <color> // Color of the text on the atoms
        }
    }
    radius: <number> // Radius of atoms
}
```

### Zones

The `zone`-block allows specifying settings regarding the appearance of zones.

```text
zone {
    config <regex> { // The settings below will be applied to all zones matching this regex
        color: <color> // The color of the zone
        line {
            thickness: <number> // The line thickness of the zone
            dash {
                length: <number> // The length of dash-segments of the line
                duty: <percentage> // How much of the dash-segment will be filled
            }
        }
        name: <string> // What to display the zone as; the name can reference groups from the regex
    }
    legend {
        display: <boolean> // Whether to display the zone-names in the sidebar legend
        title: <string> // The heading over the zones in the sidebar
    }
}
```

### Operations

The `operation`-block allows specifying settings regarding the appearance of
operations.

```text
operation {
    config {
        ry {
            color: <color> // Color of ry-operations
            name: <string> // Name to display in the sidebar legend
            radius: <number | percentage> // How big the atoms should be during ry-operations; either absolute or relative
        }
        rz {
            color: <color> // Color of rz-operations
            name: <string> // Name to display in the sidebar legend
            radius: <number | percentage> // How big the atoms should be during rz-operations; either absolute or relative
        }
        cz {
            color: <color> // Color of cz-operations
            name: <string> // Name to display in the sidebar legend
            radius: <number | percentage> // How big the atoms should be during cz-operations; either absolute or relative
        }
        measure { // Optional
            color: <color> // Color of the measurement ring
            name: <string> // Name to display in the sidebar legend
            radius: <number | percentage> // Maximum outer radius of the ring
        }
    }
    legend {
        display: <boolean> // Whether to display the operation-names in the sidebar legend
        title: <string> // The heading over the operations in the sidebar
    }
}
```

The `measure` block defaults to `#d946a6`, `"Measurement"`, and `180%` of the
atom radius. Choose a radius larger than the atom so the ring is visible. The
legend shows the entry only for programs that use `measure`.

### Traps and Shuttles

The `machine` block in a style file controls how traps and shuttles look.

```text
machine {
    trap {
        color: <color> // Color of the traps
        radius: <number> // Radius of the traps
        line_width: <number> // Line width of the traps
        name: <string> // Name to display in the sidebar legend
    }
    shuttle {
        color: <color> // Color of the shuttle
        line {
            thickness: <number> // The line thickness of the shuttle
            dash {
                length: <number> // The length of dash-segments of the line
                duty: <percentage> // How much of the dash-segment will be filled
            }
        }
        name: <string> // Name to display in the sidebar legend
    }
    legend {
        display: <boolean> // Whether to display the trap and shuttle names in the sidebar legend
        title: <string> // The heading over the names in the sidebar
    }
}
```

### Coordinates

The `coordinate`-block allows specifying settings regarding the appearance of
the coordinate system.

```text
coordinate {
    tick {
        x: <number> // Distance of ticks in the x-direction
        y: <number> // Distance of ticks in the y-direction
        color: <color> // Color of the grid
        line {
            thickness: <number> // The line thickness of the grid
            dash {
                length: <number> // The length of dash-segments of the line
                duty: <percentage> // How much of the dash-segment will be filled
            }
        }
        display: <boolean> // Whether to display the coordinate ticks
    }
    number {
        x {
            distance: <number> // Distance between coordinate numbers in x-direction
            position: <'top' | 'bottom'> // Display numbers on top or bottom
        }
        y {
            distance: <number> // Distance between coordinate numbers in y-direction
            position: <'left' | 'right'> // Display numbers on left or right side
        }
        display: <boolean> // Whether to display the numbers
        font {
            family: <string> // Font-Family of the numbers
            size: <number> // Size of the numbers
            color: <color> // Color of the numbers
        }
    }
    axis {
        x: <string> // Name of the x-axis
        y: <string> // Name of the y-axis
        display: <boolean> // Whether to display the axis-names
        font {
            family: <string> // Font-Family of the axis names
            size: <number> // Size of the axis names
            color: <color> // Color of the axis names
        }
    }
    margin: <number> // Margins around the coordinate system; The content is automatically fitted to the smallest bounding rectangle which contains all zones and atoms at all times.
}
```

### Sidebar

The `sidebar`-block allows specifying settings regarding the appearance of the
sidebar legend.

```text
sidebar {
    font {
        family: <string> // Font-Family of the sidebar legend
        size: <number> // Size of the sidebar legend
        color: <color> // Color of the sidebar legend
    }
    margin: <number> // Margin around the sidebar legend
    padding {
        color: <number> // Distance between color display and text
        heading: <number> // Distance to advance for each header item; should be larger than font size
        entry: <number> // Distance to advance for each entry item; should be larger than font size
    }
    color_radius: <number> // The radius of the color display
}
```

### Time

The `time`-block allows specifying settings regarding the appearance of the
time.

```text
time {
    display: <boolean> // Whether to display the current time
    prefix: <string> // Text to display before the time
    precision: <number> // Number of decimal places to show. Should be a natural number.
    font {
        family: <string> // Font-Family of the time
        size: <number> // Size of the time
        color: <color> // Color of the time
    }
}
```

### Viewport

The `viewport`-block allows specifying settings regarding the appearance of the
animation.

```text
viewport {
    margin: <number> // Margin around the viewport
    color: <color> // Background-color of the viewport
}
```

## Visualization Input

### Properties

Some properties can be set using special directives. These directives start with
the `#`-character.

#### Target Architectures

Use `#target` to list the architectures a program supports. Give each
architecture ID on a separate line. The ID must be a valid program identifier.
If the filename contains a dot before the extension, as in `example.v2.json`,
open the architecture manually.

```text
#target <id>
#target <id>
#target <id>
```

### Instructions

#### Atoms

An atom can be defined with the `atom`-instruction. It should be given a unique
ID and a starting position.

```text
atom <position> <id>
```

### Timed Instructions

Some instructions are timed, meaning they start at a specified time. This
starting-time is specified after an `@`-character at the start of the line.

```text
@<time> <instruction>
```

#### Loading an Atom

An atom can be loaded at its current position using the `load`-command,
optionally with a load target position.

```text
@<time> load [position] <id>
```

#### Storing an Atom

An atom can be loaded at its current position using the `store`-command,
optionally with a load target position.

```text
@<time> store [position] <id>
```

#### Moving an Atom

An atom can be moved to a new position using the `move`-command.

```text
@<time> move <position> <id>
```

#### RZ Operation

The `rz`-operation can be applied to a target using the `rz`-command.

```text
@<time> rz <number> <target>
```

#### RY Operation

The `ry`-operation can be applied to a target using the `ry`-command.

```text
@<time> ry <number> <target>
```

#### CZ Operation

The `cz`-operation can be applied to a target using the `cz`-command.

```text
@<time> cz <target>
```

(measurement)=

#### Measurement

Use `measure` to highlight an atom, a zone, or a set of targets.

```text
@<time> measure <target>
```

For a zone, MQT NAViz selects all atoms inside or on its boundary when the
measurement starts. The CZ interaction radius does not affect this selection.

A ring expands around each selected atom and fades over one time unit by
default. The usual [group timing rules](#grouping) apply. Measurement does not
move atoms or simulate outcomes.

### Syntactic Sugar

#### Automatic Time (Relative Time)

The time may be specified relative to the start or the end of the previous
operation.

- `@+` / `@+0` / `@-` / `@-0`: Execute immediately after end of preceding
  instruction
- `@+n`: Execute `n` time-steps after end of preceding instruction
- `@-n`: Execute `n` time-steps before end of preceding instruction
- `@=` / `@=+` / `@=+0` / `@=-` / `@=-0`: Execute immediately at start of
  preceding instruction
- `@=+n`: Execute `n` time-steps after start of preceding instruction
- `@=-n`: Execute `n` time-steps before start of preceding instruction

#### Grouping

Instructions and times may be grouped by specifying the time/instruction and all
group-members in brackets (`[`/`]`). A group's end-time (for the relative time
of the next instruction) is the latest any of its instructions is finished.

For example, `@+ measure { atom0, atom1 }` uses braces to pass a set of targets
to one instruction. The following group uses brackets to run two instructions at
the same time, with the same effect.

```text
@+ measure [
    atom0
    atom1
]
```

Groups may be variable. This is denoted by prepending a `~` to the group start
symbol (`~[`/`]`). Normal groups make all instructions take the same time. A
variable group makes all instructions take their minimum time. The group's
ent-time is not affected by this, only the end-times of its children
instructions.

```text
@<time> [
    <instruction>
    <instruction>
    <...>
    <instruction>
]

@<time> <instruction> [
    <arguments>
    <arguments>
    <...>
    <arguments>
]

// Variable groups

@<time> ~[
    <instruction>
    <instruction>
    <...>
    <instruction>
]

@<time> <instruction> ~[
    <arguments>
    <arguments>
    <...>
    <arguments>
]
```

## Comments

Comments in files are ignored. They can be used to document the code or to
temporarily ignore parts of the instructions.

### Single-Line Comments

Single-line comments start at `//` and go to the end of the line.

```text
// This is a comment
atom (0, 0) atom0 // This is also a comment, but the instruction is executed
// atom (0, 0) atom0 // The instruction is commented out and ignored
```

### Multi-Line Comments

Multi-line comments start at `/*` and go to the next `*/`.

```text
/*

This is a comment

This is still a comment

*/

/*
 * This is also a comment
 */

atom /* This is an inline comment */ (0, 0) atom0
```
