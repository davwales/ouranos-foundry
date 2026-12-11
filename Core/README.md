# Core

Shared, feature-agnostic building blocks. Features may depend on Core; Core never depends on a feature.

## Randomness

| Type | Kind | Role |
|------|------|------|
| `SeededRng` | C# class | Deterministic, unbiased stream keyed by a seed and a salt. `Next`, `NextInclusive`, `NextBool`, `NextFloat`, `NextElement`, `Shuffle`; `Derive()` for independent sub-streams and `ForCoords` for coordinate-keyed streams. |
| `WeightedRandom` | Static utility | `Pick` / `PickIndex` by weight, one draw per pick. Zero, negative, NaN and infinite weights count as zero. |
| `FoundryRandom` | Resource | Seed + salt authored in the inspector, with a `RandomNumberGenerator`-shaped API (`Randf`, `RandiRange`, `RandWeighted`, `Shuffle`, `Reset`) callable from GDScript. C# reaches the stream through `.Rng`. |

- Use a named salt per consumer so streams that share a seed stay independent.
- `FoundryRandom` is stateful: one shared `.tres` is one shared sequence. Enable `resource_local_to_scene` or duplicate it for independent streams.

## Update mode

`UpdateMode` is the enum time-driven nodes export to pick what advances their timers: `Process` (default) or `Physics` delta, or `Manual`, where only calls to the node's `Advance(amount)` do. `Manual` suits turn-based games: `Advance(1)` once per turn makes durations count turns. `StatusEffectComponent`, `AbilityComponent` and `Cooldown` use it.

## State machine

A generic state machine for movement profiles, AI, menus, game flow and so on. It comes as scene nodes, plus a pure C# variant for code that doesn't live in the scene tree.

### Pieces

| Type | Kind | Role |
|------|------|------|
| `StateMachine` | Node | Runs one `State` child at a time. Forwards `_Process`, `_PhysicsProcess` and `_UnhandledInput` to the current state. Emits `StateChanged(from, to)`. |
| `State` | Node | One state; its node name is the state name. Lifecycle: `Enter`, `Exit`, `Process`, `PhysicsProcess`, `HandleInput`. Emits `Entered`, `Exited` and `TransitionRequested`. |
| `StateDebugLabel` / `StateDebugLabel3D` | Label / Label3D | Shows the monitored machine's current state (`Prefix` + name). The `state_labels` debug command hides or shows them all. Hidden in release builds unless `EnabledInRelease` is set. |
| `StateMachine<TState>` | C# class | Engine-free machine keyed by any value, usually an enum. |

### Usage

```
Player (CharacterBody2D)
└─ StateMachine          InitialState = Idle (defaults to the first State child)
   ├─ Idle   (State)
   ├─ Move   (State)
   └─ Dash   (State)
```

```csharp
public partial class MoveState : State
{
    public override void PhysicsProcess(double delta)
    {
        if (Input.GetVector("ui_left", "ui_right", "ui_up", "ui_down") == Vector2.Zero)
        {
            RequestTransition("Idle");
        }
    }
}
```

- States change state with `RequestTransition(name)`, which emits a signal the machine listens to, so a state never calls its parent. Owners call `machine.TransitionTo(name)`.
- `TransitionTo` returns `false` and changes nothing if the state is unknown (it also pushes an error) or already current.
- The order is `from.Exit(to)` → `CurrentState = to` → `to.Enter(from)` → `StateChanged(from, to)`. For the initial state, `from` is empty.
- A transition requested during `Exit`, `Enter` or a `StateChanged` handler is queued and runs after the current one completes, so transitions never nest. More than 32 chained transitions push an error and drop the rest.
- From GDScript, connect to a state's `Entered`/`Exited` signals, read `IsActive`, and call `RequestTransition(...)` / `TransitionTo(...)`. C# script members keep their PascalCase names. The lifecycle methods are C# virtuals that GDScript can't override.

The pure C# variant follows the same rules:

```csharp
var machine = new StateMachine<Mode>(Mode.Idle)
    .Configure(Mode.Idle, onEnter: previous => ..., onUpdate: delta => ...)
    .Configure(Mode.Move, onExit: next => ...);
machine.StateChanged += (from, to) => ...;
machine.Start();                  // enters Idle
machine.TransitionTo(Mode.Move);
machine.Update(delta);
```

### Extending

