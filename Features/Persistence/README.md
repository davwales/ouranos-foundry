# Persistence

Save slots for any game state. Anything that implements `ISaveable` can be saved: Foundry nodes such as `HealthComponent` and `WorldGenerator`, or your own nodes, resources and plain C# objects. GDScript nodes with `save()` and `load(data)` methods work too. `SaveManager` collects them, writes one file per slot and loads them back.

## Pieces

| Type | Kind | Role |
|------|------|------|
| `ISaveable` | interface (`Core/Types`) | `SaveKey`, `Save()` → `Dictionary<string, Variant>`, `Load(data)`. It lives in Core, so any feature can implement it without referencing this one. |
| `SaveManager` | Node | Saves and loads slots: `Save(slot, metadata?)`, `Load(slot)`, `HasSave`, `DeleteSave`, `GetSlots`, `GetSlotInfo`, `GetSlotHeader`, `GetSlotPath`. Held data: `RestoreOnEnter`, `Restore(saveable)`, `RestoreAll()`, `Capture()`, `Forget(key)`, `ClearData()`. Static `Find(tree)`. |
| `SaveSlotInfo` | record | A slot's header: `Version`, `SavedAt` (UTC) and the `Metadata` passed to `Save`. |

## Usage

1. Add a `SaveManager`: as an autoload (*Project Settings → Globals → Autoload*, pointing at `SaveManager.cs`), or as a node in your main scene.
2. Make things saveable:
   - **Nodes:** add them to the `saveable` group (`SaveManager.SaveGroup`) in the editor's *Node → Groups* tab. `HealthComponent`, `StatBlock`, `DialogueRunner`, `AudioManager` and `WorldGenerator` already implement `ISaveable`.
   - **GDScript nodes:** add them to the group and give them `save()` and `load(data)`; see [GDScript](#gdscript).
   - **Anything else** (a plain C# quest log, a settings resource): call `saveManager.Register(obj)`, and `Unregister` when it goes away.
3. Call `saveManager.Save("slot1")` and `saveManager.Load("slot1")`. Both return false and emit `SaveFailed`/`LoadFailed` on failure; on success they emit `Saved`/`Loaded`.

```csharp
public partial class Inventory : Node, ISaveable
{
    public string SaveKey => "inventory";   // "" on a node means "use my node path"

    public Godot.Collections.Dictionary<string, Variant> Save()
    {
        return new() { ["gold"] = Gold, ["items"] = ItemIds.ToArray() };
    }

    public void Load(Godot.Collections.Dictionary<string, Variant> data)
    {
        Gold = data["gold"].AsInt32();
        ItemIds = [.. data["items"].AsStringArray()];
    }
}
```

### Loading from a menu into another scene

`Load` restores the saveables in the tree at that moment, which in a main menu is none of the game's. Turn on `RestoreOnEnter` and the manager, which keeps the loaded data, restores each `saveable` node as it enters the tree:

```csharp
// Saving, in the game: the header records which scene to come back to.
saves.Save("slot1", new() { ["scene"] = GetTree().CurrentScene.SceneFilePath });

// Loading, in the menu.
var saves = SaveManager.Find(GetTree());
var scene = saves.GetSlotInfo("slot1").Metadata["scene"].AsString();
if (saves.Load("slot1"))
{
    GetTree().ChangeSceneToFile(scene);   // its saveable nodes restore as they enter the tree
}
```

The same goes for every later scene change: nodes of the next level pick up their entries when they appear. Call `ClearData()` before starting a new game, so its nodes don't. The manager must outlive the scenes (an autoload, set up as a scene so `RestoreOnEnter` can be ticked).

### GDScript

A node in the group that isn't an `ISaveable` is saved through its `save()` and `load(data)` methods. It is keyed by its `save_key` property when it has one, else by its node path.

```gdscript
extends Node   # in the "saveable" group

var save_key := "chest_1"
var coins := 0

func save() -> Dictionary:
    return {"coins": coins}

func load(data: Dictionary) -> void:
    coins = data["coins"]
```

`Save`, `Load`, `HasSave`, `DeleteSave`, `GetSlots`, `Capture`, `Forget`, `RestoreAll` and `ClearData` are callable from GDScript. `GetSlotHeader(slot)` is `GetSlotInfo` as a dictionary: `version`, `saved_at` (Unix seconds) and `metadata`, or empty when there is no readable save. `Register`, `Restore` and `Find` are C#-only; from GDScript use the group and `get_tree().get_first_node_in_group("save_manager")`.

## Semantics

- **Keys.** Each saveable's data is stored under its `SaveKey`, which must be unique and stable across runs. A node with an empty `SaveKey` is keyed by its scene-tree path, which is stable for nodes placed in a scene but not for nodes spawned at runtime with generated names; give those an explicit key. When two saveables share a key, the first is saved and an error is pushed for the second.
- **Data.** `Save()` returns Variant-compatible values: numbers, strings, vectors, colours, packed arrays, and arrays and dictionaries of them. Godot objects and resources aren't saved. `Load` gets every value back with its type intact (an `int` stays an `int`, a `Vector2I` stays a `Vector2I`). Throw from `Load` when the data can't be used.
- **Loading.** `Load` restores every saveable that has an entry in the slot and leaves the others alone. When a saveable throws, the others still load; `LoadFailed` then lists each failure as `key: message`. A slot that is missing, corrupt or from a newer version loads nothing.
- **Absent saveables.** The manager keeps the data of the last save or load. An entry whose saveable isn't present (it belongs to another level, or hasn't spawned yet) is carried into the next save rather than dropped. Call `Forget(key)` for one that is gone for good (a destroyed enemy), and `ClearData()` when a new game starts.
- **Restoring later.** With `RestoreOnEnter`, a group node is restored after its own `_Ready`, so start-up values (full health) don't replace the saved ones; a parent's `_Ready` runs later still and sees the restored state. A node that leaves the tree and enters it again is not restored a second time. Without it, call `Restore(saveable)` per saveable or `RestoreAll()` once the scene is in. The held data changes on `Save`, `Load` and `Capture()`: call `Capture()` before leaving a level whose state should be there on the way back (opened chests, a defeated boss), without writing a file.
- **Settings and other separate files.** A manager saves and loads every node in its `SaveGroup`, so a second manager that only changes `SaveDirectory` still writes, and on `Load` rolls back, all game state. For a settings file, clear `SaveGroup` on that manager: it then handles only what you `Register` (e.g. the `AudioManager`). Alternatively give it a group of its own.
- **Atomic writes.** A slot is written to `<slot>.json.tmp`, flushed to disk and renamed over the old file, so a crash mid-save leaves the previous save intact. A failed save writes nothing.
- **Files.** Slots are `SaveDirectory/<slot>.FileExtension` (default `user://saves/<slot>.json`). A slot name must be a valid file name: `Save` and `Load` fail on any other, and `HasSave` and `DeleteSave` push an error and return false.

## File format and versions

```
{ format, version, saved_at, metadata: {…}, data: { <SaveKey>: { … }, … } }
```

- `format` is the layout of the file itself, owned by Foundry. `version` is your game's data version, `SaveManager.Version` (default 1).
- **Migrations:** when you change the shape of saved data, raise `Version` and override `Migrate(data, fromVersion)` in a `SaveManager` subclass. It runs on every save older than `Version`, before anything is loaded; `data` maps each SaveKey to its entry. A save newer than `Version` fails to load.
- **Encoding:** the default is JSON through Godot's `JSON.from_native`, which records each value's type (`"i:42"`, `{"type": "Vector2i", "args": [1, 2]}`). Override `Encode`/`Decode` for another format, such as compressed or encrypted bytes.
- `metadata` holds whatever you pass to `Save(slot, metadata)` (location, play time, …). Read it for a load menu with `GetSlotInfo(slot)`, alongside `SavedAt`.

## Extending

- **Any state:** implement `ISaveable`. Features implement it from Core and never reference this feature.
- **Migrations and formats:** subclass `SaveManager` and override `Migrate`, `Encode` or `Decode`.
- **Foundry features:** `HealthComponent` saves its current health (`Serialize`/`Deserialize`, both virtual), `StatBlock` its base values, `DialogueRunner` its variables and visit counts, `AudioManager` the bus volumes and mutes, and `WorldGenerator` the procedural world blueprint and the tiles changed in its chunks. Each README has the details.
