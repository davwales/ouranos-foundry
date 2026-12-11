using System;
using Godot;
using Ouranos.Foundry.Features.Persistence.Nodes;

namespace Ouranos.Foundry.Demos.Persistence;

/// <summary>
/// The demo's entry scene: a menu that loads the slot and then changes to the scene named in
/// its metadata. The <c>SaveManager</c> has <c>RestoreOnEnter</c> on, so the game scene's
/// saveables pick up their state as they enter the tree, with no code in that scene. A real
/// game registers the manager scene as an autoload; the demo adds it to the root instead, so
/// the other demos run without it.
/// </summary>
public partial class PersistenceMenu : Control
{
    public const string Slot = "demo";
    public const string SceneKey = "scene";
    public const string MenuScene = "res://Demos/Persistence/Scenes/PersistenceMenu.tscn";
    private const string GameScene = "res://Demos/Persistence/Scenes/PersistenceDemo.tscn";

    [Export]
    public PackedScene? SaveManagerScene { get; private set; }

    [Export]
    public Label? StatusLabel { get; private set; }

    [Export]
    public Button? ContinueButton { get; private set; }

    [Export]
    public Button? NewGameButton { get; private set; }

    [Export]
    public Button? DeleteButton { get; private set; }

    [Export]
    public Button? QuitButton { get; private set; }

    private SaveManager? _saves;

    public override void _Ready()
    {
        _saves = SaveManager.Find(GetTree());
        if (_saves is null)
        {
            if (SaveManagerScene is null)
            {
                GD.PushError("PersistenceMenu: SaveManagerScene is not assigned.");
                return;
            }

            _saves = SaveManagerScene.Instantiate<SaveManager>();
            // The root is still adding this scene.
            GetTree().Root.CallDeferred(Node.MethodName.AddChild, _saves);
        }

        Connect(ContinueButton, Continue);
        Connect(NewGameButton, NewGame);
        Connect(DeleteButton, DeleteSave);
        Connect(QuitButton, () => GetTree().Quit());
        Refresh();
    }

    private void Continue()
    {
        // The header says where the game was saved; Load holds the data for that scene's nodes.
        if (
            _saves?.GetSlotInfo(Slot) is { } info
            && info.Metadata.TryGetValue(SceneKey, out var scene)
            && _saves.Load(Slot)
        )
        {
            GetTree().ChangeSceneToFile(scene.AsString());
        }
    }

    private void NewGame()
    {
        _saves?.ClearData();
        GetTree().ChangeSceneToFile(GameScene);
    }

    private void DeleteSave()
    {
        _saves?.DeleteSave(Slot);
        Refresh();
    }

    private void Refresh()
    {
        var info = _saves?.GetSlotInfo(Slot);
        if (ContinueButton is not null)
        {
            ContinueButton.Disabled = info is null;
        }

        if (StatusLabel is not null)
        {
            StatusLabel.Text = info is null
                ? "No save yet."
                : $"Saved {info.SavedAt.ToLocalTime():g}, seed {info.Metadata["seed"]}."
                    + (info.IsBackup ? " The latest save is damaged; this is its backup." : "");
        }
    }

    private static void Connect(Button? button, Action action)
    {
        button?.Connect(BaseButton.SignalName.Pressed, Callable.From(action));
    }
}
