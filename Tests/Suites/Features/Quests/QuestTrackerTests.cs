using System.Collections.Generic;
using System.Linq;
using System.Threading.Tasks;
using GdUnit4;
using Godot;
using Ouranos.Foundry.Core.Types;
using Ouranos.Foundry.Features.Quests.Nodes;
using Ouranos.Foundry.Features.Quests.Resources;
using Ouranos.Foundry.Features.Quests.Types;
using Shouldly;

namespace Ouranos.Foundry.Tests.Features.Quests;

[TestSuite]
[RequireGodotRuntime]
public class QuestTrackerTests
{
    private static (QuestTracker tracker, List<string> log) CreateTracker(
        bool autoStart = false,
        params QuestDefinition[] quests
    )
    {
        var log = new List<string>();
        var tracker = new QuestTracker()
            .With(
                QuestTracker.PropertyName.Quests,
                new Godot.Collections.Array<QuestDefinition>(quests)
            )
            .With(QuestTracker.PropertyName.AutoStart, autoStart);
        tracker.QuestStarted += quest => log.Add($"Started({quest.Id})");
        tracker.ObjectiveProgressed += (quest, objective, progress) =>
            log.Add($"Progressed({quest.Id},{objective.Id},{progress})");
        tracker.ObjectiveCompleted += (quest, objective) =>
            log.Add($"ObjectiveCompleted({quest.Id},{objective.Id})");
        tracker.QuestCompleted += quest => log.Add($"Completed({quest.Id})");
        tracker.QuestAbandoned += quest => log.Add($"Abandoned({quest.Id})");
        tracker.QuestsChanged += () => log.Add("Changed");
        return (tracker, log);
    }

    /// <summary>
    /// "hunt": slay 2 wolves and gather 1 herb.
    /// </summary>
    private static QuestDefinition MakeHunt(string id = "hunt")
    {
        return new QuestDefinition
        {
            Id = id,
            Title = "The hunt",
            Objectives =
            [
                new ObjectiveDefinition
                {
                    Id = "wolves",
                    EventName = "enemy_defeated",
                    Subject = "wolf",
                    Target = 2,
                },
                new ObjectiveDefinition { Id = "herb", EventName = "item_collected" },
            ],
        };
    }

    private static string[] Ids(QuestDefinition[] quests)
    {
        return [.. quests.Select(quest => quest.Id.ToString())];
    }

    // ---- Starting and abandoning ----

    [TestCase]
    public void Ready_WhenAutoStarting_StartsTheListedQuests()
    {
        // Arrange
        var (tracker, log) = CreateTracker(autoStart: true, MakeHunt("a"), MakeHunt("b"));

        // Act
        tracker._Ready();

        // Assert
        Ids(tracker.GetActiveQuests()).ShouldBe(["a", "b"]);
        log.ShouldBe(["Started(a)", "Started(b)", "Changed"]);

        tracker.Free();
    }

    [TestCase]
    public void Ready_WhenNotAutoStarting_StartsNothing()
    {
        // Arrange
        var (tracker, log) = CreateTracker(autoStart: false, MakeHunt());

        // Act
        tracker._Ready();

        // Assert
        tracker.GetActiveQuests().ShouldBeEmpty();
        log.ShouldBeEmpty();

        tracker.Free();
    }

    [TestCase]
    public void Start_FollowsTheQuestAndListsIt()
    {
        // Arrange
        var (tracker, log) = CreateTracker();
        var hunt = MakeHunt();

        // Act
        var started = tracker.Start(hunt);

        // Assert
        started.ShouldBeTrue();
        tracker.IsActive("hunt").ShouldBeTrue();
        tracker.IsCompleted("hunt").ShouldBeFalse();
        tracker.Quests.ShouldContain(hunt);
        log.ShouldBe(["Started(hunt)", "Changed"]);

        tracker.Free();
    }

    [TestCase]
    public void Start_WhenAlreadyActive_ReturnsFalse()
    {
        // Arrange
        var (tracker, log) = CreateTracker();
        var hunt = MakeHunt();
        tracker.Start(hunt);
        log.Clear();

        // Act
        var started = tracker.Start(hunt);

        // Assert
        started.ShouldBeFalse();
        log.ShouldBeEmpty();

        tracker.Free();
    }

