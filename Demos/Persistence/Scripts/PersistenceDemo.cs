using System;
using Godot;
using Ouranos.Foundry.Core.Types;
using Ouranos.Foundry.Features.Persistence.Nodes;
using Ouranos.Foundry.Features.ProceduralGeneration.Nodes;

namespace Ouranos.Foundry.Demos.Persistence;

/// <summary>
/// The game scene. Saves the procedural world (its blueprint and painted tiles) and the
/// player's position to one slot, with this scene's path in the metadata. Paint, roll a new
/// world, save, go back to the menu and continue: the menu loads the slot and the
/// <c>SaveManager</c> restores the saveables as this scene enters the tree. Nothing here
/// restores them.
/// </summary>
public partial class PersistenceDemo : Node2D
{
    private const string Slot = PersistenceMenu.Slot;

    [Export]
    public WorldGenerator? Generator { get; private set; }

    [Export]
    public Node2D? Player { get; private set; }

    [Export]
    public Label? StatusLabel { get; private set; }

    [Export]
    public Button? SaveButton { get; private set; }

    [Export]
    public Button? LoadButton { get; private set; }

    [Export]
    public Button? NewWorldButton { get; private set; }

    [Export]
    public Button? MenuButton { get; private set; }

    [Export]
    public Button? QuitButton { get; private set; }

    private SaveManager? _saves;

    public override void _Ready()
    {
        if (Generator is null)
        {
            GD.PushError("PersistenceDemo: Generator must be assigned.");
            return;
        }

        _saves = SaveManager.Find(GetTree());
        if (_saves is null)
        {
            // Run on its own (F6): the menu owns the manager, so start there.
            Callable.From(GoToMenu).CallDeferred();
            return;
        }

        _saves.Saved += OnSaved;
        _saves.Loaded += OnLoaded;
        _saves.SaveFailed += OnFailed;
        _saves.LoadFailed += OnFailed;

        Connect(SaveButton, SaveGame);
        Connect(LoadButton, LoadGame);
        Connect(NewWorldButton, NewWorld);
        Connect(MenuButton, GoToMenu);
        Connect(QuitButton, () => GetTree().Quit());

        // Open the console with ` (backtick).
        DebugCommands.Register(this, "save", "Save the game.", SaveGame);
        DebugCommands.Register(this, "load", "Load the save.", LoadGame);
        DebugCommands.Register(this, "new_world", "Generate a world from a new seed.", NewWorld);
        var generator = Generator;
        DebugWatches.Watch(this, "Seed", () => generator.WorldState.Seed);

        // The generator, a child, was restored before this ran.
        SetStatus($"Seed {Generator.WorldState.Seed}.");
    }

    public override void _ExitTree()
    {
        if (_saves is not null)
        {
            _saves.Saved -= OnSaved;
            _saves.Loaded -= OnLoaded;
            _saves.SaveFailed -= OnFailed;
            _saves.LoadFailed -= OnFailed;
        }
    }

    private void SaveGame()
    {
        // The world can be large, so it is encoded and written off the main thread. The
        // Saved and SaveFailed handlers report the result.
        _ = _saves?.SaveAsync(
            Slot,
            new()
            {
                [PersistenceMenu.SceneKey] = SceneFilePath,
                ["seed"] = Generator?.WorldState.Seed ?? 0,
            }
        );
    }

    private void LoadGame()
    {
        _saves?.Load(Slot);
    }

    private void NewWorld()
    {
        if (Generator is null)
        {
            return;
        }

        Generator.ResetBlueprint();
        Generator.WorldState.Seed = (ulong)DateTime.UtcNow.Ticks;
        Generator.GenerateBlueprint();
        SetStatus($"New world, seed {Generator.WorldState.Seed}. Not saved yet.");
    }

    private void GoToMenu()
    {
        GetTree().ChangeSceneToFile(PersistenceMenu.MenuScene);
    }

    private void OnSaved(string slot)
    {
        SetStatus($"Saved seed {Generator?.WorldState.Seed} to {_saves?.GetSlotPath(slot)}.");
    }

    private void OnLoaded(string slot)
    {
        var info = _saves?.GetSlotInfo(slot);
        SetStatus(
            $"Loaded the save from {info?.SavedAt.ToLocalTime():g}, seed {Generator?.WorldState.Seed}."
        );
    }

    private void OnFailed(string slot, string error)
    {
        SetStatus($"'{slot}' failed: {error}");
    }

    private void SetStatus(string text)
    {
        if (StatusLabel is not null)
        {
            StatusLabel.Text = text;
        }
    }

    private static void Connect(Button? button, Action action)
    {
        button?.Connect(BaseButton.SignalName.Pressed, Callable.From(action));
    }
}
