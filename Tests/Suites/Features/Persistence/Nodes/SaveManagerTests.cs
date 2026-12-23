using System;
using System.Collections.Generic;
using System.IO;
using System.Threading.Tasks;
using GdUnit4;
using Godot;
using Ouranos.Foundry.Core.Types;
using Ouranos.Foundry.Features.Health.Nodes;
using Ouranos.Foundry.Features.Persistence.Nodes;
using Shouldly;

namespace Ouranos.Foundry.Tests.Features.Persistence.Nodes;

[TestSuite]
[RequireGodotRuntime]
public class SaveManagerTests
{
    private const string Slot = "slot1";

    // Each test saves into a directory of its own, in the tree so groups and paths work.
    private static (Node root, T manager, string directory) CreateManager<T>(int version = 1)
        where T : SaveManager, new()
    {
        var directory = $"user://save_manager_tests/{Guid.NewGuid():N}";
        var root = new Node { Name = $"Root{Guid.NewGuid():N}" };
        var manager = new T()
            .With(SaveManager.PropertyName.SaveDirectory, directory)
            .With(SaveManager.PropertyName.Version, version);
        root.AddChild(manager);
        ((SceneTree)Engine.GetMainLoop()).Root.AddChild(root);
        return (root, manager, directory);
    }

    private static (Node root, SaveManager manager, string directory) CreateManager(int version = 1)
    {
        return CreateManager<SaveManager>(version);
    }

    private static SampleSaveable AddSaveable(Node root, string name, string key = "")
    {
        var saveable = new SampleSaveable { Name = name, SaveKey = key };
        saveable.AddToGroup(SaveManager.DefaultSaveGroup);
        root.AddChild(saveable);
        return saveable;
    }

    private static void Cleanup(Node root, string directory)
    {
        root.Free();
        var path = ProjectSettings.GlobalizePath(directory);
        if (Directory.Exists(path))
        {
            Directory.Delete(path, recursive: true);
        }
    }

    [TestCase]
    public void SaveAndLoad_WithAnEmptySaveGroup_TouchOnlyRegisteredSaveables()
    {
        // Arrange
        var (root, settings, directory) = CreateManager();
        settings.With(SaveManager.PropertyName.SaveGroup, "");
        var gameState = AddSaveable(root, "Player", "player");
        var volumes = new SampleSaveable { SaveKey = "audio", Count = 3 };
        settings.Register(volumes);
        gameState.Count = 10;

        // Act
        settings.Save(Slot).ShouldBeTrue();
        var saved = File.ReadAllText(ProjectSettings.GlobalizePath(settings.GetSlotPath(Slot)));
        gameState.Count = 20;
        volumes.Count = 0;
        settings.Load(Slot).ShouldBeTrue();

        // Assert
        saved.ShouldContain("audio");
        saved.ShouldNotContain("player");
        volumes.Count.ShouldBe(3);
        gameState.Count.ShouldBe(20);

        volumes.Free();
        Cleanup(root, directory);
    }

    [TestCase]
    public void Load_AfterSave_RestoresEveryValueWithItsType()
    {
        // Arrange
        var (root, manager, directory) = CreateManager();
        var saveable = AddSaveable(root, "Player", "player");
        saveable.Count = 7;
        saveable.Ratio = 2f;
        saveable.Label = "hero";
        saveable.Cell = new Vector2I(-3, 4);
        saveable.Values = [1, 2, 3];
        manager.Save(Slot).ShouldBeTrue();
        saveable.Count = 0;
        saveable.Ratio = 0f;
        saveable.Label = "";
        saveable.Cell = Vector2I.Zero;
        saveable.Values = [];

        // Act
        var loaded = manager.Load(Slot);

        // Assert
        loaded.ShouldBeTrue();
        saveable.Count.ShouldBe(7);
        saveable.Ratio.ShouldBe(2f);
        saveable.Label.ShouldBe("hero");
        saveable.Cell.ShouldBe(new Vector2I(-3, 4));
        saveable.Values.ShouldBe([1, 2, 3]);

        Cleanup(root, directory);
    }

