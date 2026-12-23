# Persistence

Save slots for any game state. Anything that implements `ISaveable` can be saved: Foundry nodes such as `HealthComponent` and `WorldGenerator`, or your own nodes, resources and plain C# objects. GDScript nodes with `save()` and `load(data)` methods work too. `SaveManager` collects them, writes one file per slot and loads them back.

## Pieces

| Type | Kind | Role |
|------|------|------|
| `ISaveable` | interface (`Core/Types`) | `SaveKey`, `Save()` → `Dictionary<string, Variant>`, `Load(data)`. It lives in Core, so any feature can implement it without referencing this one. In `Load`, `data.GetDictionary<TValue>(key)` (`SaveDataExtensions`, in `Core/Utils`) reads a saved sub-dictionary, empty when the key is missing. `node.SetSaveKey(key)` (`SaveableExtensions`, same place) sets the key of a node created in code. |
| `SaveManager` | Node | Saves and loads slots: `Save(slot, metadata?)`, `SaveAsync(slot, metadata?)`, `Load(slot)`, `HasSave`, `DeleteSave`, `GetSlots`, `GetSlotInfo`, `GetSlotHeader`, `GetSlotPath`. Held data: `RestoreOnEnter`, `Restore(saveable)`, `RestoreAll()`, `Capture()`, `Forget(key)`, `ForgetNode(node)`, `ClearData()`. Static `Find(tree)`. |
| `SaveSlotInfo` | record | A slot's header: `Version`, `SavedAt` (UTC), the `Metadata` passed to `Save`, and `IsBackup`. |

## Usage

