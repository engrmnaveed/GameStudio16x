# Drafts of reports to the engine

Reports the studio would send to [rwgpuengine](https://github.com/engrmnaveed/rwgpuengine) for faults met
while building it, kept here for the owner to read. **Nothing here has been filed.** Whether and when to file
them is the owner's decision.

Each draft is the exact text the report screen would show, written by the studio's own code with
`cargo xtask report-drafts` (it needs `GS16X_RWGPU`): the block a program reads, the files of a small project
made for the report, then words for people. The folder beside each draft holds what the producer said
(`form.json`) and the small project (`project/`). The check of what must never be in a report found nothing
in any of them.

| draft | the roadmap's item | kind | codes | characters | address |
|---|---|---|---|---|---|
| [web-player-tells-nothing.md](web-player-tells-nothing.md) | 1, the web player tells an embedding page nothing | limit | none | 4,128 | 6,794 bytes |
| [unloadable-playtest-has-no-name.md](unloadable-playtest-has-no-name.md) | 3, a playtest that cannot load has no name | limit | E0201, E0202 | 5,327 | 9,011 bytes: over 8,192, so it goes by the clipboard |
| [windows-paths-in-json.md](windows-paths-in-json.md) | 10, paths with `\` in the JSON on Windows | limit | none | 3,910 | 6,536 bytes |

"Address" is the length of the engine's new-issue page with the text filled in, which is how a report is sent
until the engine's channel exists (record [0009](../decisions/0009-reports-to-the-engine.md)).

Three things to know before filing:

- The drafts say `studio = "0.1.0"` and `engine = "0.1.0"`, as built today. Made again after a release, they
  say the versions of then.
- The third was seen in CI on Windows and not run by hand on a Windows machine; its draft says so. On macOS its
  small project passes, so its command shows the fault only on Windows.
- Filed today, each would be an issue with no proof of its channel, handled as any stranger's (handover part
  3, "Until the engine's side exists").