- Subclass `State` and override its lifecycle methods. Share wiring (the body being moved, an animation player) through a base state with `[Export]`s.
- Subclass `StateMachine` to add guards or logging. `CurrentState`, `PreviousState` and `States` (by name) are public.
- Only direct `State` children are registered when the machine is ready, and again whenever it re-enters the tree.

## Stats

Attributes such as strength, max health or move speed, with modifiers from gear, effects and talents.

### Pieces

| Type | Kind | Role |
|------|------|------|
| `StatDefinition` | Resource | One stat: `Id`, `DisplayName`, `BaseValue`, and the `MinValue`/`MaxValue` the final value is clamped to (unbounded by default). |
| `StatModifier` | Resource | A change to one stat: `StatId`, `Operation`, `Value`, `Priority`. Plain data that items and effects can hold and share. |
| `StatBlock` | Node | The stats of one entity: `GetValue`, `GetBaseValue`/`SetBaseValue`, `AddModifier`, `RemoveModifier`, `RemoveModifiersFrom`, `ClearModifiers`, `GetModifiers`, `Recalculate`. Emits `StatChanged(statId, oldValue, newValue)`. Implements `ISaveable`. |

### Usage

1. Create a `StatDefinition` per stat (**New Resource → StatDefinition**) and give it a unique `Id`.
2. Add a `StatBlock` to the entity and list the definitions in `Stats`.
3. Apply modifiers with the thing that grants them as the source, and remove them the same way:

```csharp
foreach (var modifier in sword.Modifiers)
{
    stats.AddModifier(modifier, source: sword);
}

stats.RemoveModifiersFrom(sword);   // on unequip

var damage = stats.GetValue("strength") * 2;
```

To drive another feature, read the stat and react to `StatChanged`:

```csharp
stats.StatChanged += (id, _, newValue) =>
{
    if (id == "move_speed")
    {
        controller.SetSpeed(newValue);
    }
};
```

Max health needs no code: assign the block to `HealthComponent.Stats` (see `Features/Health/README.md`).

### Evaluation order

```
value = (base + Σ Add) × (1 + Σ PercentAdd) × Π Multiply
```

- The order is fixed, not the order modifiers were added in, so the same modifiers always give the same value. With base 10, +5, +20%, +30% and ×2: (10 + 5) × 1.5 × 2 = 45.
- `PercentAdd` values are fractions (0.2 = +20%) and add up with each other. `Multiply` values are factors (1.5 = ×1.5) and compound.
- If any `Override` modifier applies, its `Value` replaces the result and every other modifier is ignored. The highest `Priority` wins; on a tie, the most recently added one does. Other operations ignore `Priority`.
- The result is then clamped to the definition's `MinValue`/`MaxValue`. Base values aren't clamped, so removing a large debuff restores the real value.
- `StatChanged` fires only when a final value moves, with the old and new final values.

### Semantics

- **Sources** are any `GodotObject`: an item resource, a `StatusEffectInstance`, a node. Two items sharing one modifier resource are separate applications, removed separately by source. `RemoveModifier(modifier)` removes every application of that modifier, whatever its source.
- **Unknown stats:** `GetValue` and friends push an error and return 0; `AddModifier` returns false. Check `HasStat` for optional stats.
- **Stats** is read the first time the block is used. A duplicated or empty `Id`, or a `MinValue` above `MaxValue`, pushes an error and the stat is skipped.
- **Saving** stores base values only. Modifiers belong to their sources (equipment, effects), which re-apply them when they are restored. Saved stats the block no longer has are ignored.
- From GDScript, call the same methods and connect to `StatChanged`. GDScript has to pass every argument, e.g. `stats.AddModifier(modifier, null)`.

### Extending

- Override `Calculate(stat, baseValue, modifiers)` for a custom formula, e.g. diminishing returns. The block still clamps the result and emits `StatChanged`. Call `Recalculate()` when the formula depends on something outside the block, or after editing an applied modifier in place.
- Override `AddModifier` to add immunities, or to scale modifiers before passing them to `base.AddModifier`.
- Derived stats (max health from vitality): listen to `StatChanged` and `SetBaseValue` on the derived stat.
- Status effects that modify stats: subclass `StatusEffectDefinition`, add its modifiers in `OnApplied` with the effect instance as the source, and `RemoveModifiersFrom(effect)` in `OnRemoved`.

## Pooling

Reuse for things that are spawned and freed constantly (projectiles, hit effects, pickups, floating text), without the instantiation and GC hitches.

### Pieces