    [TestCase]
    public void Save_WithAnEmptySaveKey_KeysTheNodeByItsPath()
    {
        // Arrange
        var (root, manager, directory) = CreateManager();
        var saveable = AddSaveable(root, "Unkeyed");
        saveable.Count = 5;
        manager.Save(Slot);
        saveable.Free();
        var other = new SampleSaveable { Name = "Unkeyed" };
        root.AddChild(other);

        // Act
        var restored = manager.Restore(other);

        // Assert
        restored.ShouldBeTrue();
        other.Count.ShouldBe(5);

        Cleanup(root, directory);
    }

    [TestCase]
    public void Load_WithARegisteredSaveable_RestoresIt()
    {
        // Arrange
        var (root, manager, directory) = CreateManager();
        var settings = new Settings { Volume = 0.25 };
        manager.Register(settings);
        manager.Save(Slot);
        settings.Volume = 1;

        // Act
        manager.Load(Slot);

        // Assert
        settings.Volume.ShouldBe(0.25);

        manager.Unregister(settings);
        Cleanup(root, directory);
    }

    [TestCase]
    public void Save_WhenASaveableIsAbsent_KeepsItsEntryFromTheLastLoad()
    {
        // Arrange
        var (root, manager, directory) = CreateManager();
        var level1 = AddSaveable(root, "Level1", "level1");
        var level2 = AddSaveable(root, "Level2", "level2");
        level1.Count = 1;
        level2.Count = 2;
        manager.Save(Slot);
        level2.Free();
        manager.Load(Slot);
        level1.Count = 10;

        // Act
        manager.Save(Slot);

        // Assert
        manager.ClearData();
        manager.Load(Slot);
        var returning = AddSaveable(root, "Level2Again", "level2");
        manager.Restore(returning).ShouldBeTrue();
        returning.Count.ShouldBe(2);
        level1.Count.ShouldBe(10);

        Cleanup(root, directory);
    }

    [TestCase]
    public void Load_WhenASaveableHasNoEntry_LeavesItAlone()
    {
        // Arrange
        var (root, manager, directory) = CreateManager();
        manager.Save(Slot);
        var late = AddSaveable(root, "Late", "late");
        late.Count = 3;

        // Act
        var loaded = manager.Load(Slot);

        // Assert
        loaded.ShouldBeTrue();
        late.Count.ShouldBe(3);
        late.LoadCount.ShouldBe(0);

        Cleanup(root, directory);
    }

    [TestCase]
    public void Save_WhenASaveableThrows_KeepsThePreviousSaveAndReportsFailure()
    {
        // Arrange
        var (root, manager, directory) = CreateManager();
        var saveable = AddSaveable(root, "Player", "player");
        saveable.Count = 1;
        manager.Save(Slot);
        saveable.Count = 2;
        saveable.ThrowOnSave = true;
        var failures = new List<string>();
        void OnFailed(string slot, string error)
        {
            failures.Add(error);
        }

        manager.SaveFailed += OnFailed;

        // Act
        var saved = manager.Save(Slot);

        // Assert
        saved.ShouldBeFalse();
        failures.ShouldBe(["Save exploded."]);
        saveable.ThrowOnSave = false;
        manager.Load(Slot);
        saveable.Count.ShouldBe(1);
        Directory
            .GetFiles(ProjectSettings.GlobalizePath(directory))
            .ShouldBe([ProjectSettings.GlobalizePath(manager.GetSlotPath(Slot))]);

        manager.SaveFailed -= OnFailed;
        Cleanup(root, directory);
    }

    [TestCase]
    public void Load_WhenOneSaveableThrows_LoadsTheOthersAndReportsFailure()
    {
        // Arrange
        var (root, manager, directory) = CreateManager();
        var broken = AddSaveable(root, "Broken", "broken");
        var healthy = AddSaveable(root, "Healthy", "healthy");
        healthy.Count = 4;
        manager.Save(Slot);
        healthy.Count = 0;
        broken.ThrowOnLoad = true;
        var failures = new List<string>();
        void OnFailed(string slot, string error)
        {
            failures.Add(error);
        }

        manager.LoadFailed += OnFailed;

        // Act
        var loaded = manager.Load(Slot);

        // Assert
        loaded.ShouldBeFalse();
        healthy.Count.ShouldBe(4);
        failures.ShouldBe(["broken: Load exploded."]);

        manager.LoadFailed -= OnFailed;
        Cleanup(root, directory);
    }

