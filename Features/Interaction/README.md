# Interaction

"Walk up to it or look at it, see a prompt, press a key" for 2D and 3D: doors, chests, levers, pickups, NPCs. An interactor on the player focuses the best interactable in reach and uses it. An interactable only reports that it was used, so what that means stays in your game:

```csharp
door.Interacted += interactor => Open();
```

## Pieces

| Type | Kind | Role |
|------|------|------|
| `Interactable2D` / `Interactable3D` | Area2D / Area3D | Can be focused and used: `Prompt`, `Enabled`, `FocusPriority`, `HoldDuration`; `SetEnabled`, `SetPrompt`, virtual `CanInteract` and `Interact`. Signals `Interacted`, `FocusEntered`, `FocusExited`, each with the interactor. |
| `Interactor2D` / `Interactor3D` | Area2D / Area3D | Focuses one of the interactables its area overlaps (3D: or the one its `Ray` hits) and uses it on `InteractAction`: `Focused`, `HoldProgress`, `BeginInteract`, `CancelInteract`, `Interact`. Signals `FocusChanged`, `HoldProgressChanged`, `Interacted`. |
| `InteractionPrompt` | Control | Shows the focus's prompt and the action's binding ("[E] Open") and a bar for hold progress. Hidden without a focus. |
| `IInteractable` / `IInteractor` | interface | What the interactors and the prompt work against. |
| `InteractionTracker` | class | The focus and hold logic behind both interactors. |

## Usage

1. Give anything usable an `Interactable2D`/`3D` with a collision shape, set its `Prompt`, and connect `Interacted`.
2. Give the player an `Interactor2D`/`3D` with a collision shape the size of their reach. `InteractAction` defaults to `ui_accept` (Enter/Space); set it to your own Input Map action.
3. Add an `InteractionPrompt` to the HUD and set its `Target` to the interactor. For a player that spawns later, call `prompt.MonitorInteractor(interactor)`.

Both areas use the default collision layer and mask. To keep interactions off the physics layers of the rest of the game, put the interactables on a layer of their own and set the interactor's mask to it.

**First person.** Add a `RayCast3D` under the camera, as long as the player's reach, and set it as the `Interactor3D`'s `Ray`. The focus is then whatever interactable the ray hits, and walls block it. The interactor's own area isn't used, so it needs no shape (ignore the editor's warning).

**Hold to use.** Set `HoldDuration` on the interactable. The action must then be held that long; releasing it or losing the focus abandons the hold. `HoldProgress` goes from 0 to 1.

**Conditions.** Disable an interactable that is used up (`chest.SetEnabled(false)`), or override `CanInteract` when it depends on who asks:

```csharp
public partial class LockedDoor : Interactable2D
{
    public override bool CanInteract(Node interactor)
    {
        return interactor.Owner is Player player && player.HasKey(KeyId);
    }
}
```

**Who interacted.** Signals carry the interactor node; its `Owner` is the root of the scene it was placed in, usually the character.

**World-space prompts and highlights.** Show a label or an outline from the interactable's `FocusEntered` and hide it on `FocusExited`.

**AI and custom input.** Clear `InteractAction` and call `BeginInteract()`/`CancelInteract()` for press and release, or `Interact()` to use the focus at once, skipping any hold.

## Semantics

- **Focus.** Each physics frame the interactor focuses, among its candidates that are `Enabled` and pass `CanInteract`, the one with the highest `FocusPriority`, then the nearest (by area origin). An interactor focuses one interactable at a time; an interactable can be focused by several interactors.
- **Input.** The action is read in `_UnhandledInput`, so UI that handles the key first wins, and a press that starts an interaction is marked handled. A press without a focus is left for the rest of the game.
- **Holds** advance in physics time and complete once per press: keeping the action held doesn't use the interactable again.
- **Prompt changes.** The prompt reads the focus every frame, so `SetPrompt("Close")` after a door opens shows at once.
- **Binding text.** The first event bound to the action: the key's name in the player's keyboard layout, or Godot's description of a mouse or joypad button.

## Extending

- **Rules:** override `CanInteract`, or `Interact` to change what using it does or reports.
- **Your own interactable:** implement `IInteractable` on any `Area2D`/`Area3D`; interactors find it like the built-in ones.
- **Prompt look:** set `Label` and `HoldBar` to your own nodes, and override `InteractionPrompt.FormatPrompt(binding, prompt)` for other wording or button glyphs. The default translates the prompt with `Tr`.
