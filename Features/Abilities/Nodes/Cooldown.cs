#nullable enable

using System;
using Godot;
using Ouranos.Foundry.Core.Types;
using Ouranos.Foundry.Features.Abilities.Types;

namespace Ouranos.Foundry.Features.Abilities.Nodes;

/// <summary>
/// A reusable cooldown with charges, for anything that isn't an ability: a weapon's fire
/// rate, a dash, an enemy's attack delay. Call <see cref="Start"/> when the action
/// happens; it returns false while there is no charge.
/// </summary>
[GlobalClass]
[Icon("res://addons/ouranos_foundry/Assets/icons/foundry_node.svg")]
public partial class Cooldown : Node
{
    /// <summary>
    /// Time to restore one charge, in seconds, or in the unit you advance a manually
    /// updated cooldown by. 0 means <see cref="Start"/> always succeeds.
    /// </summary>
    [Export(PropertyHint.Range, "0,3600,0.01,or_greater,suffix:s")]
    public double Duration
    {
        get;
        private set
        {
            field = Math.Max(value, 0);
            _tracker.Duration = field;
        }
    } = 1;

    [Export(PropertyHint.Range, "1,10,1,or_greater")]
    public int MaxCharges
    {
        get;
        private set
        {
            field = Math.Max(value, 1);
            _tracker.MaxCharges = field;
            UpdateProcessing();
        }
    } = 1;

    [Export]
    public UpdateMode UpdateMode { get; private set; } = UpdateMode.Process;

    /// <summary>
    /// A charge was used.
    /// </summary>
    [Signal]
    public delegate void StartedEventHandler();

    [Signal]
    public delegate void ChargeRestoredEventHandler(int charges);

    /// <summary>
    /// The cooldown finished: it went from no charges to at least one.
    /// </summary>
    [Signal]
    public delegate void BecameReadyEventHandler();

    private readonly CooldownTracker _tracker = new(duration: 1);

    public bool IsReady => _tracker.IsReady;

    public int Charges => _tracker.Charges;

    /// <summary>
    /// Time until the next charge is restored. 0 when full.
    /// </summary>
    public double Remaining => _tracker.Remaining;

    /// <summary>
    /// 0..1 towards the next charge. 1 when full.
    /// </summary>
    public double Progress => _tracker.Progress;

    public bool IsPaused { get; private set; }

    public override void _Ready()
    {
        UpdateProcessing();
    }

    public override void _Process(double delta)
    {
        if (UpdateMode == UpdateMode.Process && !IsPaused)
        {
            Advance(delta);
        }
    }

    public override void _PhysicsProcess(double delta)
    {
        if (UpdateMode == UpdateMode.Physics && !IsPaused)
        {
            Advance(delta);
        }
    }

    /// <summary>
    /// Uses a charge and starts recharging it. Returns false if there is no charge.
    /// </summary>
    public bool Start()
    {
        if (!_tracker.TryConsume())
        {
            return false;
        }

        UpdateProcessing();
        EmitSignal(SignalName.Started);
        return true;
    }

    /// <summary>
    /// Restores every charge at once.
    /// </summary>
    public void Reset()
    {
        var wasReady = IsReady;
        EmitRestored(_tracker.Reset(), wasReady);
    }

    /// <summary>
    /// Stops (or resumes) the automatic countdown. A direct <see cref="Advance"/> call
    /// still counts down while paused.
    /// </summary>
    public void SetPaused(bool isPaused)
    {
        IsPaused = isPaused;
        UpdateProcessing();
    }

    /// <summary>
    /// Applies to recharges that start from now on; the one in progress keeps its length.
    /// </summary>
    public void SetDuration(double duration)
    {
        Duration = duration;
    }

    /// <summary>
    /// Raising the maximum keeps a full cooldown full, and otherwise adds empty charges
    /// that recharge in turn. Lowering it drops the charges above the new maximum.
    /// </summary>
    public void SetMaxCharges(int maxCharges)
    {
        MaxCharges = maxCharges;
    }

    /// <summary>
    /// Counts the recharge down. Called automatically unless <see cref="UpdateMode"/> is
    /// <see cref="UpdateMode.Manual"/>.
    /// </summary>
    public void Advance(double delta)
    {
        var wasReady = IsReady;
        EmitRestored(_tracker.Advance(delta), wasReady);
    }

    private void EmitRestored(int restored, bool wasReady)
    {
        if (restored == 0)
        {
            return;
        }

        UpdateProcessing();

        var charges = Charges;
        for (var i = restored - 1; i >= 0; i--)
        {
            EmitSignal(SignalName.ChargeRestored, charges - i);
        }

        if (!wasReady)
        {
            EmitSignal(SignalName.BecameReady);
        }
    }

    // A full or paused cooldown has nothing to count down, so it costs nothing per frame.
    private void UpdateProcessing()
    {
        var isCounting = _tracker.IsRecharging && !IsPaused;
        SetProcess(isCounting && UpdateMode == UpdateMode.Process);
        SetPhysicsProcess(isCounting && UpdateMode == UpdateMode.Physics);
    }
}
