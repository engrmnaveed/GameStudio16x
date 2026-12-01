# rwgpuengine {engine_version}, for GameStudio16x {studio_version} ({system})

This is [rwgpuengine](https://github.com/engrmnaveed/rwgpuengine), the engine GameStudio16x runs, checks
and draws games with.

- Built from commit `{commit}` with `cargo xtask dist`, by the release workflow of GameStudio16x.
- It is **not a release by the engine's project**. The engine has none yet.
- It is not signed. Its licence is in `LICENSE`.

## Use it with the studio

Keep this folder together: the program looks for its web player beside itself. On the studio's **Home**,
click **Choose the engine's program…** and pick `rwgpu` (`rwgpu.exe` on Windows) in this folder.

On macOS, a browser's download mark passes to what is unpacked from it, and macOS then blocks the program.
Take the mark off this folder first, in Terminal: `xattr -dr com.apple.quarantine` followed by the folder.
