# Raw answers of the engine

What `rwgpu … --json` printed for River Town (engine 0.1.0), kept so that the boundary's reading of the
engine's JSON is tested without an engine. Recorded in a temporary copy of `fixtures/projects/river_town`,
in the same three situations as `fixtures/README.md` (clean, mistake, repaint), plus:

| file | how it was made |
|---|---|
| `test.missing.json` | `test --filter hamlet` with `tests/refs/hamlet.png` removed |
| `shot.charter.json` | `shot --input tests/charter.toml`: a frame with entities off the picture |
| `check.not-a-project.json` | `check` of an empty folder |
| `explain.unknown.json` | `explain nonsense_xyz`, which exits with 2 |
| `new.json` | `new newp --name "My Game"` |
| `version.format3.json` | `version.json` with `format` changed to 3 by hand: a layout the studio does not know |
| `check.truncated.json` | the first half of `check.mistake.json`: an answer cut off |
