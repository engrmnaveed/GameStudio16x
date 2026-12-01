# Common questions

## Is there a download?

Yes, a pre-release: 0.2.0-beta.1, on the [Releases page](https://github.com/engrmnaveed/GameStudio16x/releases),
for macOS, Windows and Linux, with the engine beside it. Its downloads are not signed, and it says how to open
them. You can also [build the app from source](quick-start.md).

## Which systems does it run on?

macOS passes the studio's acceptance test. Windows and Linux have not run it yet.

## Do I need a coding agent?

No. The studio shows you the game, its problems, its playtests and its world without one. With Claude Code
or Codex installed and signed in, the Agent area can start it in your project. If an agent changes the
files, whatever tool it runs in, the studio notices and checks again.

## Does the studio change my files?

Only one of its own: `.gamestudio16x/project.toml` in the project. See
[what the studio writes](how-it-works.md#what-the-studio-writes-and-where).

## It says no engine is set up

The engine is a separate program. Get it from the release page (Home's **Open the release page**), or build
it as the [quick start](quick-start.md) says. Then, on Home, click **Choose the engine's program…** and pick
its `rwgpu` program. If you set the
`GS16X_RWGPU` environment variable, it wins over that choice; the studio says so if it names no program.

## It says the engine answered in another layout

For example: "The engine answered in layout 3; this studio reads layout 2 only." The engine is newer or
older than the studio knows. Use a version that writes layout 2; the studio is tested with `a9a9524`.

## It says a folder is not a project

A project of rwgpuengine is a folder with an `rwgpu.toml` file. Open that folder, not one above or below it.

## Live view says it is drawn by the CPU renderer

Your window has no WebGPU the game can use. The game still runs, with the same picture and state, only
slower.

## I clicked a house in World and got something else

The picture knows things as rectangles, so a click can miss where they overlap. Pick it from the list under
**Entities** instead.

## A playtest fails but the change is right

The studio does not accept new pictures. [Update the reference with the
engine](does-it-still-work.md#if-the-change-is-what-you-wanted) once you have looked at the difference.

## What is under "Later" in the list of areas?

Areas planned for later versions, such as Timeline. Their place is kept, so that nothing moves when they
arrive. See [what comes next](how-it-works.md#what-comes-next).

## Can I use another engine?

Not today. rwgpuengine is the only way to build the studio knows.

## How do I report a problem?

Open an [issue](https://github.com/engrmnaveed/GameStudio16x/issues) with the exact action, the screen,
your operating system, what you expected, and the studio's and engine's versions. **About**, on Home and at
the foot of the list of areas, shows the studio's version and the commit it was built from: name both.
Use a small made-up project, and take your paths and names out of anything you share. For a security
problem, follow [SECURITY.md](../../SECURITY.md) instead.

---

[Guide](README.md)
