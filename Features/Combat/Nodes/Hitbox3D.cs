#nullable enable

using Godot;
using Ouranos.Foundry.Core.Resources;
using Ouranos.Foundry.Features.Combat.Resources;
using Ouranos.Foundry.Features.Combat.Types;
using Ouranos.Foundry.Features.Combat.Utils;

namespace Ouranos.Foundry.Features.Combat.Nodes;

/// <summary>
/// An area that deals a hit to every <see cref="Hurtbox3D"/> it overlaps while active.
/// </summary>
[GlobalClass]
[Icon("res://addons/ouranos_foundry/Assets/icons/foundry_node.svg")]
public partial class Hitbox3D : Area3D
{
    /// <summary>
    /// Hurtboxes on the same team aren't hit. Empty: neutral, hits every team.
    /// </summary>
    [Export]
    public StringName Team { get; private set; } = "";

    [Export]
    public float Damage { get; private set; } = 10f;

    /// <summary>
    /// Null: untyped.
    /// </summary>
    [Export]
    public DamageTypeDefinition? DamageType { get; private set; }

    /// <summary>
    /// Who gets credit for the hits. Null: the hitbox's <c>Owner</c> (the root of the
    /// scene it was saved in), or the hitbox itself if it has none.
    /// </summary>
    [Export]
    public Node? Source { get; private set; }

    [Export]
    public bool StartActive { get; private set; } = true;

    /// <summary>
    /// 0: each hurtbox is hit once per activation. Above 0: a hurtbox that stays inside
    /// is hit again every this many seconds.
    /// </summary>
    [Export]
    public double RehitInterval { get; private set; }

    [Signal]
    public delegate void HitLandedEventHandler(HitData hit);

    private readonly HitTracker<Hurtbox3D> _tracker = new();
    private ulong _firstPollFrame;

    public bool IsActive => _tracker.IsActive;

    public override void _Ready()
    {
        if (StartActive && !IsActive)
        {
            _tracker.Activate();
        }

        SetPhysicsProcess(IsActive);
    }

    public override void _PhysicsProcess(double delta)
    {
        if (IsInsideTree() && Engine.GetPhysicsFrames() < _firstPollFrame)
        {
            return;
        }

        if (Monitoring)
        {
            foreach (var area in GetOverlappingAreas())
            {
                if (area is Hurtbox3D hurtbox)
                {
                    TryHit(hurtbox);
                }
            }
        }

        if (_tracker.Advance(delta))
        {
            Deactivate();
        }
    }

    /// <summary>
    /// Starts a fresh swing: the hitbox forgets who it already hit. With
    /// <paramref name="duration"/> above 0 it deactivates after that many seconds of
    /// physics time; otherwise it stays active until <see cref="Deactivate"/>. It hits what
    /// it overlaps where it is now, so move it first.
    /// </summary>
    public void Activate(double duration = 0)
    {
        _tracker.Activate(duration);
        _firstPollFrame = HitRules.FirstFrameWithOverlapsFromNow();
        SetPhysicsProcess(true);
    }

    public void Deactivate()
    {
        _tracker.Deactivate();
        SetPhysicsProcess(false);
    }

    /// <summary>
    /// Delivers a hit to <paramref name="hurtbox"/> if the hitbox is active, hasn't hit
    /// it yet this activation (or <see cref="RehitInterval"/> has passed),
    /// <see cref="CanHit"/> allows it and the hurtbox accepts it. Overlapping hurtboxes
    /// are tried every physics frame; call it yourself for hitscan or scripted damage.
    /// </summary>
    public bool TryHit(Hurtbox3D hurtbox)
    {
        if (!_tracker.CanHit(hurtbox) || !CanHit(hurtbox))
        {
            return false;
        }

        var hit = CreateHit(hurtbox);
        if (!hurtbox.ReceiveHit(hit))
        {
            return false;
        }

        _tracker.Record(hurtbox, RehitInterval);
        EmitSignal(SignalName.HitLanded, hit);
        return true;
    }

    public void SetDamage(float damage)
    {
        Damage = damage;
    }

    public void SetTeam(StringName team)
    {
        Team = team;
    }

    public void SetSource(Node? source)
    {
        Source = source;
    }

    /// <summary>
    /// By default: the teams differ (or either is empty) and the hurtbox isn't the
    /// attacker's own. Override for friendly fire, immunities or line-of-sight checks.
    /// </summary>
    protected virtual bool CanHit(Hurtbox3D hurtbox)
    {
        return HitRules.TeamsAllowHit(Team, hurtbox.Team)
            && !HitRules.IsOwnHurtbox(this, Source, hurtbox);
    }

    /// <summary>
    /// Builds the payload of one hit. Override for crits, stat-scaled damage or falloff.
    /// </summary>
    protected virtual HitData CreateHit(Hurtbox3D hurtbox)
    {
        return new HitData(this, hurtbox, Damage, DamageType, HitRules.ResolveSource(this, Source));
    }
}
