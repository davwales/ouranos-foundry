using Godot;
using Ouranos.Foundry.Features.SceneFlow.Nodes;

namespace Ouranos.Foundry.Demos.Launcher;

public partial class DemoLauncher : Control
{
    private static readonly (string Name, string ScenePath)[] Demos =
    [
        ("Audio", "res://Demos/Audio/Scenes/AudioDemo.tscn"),
        ("Dialogue", "res://Demos/Dialogue/Scenes/DialogueDemo.tscn"),
        ("Event Bus", "res://Demos/Events/Scenes/EventBusDemo.tscn"),
        ("Health", "res://Demos/Health/Scenes/HealthDemo.tscn"),
        ("Loot Tables", "res://Demos/LootTables/Scenes/LootTableDemo.tscn"),
        ("Persistence", "res://Demos/Persistence/Scenes/PersistenceDemo.tscn"),
        (
            "Procedural Generation",
            "res://Demos/ProceduralGeneration/Scenes/ProceduralGeneration.tscn"
        ),
        ("Scene Flow", "res://Demos/SceneFlow/Scenes/SceneFlowDemo.tscn"),
        ("Stats", "res://Demos/Stats/Scenes/StatsDemo.tscn"),
        ("State Machine", "res://Demos/StateMachine/Scenes/StateMachineDemo.tscn"),
        ("Status Effects", "res://Demos/StatusEffects/Scenes/StatusEffectsDemo.tscn"),
    ];

    [Export]
    public VBoxContainer? ButtonList { get; private set; }

    public override void _Ready()
    {
        if (ButtonList is null)
        {
            GD.PushError("DemoLauncher: ButtonList is not assigned.");
            return;
        }

        foreach (var (name, scenePath) in Demos)
        {
            var button = new Button { Text = name };
            button.Connect(
                BaseButton.SignalName.Pressed,
                Callable.From(() => ChangeScene(scenePath))
            );
            ButtonList.AddChild(button);
        }
    }

    private void ChangeScene(string scenePath)
    {
        // The project's SceneManager autoload fades between scenes.
        if (SceneManager.Find(GetTree()) is { } scenes)
        {
            scenes.ChangeScene(scenePath);
        }
        else
        {
            GetTree().ChangeSceneToFile(scenePath);
        }
    }
}