| Type | Kind | Role |
|------|------|------|
| `NodePool` | Node | Pools instances of `Scene`: `Get(parent?)`, `Get<T>()`, `Release`, `ReleaseAfter`, `ReleaseAll`; static `Recycle(node)` and `GetPool(node)`. Exports `Prewarm`, `MaxSize`, `Overflow`, `Lifetime`. Emits `Taken(node)` and `Released(node)`. |
| `IPoolable` | interface | `OnTakenFromPool()` / `OnReturnedToPool()`: a pooled node or object resets its own state. |
| `PoolOverflow` | enum | What `Get` does when all `MaxSize` nodes are in use: `Grow` (default), `ReuseOldest` or `Refuse`. |
| `ObjectPool<T>` | C# class | The same for plain C# objects, engine-free: `Get`, `Release`, `Prewarm`, `Clear`. |

### Usage

1. Add a `NodePool` to the scene and assign the `Scene` it hands out. Set `Prewarm` to the number you expect to need at once, so they are made at load time.
2. Take a node where you would have instantiated one, and place it:

   ```csharp
   var bullet = Bullets.Get<Bullet>();      // or Get<Bullet>(parent), e.g. a y-sorted layer
   bullet?.Launch(muzzle.GlobalPosition, direction);
   ```

3. Give it back where you would have freed it. In the pooled scene's own script, `NodePool.Recycle(this)` replaces `QueueFree()`: it returns the node to its pool at the end of the frame, or frees it if it didn't come from one, so the scene works either way and never needs a reference to the pool. From outside, call `pool.Release(node)`, or let the pool do it: `Lifetime` releases every node that long after it is taken, and `ReleaseAfter(node, seconds)` does it for one.

A reused node keeps the state it was released with, and its `_Ready` ran only once. Reset per-use state in `IPoolable`:

```csharp
public partial class Bullet : Node2D, IPoolable
{
    public void OnTakenFromPool()
    {
        _hits = 0;
        _trail.Restart();
    }

    public void OnReturnedToPool()
    {
        _trail.Emitting = false;
    }
}
```

A GDScript node defines `on_taken_from_pool()` and `on_returned_to_pool()` instead, and gives itself back with `get_meta("foundry_node_pool").Release(self)`.

For plain objects: `new ObjectPool<List<int>>(() => [], onRelease: list => list.Clear())`, then `Get()` and `Release(list)`.

### Semantics

- **Idle nodes** stay in the tree as children of the pool, hidden and with `ProcessMode` disabled, which also takes their collision objects out of the physics world and stops their timers and animations. `Get` restores the process mode and shows the node. Nothing enters or leaves the tree unless `Get` is given a parent, in which case `Release` moves the node back under the pool.
- **Placement.** A pool is a plain `Node`, so a `Node2D` or `Node3D` taken without a parent is in world space. Set its position after `Get`; `OnTakenFromPool` has already run by then. With physics interpolation on, call `ResetPhysicsInterpolation()` after moving it.
- **`MaxSize`** (0: no limit) caps the nodes the pool keeps, in use and idle together. When all are in use, `Overflow` decides: `Grow` makes an extra one, which is freed rather than kept when it comes back; `ReuseOldest` takes back the node that has been out the longest (its `OnReturnedToPool` runs) and hands it out again, which suits effects where the oldest is the least missed; `Refuse` makes `Get` return null.
- **Release now or later.** `Release` acts at once, and pushes an error and returns false for a node that is already released or belongs elsewhere. Reparenting or disabling a collision object inside a physics callback (`body_entered`, `area_entered`) is not allowed by the engine, so use `Recycle` there: like `QueueFree`, it waits for the end of the frame, and calling it twice is harmless.
- **Timed releases** (`Lifetime`, `ReleaseAfter`) count the pool's process time, so they pause with it. Releasing a node sooner cancels its timer.
- **A freed node** is forgotten: a node freed while in use (its level was unloaded) no longer counts. Freeing the pool frees its idle nodes; nodes in use under another parent live on and are freed by their next `Recycle`.
- **`ObjectPool<T>`** calls `onGet`/`onRelease` and the `IPoolable` hooks, keeps at most `maxSize` idle objects (0: no limit), returns false from a second `Release` of the same object, and is not thread-safe.

### Extending

- Override `NodePool.CreateInstance()` to build nodes in code or pick among several scenes.
- Override `Activate(node)` / `Deactivate(node)` to change how a node is switched on and off, e.g. to keep an idle node processing.

## Damage types

