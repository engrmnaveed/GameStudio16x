# Changelog

## Unreleased

Work toward 0.1, "see and run": open a project, see its problems, play it, run its playtests with picture
differences, and look at the world at a frame. The plan and its progress are in
[docs/roadmap.md](docs/roadmap.md).

Built so far. The screens were built against answers recorded from the engine; the desktop app connects
them to a real project and passes 0.1's acceptance test on macOS. Windows and Linux have not run it yet.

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

- The studio finds the engine (the `GS16X_RWGPU` variable, then Settings, then `PATH`), runs its commands
  and reads their JSON, layout 2 only; another layout is refused with one line that names both.
- An open project answers the screens: its summary, problems, playtests with their pictures, the world at a
  moment, a picture of a moment, an explanation, the live view, a file to read and the bytes of a picture.
  Every path a screen sends must stay inside the project.
- Problems update by themselves: a changed file is checked again and told to the screens in about 75 ms.
- Home's list of projects and the settings live in the app's config folder. Inside a project the studio
  writes only `.gamestudio16x/project.toml`.
- `cargo xtask accept` runs 0.1's acceptance test on the built app with a copy of River Town: it opens,
  plays, shows the engine's state hashes, shows a mistake in Problems within a second and clears it, shows
  the pictures of a failed playtest, and writes nothing into the project's own files. It needs the app as
  it ships, with its screens inside the program; a development build refuses the run with one line that
  says how to build it.
- `cargo xtask fixtures` makes the recorded answers in `fixtures/ipc/` again from the real engine;
  `--check` fails when one differs.
- A [user guide](docs/guide/README.md) with pictures and short clips of the screens, also built as one
  offline HTML page and a PDF (`cargo xtask guide build`). Its pictures are made by a script
  (`cargo xtask guide pictures`), and the gate fails when they are older than the screens.
- **Engine** and reports to the engine: the engine a project runs on, a newer version and what it fixes in
  this project, the project's workarounds with the reports behind them, and a report screen that shows the
  exact text of a report with Send and Cancel. Send opens the engine's new-issue page in the browser with
  that text filled in; nothing leaves before it, and a text that holds a path of this computer, a user name,
  the game's name, lines of the game's files, a key or an e-mail address cannot be sent. Moving a project to
  a newer engine runs every playtest with both engines and puts everything back if a step fails. The
  engine has no releases yet, so the studio asks for none. `cargo xtask dry-run` runs the whole loop
  against made-up engines and a local stand-in.

### Changed

- On Windows, a path inside a project that the engine prints with `\` is read with `/`, so the pictures of
  a playtest open there too.
- A playtest says whether it could be loaded (`loaded`); one that could not has no state hash.
