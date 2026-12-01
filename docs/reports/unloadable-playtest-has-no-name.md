```toml rwgpu-report
[report]
schema = 1
kind = "limit"
title = "A playtest that cannot load has no name and no reason of its own"
need = "When a playtest cannot load, the studio shows which playtest it is and why, beside that playtest."
engine = "0.1.0"
studio = "0.1.0"
system = "macos-aarch64"
codes = ["E0201", "E0202"]
fingerprint = "sha256:ad3be2e06752e83071acc34e1617c2a31ad8c56ed96edafc8a0699eb5c226e86"

[repro]
command = "rwgpu test . --json"
expected = "The entry of `tests/broken.toml` has its `name`, and the reasons it could not load (E0201 and E0202 in `scenes/broken.toml`) are tied to it, in the entry or by a field of each diagnostic."
actual = "The entry of `tests/broken.toml` has only `path`, `ok` and `loaded`. E0201 and E0202 come once, at the top of the answer, with the scene's file, and nothing says they are the reasons of this playtest; with several playtests on several broken scenes, whose reason is whose cannot be told."

[workaround]
used = true
summary = "The studio names a playtest that did not load by its file's stem, and shows the answer's own diagnostics under no playtest."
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

```toml file=scenes/broken.toml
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
prefab = "dor"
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

```toml file=tests/broken.toml
# Playtest: scripted input plus expectations. Run with `rwgpu test`.
# A mover steps once every 8 frames while a direction is held,
# so `for = 24` gives exactly three steps.

[test]
doc = "The same walk, on a scene with a mistake: it cannot load."
scene = "scenes/broken.toml"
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

Met while building version 0.1 of the studio. The small project is the starter project with one more scene, a copy of the main one whose door is written `dor`, and one more playtest on it.

Written by GameStudio16x 0.1.0. The producer read this exact text before it was sent. It is not signed: the proof of the studio's channel waits for the engine's owner.