`DamageTypeDefinition` is a Resource naming one kind of damage (`Id`, `DisplayName`), shared by every feature that deals or resists damage, such as Combat and Health. The library defines no types, so they fit any genre: save one `.tres` per type (**New Resource → DamageTypeDefinition**), e.g. `fire.tres`, `plasma.tres`.

- Pick types in the inspector rather than typing names, so a misspelled type can't happen. Null means untyped damage.
- Compare by reference. Godot loads each `.tres` path once, so every reference to it is the same instance:

  ```csharp
  [Export] public DamageTypeDefinition? Fire { get; private set; }

  hurtbox.HitReceived += hit =>
  {
      var amount = hit.DamageType == Fire ? hit.Amount * 0.5f : hit.Amount;
      health.Damage(amount, hit.Source as Node);
  };
  ```

- `Id` is for saves, logs and lookups by name; code shouldn't need it to compare types. A duplicated or `resource_local_to_scene` copy is a different instance, so compare `Id`s in that case.
- Subclass it to add data your game needs (an icon, a colour, a resistance group).

## Event bus

A global, typed message bus for game-wide events, such as an enemy dying, loot dropping or a quest finishing. Achievements, audio, analytics and UI can react without references to whoever raised the event.

### Pieces

| Type | Kind | Role |
|------|------|------|
| `EventBus` | Static C# class | `Subscribe<T>(handler)` / `Subscribe<T>(owner, handler)` return an `IDisposable`; `Publish<T>(evt)`; `SubscriberCount<T>()`. |
| `NamedEvent` | C# record | `(StringName Name, Variant Payload)`: the event type GDScript can send and receive. |
| `EventBusBridge` | Node | Re-emits every `NamedEvent` as `EventReceived(name, payload)` while it's in the tree, optionally filtered by `EventName`. `Publish(name, payload)` puts one on the bus. |

### Usage

Define an event per fact, as an immutable record, and publish it where the fact happens:

```csharp
public sealed record EnemyDefeated(string Enemy, int Experience);

health.HealthDepleted += () => EventBus.Publish(new EnemyDefeated(Name, 50));
```

Subscribe from any node, passing the node as the owner. The subscription ends by itself when the node exits the tree:

```csharp
public override void _EnterTree()
{
    EventBus.Subscribe<EnemyDefeated>(this, OnEnemyDefeated);
}
```

Plain C# objects dispose the returned subscription instead: `_subscription.Dispose()`.

From GDScript, use an `EventBusBridge`, either as a child node or as an autoload (add `res://addons/ouranos_foundry/Core/Nodes/EventBusBridge.cs` as, say, `Events`). GDScript has to pass both arguments to `Publish` (`null` for no payload). C# code reaches GDScript by publishing a `NamedEvent`:

```gdscript
func _ready() -> void:
	Events.EventReceived.connect(_on_event)
	Events.Publish(&"bell_rung", null)

func _on_event(name: StringName, payload: Variant) -> void:
	if name == &"chest_opened":
		gold += payload
```

```csharp
EventBus.Publish(new NamedEvent("chest_opened", 10));
```

You can also drop a bridge into a scene with `EventName = chest_opened` and connect its `EventReceived` in the editor, without writing any code.

### Semantics

- **Typed by exact type.** `Publish<T>` reaches subscribers of `T` only, not subscribers of base types or interfaces.
- **Synchronous** on the publishing thread, in subscription order. Publish from the main thread when handlers touch the scene tree (procgen passes run on worker threads).
- **Re-entrancy.** A handler may publish, subscribe or unsubscribe. A subscription added during a publish receives the next event, not the current one. A subscription disposed during a publish isn't called again.
- **Failures.** A handler that throws is reported with `GD.PushError`, and the remaining handlers still run.
- **Lifetime.** An owned subscription ends when its owner exits the tree. Subscribe in `_EnterTree` (not `_Ready`) for nodes that leave and re-enter the tree, such as pooled ones. Whether or not it has an owner, a subscription never calls into a freed node: one whose owner, or whose handler's target, has been freed is dropped at the next publish. That covers handlers that are methods of the node (or lambdas capturing only `this`); a lambda that captures another node in a local isn't tracked, so give it an owner.

### Bus or signal?

- **Use a signal** between a node and its parent or children, inside a feature, and whenever the listener already holds a reference ("signal up, call down"). Signals are explicit, visible in the editor and scoped to one emitter.
- **Use the bus** for facts that many unrelated systems care about, where the listener can't or shouldn't find the emitter: achievements counting kills across every enemy, an audio manager, analytics, a toast UI.
- **Publish facts, not commands.** `EnemyDefeated`, not `PlaySound`. A command has one intended receiver, so call it directly.
- **Library features don't publish to the bus.** They expose signals, and your game bridges the ones it cares about, as in the `HealthDepleted` example above. Your game owns its event types.

