using Godot;
using Ouranos.Foundry.Features.SceneFlow.Nodes;

namespace Ouranos.Foundry.Demos.Launcher;

public partial class DemoLauncher : Control
{
    private static readonly (string Name, string ScenePath)[] Demos =
    [
        ("Abilities", "res://Demos/Abilities/Scenes/AbilitiesDemo.tscn"),
        ("Audio", "res://Demos/Audio/Scenes/AudioDemo.tscn"),
        ("Camera 2D", "res://Demos/Camera/Scenes/CameraDemo2D.tscn"),
        ("Camera 3D", "res://Demos/Camera/Scenes/CameraDemo3D.tscn"),
        (
            "Character Controllers",
            "res://Demos/CharacterControllers/Scenes/CharacterControllersDemo.tscn"
        ),
        ("Combat 2D", "res://Demos/Combat/Scenes/CombatDemo2D.tscn"),
        ("Combat 3D", "res://Demos/Combat/Scenes/CombatDemo3D.tscn"),
        ("Dialogue", "res://Demos/Dialogue/Scenes/DialogueDemo.tscn"),
        ("Event Bus", "res://Demos/Events/Scenes/EventBusDemo.tscn"),
        ("Health", "res://Demos/Health/Scenes/HealthDemo.tscn"),
        ("Interaction 2D", "res://Demos/Interaction/Scenes/InteractionDemo2D.tscn"),
        ("Interaction 3D", "res://Demos/Interaction/Scenes/InteractionDemo3D.tscn"),
        ("Loot Tables", "res://Demos/LootTables/Scenes/LootTableDemo.tscn"),
        ("Persistence", "res://Demos/Persistence/Scenes/PersistenceMenu.tscn"),
        ("Pooling", "res://Demos/Pooling/Scenes/PoolingDemo.tscn"),
        (
            "Procedural Generation",
            "res://Demos/ProceduralGeneration/Scenes/ProceduralGeneration.tscn"
        ),
        ("Quests", "res://Demos/Quests/Scenes/QuestsDemo.tscn"),
        ("Reputation", "res://Demos/Reputation/Scenes/ReputationDemo.tscn"),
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

        ButtonList.AddChild(
            new Label
            {
                Text = "Press ` in any demo for the debug console.",
                HorizontalAlignment = HorizontalAlignment.Center,
                Modulate = new Color(1, 1, 1, 0.6f),
            }
        );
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
