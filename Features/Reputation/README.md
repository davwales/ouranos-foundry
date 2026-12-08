# Reputation

The player's standing with anything that can hold an opinion: regions, factions, towns, single characters. Scopes form a tree of any depth, so what you do for one character also counts a little for its town, and what you do for a town counts a little for everyone in it. Named tiers (hostile, neutral, friendly, …) and inspector-authored conditions turn the numbers into gameplay.

## Pieces

| Type | Kind | Role |
|------|------|------|
| `ReputationScopeDefinition` | Resource | One scope: `Id`, `DisplayName`, optional `Parent`, `InheritFactor`, `BaseValue`. |
| `ReputationTierDefinition` | Resource | A named range of standing: `Id`, `DisplayName`, `MinValue`. |
| `ReputationManager` | Node | The standings: `GetStanding`, `GetTier`, `Change`, `Pin`, `Unpin`, `IsPinned`, `AddScope`, `HasScope`. Emits `ReputationChanged` and `TierChanged`. Implements `ISaveable`. |
| `ReputationCondition` | Resource | A test of one scope's standing against a value or a tier: `IsMet(manager)`. |
| `ReputationLedger` | C# class | The engine-free logic behind the manager, for use in plain C# code. |
| `ReputationChange` | C# record | What the ledger's `Changed` event carries: `Scope`, `Previous`, `Current`, `Source`. |
| `ReputationComparison` | Enum | `GreaterOrEqual`, `Greater`, `LessOrEqual`, `Less`, `Equal`. |

## Usage

1. Create a `ReputationScopeDefinition` per scope (**New Resource → ReputationScopeDefinition**), give it a unique `Id`, and set `Parent` on the ones that belong to another.
2. Optionally create a `ReputationTierDefinition` per tier.
3. Add a `ReputationManager` (an autoload suits a game-wide one) and list the scopes and tiers. Parents are tracked through their children, so listing the leaves is enough.

```csharp
reputation.Change("mira", 10f, quest);        // source: anything a listener may want

var standing = reputation.GetStanding("mira");
var tier = reputation.GetTier("oakham");      // a ReputationTierDefinition, or null without tiers

reputation.ReputationChanged += (scope, previous, current, source) => ...;
reputation.TierChanged += (scope, previous, current) =>
    ShowToast($"{scope}: {current.DisplayName}");
```

### How a change spreads

A change counts fully at its own scope and partly along its line. Each step, up to a parent or down to a child, multiplies it by the child's `InheritFactor`. It never moves sideways.

```
vale ─ oakham ─ mira, tobin        InheritFactor 0.5 everywhere
     └ saltmere ─ ysolde
```

| Change | vale | oakham | mira | tobin | saltmere | ysolde |
|--------|------|--------|------|-------|----------|--------|
| `Change("mira", 8)` | 2 | 4 | 8 | 0 | 0 | 0 |
| `Change("oakham", 8)` | 4 | 8 | 4 | 4 | 0 | 0 |
| `Change("vale", 8)` | 8 | 4 | 2 | 2 | 4 | 2 |

- A favour to one character is partly a favour to its town, but its neighbours only warm to you when you help the town itself.
- `BaseValue` carries down the same way (a hostile town's people start out hostile) but not up.
- `InheritFactor` 0 cuts a scope off from its parent in both directions; 1 passes everything on.
- `ReputationChanged` fires once for every scope whose standing moved, not only the one that was changed.

### Pinned scopes

`Pin(scope, value)` fixes a scope's standing whatever happens on its line: this character likes you regardless. Changes are still recorded, so `Unpin` returns it to where it would have been. Pinning only affects that scope; its children keep inheriting as before.

### Tiers

A tier covers its `MinValue` up to the next tier's, and the lowest tier also covers everything below it. One list of tiers applies to every scope. `TierChanged` fires when a scope crosses into another tier.

### Conditions

A `ReputationCondition` is a resource other code can export and evaluate without knowing how standing works:

```csharp
[Export] public ReputationCondition? DiscountCondition { get; private set; }

var price = DiscountCondition?.IsMet(reputation) == true ? item.Price / 2 : item.Price;
```

Set `Scope`, `Comparison` and `Value`, or set `Tier` to compare tiers instead: at least Friendly, below Neutral, exactly Hostile. Features don't reference each other, so gating dialogue or aggression is one line of game code that calls `IsMet`.

### Saving

Put the manager in a `SaveManager`'s save group, or `Register` it. It saves the changes and pins, not the totals, so retuning a `BaseValue` or `InheritFactor` applies to existing saves. Loading emits `ReputationChanged` for every scope that moved. Saved scopes the manager doesn't have are ignored, so call `AddScope` for runtime scopes before loading.

### Game-wide events

Like every feature, the manager emits signals and leaves the `EventBus` to the game. Forward what unrelated systems care about:

```csharp
public sealed record TierReached(StringName Scope, StringName Tier);

reputation.TierChanged += (scope, _, current) =>
    EventBus.Publish(new TierReached(scope, current.Id));
```

## Extending

- Scopes created at runtime (a procedurally generated town, a spawned character): build a `ReputationScopeDefinition` in code and call `AddScope`. Changes already made to its ancestors apply to it at once.
- Subclass `ReputationCondition` and override `IsMet` for tests the built-in comparison can't express, e.g. standing with one scope relative to another.
- Subclass `ReputationScopeDefinition` or `ReputationTierDefinition` to add data your game needs (an icon, a colour, a banner).
- Override `Save` and `Load` to store more alongside the standings.
- Use `ReputationLedger` directly for standings that don't live in the scene tree, e.g. NPC-to-NPC opinions in a simulation.
- From GDScript, call the same methods and connect to the signals. GDScript has to pass every argument, e.g. `reputation.Change("mira", 10.0, null)`.
