```toml rwgpu-report
[report]
schema = 1
kind = "limit"
title = "On Windows the JSON writes paths inside a project with backslashes"
need = "A program reads the engine's JSON the same way on every system: a path inside the project names the same file on macOS, Linux and Windows."
engine = "0.1.0"
studio = "0.1.0"
system = "windows-x86_64"
codes = []
fingerprint = "sha256:4d527fb5127dfad4934af65604b8f1d1a0cc8eacfe5234c77c4adc2dfc0eb635"

[repro]
command = "rwgpu test . --json"
expected = "On Windows, `test --json` writes the playtest's path as `tests/smoke.toml`, as it does on macOS and Linux, and so do every diagnostic's `file` and every picture's path."
actual = 'On Windows the paths inside the project come with `\` between their parts: `tests\smoke.toml`, `tests\refs\hamlet.png`.'

[workaround]
used = true
summary = '''The studio turns `\` into `/` in those fields where the system's separator is `\` (its workaround s-0001).'''
```

```toml file=rwgpu.toml
# Project settings. This folder is the project root: every path in the
# project is relative to it. Reference: AGENTS.md, or `rwgpu explain rwgpu.toml`.

[project]
name = "repro"
engine = "0.1"
main_scene = "scenes/main.toml"

[display]
width = 640
height = 480
background = "#1d2330"

[iso]
tile_width = 64
tile_height = 32
z_height = 32

[sim]
tick_rate = 60
seed = 1
```

```toml file=prefabs/crate.toml
doc = "A wooden crate. The player pushes it one cell by walking into it; it holds pressure plates."
block = { color = "#a0703c", height = 0.8 }
pushable = true
```

```toml file=prefabs/door.toml
doc = "A door. Solid while enabled."
block = { color = "#b5523b", height = 1.2 }
solid = true
```

```toml file=prefabs/plate.toml
doc = "A pressure plate: emits `pressed` when an actor steps on it, `released` when it leaves."
tile = { color = "#d9c27a" }
trigger = {}
```

```toml file=prefabs/player.toml
doc = "The player: moves one cell per direction input."
sprite = { shape = "circle", color = "#ffcc33", size = [22, 30] }
mover = { step_frames = 8 }
```

```toml file=prefabs/wall.toml
doc = "A stone wall block. Blocks movement."
block = { color = "#8d939b", height = 1.0 }
solid = true
```

```toml file=scenes/main.toml
# Starter scene: step on the plate to open the door.
#
# Grid: +x runs down-right on screen, +y down-left, z is height.
# The ground is 6x6: cells (0, 0) to (5, 5).

[scene]
name = "Starter"
doc = "Step on the plate to open the door."

[ground]
size = [6, 6]

[[entity]]
name = "player"
prefab = "player"
pos = [1, 1]

# A wall along x = 3, with the door at (3, 4).
[[entity]]
prefab = "wall"
cells = [[3, 0], [3, 1], [3, 2], [3, 3], [3, 5]]

[[entity]]
name = "door"
prefab = "door"
pos = [3, 4]

[[entity]]
name = "plate"
prefab = "plate"
pos = [1, 4]

[[connect]]
from = "plate"
signal = "pressed"
to = "door"
action = "disable"
```

```toml file=tests/smoke.toml
# Playtest: scripted input plus expectations. Run with `rwgpu test`.
# A mover steps once every 8 frames while a direction is held,
# so `for = 24` gives exactly three steps.

[test]
doc = "Step on the plate, walk through the opened door."
scene = "scenes/main.toml"
frames = 120

[[input]]
frame = 10
hold = "down"        # (1, 2) (1, 3) (1, 4) = plate: the door opens
for = 24

[[input]]
frame = 60
hold = "right"       # (2, 4) (3, 4) open door, (4, 4)
for = 24

[[expect]]
entity = "player"
pos = [4, 4]

[[expect]]
entity = "door"
enabled = false

[[expect]]
event = "signal"
signal = "pressed"
```

---

Seen in the studio's CI on Windows, on GitHub's runners, with River Town; the writer of this report did not run the small project on a Windows machine. On macOS this small project passes and its paths have `/`, so the command shows the fault only on Windows.

Written by GameStudio16x 0.1.0. The producer read this exact text before it was sent. It is not signed: the proof of the studio's channel waits for the engine's owner.
