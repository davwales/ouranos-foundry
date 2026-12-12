#nullable enable

using Godot;
using Ouranos.Foundry.Features.Abilities.Nodes;

namespace Ouranos.Foundry.Features.Abilities.Utils;

/// <summary>
/// Subscribes a monitor to an <see cref="AbilityComponent"/>'s <c>AbilityGranted</c> and
/// <c>AbilityRevoked</c> signals and keeps the handlers so they can be unsubscribed again.
/// </summary>
internal sealed class AbilityConnection
{
    private AbilityComponent.AbilityGrantedEventHandler? _onGranted;
    private AbilityComponent.AbilityRevokedEventHandler? _onRevoked;

    public AbilityComponent? Component { get; private set; }

    /// <summary>
    /// Switches to <paramref name="component"/> and immediately reports the abilities it
    /// already holds as granted.
    /// </summary>
    public void Connect(
        AbilityComponent? component,
        AbilityComponent.AbilityGrantedEventHandler onGranted,
        AbilityComponent.AbilityRevokedEventHandler onRevoked
    )
    {
        Disconnect();
        if (component is null)
        {
            return;
        }

        Component = component;
        _onGranted = onGranted;
        _onRevoked = onRevoked;
        component.AbilityGranted += onGranted;
        component.AbilityRevoked += onRevoked;

        foreach (var ability in component.GetAbilities())
        {
            onGranted(ability);
        }
    }

    public void Disconnect()
    {
        if (Component is not null && GodotObject.IsInstanceValid(Component))
        {
            Component.AbilityGranted -= _onGranted;
            Component.AbilityRevoked -= _onRevoked;
        }

        Component = null;
    }
}
