# Architecture decisions

Why things are built the way they are, in short [MADR](https://adr.github.io/madr/) form. Add one
when a choice was hard to make or would be hard to undo. A superseded record stays, and links to
its replacement.

| ADR | Decision |
|---|---|
| [0001](0001-three-kinds-of-crate.md) | Crates are plain Rust with an optional `bevy` feature |
| [0002](0002-return-what-happened.md) | A change returns what happened, and Bevy announces it as one message |
| [0003](0003-distribution.md) | A branch per Bevy version, and SemVer per crate |
| [0004](0004-demos-in-their-own-crate.md) | Demos live in one unpublished crate |
| [0005](0005-worldgen-is-a-plan-and-a-stream.md) | World generation is a plan and a stream of chunks |
