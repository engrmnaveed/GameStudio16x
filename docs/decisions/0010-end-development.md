# 0010. End development with the engine project

**Accepted by the owner on 2026-12-27** · [Product decision](../../PRD.md)

## Question

What would the studio have to know about a game written directly in Rust? We checked which
projects it recognizes and repeated the workflow the beta was built to support.

## Project recognition

The [registry](../../crates/ways/src/lib.rs) contains one adapter. Its
[project check](../../crates/ways/src/rwgpuengine/mod.rs) looks for a file named `rwgpu.toml`.
The table uses the studio at [d9ac5ab](https://github.com/engrmnaveed/GameStudio16x/tree/d9ac5abce2549d706a3f09f985c3405dcadb6181)
and the [final engine tree](https://github.com/engrmnaveed/rwgpuengine/tree/101a0432b15247531d247c189dc66f275406a975).

| Folders passed to `ways::of` | Recognized |
| --- | ---: |
| All 12 top-level example projects in `examples/` | 12 |
| The standalone Cargo package in `docs/experiments/direct-rust/` | 0 of 1 |

To repeat the check in a scratch checkout, save this program as `crates/ways/examples/detect.rs`.
Run `cargo run --locked -p ways --example detect -- ../rwgpuengine/examples/*/ ../rwgpuengine/docs/experiments/direct-rust`
with the engine checkout alongside the studio.

```rust
fn main() {
    for folder in std::env::args_os().skip(1) {
        let path = std::path::Path::new(&folder);
        println!("{} {}", path.file_name().unwrap().to_string_lossy(), ways::of(path).is_some());
    }
}
```

Recognition only selects an adapter. It says nothing about whether a later engine example can
run on the older engine pinned by Studio. The standalone package contains the
[fixed board and graphics experiments](https://github.com/engrmnaveed/rwgpuengine/blob/101a0432b15247531d247c189dc66f275406a975/docs/experiments/2026-12-27-direct-rust.md).
This single case demonstrates the file requirement. It cannot predict how other games perform.

Recognizing `Cargo.toml` would tell us how to find a package. It would not tell us which input to
replay, how to inspect a frame or which pictures to compare. The existing adapter implements all
17 methods of [`Way`](../../crates/studio_core/src/way.rs), including four with defaults.
Its seven Rust files contain 3,106 lines including comments, tests and blank lines
(`wc -l crates/ways/src/rwgpuengine/*.rs`). These counts describe the current integration.
They do not estimate how many lines or hours another one would take.

## Repeating the macOS acceptance run

On 2026-12-27 we built the release configuration from the Studio revision above on an
Apple M5 Pro running macOS 27.2.1. We used the original pinned engine
[`a9a9524`](https://github.com/engrmnaveed/rwgpuengine/tree/a9a9524a2036fa38e0f2bc6fb99a6bca3363e30b)
and the studio's copy of River Town. Follow the [engine setup](../../CONTRIBUTING.md#the-engine-for-development)
and [acceptance instructions](../../CONTRIBUTING.md#the-acceptance-run), then repeat
`cargo xtask accept` five times on the same build. These are the elapsed times from the
runner's final JSON line, in order, including the first launch.

| Run | First window (ms) | Mistake shown (ms) | Fix shown (ms) | Checks passed |
| --- | ---: | ---: | ---: | ---: |
| 1 | 959 | 75 | 66 | 27 |
| 2 | 331 | 73 | 73 | 27 |
| 3 | 355 | 76 | 74 | 27 |
| 4 | 355 | 70 | 74 | 27 |
| 5 | 334 | 76 | 74 | 27 |
| Median | 355 | 75 | 74 | 27 |

All seven playtests passed at the start. Repainting a building caused four failures. The studio
showed the expected picture, the new one and the difference. Restoring the color cleared all four.
A simulated agent made two changes. Reject restored the first byte for byte, and Accept kept the second.

After GitHub flagged the project's Serde versions, we updated the lockfile and rebuilt. One
separate smoke test of that build passed all 27 checks with a first window at 711 ms, the mistake
at 260 ms and the fix at 77 ms. It is excluded from the medians above because the build changed.

These five runs were a reproduction check. The original [release measurements](../roadmap.md#progress)
used ten launches for the startup budget. The page policy still rejected three inline styles on
selection controls in each run. Windows and Linux builds had no corresponding acceptance run.
The simulated agent did not establish live Claude Code or Codex compatibility.

## Decision

We could maintain the beta for existing engine projects, build a second adapter or preserve the
prototype and test future games directly. The owner chose the third option. The studio provided
fast feedback for the engine's own projects. Its only engine is now discontinued, and the next
experiments would first need a new agreement between each game and the studio about how to
expose the evidence above. We prefer to build those tests in the games that need them.

The engine's timing comparison measured game logic on one machine. Neither study measured
agent productivity. The [beta](https://github.com/engrmnaveed/GameStudio16x/releases/tag/v0.2.0-beta.1)
and its original tag remain available for reproduction.
