# Quick start

Install the studio or build it, give it an engine and open a game. About two minutes of reading. The first
builds take longer.

## From a release

Releases are on the [Releases page](https://github.com/engrmnaveed/GameStudio16x/releases); the first,
0.2.0-beta.1, is a pre-release. Their downloads are not signed yet,
so your system warns you the first time; each release says how to open them on macOS, Windows and Linux,
and where to get its engine. Install the studio and unpack the engine as it says, then go on at
step 4, **Give it the engine**.

On a Mac you can also install the studio with Homebrew:

```bash
brew tap engrmnaveed/tap
brew trust engrmnaveed/tap
brew install --cask engrmnaveed/tap/gamestudio16x
```

The first two commands are needed once: Homebrew 6 and later load casks only from taps you trust. What
Homebrew downloads carries the download mark, so macOS blocks the first launch: open the app, click **Done**
(not **Move to Trash**), then in **System Settings → Privacy & Security** click **Open Anyway**. The
release's own install command avoids this step. The engine is still a separate download on the release's
page.

To work on the studio, or on a system a release does not cover, build both from source with steps 1 to 3.

## 1. What you need

- [git](https://git-scm.com/).
- Rust, through [rustup](https://rustup.rs/). Each repository names the version it needs, and rustup
  installs it the first time you build.
- [Node.js](https://nodejs.org/) 22 or later.
- The tools your system needs to build desktop apps:
  [Tauri's prerequisites](https://v2.tauri.app/start/prerequisites/).

macOS is the system that has passed the studio's acceptance test. Windows and Linux have not run it yet.

## 2. Get an engine

The engine is the program that runs, checks and draws a game. The studio's first is
[rwgpuengine](https://github.com/engrmnaveed/rwgpuengine). The studio is tested with version 0.1.0 at
commit `a9a9524`.

```bash
git clone https://github.com/engrmnaveed/rwgpuengine
```

```bash
cd rwgpuengine
git checkout a9a9524
cargo xtask dist
```

The program is now `target/release/rwgpu` in that folder (`rwgpu.exe` on Windows). Note where it is.

## 3. Build the studio

In a folder of your choice, outside the engine's:

```bash
git clone https://github.com/engrmnaveed/GameStudio16x
```

```bash
cd GameStudio16x
npm ci --prefix app/ui
npm ci --prefix app
```

```bash
cd app
npm run tauri build
```

The built app is under `target/release/bundle/` in the `GameStudio16x` folder. On macOS it is
`macos/GameStudio16x.app`, with a disk image in `dmg/`. On Windows and Linux, installers and packages are in
folders beside it. The app is not signed.

## 4. Give it the engine

Start the app. The first time, Home says what it needs before you start: the engine. It is a separate program,
which the studio does not include.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="images/home.png">
  <img src="images/home-light.png" alt="Home: your projects, river-town (opened last), tiny-town, and old-maze, whose folder is gone, with the buttons Open a project folder and New project. Beside them, what you can do in each area, and the engine, rwgpuengine 0.1.0, ready, with a Change button.">
</picture>

*Home once the engine is chosen, on recorded answers: the projects in the list are made up.*

Click **Choose the engine's program…** and pick the `rwgpu` program you built. Home then shows the engine
under **Engine** with its version, `0.1.0`, and where it was chosen, and the projects you open come first.

The studio looks for the engine in this order: the `GS16X_RWGPU` environment variable, then the program you
chose, then `rwgpu` on your `PATH`.

## 5. Open a game

Copy the engine's example `examples/river_town` to a folder of your own. Then click **Open a project
folder…** and pick the copy. A project is a folder that has an `rwgpu.toml` file.

To start a new game instead, click **New project…**, type a name and choose where to create it. The engine
makes the new folder from its starter game.

The project opens on **Live view**, with the game running. The studio checks it for problems and runs its
playtests at once. The line at the foot says how many pass, for example `7 playtests pass` for River Town,
and whether there are problems.

---

Next: [See the game run](see-the-game-run.md) · [Guide](README.md)