    [TestCase]
    public void Load_FromAnOlderVersion_MigratesTheDataFirst()
    {
        // Arrange
        var (oldRoot, oldManager, directory) = CreateManager();
        AddSaveable(oldRoot, "Player", "player").Label = "hero";
        oldManager.Save(Slot);
        oldRoot.Free();
        var (root, manager, _) = CreateManager<MigratingSaveManager>(version: 2);
        manager.With(SaveManager.PropertyName.SaveDirectory, directory);
        var saveable = AddSaveable(root, "Player", "player");

        // Act
        var loaded = manager.Load(Slot);

        // Assert
        loaded.ShouldBeTrue();
        manager.MigratedFrom.ShouldBe(1);
        saveable.Label.ShouldBe("migrated hero");

        Cleanup(root, directory);
    }

    [TestCase]
    public void Load_FromTheSameVersion_DoesNotMigrate()
    {
        // Arrange
        var (root, manager, directory) = CreateManager<MigratingSaveManager>(version: 2);
        AddSaveable(root, "Player", "player").Label = "hero";
        manager.Save(Slot);

        // Act
        manager.Load(Slot);

        // Assert
        manager.MigratedFrom.ShouldBeNull();

        Cleanup(root, directory);
    }

    [TestCase]
    public void Load_FromANewerVersion_FailsWithoutLoading()
    {
        // Arrange
        var (newRoot, newManager, directory) = CreateManager(version: 3);
        AddSaveable(newRoot, "Player", "player").Count = 9;
        newManager.Save(Slot);
        newRoot.Free();
        var (root, manager, _) = CreateManager(version: 2);
        manager.With(SaveManager.PropertyName.SaveDirectory, directory);
        var saveable = AddSaveable(root, "Player", "player");

        // Act
        var loaded = manager.Load(Slot);

        // Assert
        loaded.ShouldBeFalse();
        saveable.LoadCount.ShouldBe(0);

        Cleanup(root, directory);
    }

    [TestCase]
    public void Load_WhenTheFileIsCorrupt_FailsWithoutLoading()
    {
        // Arrange
        var (root, manager, directory) = CreateManager();
        var saveable = AddSaveable(root, "Player", "player");
        manager.Save(Slot);
        File.WriteAllText(ProjectSettings.GlobalizePath(manager.GetSlotPath(Slot)), "{ nope");

        // Act
        var loaded = manager.Load(Slot);

        // Assert
        loaded.ShouldBeFalse();
        saveable.LoadCount.ShouldBe(0);

        Cleanup(root, directory);
    }

    [TestCase]
    public void Load_WhenTheSlotIsEmpty_ReportsFailure()
    {
        // Arrange
        var (root, manager, directory) = CreateManager();
        var failures = new List<string>();
        void OnFailed(string slot, string error)
        {
            failures.Add(slot);
        }

        manager.LoadFailed += OnFailed;

        // Act
        var loaded = manager.Load("missing");

        // Assert
        loaded.ShouldBeFalse();
        failures.ShouldBe(["missing"]);

        manager.LoadFailed -= OnFailed;
        Cleanup(root, directory);
    }

    [TestCase]
    public void Save_WithAnInvalidSlotName_Fails()
    {
        // Arrange
        var (root, manager, directory) = CreateManager();

        // Act
        var saved = manager.Save("../escape");

        // Assert
        saved.ShouldBeFalse();
        Directory.Exists(ProjectSettings.GlobalizePath(directory)).ShouldBeFalse();

        Cleanup(root, directory);
    }

    [TestCase]
    public void GetSlotInfo_AfterSave_ReturnsTheHeaderAndMetadata()
    {
        // Arrange
        var (root, manager, directory) = CreateManager(version: 4);
        var before = DateTime.UtcNow.AddSeconds(-1);
        manager.Save(Slot, new() { ["location"] = "Harbor" });

        // Act
        var info = manager.GetSlotInfo(Slot);

        // Assert
        info.ShouldNotBeNull();
        info.Slot.ShouldBe(Slot);
        info.Version.ShouldBe(4);
        info.SavedAt.ShouldBeGreaterThan(before);
        info.Metadata["location"].AsString().ShouldBe("Harbor");
        manager.GetSlotInfo("missing").ShouldBeNull();

        Cleanup(root, directory);
    }

