# Plugins to use instead

Foundry doesn't build what an accepted plugin already does. Check here before you propose a crate.

| For | Use | Good to know |
|---|---|---|
| Sound and music | `bevy_kira_audio` | Fades and crossfades. No playlists, and no limit on how often one sound plays at once. Watch `bevy_seedling`, which Bevy may adopt. |
| Dialogue | `bevy_yarnspinner` | Compiles all scripts as one project, so node titles must be unique across files. |
| Walking, jumping | `bevy-tnua`, or `MoveAndSlide` in Avian | Tnua floats a physics body above the ground, so it feels different from a Godot `CharacterBody`. |
| Input and rebinding | `bevy_enhanced_input` | |
| Settings files | The `bevy_settings` feature of Bevy | Bevy publishes it as `bevy-settings`. |
| Game states, screens | `bevy_state`, part of Bevy | Also what the old state machine was for. Use a plain enum component for a creature. |
| Loading | `bevy_asset_loader`, `iyes_progress` | |
| Debug console | `bevy_console` | |
| Inspecting a running game | `bevy-inspector-egui`, Bevy's `DiagnosticsOverlay` | |
| Events between systems | Messages, part of Bevy | |
| Pooling | Nothing: spawn and despawn | |

## Tested together

These compiled together on Bevy 0.20.1 on 2026-12-23: `bevy_kira_audio` 0.27.1,
`bevy_yarnspinner` 0.10.0, `bevy-tnua` 0.33.2 with `bevy-tnua-avian2d` 0.13.2, `avian2d` 0.8.0,
`bevy_enhanced_input` 0.27.2, `bevy_asset_loader` 0.28.1, `iyes_progress` 0.18.0, `bevy_console`
0.19.0, `bevy-inspector-egui` 0.38.0 and `bevy_settings`. Compiled, not played: nobody has judged
how they feel in a game yet. On Linux, `bevy_kira_audio` needs the ALSA headers.

## When one falls behind

These follow Bevy on their own time. If one isn't ready when a game wants to upgrade, the game
waits or uses the plugin's development branch. Foundry's own upgrade waits only for Avian, which
`ouranos_combat` is built on.