    [TestCase]
    public void Start_WhenTheQuestIsInvalid_ReturnsFalse()
    {
        // Arrange
        var (tracker, _) = CreateTracker();
        var noId = MakeHunt(id: "");
        var repeatedObjective = MakeHunt();
        repeatedObjective.Objectives[1].Id = "wolves";

        // Act
        var nothing = tracker.Start(null);
        var withoutId = tracker.Start(noId);
        var withRepeat = tracker.Start(repeatedObjective);

        // Assert
        nothing.ShouldBeFalse();
        withoutId.ShouldBeFalse();
        withRepeat.ShouldBeFalse();
        tracker.GetActiveQuests().ShouldBeEmpty();

        tracker.Free();
    }

    [TestCase]
    public void Start_WhenTheQuestHasNoObjectives_CompletesItAtOnce()
    {
        // Arrange
        var (tracker, log) = CreateTracker();

        // Act
        tracker.Start(new QuestDefinition { Id = "arrive" });

        // Assert
        tracker.IsCompleted("arrive").ShouldBeTrue();
        log.ShouldBe(["Started(arrive)", "Completed(arrive)", "Changed"]);

        tracker.Free();
    }

    [TestCase]
    public void Abandon_ForgetsTheQuestAndItsProgress()
    {
        // Arrange
        var (tracker, log) = CreateTracker();
        var hunt = MakeHunt();
        tracker.Start(hunt);
        tracker.Report("enemy_defeated", "wolf");
        log.Clear();

        // Act
        var abandoned = tracker.Abandon("hunt");
        var again = tracker.Abandon("hunt");
        tracker.Start(hunt);

        // Assert
        abandoned.ShouldBeTrue();
        again.ShouldBeFalse();
        tracker.GetProgress("hunt", "wolves").ShouldBe(0f);
        log.ShouldBe(["Abandoned(hunt)", "Changed", "Started(hunt)", "Changed"]);

        tracker.Free();
    }

    // ---- Progress ----

    [TestCase]
    public void Report_MovesTheMatchingObjectivesOn()
    {
        // Arrange
        var (tracker, log) = CreateTracker();
        tracker.Start(MakeHunt());
        log.Clear();

        // Act
        tracker.Report("enemy_defeated", "wolf");
        tracker.Report("enemy_defeated", "boar");
        tracker.Report("door_opened");

        // Assert
        tracker.GetProgress("hunt", "wolves").ShouldBe(1f);
        tracker.GetProgress("hunt", "herb").ShouldBe(0f);
        log.ShouldBe(["Progressed(hunt,wolves,1)", "Changed"]);

        tracker.Free();
    }

    [TestCase]
    public void Report_WhenEveryObjectiveIsComplete_CompletesTheQuest()
    {
        // Arrange
        var (tracker, log) = CreateTracker();
        tracker.Start(MakeHunt());
        tracker.Report("enemy_defeated", "wolf");
        tracker.Report("item_collected", "herb");
        log.Clear();

        // Act
        tracker.Report("enemy_defeated", "wolf");

        // Assert
        tracker.IsActive("hunt").ShouldBeFalse();
        tracker.IsCompleted("hunt").ShouldBeTrue();
        Ids(tracker.GetCompletedQuests()).ShouldBe(["hunt"]);
        tracker.GetProgress("hunt", "wolves").ShouldBe(2f);
        log.ShouldBe([
            "Progressed(hunt,wolves,2)",
            "ObjectiveCompleted(hunt,wolves)",
            "Completed(hunt)",
            "Changed",
        ]);

        tracker.Free();
    }

    [TestCase]
    public void Report_WhenTheObjectiveIsComplete_ChangesNothing()
    {
        // Arrange
        var (tracker, log) = CreateTracker();
        tracker.Start(MakeHunt());
        tracker.Report("item_collected", "herb");
        log.Clear();

        // Act
        tracker.Report("item_collected", "herb");

        // Assert
        log.ShouldBeEmpty();

        tracker.Free();
    }

    [TestCase]
    public void Report_WhenTheQuestIsCompleted_DoesNotStartItAgain()
    {
        // Arrange
        var (tracker, log) = CreateTracker();
        var arrive = new QuestDefinition { Id = "arrive" };
        tracker.Start(arrive);
        log.Clear();

        // Act
        var started = tracker.Start(arrive);
        tracker.Report("enemy_defeated", "wolf");

        // Assert
        started.ShouldBeFalse();
        log.ShouldBeEmpty();

        tracker.Free();
    }