    [TestCase]
    public void Slots_AfterSavingAndDeleting_AreListedAndRemoved()
    {
        // Arrange
        var (root, manager, directory) = CreateManager();
        manager.GetSlots().ShouldBeEmpty();
        manager.Save("b");
        manager.Save("a");

        // Act
        var listed = manager.GetSlots();
        var deleted = manager.DeleteSave("a");

        // Assert
        listed.ShouldBe(["a", "b"]);
        deleted.ShouldBeTrue();
        manager.HasSave("a").ShouldBeFalse();
        manager.HasSave("b").ShouldBeTrue();
        manager.DeleteSave("a").ShouldBeFalse();

        Cleanup(root, directory);
    }

    [TestCase]
    public void RestoreOnEnter_WhenAGroupNodeEntersTheTree_RestoresItAfterItsReady()
    {
        // Arrange
        var (root, manager, directory) = CreateRestoringManager();
        var health = AddHealth(root);
        health.SetHealth(70f);
        manager.Save(Slot).ShouldBeTrue();
        health.Free();
        manager.Load(Slot).ShouldBeTrue();

        // Act: _Ready sets the fresh component to full health; the restore must come after.
        var restored = AddHealth(root);

        // Assert
        restored.CurrentHealth.ShouldBe(70f);

        Cleanup(root, directory);
    }

    [TestCase]
    public void RestoreOnEnter_WhenANodeReentersTheTree_LeavesItsNewerStateAlone()
    {
        // Arrange
        var (root, manager, directory) = CreateRestoringManager();
        var saveable = AddSaveable(root, "Player", "player");
        saveable.Count = 1;
        manager.Save(Slot);
        saveable.Count = 2;

        // Act
        root.RemoveChild(saveable);
        root.AddChild(saveable);

        // Assert
        saveable.Count.ShouldBe(2);

        Cleanup(root, directory);
    }

    [TestCase]
    public void RestoreOnEnter_WhenOff_LeavesEnteringNodesAlone()
    {
        // Arrange
        var (root, manager, directory) = CreateManager();
        AddSaveable(root, "Player", "player").Count = 1;
        manager.Save(Slot);
        root.GetNode("Player").Free();

        // Act
        var entered = AddSaveable(root, "Player", "player");

        // Assert
        entered.LoadCount.ShouldBe(0);

        Cleanup(root, directory);
    }

    [TestCase]
    public void RestoreAll_AfterStateChanged_AppliesTheHeldDataWithoutAFile()
    {
        // Arrange
        var (root, manager, directory) = CreateManager();
        var saveable = AddSaveable(root, "Player", "player");
        saveable.Count = 1;
        manager.Save(Slot);
        manager.DeleteSave(Slot);
        saveable.Count = 2;

        // Act
        var restored = manager.RestoreAll();

        // Assert
        restored.ShouldBeTrue();
        saveable.Count.ShouldBe(1);

        Cleanup(root, directory);
    }

    [TestCase]
    public void Capture_WhenTheSaveableLeavesAndReturns_RestoresTheCapturedStateWithoutAFile()
    {
        // Arrange
        var (root, manager, directory) = CreateManager();
        var saveable = AddSaveable(root, "Chest", "chest");
        saveable.Count = 3;

        // Act
        var captured = manager.Capture();
        saveable.Free();
        var returned = AddSaveable(root, "Chest", "chest");
        var restored = manager.Restore(returned);

        // Assert
        captured.ShouldBeTrue();
        restored.ShouldBeTrue();
        returned.Count.ShouldBe(3);
        manager.HasSave(Slot).ShouldBeFalse();

        Cleanup(root, directory);
    }

    [TestCase]
    public void Forget_WithAHeldEntry_DropsItFromLaterSaves()
    {
        // Arrange
        var (root, manager, directory) = CreateManager();
        var enemy = AddSaveable(root, "Enemy", "enemy");
        manager.Save(Slot);
        enemy.Free();

        // Act
        var forgotten = manager.Forget("enemy");
        manager.Save(Slot);

        // Assert
        forgotten.ShouldBeTrue();
        manager.Forget("enemy").ShouldBeFalse();
        File.ReadAllText(ProjectSettings.GlobalizePath(manager.GetSlotPath(Slot)))
            .ShouldNotContain("enemy");

        Cleanup(root, directory);
    }

