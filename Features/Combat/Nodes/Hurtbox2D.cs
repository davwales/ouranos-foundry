#nullable enable

using Godot;
using Ouranos.Foundry.Features.Combat.Resources;
using Ouranos.Foundry.Features.Combat.Types;

namespace Ouranos.Foundry.Features.Combat.Nodes;

/// <summary>
/// An area that can be hit by a <see cref="Hitbox2D"/>. It only reports the hit:
/// connect <c>HitReceived</c> to whatever takes the damage.
/// </summary>
[GlobalClass]
[Icon("res://addons/ouranos_foundry/Assets/icons/foundry_node.svg")]
public partial class Hurtbox2D : Area2D
{
    /// <summary>
    /// Hitboxes on the same team don't hit this. Empty: neutral, hit by every team.
    /// </summary>
    [Export]
    public StringName Team { get; private set; } = "";

    /// <summary>
    /// Above 0: after each accepted hit, further hits are rejected for this many seconds.
    /// </summary>
    [Export]
    public double InvulnerabilityDuration { get; private set; }

    [Signal]
    public delegate void HitReceivedEventHandler(HitData hit);

    [Signal]
    public delegate void InvulnerabilityStartedEventHandler();

    [Signal]
    public delegate void InvulnerabilityEndedEventHandler();

    private readonly InvulnerabilityWindow _invulnerability = new();

    public Hurtbox2D()
    {
        // Set once here rather than enforced in _Ready, so game code can turn it back on.
        Monitoring = false;
    }

    public bool IsInvulnerable => _invulnerability.IsActive;

    public override void _Ready()
    {
        SetPhysicsProcess(_invulnerability.IsTimed);
    }

    public override void _PhysicsProcess(double delta)
    {
        if (_invulnerability.Advance(delta))
        {
            OnInvulnerabilityEnded();
        }
    }

    /// <summary>
    /// Called by a hitbox to deliver <paramref name="hit"/>. Returns false, and emits
    /// nothing, while invulnerable. Override to block, parry or scale a hit.
    /// </summary>
    public virtual bool ReceiveHit(HitData hit)
    {
        if (IsInvulnerable)
        {
            return false;
        }

        EmitSignal(SignalName.HitReceived, hit);

        if (InvulnerabilityDuration > 0)
        {
            StartInvulnerability(InvulnerabilityDuration);
        }

        return true;
    }

    /// <summary>
    /// Rejects hits for <paramref name="duration"/> seconds of physics time, or until
    /// <see cref="EndInvulnerability"/> when it is 0 or less. A longer running window
    /// isn't shortened.
    /// </summary>
    public void StartInvulnerability(double duration)
    {
        var started = _invulnerability.Start(duration);
        SetPhysicsProcess(_invulnerability.IsTimed);

        if (started)
        {
            EmitSignal(SignalName.InvulnerabilityStarted);
        }
    }

    public void EndInvulnerability()
    {
        if (_invulnerability.End())
        {
            OnInvulnerabilityEnded();
        }
    }

    public void SetTeam(StringName team)
    {
        Team = team;
    }

    private void OnInvulnerabilityEnded()
    {
        SetPhysicsProcess(false);
        EmitSignal(SignalName.InvulnerabilityEnded);
    }
}