    [TestCase]
    public void Report_WhenAnObjectiveReaches_KeepsTheHighestValue()
    {
        // Arrange
        var (tracker, _) = CreateTracker();
        tracker.Start(
            new QuestDefinition
            {
                Id = "rich",
                Objectives =
                [
                    new ObjectiveDefinition
                    {
                        Id = "gold",
                        EventName = "gold_changed",
                        Mode = ObjectiveMode.Reach,
                        Target = 100,
                    },
                ],
            }
        );

        // Act
        tracker.Report("gold_changed", 60);
        tracker.Report("gold_changed", 45);
        var before = tracker.GetProgress("rich", "gold");
        tracker.Report("gold_changed", 120);

        // Assert
        before.ShouldBe(60f);
        tracker.IsCompleted("rich").ShouldBeTrue();

        tracker.Free();
    }

    [TestCase]
    public void Report_WhenAHandlerAbandonsTheQuest_StopsProgressingIt()
    {
        // Arrange
        var (tracker, _) = CreateTracker();
        var quest = MakeHunt();
        quest.Objectives[1].EventName = "enemy_defeated";
        tracker.Start(quest);
        tracker.ObjectiveProgressed += (_, _, _) => tracker.Abandon("hunt");

        // Act
        tracker.Report("enemy_defeated", "wolf");

        // Assert
        tracker.IsActive("hunt").ShouldBeFalse();
        tracker.IsCompleted("hunt").ShouldBeFalse();

        tracker.Free();
    }

    [TestCase]
    public void Advance_MovesOneObjectiveOnDirectly()
    {
        // Arrange
        var (tracker, log) = CreateTracker();
        tracker.Start(MakeHunt());
        log.Clear();

        // Act
        var advanced = tracker.Advance("hunt", "wolves");
        var unknownObjective = tracker.Advance("hunt", "boars");
        var inactiveQuest = tracker.Advance("feast", "wolves");

        // Assert
        advanced.ShouldBeTrue();
        unknownObjective.ShouldBeFalse();
        inactiveQuest.ShouldBeFalse();
        tracker.GetProgress("hunt", "wolves").ShouldBe(1f);
        log.ShouldBe(["Progressed(hunt,wolves,1)", "Changed"]);

        tracker.Free();
    }

    [TestCase]
    public void EventBus_WhileInTheTree_ReportsNamedEvents()
    {
        // Arrange
        var (tracker, _) = CreateTracker();
        ((SceneTree)Engine.GetMainLoop()).Root.AddChild(tracker);
        tracker.Start(MakeHunt());

        // Act
        EventBus.Publish(new NamedEvent("enemy_defeated", "wolf"));

        // Assert
        tracker.GetProgress("hunt", "wolves").ShouldBe(1f);

        tracker.Free();
    }

    [TestCase]
    public void EventBus_WhenNotListening_IsIgnored()
    {
        // Arrange
        var (tracker, _) = CreateTracker();
        tracker.Set(QuestTracker.PropertyName.ListenToEventBus, false);
        ((SceneTree)Engine.GetMainLoop()).Root.AddChild(tracker);
        tracker.Start(MakeHunt());

        // Act
        EventBus.Publish(new NamedEvent("enemy_defeated", "wolf"));

        // Assert
        tracker.GetProgress("hunt", "wolves").ShouldBe(0f);

        tracker.Free();
    }

    // ---- Saving ----

    [TestCase]
    public void SaveAndLoad_RestoresProgressAndCompletedQuests()
    {
        // Arrange
        var hunt = MakeHunt();
        var arrive = new QuestDefinition { Id = "arrive" };
        var (tracker, _) = CreateTracker();
        tracker.Start(arrive);
        tracker.Start(hunt);
        tracker.Report("enemy_defeated", "wolf");
        var data = tracker.Save();
        var (restored, log) = CreateTracker(autoStart: false, hunt, arrive);

        // Act
        restored.Load(data);

        // Assert
        Ids(restored.GetActiveQuests()).ShouldBe(["hunt"]);
        Ids(restored.GetCompletedQuests()).ShouldBe(["arrive"]);
        restored.GetProgress("hunt", "wolves").ShouldBe(1f);
        restored.GetProgress("hunt", "herb").ShouldBe(0f);
        log.ShouldBe(["Changed"]);

        tracker.Free();
        restored.Free();
    }

