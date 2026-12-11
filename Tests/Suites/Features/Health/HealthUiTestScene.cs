using Godot;
using Ouranos.Foundry.Features.Health.Nodes;

namespace Ouranos.Foundry.Tests.Features.Health;

/// <summary>
/// A health component and one monitor under a root that is in the tree, so both are ready.
/// Free the root at the end of the test.
/// </summary>
internal static class HealthUiTestScene
{
    public static (Node root, HealthComponent component, T monitor) Create<T>(
        T monitor,
        float maxHealth = 100f,
        float startingHealth = -1f,
        bool target = true
    )
        where T : Node
    {
        var root = new Node();
        var component = new HealthComponent()
            .With(HealthComponent.PropertyName.BaseMaxHealth, maxHealth)
            .With(HealthComponent.PropertyName.StartingHealth, startingHealth);
        if (target)
        {
            monitor.Set("Target", component);
        }

        root.AddChild(component);
        root.AddChild(monitor);
        ((SceneTree)Engine.GetMainLoop()).Root.AddChild(root);
        return (root, component, monitor);
    }
}
