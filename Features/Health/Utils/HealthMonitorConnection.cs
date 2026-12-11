#nullable enable

using System;
using Godot;
using Ouranos.Foundry.Features.Health.Nodes;

namespace Ouranos.Foundry.Features.Health.Utils;

/// <summary>
/// The subscription bookkeeping of a health monitor: the built-in bars and hearts use it,
/// and so can your own UI. <c>Monitor</c> switches to a component and reports its health
/// straight away; <c>Disconnect</c> (in <c>_ExitTree</c>) lets go of it.
/// </summary>
public sealed class HealthMonitorConnection
{
    private HealthComponent.HealthChangedEventHandler? _healthChangedHandler;
    private HealthComponent.HealthDecreasedEventHandler? _healthDecreasedHandler;

    /// <summary>The monitored component, or null.</summary>
    public HealthComponent? Component { get; private set; }

    /// <summary>
    /// Monitors <paramref name="component"/> instead of the current one (null: nothing).
    /// <paramref name="onHealthChanged"/> gets <c>(current, max)</c> now, with <c>(0, 0)</c>
    /// for null, and on every later change to either. <paramref name="onHealthDecreased"/>
    /// gets <c>(amount, current)</c> on damage only.
    /// </summary>
    public void Monitor(
        HealthComponent? component,
        Action<float, float> onHealthChanged,
        Action<float, float>? onHealthDecreased = null
    )
    {
        if (Component != component)
        {
            Disconnect();
            Component = component;

            if (component is not null)
            {
                _healthChangedHandler = (current, max) => onHealthChanged(current, max);
                component.HealthChanged += _healthChangedHandler;

                if (onHealthDecreased is not null)
                {
                    _healthDecreasedHandler = (amount, current, _, _) =>
                        onHealthDecreased(amount, current);
                    component.HealthDecreased += _healthDecreasedHandler;
                }
            }
        }

        onHealthChanged(component?.CurrentHealth ?? 0f, component?.MaxHealth ?? 0f);
    }

    public void Disconnect()
    {
        // A freed component took its connections with it.
        if (Component is not null && GodotObject.IsInstanceValid(Component))
        {
            if (_healthChangedHandler is not null)
            {
                Component.HealthChanged -= _healthChangedHandler;
            }

            if (_healthDecreasedHandler is not null)
            {
                Component.HealthDecreased -= _healthDecreasedHandler;
            }
        }

        Component = null;
        _healthChangedHandler = null;
        _healthDecreasedHandler = null;
    }
}