    [TestCase]
    public void Load_ThenReport_CompletesTheRestoredQuest()
    {
        // Arrange
        var hunt = MakeHunt();
        var (tracker, _) = CreateTracker();
        tracker.Start(hunt);
        tracker.Report("enemy_defeated", "wolf");
        tracker.Report("item_collected", "herb");
        var data = tracker.Save();
        var (restored, _) = CreateTracker(autoStart: false, hunt);
        restored.Load(data);

        // Act
        restored.Report("enemy_defeated", "wolf");

        // Assert
        restored.IsCompleted("hunt").ShouldBeTrue();

        tracker.Free();
        restored.Free();
    }

    [TestCase]
    public void Load_ReplacesTheCurrentState()
    {
        // Arrange
        var (tracker, _) = CreateTracker();
        var data = tracker.Save();
        tracker.Start(MakeHunt());
        tracker.Start(new QuestDefinition { Id = "arrive" });

        // Act
        tracker.Load(data);

        // Assert
        tracker.GetActiveQuests().ShouldBeEmpty();
        tracker.GetCompletedQuests().ShouldBeEmpty();

        tracker.Free();
    }

    [TestCase]
    public void Load_WhenAutoStarting_StartsTheListedQuestsTheSaveLacks()
    {
        // Arrange
        var (tracker, _) = CreateTracker(autoStart: true, MakeHunt("old"), MakeHunt("new"));
        var data = new Godot.Collections.Dictionary<string, Variant>
        {
            ["completed"] = new[] { "old" },
        };

        // Act
        tracker.Load(data);

        // Assert
        Ids(tracker.GetActiveQuests()).ShouldBe(["new"]);
        tracker.IsCompleted("old").ShouldBeTrue();

        tracker.Free();
    }

    [TestCase]
    public void Load_WhenASavedQuestIsUnknown_DropsIt()
    {
        // Arrange
        var (tracker, _) = CreateTracker();
        var data = new Godot.Collections.Dictionary<string, Variant>
        {
            ["active"] = new Godot.Collections.Dictionary<string, Variant>
            {
                ["gone"] = new Godot.Collections.Dictionary<string, float> { ["wolves"] = 1 },
            },
        };

        // Act
        tracker.Load(data);

        // Assert
        tracker.GetActiveQuests().ShouldBeEmpty();

        tracker.Free();
    }

    // Loading completes such a quest at the end of the frame, once everything has loaded.
    private static async Task NextFrame()
    {
        var tree = (SceneTree)Engine.GetMainLoop();
        await tree.ToSignal(tree, SceneTree.SignalName.ProcessFrame);
        await tree.ToSignal(tree, SceneTree.SignalName.ProcessFrame);
    }

    [TestCase]
    public async Task Load_WhenSavedOnTheLastObjective_CompletesTheQuestAfterwards()
    {
        // Arrange: an autosave on ObjectiveCompleted, which fires before the quest completes.
        var hunt = MakeHunt();
        var (tracker, _) = CreateTracker();
        Godot.Collections.Dictionary<string, Variant>? autosave = null;
        tracker.ObjectiveCompleted += (_, _) => autosave = tracker.Save();
        tracker.Start(hunt);
        tracker.Report("item_collected", "herb");
        tracker.Report("enemy_defeated", "wolf");
        tracker.Report("enemy_defeated", "wolf");
        var (restored, log) = CreateTracker(autoStart: false, hunt);

        // Act
        restored.Load(autosave.ShouldNotBeNull());
        var whileLoading = log.ToArray();
        await NextFrame();

        // Assert
        whileLoading.ShouldBe(["Changed"]);
        log.ShouldBe(["Changed", "Completed(hunt)", "Changed"]);
        restored.IsCompleted("hunt").ShouldBeTrue();
        restored.IsActive("hunt").ShouldBeFalse();

        tracker.Free();
        restored.Free();
    }

    [TestCase]
    public async Task Load_WhenATargetWasLoweredBelowTheProgress_CompletesTheQuest()
    {
        // Arrange
        var hunt = MakeHunt();
        var (tracker, _) = CreateTracker(autoStart: false, hunt);
        tracker.Start(hunt);
        tracker.Report("item_collected", "herb");
        tracker.Report("enemy_defeated", "wolf");
        var data = tracker.Save();
        hunt.Objectives[0].Target = 1;

        // Act
        tracker.Load(data);
        await NextFrame();

        // Assert
        tracker.IsCompleted("hunt").ShouldBeTrue();

        tracker.Free();
    }
}
