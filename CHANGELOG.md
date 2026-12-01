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

### Added

- **Agent** (0.2): start Claude Code or Codex in the project, by its own command line and with the
  studio's bridge as its one tool server; send requests that carry what you are looking at; see what it
  said, ran and changed in plain words; allow or refuse each request for permission with a button that
  shows the exact action; stop and resume. The studio never signs in for you and never sees an agent's
  credentials. Proven against a made-up agent; not yet run against the real ones.

- The studio finds the engine (the `GS16X_RWGPU` variable, then Settings, then `PATH`), runs its commands
  and reads their JSON, layout 2 only; another layout is refused with one line that names both.
- An open project answers the screens: its summary, problems, playtests with their pictures, the world at a
  moment, a picture of a moment, an explanation, the live view, a file to read and the bytes of a picture.
  Every path a screen sends must stay inside the project.
- Problems update by themselves: a changed file is checked again and told to the screens in about 75 ms.
- Home's list of projects and the settings live in the app's config folder. Inside a project the studio
  writes only `.gamestudio16x/project.toml`.
- `cargo xtask fixtures` makes the recorded answers in `fixtures/ipc/` again from the real engine;
  `--check` fails when one differs.

### Changed

- A playtest says whether it could be loaded (`loaded`); one that could not has no state hash.