## Debug commands

Global registries of debug commands, toggles and watched values. Any code registers here, including Core and features, without a reference to the UI that shows them: the [DebugTools](../Features/DebugTools/README.md) console and overlay, or your own.

### Pieces

| Type | Kind | Role |
|------|------|------|
| `DebugCommands` | Static C# class | `Register(name, description, handler)` and `Register(owner, …)` for any delegate or a `Callable`; `RegisterToggle(owner, name, description, apply, initial)`; `RegisterAttributed(assembly)`; `Execute(line)`, `Complete(input)`, `Commands`, `Has(name)`. |
| `DebugWatches` | Static C# class | `Watch(label, getter)` and `Watch(owner, label, getter)`, `Unwatch(label)`, `Read()`. |
| `DebugCommandAttribute` | Attribute | `[DebugCommand("name", "description")]` on a static method. |
| `DebugArguments` | Static utility | Splits command lines (quotes, escapes) and converts arguments to parameter types. |
| `DebugCommandResult` / `DebugCommandInfo` | C# records | The outcome of `Execute` (`Success`, `Output`), and a command's `Name`, `Description` and `Usage`. |

### Usage

```csharp
DebugCommands.Register(this, "give", "Give an item.", (string item, int count = 1) => inventory.Add(item, count));
DebugCommands.RegisterToggle(this, "hitboxes", "Show hitboxes.", visible => Hitbox.Visible = visible, Hitbox.Visible);
DebugWatches.Watch(this, "Speed", () => body.Velocity.Length());
```

### Semantics

- **Arguments.** A handler's parameters can be `string`, `int`, `long`, `ulong`, `float`, `double`, `bool` (`true`/`false`, `on`/`off`, `yes`/`no`, `1`/`0`), any enum (by name, any case), `Vector2`, `Vector2I`, `Vector3` and `Vector3I` (`3,4` or `(3, 4)`), or nullable versions of these. Optional parameters may be left out, and a trailing `params` array takes the rest. Quote an argument to include spaces: `give "iron sword"`. Numbers use the invariant culture.
- **Results.** A non-null return value is printed. `Execute` never throws: an unknown command (with a "did you mean" suggestion), a wrong argument count (with the usage line, e.g. `give <item> [count]`), an argument that doesn't convert, and an exception from the handler all come back as an error result.
- **Names** are one word, matched ignoring case. Registering a taken name shadows the earlier command until the newer one is removed.
- **Toggles** are on/off switches that any number of owners share, such as every `StateDebugLabel` (`state_labels`). `name` flips the toggle and `name on|off` sets it, for every owner. The first registration sets its value. The toggle remembers it, so later registrations (the labels of the next scene) are set to the current value as soon as they register.
- **Lifetime** follows the [event bus](#event-bus): an owned registration ends when its owner exits the tree, and a registration whose owner, or whose handler's Godot object, has been freed is dropped. Disposing the returned `IDisposable` ends it at once.
- **Threads.** Handlers and getters run on the thread that calls `Execute` or `Read`, which is the main thread for the console.
- **Built in:** `StateDebugLabel` and `StateDebugLabel3D` register `state_labels`. ProceduralGeneration's `BlueprintDebugOverlay` registers `procgen_overlay` and a `procgen_<layer>` per drawer.

## Text input focus

`TextInputFocus.IsTyping(node)` is true while a text field has the keyboard: a `LineEdit` being edited (so also a `SpinBox`) or an editable `TextEdit`, in the node's viewport or in the root window. Godot's polling calls (`Input.IsActionPressed`, `IsActionJustPressed`, `GetVector`) see every held key whichever control the key press went to, so gameplay that polls must check for itself:

```csharp
public override void _PhysicsProcess(double delta)
{
    if (TextInputFocus.IsTyping(this))
    {
        return; // The player is typing in the console, a chat box or a name field.
    }

    if (Input.IsActionJustPressed("dash")) { … }
}
```

It reads the focus, so it needs no reference to whatever owns the text field. CharacterControllers' `InputHandlerComponent` checks it by default, and the DebugTools console is one such text field. Input handled in `_UnhandledInput` needs no check for key presses that type text, because the text field consumes those; the console also swallows the rest while it is open.