    [TestCase]
    public void ForgetNode_WithSaveablesInAndUnderIt_DropsTheirEntriesOnly()
    {
        // Arrange
        var (root, manager, directory) = CreateManager();
        var enemy = AddSaveable(root, "Enemy");
        AddSaveable(enemy, "Stats", "enemy_stats");
        AddScriptSaveable(AddHealth(enemy));
        var player = AddSaveable(root, "Player");
        manager.Capture();

        // Act
        var forgotten = manager.ForgetNode(enemy);

        // Assert
        forgotten.ShouldBeTrue();
        manager.Forget(enemy.GetPath()).ShouldBeFalse();
        manager.Forget("enemy_stats").ShouldBeFalse();
        manager.Forget(enemy.GetNode("Health").GetPath()).ShouldBeFalse();
        manager.Forget("chest").ShouldBeFalse();
        manager.Forget(player.GetPath()).ShouldBeTrue();
        manager.ForgetNode(enemy).ShouldBeFalse();

        Cleanup(root, directory);
    }

    [TestCase]
    public void RestoreOnEnter_WhenAForgottenNodeIsReplaced_LeavesTheNextOneAlone()
    {
        // Arrange
        var (root, manager, directory) = CreateRestoringManager();
        var health = AddHealth(root);
        health.SetHealth(10f);
        manager.Save(Slot).ShouldBeTrue();

        // Act
        manager.ForgetNode(health);
        health.Free();
        var next = AddHealth(root);

        // Assert
        next.CurrentHealth.ShouldBe(next.MaxHealth);

        Cleanup(root, directory);
    }

    [TestCase]
    public void Load_WhenASpawnerRespawnsByName_RestoresEachSpawnedNode()
    {
        // Arrange: loading while the enemies are there, hurt further since the save.
        var (root, manager, directory) = CreateRestoringManager();
        var spawner = new Spawner(root);
        manager.Register(spawner);
        var first = spawner.Spawn("Enemy0");
        first.SetHealth(10f);
        spawner.Spawn("Enemy1").SetHealth(60f);
        manager.Save(Slot).ShouldBeTrue();
        first.SetHealth(5f);

        // Act
        manager.Load(Slot).ShouldBeTrue();

        // Assert
        var restored = root.GetNode<HealthComponent>("Enemy0/Health");
        restored.ShouldNotBe(first);
        restored.CurrentHealth.ShouldBe(10f);
        root.GetNode<HealthComponent>("Enemy1/Health").CurrentHealth.ShouldBe(60f);

        Cleanup(root, directory);
    }

    [TestCase]
    public void Find_WithAManagerInTheTree_ReturnsIt()
    {
        // Arrange
        var (root, manager, directory) = CreateManager();

        // Act
        var found = SaveManager.Find(root.GetTree());

        // Assert
        found.ShouldBe(manager);

        Cleanup(root, directory);
    }

    [TestCase]
    public void SaveAndLoad_WithAGDScriptNode_UseItsSaveAndLoadMethods()
    {
        // Arrange
        var (root, manager, directory) = CreateManager();
        var chest = AddScriptSaveable(root);
        chest.Set("coins", 12);
        manager.Save(Slot).ShouldBeTrue();
        var saved = File.ReadAllText(ProjectSettings.GlobalizePath(manager.GetSlotPath(Slot)));
        chest.Set("coins", 0);

        // Act
        var loaded = manager.Load(Slot);

        // Assert
        loaded.ShouldBeTrue();
        saved.ShouldContain("s:chest");
        chest.Get("coins").AsInt32().ShouldBe(12);

        Cleanup(root, directory);
    }

    [TestCase]
    public void GetSlotHeader_AfterSave_ReturnsTheHeaderAsADictionary()
    {
        // Arrange
        var (root, manager, directory) = CreateManager(version: 3);
        manager.Save(Slot, new() { ["scene"] = "res://forest.tscn" });

        // Act
        var header = manager.GetSlotHeader(Slot);
        var missing = manager.GetSlotHeader("empty");

        // Assert
        header["version"].AsInt32().ShouldBe(3);
        header["saved_at"].AsInt64().ShouldBeGreaterThan(0);
        header["metadata"].AsGodotDictionary()["scene"].AsString().ShouldBe("res://forest.tscn");
        missing.ShouldBeEmpty();

        Cleanup(root, directory);
    }