1. Add a `SaveManager`: as an autoload (*Project Settings → Globals → Autoload*, pointing at `SaveManager.cs`), or as a node in your main scene.
2. Make things saveable:
   - **Nodes:** add them to the `saveable` group (`SaveManager.SaveGroup`) in the editor's *Node → Groups* tab. `HealthComponent`, `StatBlock`, `DialogueRunner`, `AudioManager` and `WorldGenerator` already implement `ISaveable`.
   - **GDScript nodes:** add them to the group and give them `save()` and `load(data)`; see [GDScript](#gdscript).
   - **Anything else** (a plain C# quest log, a settings resource): call `saveManager.Register(obj)`, and `Unregister` when it goes away.
3. Call `saveManager.Save("slot1")` and `saveManager.Load("slot1")`. Both return false and emit `SaveFailed`/`LoadFailed` on failure; on success they emit `Saved`/`Loaded`.
4. For autosaves and large saves, call `SaveAsync` instead, so the game doesn't hitch; see [Saving in the background](#saving-in-the-background).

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

### Spawned nodes

A save holds the state of nodes, not the nodes themselves, and finds each by its path. An enemy spawned where another one died has the same path, so it would load the dead one's state. Name each one uniquely before `AddChild`, which covers every saveable under it, and forget it when it dies:

```csharp
// Spawning. The spawner is an ISaveable that saves _nextId and the names of the living.
var enemy = EnemyScene.Instantiate();
enemy.Name = $"Enemy{_nextId++}";
AddChild(enemy);

// Dying.
SaveManager.Find(GetTree())?.ForgetNode(enemy);
enemy.QueueFree();
```

In its `Load`, the spawner takes out the enemies that are there (`RemoveChild`, then `QueueFree`, so that their names are free at once) and spawns the saved names again; with `RestoreOnEnter` each picks up its state as it enters the tree. The manager warns when it saves a node by a name Godot generated (`@Node2D@12`), which the next run may give to another node.

A node whose path changes, such as a companion who follows the player between levels, needs a key instead. Set it before `AddChild`: `companion.GetNode<HealthComponent>("Health").SetSaveKey("companion/health")`.

### Saving in the background

`Save` reads every saveable, encodes the file and flushes it to disk before it returns, which costs a frame or more once a save is large. `SaveAsync` reads the saveables straight away, on the main thread, and does the encoding and writing on a worker thread:

```csharp
_ = saves.SaveAsync("autosave", metadata);    // fire and forget; Saved or SaveFailed follows

if (await saves.SaveAsync("slot1"))           // or wait for it, e.g. before quitting to the menu
{
    GetTree().ChangeSceneToFile(MenuScene);
}
```

- The save holds the state of the moment `SaveAsync` was called. Changes made while it is being written go into the next save.
- `Saved`/`SaveFailed` are emitted on the main thread, and saves reach the disk in the order they were asked for. `Load`, `Save`, `DeleteSave`, the slot queries (`HasSave`, `GetSlots`, `GetSlotInfo`) and the manager leaving the tree (quitting included) wait for a save in flight, so nothing reads a half-written slot or loses the last autosave.
- An `Encode` override runs on the worker thread during `SaveAsync`, so it must not touch the scene tree.

### Load menus

`GetSlots()` lists the slots and `GetSlotInfo(slot)` gives each one's `SavedAt`, `Version` and `Metadata`. Only the file's first line is read, so a menu of many large saves opens without parsing any of them. Put what the menu shows (location, play time, level) in the metadata.

`info.IsBackup` is true when the slot's header can't be read and the info describes its backup, which is what `Load` will load; a menu can say so. Only the header is checked: a file damaged further down is found, and replaced by its backup, when it is loaded.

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

`Save`, `Load`, `HasSave`, `DeleteSave`, `GetSlots`, `Capture`, `Forget`, `ForgetNode`, `RestoreAll` and `ClearData` are callable from GDScript. `GetSlotHeader(slot)` is `GetSlotInfo` as a dictionary: `version`, `saved_at` (Unix seconds), `metadata` and `backup`, or empty when there is no readable save. `SaveAsync`, `Register`, `Restore` and `Find` are C#-only; from GDScript use the group and `get_tree().get_first_node_in_group("save_manager")`.

## Semantics

- **Keys.** Each saveable's data is stored under its `SaveKey`, which must be unique and stable across runs. A node with an empty `SaveKey` is keyed by its scene-tree path, which is stable for nodes placed in a scene; see [Spawned nodes](#spawned-nodes) for the others. When two saveables share a key, the first is saved and an error is pushed for the second.
- **Data.** `Save()` returns Variant-compatible values: numbers, strings, vectors, colours, packed arrays, and arrays and dictionaries of them. Godot objects and resources aren't saved. `Load` gets every value back with its type intact (an `int` stays an `int`, a `Vector2I` stays a `Vector2I`). The manager copies what `Save()` returns and what it passes to `Load`, so a saveable may return and keep its own arrays and dictionaries. Throw from `Load` when the data can't be used.
- **Loading.** `Load` restores every saveable that has an entry in the slot and leaves the others alone. When a saveable throws, the others still load; `LoadFailed` then lists each failure as `key: message`. A slot that is missing, from a newer version, or corrupt with no usable backup loads nothing.
- **Absent saveables.** The manager keeps the data of the last save or load. A save updates it once every saveable has been read, even if writing the file then fails. An entry whose saveable isn't present (it belongs to another level, or hasn't spawned yet) is carried into the next save rather than dropped. Call `ForgetNode(node)` or `Forget(key)` for one that is gone for good (a destroyed enemy), and `ClearData()` when a new game starts.
- **Restoring later.** With `RestoreOnEnter`, a group node is restored after its own `_Ready`, so start-up values (full health) don't replace the saved ones; a parent's `_Ready` runs later still and sees the restored state. A node that leaves the tree and enters it again is not restored a second time. Without it, call `Restore(saveable)` per saveable or `RestoreAll()` once the scene is in. The held data changes on `Save`, `Load` and `Capture()`: call `Capture()` before leaving a level whose state should be there on the way back (opened chests, a defeated boss), without writing a file.
- **Settings and other separate files.** A manager saves and loads every node in its `SaveGroup`, so a second manager that only changes `SaveDirectory` still writes, and on `Load` rolls back, all game state. For a settings file, clear `SaveGroup` on that manager: it then handles only what you `Register` (e.g. the `AudioManager`). Alternatively give it a group of its own.
- **Atomic writes.** A slot is written to `<slot>.json.tmp`, flushed to disk and swapped in for the old file, so a crash mid-save leaves the previous save intact. A failed save writes nothing.
- **Backups.** With `KeepBackup` (on by default), the save a slot held before is kept as `<slot>.json.bak`. When the slot's file can't be read (a damaged disk, a bad sync), `Load` loads the backup instead, with a warning, and `GetSlotInfo` reports it with `IsBackup`. `DeleteSave` removes both. Backups aren't slots: `GetSlots` doesn't list them.
- **Files.** Slots are `SaveDirectory/<slot>.FileExtension` (default `user://saves/<slot>.json`). A slot name must be a valid file name: `Save` and `Load` fail on any other, and `HasSave` and `DeleteSave` push an error and return false.

## File format and versions

```
{ format, version, saved_at, metadata: {…} }                                    ← header line
{ format, version, saved_at, metadata: {…}, data: { <SaveKey>: { … }, … } }   ← body
```

- The **header line** is plain JSON, always, and is all `GetSlotInfo` reads. The **body** is what `Encode` returns and what `Load` reads; it repeats the header fields, so it stands on its own. Saves from before the header line (format 1: the body alone) still load.

- `format` is the layout of the file itself, owned by Foundry. `version` is your game's data version, `SaveManager.Version` (default 1).
- **Migrations:** when you change the shape of saved data, raise `Version` and override `Migrate(data, fromVersion)` in a `SaveManager` subclass. It runs on every save older than `Version`, before anything is loaded; `data` maps each SaveKey to its entry. A save newer than `Version` fails to load.
- **Encoding:** the default is JSON through Godot's `JSON.from_native`, which records each value's type (`"i:42"`, `{"type": "Vector2i", "args": [1, 2]}`). Override `Encode`/`Decode` for another format, such as compressed or encrypted bytes. They cover the body only: the header line, with your metadata, stays readable.
- `metadata` holds whatever you pass to `Save(slot, metadata)` (location, play time, …). Read it for a load menu with `GetSlotInfo(slot)`, alongside `SavedAt`.

## Extending

- **Any state:** implement `ISaveable`. Features implement it from Core and never reference this feature.
- **Migrations and formats:** subclass `SaveManager` and override `Migrate`, `Encode` or `Decode`.
- **Foundry features:** `HealthComponent` saves its current health (`Serialize`/`Deserialize`, both virtual), `StatBlock` its base values, `DialogueRunner` its variables and visit counts, `AudioManager` the bus volumes and mutes, and `WorldGenerator` the procedural world blueprint and the tiles changed in its chunks. Each README has the details.
