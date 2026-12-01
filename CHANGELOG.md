# Changelog

## Unreleased

Work toward 0.1, "see and run": open a project, see its problems, play it, run its playtests with picture
differences, and look at the world at a frame. The plan and its progress are in
[docs/roadmap.md](docs/roadmap.md).

Built so far, against answers recorded from the engine; the desktop app that connects them to a real
project is not finished:

- **Home**: the projects opened before, open a folder, start a new project, and the engine found for each
  way to build.
- **Problems**: every problem with its file, line, the engine's hint and what its code means, and the
  place in the file with the line marked. It follows the files as they change.
- **Playtests**: each playtest passed or failed with its state hash, and for a picture that differs the
  reference, what the game draws now and the difference, side by side.
- **World**: one moment of a run: a picture to click, everything that exists with its properties, and the
  log of what happened and what was refused, with the engine's reasons.
- **Live view**: the game, playable, in the window; play live or replay a playtest.