    [TestCase]
    public void HasSaveAndDeleteSave_WithAnInvalidSlotName_ReturnFalse()
    {
        // Arrange
        var (root, manager, directory) = CreateManager();

        // Act
        var has = manager.HasSave("../escape");
        var deleted = manager.DeleteSave("");

        // Assert
        has.ShouldBeFalse();
        deleted.ShouldBeFalse();

        Cleanup(root, directory);
    }

    // ---- Background saves, the header line and backups ----

    private static string GlobalPath(SaveManager manager)
    {
        return ProjectSettings.GlobalizePath(manager.GetSlotPath(Slot));
    }

    [TestCase]
    public async Task SaveAsync_WritesTheSlotAndEmitsSavedOnTheMainThread()
    {
        // Arrange
        var (root, manager, directory) = CreateManager();
        var saveable = AddSaveable(root, "Player", "player");
        saveable.Count = 7;
        var mainThread = System.Environment.CurrentManagedThreadId;
        var savedOnThread = -1;
        manager.Saved += _ => savedOnThread = System.Environment.CurrentManagedThreadId;

        // Act
        var pending = manager.SaveAsync(Slot);
        saveable.Count = 0;
        var saved = await pending;
        var loaded = manager.Load(Slot);

        // Assert
        saved.ShouldBeTrue();
        savedOnThread.ShouldBe(mainThread);
        loaded.ShouldBeTrue();
        saveable.Count.ShouldBe(7);

        Cleanup(root, directory);
    }

    [TestCase]
    public void Load_WhileBackgroundSavesAreInFlight_SeesTheLastOne()
    {
        // Arrange
        var (root, manager, directory) = CreateManager();
        var saveable = AddSaveable(root, "Player", "player");

        // Act
        for (var count = 1; count <= 5; count++)
        {
            saveable.Count = count;
            _ = manager.SaveAsync(Slot);
        }

        saveable.Count = 0;
        var loaded = manager.Load(Slot);

        // Assert
        loaded.ShouldBeTrue();
        saveable.Count.ShouldBe(5);

        Cleanup(root, directory);
    }

    [TestCase]
    public async Task SaveAsync_WhenASaveableThrows_ReportsFailureWithoutWriting()
    {
        // Arrange
        var (root, manager, directory) = CreateManager();
        AddSaveable(root, "Player", "player").ThrowOnSave = true;
        var failures = new List<string>();
        manager.SaveFailed += (slot, _) => failures.Add(slot);

        // Act
        var saved = await manager.SaveAsync(Slot);

        // Assert
        saved.ShouldBeFalse();
        failures.ShouldBe([Slot]);
        manager.HasSave(Slot).ShouldBeFalse();

        Cleanup(root, directory);
    }

    [TestCase]
    public void GetSlotInfo_ReadsTheHeaderLineWithoutTheBody()
    {
        // Arrange
        var (root, manager, directory) = CreateManager(version: 3);
        AddSaveable(root, "Player", "player");
        manager.Save(Slot, new() { ["location"] = "Harbour" });
        var path = GlobalPath(manager);
        var headerLine = File.ReadAllLines(path)[0];
        File.WriteAllText(path, headerLine + "\n{ not a save");

        // Act
        var info = manager.GetSlotInfo(Slot);

        // Assert
        info.ShouldNotBeNull();
        info.Version.ShouldBe(3);
        info.Metadata["location"].AsString().ShouldBe("Harbour");
        info.IsBackup.ShouldBeFalse();

        Cleanup(root, directory);
    }

