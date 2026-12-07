#nullable enable

using System.Collections.Generic;
using Godot;
using Ouranos.Foundry.Features.Interaction.Types;

namespace Ouranos.Foundry.Features.Interaction.Nodes;

/// <summary>
/// Finds the interactables its area overlaps, focuses the best one (highest
/// <c>FocusPriority</c>, then nearest) and uses it on <c>InteractAction</c>. Put it on the
/// player with a collision shape the size of their reach, or set <c>Ray</c> to use what
/// the player looks at instead.
/// </summary>
[GlobalClass]
[Icon("res://addons/ouranos_foundry/Assets/icons/foundry_node.svg")]
public partial class Interactor3D : Area3D, IInteractor
{
    /// <summary>
    /// The Input Map action that interacts: pressed to use, held for interactables with a
    /// <c>HoldDuration</c>. Empty: drive it from code with <c>BeginInteract</c>.
    /// </summary>
    [Export]
    public StringName InteractAction { get; private set; } = "ui_accept";

    /// <summary>
    /// Set, the only candidate is the interactable this ray hits, and the area's own shape
    /// isn't used: for first-person, with the ray under the camera. Bodies block it.
    /// </summary>
    [Export]
    public RayCast3D? Ray { get; private set; }

    /// <summary>The focus changed. <paramref name="interactable"/> is null when it was lost.</summary>
    [Signal]
    public delegate void FocusChangedEventHandler(Node? interactable);

    /// <summary>A hold moved on: 0 to 1, and 0 again when it ends or is abandoned.</summary>
    [Signal]
    public delegate void HoldProgressChangedEventHandler(float progress);

    [Signal]
    public delegate void InteractedEventHandler(Node interactable);

    private readonly InteractionTracker _tracker;

    public Interactor3D()
    {
        _tracker = new InteractionTracker(this);
        _tracker.FocusChanged += focus =>
            EmitSignal(SignalName.FocusChanged, Variant.From(focus as Node));
        _tracker.HoldProgressChanged += progress =>
            EmitSignal(SignalName.HoldProgressChanged, progress);
        _tracker.Interacted += target => EmitSignal(SignalName.Interacted, (Node)target);
    }

    public IInteractable? Focused => _tracker.Focused;

    public float HoldProgress => _tracker.HoldProgress;

    public override void _Ready()
    {
        if (InteractAction.IsEmpty || !InputMap.HasAction(InteractAction))
        {
            if (!InteractAction.IsEmpty)
            {
                GD.PushWarning(
                    $"Interactor3D '{Name}': no '{InteractAction}' action in the Input Map; ignoring it."
                );
            }

            SetProcessUnhandledInput(false);
        }

        if (Ray is not null)
        {
            Ray.CollideWithAreas = true;
            Monitoring = false;
        }
    }

    public override void _PhysicsProcess(double delta)
    {
        if (Ray is null && Focused is null && !HasOverlappingAreas())
        {
            return;
        }

        _tracker.Update(FindCandidates());
        _tracker.Advance(delta);
    }

    public override void _UnhandledInput(InputEvent inputEvent)
    {
        if (inputEvent.IsActionPressed(InteractAction))
        {
            if (BeginInteract())
            {
                GetViewport().SetInputAsHandled();
            }
        }
        else if (inputEvent.IsActionReleased(InteractAction))
        {
            CancelInteract();
        }
    }

    public override void _ExitTree()
    {
        _tracker.Update([]);
    }

    /// <summary>
    /// What pressing <c>InteractAction</c> does: uses the focus, or starts holding when it
    /// has a <c>HoldDuration</c>. Returns false without a focus.
    /// </summary>
    public bool BeginInteract()
    {
        return _tracker.Begin();
    }

    /// <summary>What releasing <c>InteractAction</c> does: abandons a hold.</summary>
    public void CancelInteract()
    {
        _tracker.Cancel();
    }

    /// <summary>
    /// Uses the focus now, skipping any hold, e.g. for an AI. Returns false without a focus
    /// or when it refused.
    /// </summary>
    public bool Interact()
    {
        return _tracker.Interact();
    }

    private IEnumerable<(IInteractable, float)> FindCandidates()
    {
        if (Ray is not null)
        {
            if (Ray.GetCollider() is IInteractable hit)
            {
                yield return (hit, 0f);
            }

            yield break;
        }

        foreach (var area in GetOverlappingAreas())
        {
            if (area is IInteractable interactable)
            {
                yield return (interactable, GlobalPosition.DistanceSquaredTo(area.GlobalPosition));
            }
        }
    }
}
