# Quests

Quests with objectives, and achievements, that progress from events. An objective counts something (defeat 5 wolves) or follows a value (reach 100 gold); a quest completes when all of its objectives have, and an achievement is an objective that unlocks once. Both trackers listen to the [event bus](../../Core/README.md#event-bus), so nothing that raises an event needs to know a quest exists, and both save.

## Pieces

| Type | Kind | Role |
|------|------|------|
| `ObjectiveDefinition` | Resource | Something to do or reach: `Id`, `Description`, `EventName`, `Subject`, `Mode`, `Target`. Hooks: `Matches`, `GetAmount`. |
| `QuestDefinition` | Resource | A quest: `Id`, `Title`, `Description`, `Objectives`. |
| `AchievementDefinition` | Resource | An objective with a `Title` and an `Icon`, followed on its own. |
| `QuestTracker` | Node | Follows quests: `Start`, `Abandon`, `IsActive`, `IsCompleted`, `GetActiveQuests`, `GetCompletedQuests`, `GetProgress`, `Report`, `Advance`. Implements `ISaveable`. |
| `AchievementTracker` | Node | Follows achievements: `IsUnlocked`, `GetProgress`, `Report`, `Unlock`. Implements `ISaveable`. |
| `QuestLog` | VBoxContainer | Quest log: each quest's title and a line per objective with its progress. |
| `ObjectiveProgress` | C# class | The engine-free progress logic behind every objective and achievement: `Apply`, `Set`, `Value`, `Target`, `Fraction`, `IsComplete`. |
| `ObjectiveMode` | Enum | How progress moves: `Count` adds every amount, `Reach` keeps the highest. |

## Usage

1. Create a `QuestDefinition` (**New Resource → QuestDefinition**), give it an `Id`, and add an `ObjectiveDefinition` per objective, each with its own `Id`, the `EventName` that moves it on and a `Target`.
2. Add a `QuestTracker` and list the quest in `Quests`. It starts when the tracker is ready.
3. Publish the events where they happen:

```csharp
health.HealthDepleted += () => EventBus.Publish(new NamedEvent("enemy_defeated", "wolf"));
```

```csharp
quests.ObjectiveProgressed += (quest, objective, progress) => ...;
quests.QuestCompleted += quest => GiveReward(quest.Id);
```

For a quest log, add a `QuestLog` and set its `Target` to the tracker.

Achievements work the same way: create an `AchievementDefinition` per achievement, list them on an `AchievementTracker` and react to `AchievementUnlocked(achievement)`.

### Events

An event is a name and an optional payload. An objective counts the events named `EventName`; if it has a `Subject`, only those whose payload is that text:

| Objective | `EventName` | `Subject` | `Mode` | `Target` | Published as |
|-----------|-------------|-----------|--------|----------|--------------|
| Defeat 5 enemies | `enemy_defeated` | | `Count` | 5 | `new NamedEvent("enemy_defeated", "boar")` |
| Defeat 3 wolves | `enemy_defeated` | `wolf` | `Count` | 3 | `new NamedEvent("enemy_defeated", "wolf")` |
| Collect 20 gold | `gold_gained` | | `Count` | 20 | `new NamedEvent("gold_gained", 5)` |
| Hold 100 gold | `gold_changed` | | `Reach` | 100 | `new NamedEvent("gold_changed", wallet.Gold)` |
| Reach the tower | `place_reached` | `tower` | `Count` | 1 | `new NamedEvent("place_reached", "tower")` |

A numeric payload is the amount, and any other payload counts as 1.

The trackers only listen for `NamedEvent`, the one event type the library knows. To drive them from your own typed events, or without the bus at all, call `Report`:

```csharp
EventBus.Subscribe<EnemyDefeated>(this, e => quests.Report("enemy_defeated", e.Enemy));
```

From GDScript, publish through an `EventBusBridge` or call `Report(name, payload)` on the tracker.

### Handing out quests

Turn `AutoStart` off and start quests as the game hands them out. For an objective with no event, such as talking to a character, leave `EventName` empty and move it on yourself:

```csharp
quests.Start(huntersErrand);                      // from an NPC, a notice board, a trigger
quests.Advance("hunters_errand", "talk_to_elder");
quests.Abandon("hunters_errand");

if (quests.IsCompleted("hunters_errand")) { ... }
```

`achievements.Unlock("story_finished")` does the same for an achievement.

### Saving

Both trackers are `ISaveable`: add them to the `saveable` group of a [`SaveManager`](../Persistence/README.md), and give each a `SaveKey` if its node path isn't stable.

## Semantics

- **Progress** runs from 0 to the objective's `Target`, only rises, and stops there. `Count` adds each amount and ignores amounts of 0 or less. `Reach` keeps the highest amount reported, so it doesn't fall again when the value does.
- **Starting:** `Start(quest)` emits `QuestStarted` and adds the quest to `Quests`. It returns false for a quest that is active or completed, and pushes an error for one without an `Id` or whose objectives don't each have their own. A quest without objectives completes at once.
- **Objectives** of a quest progress in any order. Each emits `ObjectiveProgressed(quest, objective, progress)` when it moves and `ObjectiveCompleted(quest, objective)` when it reaches its target, after which events no longer affect it.
- **Completion:** when the last objective completes, the quest stops being active and `QuestCompleted(quest)` is emitted. A completed quest stays completed: `Start` doesn't restart it.
- **Abandoning** forgets the quest's progress and emits `QuestAbandoned`. It can be started again from zero.
- **`AutoStart`** starts every quest in `Quests` that is neither active nor completed, when the tracker is ready and after a load. That includes one that was abandoned, so turn it off in a game where quests can be.
- **`QuestsChanged`** follows every change, a load included. It's all a quest log needs to listen to.
- **Achievements** are all followed from the start. One emits `AchievementProgressed(achievement, progress)` as it moves and `AchievementUnlocked(achievement)` once, on reaching its target or through `Unlock`. `AchievementsChanged` follows every change.
- **Saving** stores each active objective's progress by quest and objective `Id`, the ids of the completed quests, and each achievement's progress by `Id`. Loading replaces the tracker's state without the signals of starting, completing or unlocking; only `QuestsChanged` and `AchievementsChanged` are emitted. The exception is an active quest whose objectives are all done, because it was saved in an `ObjectiveCompleted` handler or a `Target` was lowered since: it completes at the end of the frame, with `QuestCompleted`, once the other saveables have loaded. The tracker finds a saved quest's definition in `Quests`: an active quest that isn't there is dropped with a warning, so list or start quests before loading.
- **Signal handlers** may start, abandon or advance quests, including the one being processed.
- **Bus or signals:** the trackers subscribe to the bus but never publish to it. To tell the rest of the game that a quest finished, bridge the signal: `quests.QuestCompleted += quest => EventBus.Publish(new QuestFinished(quest.Id));`.

## Extending

- **Custom objectives:** subclass `ObjectiveDefinition` (or `AchievementDefinition`) and override `Matches(eventName, payload)` and `GetAmount(payload)`, e.g. for a dictionary payload:

  ```csharp
  [GlobalClass]
  public partial class DamageDealtObjective : ObjectiveDefinition
  {
      [Export]
      public StringName DamageType { get; set; } = "";

      public override bool Matches(StringName eventName, Variant payload)
      {
          return eventName == "damage_dealt"
              && payload.AsGodotDictionary()["type"].AsStringName() == DamageType;
      }

      public override float GetAmount(Variant payload)
      {
          return payload.AsGodotDictionary()["amount"].AsSingle();
      }
  }
  ```

- **Rewards, prerequisites and chains:** subclass `QuestDefinition` with the fields your game needs (a reward, a next quest) and act on them from `QuestCompleted`.
- **Custom quest log:** subclass `QuestLog` and override `CreateEntry(quest, isCompleted)`, or build your own Control from `QuestsChanged`, `GetActiveQuests` and `GetProgress`. `QuestLog.FormatObjective(objective, progress)` gives the default "Slay wolves 2/5" text.
- **Custom save data:** `Save` and `Load` are virtual on both trackers.