    [TestCase]
    public void LoadAndGetSlotInfo_WithAFormat1File_StillReadIt()
    {
        // Arrange: format 1 had no header line, only the body.
        var (root, manager, directory) = CreateManager();
        var saveable = AddSaveable(root, "Player", "player");
        saveable.Count = 7;
        manager.Save(Slot, new() { ["location"] = "Harbour" });
        var path = GlobalPath(manager);
        File.WriteAllText(path, File.ReadAllLines(path)[1].Replace("\"format\":2", "\"format\":1"));
        saveable.Count = 0;

        // Act
        var info = manager.GetSlotInfo(Slot);
        var loaded = manager.Load(Slot);

        // Assert
        info.ShouldNotBeNull();
        info.Metadata["location"].AsString().ShouldBe("Harbour");
        loaded.ShouldBeTrue();
        saveable.Count.ShouldBe(7);

        Cleanup(root, directory);
    }

    [TestCase]
    public void Load_WhenTheFileIsCorruptAndThereIsABackup_LoadsTheBackup()
    {
        // Arrange
        var (root, manager, directory) = CreateManager();
        var saveable = AddSaveable(root, "Player", "player");
        saveable.Count = 1;
        manager.Save(Slot, new() { ["location"] = "Harbour" });
        saveable.Count = 2;
        manager.Save(Slot, new() { ["location"] = "Castle" });
        File.WriteAllText(GlobalPath(manager), "{ nope");

        // Act
        var info = manager.GetSlotInfo(Slot);
        var loaded = manager.Load(Slot);

        // Assert
        info.ShouldNotBeNull();
        info.IsBackup.ShouldBeTrue();
        info.Metadata["location"].AsString().ShouldBe("Harbour");
        loaded.ShouldBeTrue();
        saveable.Count.ShouldBe(1);

        Cleanup(root, directory);
    }

    [TestCase]
    public void Save_WithKeepBackupOff_WritesNoBackup()
    {
        // Arrange
        var (root, manager, directory) = CreateManager();
        manager.With(SaveManager.PropertyName.KeepBackup, false);
        AddSaveable(root, "Player", "player");

        // Act
        manager.Save(Slot);
        manager.Save(Slot);

        // Assert
        File.Exists(GlobalPath(manager) + ".bak").ShouldBeFalse();

        Cleanup(root, directory);
    }

    [TestCase]
    public void DeleteSave_RemovesTheBackupToo()
    {
        // Arrange
        var (root, manager, directory) = CreateManager();
        AddSaveable(root, "Player", "player");
        manager.Save(Slot);
        manager.Save(Slot);
        var backup = GlobalPath(manager) + ".bak";
        var hadBackup = File.Exists(backup);

        // Act
        var deleted = manager.DeleteSave(Slot);

        // Assert
        hadBackup.ShouldBeTrue();
        deleted.ShouldBeTrue();
        File.Exists(backup).ShouldBeFalse();
        manager.GetSlots().ShouldBeEmpty();

        Cleanup(root, directory);
    }

    private static (Node root, SaveManager manager, string directory) CreateRestoringManager()
    {
        var (root, manager, directory) = CreateManager();
        // Set before the manager enters the tree, as the scene loader does.
        root.RemoveChild(manager);
        manager.With(SaveManager.PropertyName.RestoreOnEnter, true);
        root.AddChild(manager);
        return (root, manager, directory);
    }

    private static HealthComponent AddHealth(Node root)
    {
        var health = new HealthComponent { Name = "Health" };
        health.AddToGroup(SaveManager.DefaultSaveGroup);
        root.AddChild(health);
        return health;
    }

    private static Node AddScriptSaveable(Node root)
    {
        var script = new GDScript
        {
            SourceCode = """
                extends Node

                var save_key := "chest"
                var coins := 0

                func save() -> Dictionary:
                    return {"coins": coins}

                func load(data: Dictionary) -> void:
                    coins = data["coins"]
                """,
        };
        script.Reload();
        var node = new Node { Name = "Chest" };
        node.SetScript(script);
        node.AddToGroup(SaveManager.DefaultSaveGroup);
        root.AddChild(node);
        return node;
    }

    // ---- Saveables that hand over their own containers ----

    [TestCase]
    public void RestoreAll_WhenASaveableReturnedItsLiveArray_BringsBackTheSavedItems()
    {
        // Arrange
        var (root, manager, directory) = CreateManager();
        var inventory = new LiveInventory { Items = ["sword"] };
        manager.Register(inventory);
        manager.Save(Slot).ShouldBeTrue();

        // Act: twice, because loading must not hand out the held array either.
        inventory.Items.Add("gold");
        manager.RestoreAll().ShouldBeTrue();
        var first = inventory.Items.ToString();
        inventory.Items.Add("gems");
        manager.RestoreAll().ShouldBeTrue();

        // Assert
        first.ShouldBe("[\"sword\"]");
        inventory.Items.ToString().ShouldBe("[\"sword\"]");

        Cleanup(root, directory);
    }

    [TestCase]
    public void RestoreAll_AfterLoad_BringsBackTheLoadedItems()
    {
        // Arrange
        var (root, manager, directory) = CreateManager();
        var inventory = new LiveInventory { Items = ["sword"] };
        manager.Register(inventory);
        manager.Save(Slot).ShouldBeTrue();
        manager.Load(Slot).ShouldBeTrue();

        // Act
        inventory.Items.Add("gold");
        manager.RestoreAll().ShouldBeTrue();

        // Assert
        inventory.Items.ToString().ShouldBe("[\"sword\"]");

        Cleanup(root, directory);
    }

    [TestCase]
    public void RestoreAll_AfterCapture_BringsBackTheCapturedItems()
    {
        // Arrange
        var (root, manager, directory) = CreateManager();
        var inventory = new LiveInventory { Items = ["sword"] };
        manager.Register(inventory);
        manager.Capture().ShouldBeTrue();

        // Act
        inventory.Items.Add("gold");
        manager.RestoreAll().ShouldBeTrue();

        // Assert
        inventory.Items.ToString().ShouldBe("[\"sword\"]");

        Cleanup(root, directory);
    }

    [TestCase]
    public async Task SaveAsync_WhenTheGameGoesOnMeanwhile_WritesTheStateItWasAskedFor()
    {
        // Arrange
        var (root, manager, directory) = CreateManager();
        var inventory = new LiveInventory { Items = ["sword"] };
        manager.Register(inventory);
        var metadata = new Godot.Collections.Dictionary<string, Variant> { ["level"] = 1 };

        // Act
        var saving = manager.SaveAsync(Slot, metadata);
        inventory.Items.Add("gold");
        metadata["level"] = 2;
        manager.Capture();
        (await saving).ShouldBeTrue();
        manager.Load(Slot).ShouldBeTrue();

        // Assert
        inventory.Items.ToString().ShouldBe("[\"sword\"]");
        manager.GetSlotInfo(Slot).ShouldNotBeNull().Metadata["level"].AsInt32().ShouldBe(1);

        Cleanup(root, directory);
    }

    // Saves the array it plays with and keeps the one it is given, as a script easily does.
    // The README's recipe for spawned nodes.
    private sealed class Spawner(Node root) : ISaveable
    {
        private readonly List<string> _names = [];

        public string SaveKey => "spawner";

        public HealthComponent Spawn(string name)
        {
            _names.Add(name);
            var enemy = new Node { Name = name };
            root.AddChild(enemy);
            return AddHealth(enemy);
        }

        public Godot.Collections.Dictionary<string, Variant> Save()
        {
            return new() { ["names"] = _names.ToArray() };
        }

        public void Load(Godot.Collections.Dictionary<string, Variant> data)
        {
            foreach (var name in _names)
            {
                var enemy = root.GetNode(name);
                root.RemoveChild(enemy);
                enemy.QueueFree();
            }

            _names.Clear();
            foreach (var name in data["names"].AsStringArray())
            {
                Spawn(name);
            }
        }
    }

    private sealed class LiveInventory : ISaveable
    {
        public Godot.Collections.Array Items { get; set; } = [];

        public string SaveKey => "inventory";

        public Godot.Collections.Dictionary<string, Variant> Save()
        {
            return new() { ["items"] = Items };
        }

        public void Load(Godot.Collections.Dictionary<string, Variant> data)
        {
            Items = data["items"].AsGodotArray();
        }
    }

    private sealed class Settings : ISaveable
    {
        public double Volume { get; set; }

        public string SaveKey => "settings";

        public Godot.Collections.Dictionary<string, Variant> Save()
        {
            return new() { ["volume"] = Volume };
        }

        public void Load(Godot.Collections.Dictionary<string, Variant> data)
        {
            Volume = data["volume"].AsDouble();
        }
    }
}
