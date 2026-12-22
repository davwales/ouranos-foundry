#nullable enable

using System;
using System.Collections.Generic;
using Godot;
using Ouranos.Foundry.Core.Types;
using Ouranos.Foundry.Features.StatusEffects.Resources;
using Ouranos.Foundry.Features.StatusEffects.Types;

namespace Ouranos.Foundry.Features.StatusEffects.Nodes;

/// <summary>
/// Holds the status effects active on its owner, counts down their durations and ticks
/// them. It doesn't know what any effect does: games react to its signals, or to the
/// hooks on <see cref="StatusEffectDefinition"/>. It costs nothing per frame while no effect
/// is active.
/// </summary>
[GlobalClass]
[Icon("res://addons/ouranos_foundry/Assets/icons/foundry_node.svg")]
public partial class StatusEffectComponent : Node, ISaveable
{
    private const string EffectsKey = "effects";
    private const string DefinitionKey = "definition";
    private const string StacksKey = "stacks";
    private const string DurationKey = "duration";
    private const string RemainingKey = "remaining";
    private const string SinceTickKey = "since_tick";

    // The fraction of an interval a tick may come early. Summed frame times fall just short of
    // the interval, and the tick due on the expiry has no later frame to fire in.
    private const double TickTolerance = 1e-3;

    /// <summary>
    /// The key a <c>SaveManager</c> stores this component under. Empty: its node path.
    /// </summary>
    [Export]
    public string SaveKey { get; private set; } = "";

    [Export]
    public UpdateMode UpdateMode { get; private set; } = UpdateMode.Process;

    [Signal]
    public delegate void EffectAppliedEventHandler(StatusEffectInstance effect);

    /// <summary>
    /// The active effect's stacks or time changed: it was applied again, or changed through
    /// <c>SetStacks</c>, <c>SetRemainingTime</c> and the like.
    /// </summary>
    [Signal]
    public delegate void EffectRefreshedEventHandler(StatusEffectInstance effect);

    [Signal]
    public delegate void EffectTickedEventHandler(StatusEffectInstance effect);

    [Signal]
    public delegate void EffectRemovedEventHandler(
        StatusEffectInstance effect,
        StatusEffectRemovalReason reason
    );

    // In application order, so UI lists effects in the order they were gained.
    private readonly List<StatusEffectInstance> _effects = [];

    // Advance's snapshot of _effects, reused between frames. Null while an Advance uses it.
    private List<StatusEffectInstance>? _scratch = [];

    public override void _Ready()
    {
        UpdateProcessing();
    }

    public override void _Process(double delta)
    {
        if (UpdateMode == UpdateMode.Process)
        {
            Advance(delta);
        }
    }

    public override void _PhysicsProcess(double delta)
    {
        if (UpdateMode == UpdateMode.Physics)
        {
            Advance(delta);
        }
    }

    /// <summary>
    /// Applies the effect, or re-applies it according to its stacking policy if one with
    /// the same id is active. Returns the affected effect, or null if nothing changed.
    /// <paramref name="duration"/> replaces the definition's <c>Duration</c> for this
    /// application (negative: use the definition's), e.g. a stun that lasts longer per rank.
    /// <paramref name="stacks"/> is how many stacks it starts with, or adds under
    /// <see cref="StatusEffectStacking.StackIntensity"/>.
    /// Override to add immunities or resistances.
    /// </summary>
    public virtual StatusEffectInstance? ApplyEffect(
        StatusEffectDefinition? definition,
        GodotObject? source = null,
        double duration = -1,
        int stacks = 1
    )
    {
        if (definition is null)
        {
            GD.PushError($"StatusEffectComponent '{Name}': cannot apply a null effect.");
            return null;
        }

        if (definition.Id.IsEmpty)
        {
            GD.PushError(
                $"StatusEffectComponent '{Name}': effect '{definition.ResourcePath}' has no Id."
            );
            return null;
        }

        stacks = Math.Max(stacks, 1);
        var existing = GetEffect(definition.Id);
        if (existing is null || definition.DurationType == StatusEffectDurationType.Instant)
        {
            var effect = new StatusEffectInstance(definition, source)
            {
                Stacks = ClampStacks(definition, stacks),
            };
            Restart(effect, duration);
            Add(effect);
            return effect;
        }

        switch (existing.Definition.Stacking)
        {
            case StatusEffectStacking.Ignore:
                return null;
            case StatusEffectStacking.Refresh:
                Restart(existing, duration);
                break;
            case StatusEffectStacking.StackIntensity:
                existing.Stacks = ClampStacks(existing.Definition, existing.Stacks + stacks);
                Restart(existing, duration);
                break;
            case StatusEffectStacking.StackDuration:
                Extend(existing, duration >= 0 ? duration : existing.Definition.Duration);
                break;
        }

        existing.Source = source;
        Refreshed(existing);
        return existing;
    }

    /// <summary>
    /// Sets the active effect's stack count, whatever its stacking policy, capped at
    /// <c>MaxStacks</c> when that is set. 0 or less removes the effect. Emits
    /// <c>EffectRefreshed</c> when the count changes. Returns false if the effect isn't active.
    /// </summary>
    public bool SetStacks(StringName id, int stacks)
    {
        var effect = GetEffect(id);
        if (effect is null)
        {
            return false;
        }

        if (stacks <= 0)
        {
            Remove(effect, StatusEffectRemovalReason.Removed);
            return true;
        }

        stacks = ClampStacks(effect.Definition, stacks);
        if (stacks != effect.Stacks)
        {
            effect.Stacks = stacks;
            Refreshed(effect);
        }

        return true;
    }

    /// <summary>
    /// Adds stacks to the active effect, or takes them away with a negative
    /// <paramref name="amount"/>: <c>AddStacks("shield", -1)</c> consumes one, and the last
    /// one takes the effect with it. The time left is unchanged. See <c>SetStacks</c>.
    /// </summary>
    public bool AddStacks(StringName id, int amount)
    {
        return GetEffect(id) is { } effect && SetStacks(id, effect.Stacks + amount);
    }

    /// <summary>
    /// Sets how long the active timed effect has left. 0 or less expires it. Emits
    /// <c>EffectRefreshed</c>. Returns false if the effect isn't active or isn't timed.
    /// </summary>
    public bool SetRemainingTime(StringName id, double seconds)
    {
        if (GetEffect(id) is not { IsTimed: true } effect)
        {
            return false;
        }

        effect.RemainingTime = seconds;
        effect.Duration = Math.Max(effect.Duration, seconds);
        TimeChanged(effect);
        return true;
    }

    /// <summary>
    /// Adds <paramref name="seconds"/> to the active timed effect, or shortens it with a
    /// negative value; it expires when nothing is left. Emits <c>EffectRefreshed</c>.
    /// Returns false if the effect isn't active or isn't timed.
    /// </summary>
    public bool ExtendDuration(StringName id, double seconds)
    {
        if (GetEffect(id) is not { IsTimed: true } effect)
        {
            return false;
        }

        Extend(effect, seconds);
        TimeChanged(effect);
        return true;
    }

    /// <summary>
    /// Removes the active effect with this id. Returns false if there is none.
    /// </summary>
    public bool RemoveEffect(StringName id)
    {
        var effect = GetEffect(id);
        if (effect is null)
        {
            return false;
        }

        Remove(effect, StatusEffectRemovalReason.Removed);
        return true;
    }

    /// <summary>
    /// Removes every active effect.
    /// </summary>
    public void ClearEffects()
    {
        foreach (var effect in _effects.ToArray())
        {
            if (effect.IsActive)
            {
                Remove(effect, StatusEffectRemovalReason.Removed);
            }
        }
    }

    public bool HasEffect(StringName id)
    {
        return GetEffect(id) is not null;
    }

    public StatusEffectInstance? GetEffect(StringName id)
    {
        foreach (var effect in _effects)
        {
            if (effect.Id == id)
            {
                return effect;
            }
        }

        return null;
    }

    /// <summary>
    /// A snapshot of the active effects in the order they were applied. It's safe to
    /// remove effects while iterating it.
    /// </summary>
    public StatusEffectInstance[] GetActiveEffects()
    {
        return [.. _effects];
    }

    /// <summary>
    /// Counts down durations and fires ticks. Called automatically unless
    /// <see cref="UpdateMode"/> is <see cref="UpdateMode.Manual"/>.
    /// A tick that falls exactly on the expiry time fires before the effect expires.
    /// </summary>
    public void Advance(double delta)
    {
        if (delta <= 0 || _effects.Count == 0)
        {
            return;
        }

        // Signal handlers may apply or remove effects, so iterate a snapshot. One of them
        // calling Advance finds the scratch list taken and gets a list of its own.
        var snapshot = _scratch ?? [];
        _scratch = null;
        snapshot.AddRange(_effects);
        foreach (var effect in snapshot)
        {
            if (effect.IsActive)
            {
                AdvanceEffect(effect, delta);
            }
        }

        snapshot.Clear();
        _scratch = snapshot;
    }

    /// <summary>
    /// Every active effect: its definition (the resource's UID or path), stacks, time left
    /// and tick phase. Sources aren't saved, and neither is an effect whose definition
    /// isn't a saved resource.
    /// </summary>
    public virtual Godot.Collections.Dictionary<string, Variant> Save()
    {
        var effects = new Godot.Collections.Array<Godot.Collections.Dictionary<string, Variant>>();
        foreach (var effect in _effects)
        {
            var path = effect.Definition.ResourcePath;
            if (string.IsNullOrEmpty(path) || path.Contains("::"))
            {
                GD.PushWarning(
                    $"StatusEffectComponent '{Name}': '{effect.Id}' isn't saved; its definition is not a resource file."
                );
                continue;
            }

            effects.Add(
                new()
                {
                    // The UID survives the file being moved or renamed.
                    [DefinitionKey] = ResourceUid.PathToUid(path),
                    [StacksKey] = effect.Stacks,
                    [DurationKey] = effect.Duration,
                    [RemainingKey] = effect.RemainingTime,
                    [SinceTickKey] = effect.TimeSinceTick,
                }
            );
        }

        return new() { [EffectsKey] = effects };
    }

    /// <summary>
    /// Replaces the active effects with the saved ones. The current effects are removed and
    /// the saved ones applied through the usual hooks and signals (<c>OnRemoved</c>,
    /// <c>OnApplied</c>, …), so whatever they grant is undone and granted again. An effect
    /// whose definition no longer exists is dropped with a warning.
    /// </summary>
    public virtual void Load(Godot.Collections.Dictionary<string, Variant> data)
    {
        ClearEffects();
        if (!data.TryGetValue(EffectsKey, out var saved))
        {
            return;
        }

        foreach (var entry in saved.AsGodotArray<Godot.Collections.Dictionary<string, Variant>>())
        {
            var path = entry[DefinitionKey].AsString();
            var definition = ResourceLoader.Exists(path)
                ? ResourceLoader.Load(path) as StatusEffectDefinition
                : null;
            if (definition is null || definition.Id.IsEmpty)
            {
                GD.PushWarning(
                    $"StatusEffectComponent '{Name}': dropped the saved effect '{path}'."
                );
                continue;
            }

            // Already there when an effect restored before it applied it from a hook.
            var existing = GetEffect(definition.Id);
            var effect = existing ?? new StatusEffectInstance(definition, null);
            effect.Stacks = ClampStacks(definition, entry[StacksKey].AsInt32());
            effect.Duration = entry[DurationKey].AsDouble();
            effect.RemainingTime = entry[RemainingKey].AsDouble();
            effect.TimeSinceTick = entry[SinceTickKey].AsDouble();
            if (existing is null)
            {
                Add(effect);
            }
            else
            {
                Refreshed(effect);
            }
        }
    }

    private void AdvanceEffect(StatusEffectInstance effect, double delta)
    {
        var definition = effect.Definition;
        var elapsed = delta;

        if (effect.IsTimed)
        {
            // Never tick past the expiry.
            elapsed = Math.Min(delta, Math.Max(effect.RemainingTime, 0));
            effect.RemainingTime -= elapsed;
        }

        if (definition.TickInterval > 0)
        {
            effect.TimeSinceTick += elapsed;
            var due = definition.TickInterval * (1 - TickTolerance);
            while (effect.IsActive && effect.TimeSinceTick >= due)
            {
                effect.TimeSinceTick -= definition.TickInterval;
                definition.OnTicked(this, effect);
                EmitSignal(SignalName.EffectTicked, effect);
            }
        }

        // A tick handler may have removed or refreshed the effect.
        if (effect.IsActive && effect.IsTimed && effect.RemainingTime <= 0)
        {
            Remove(effect, StatusEffectRemovalReason.Expired);
        }
    }

    private void Add(StatusEffectInstance effect)
    {
        var definition = effect.Definition;
        var isInstant = definition.DurationType == StatusEffectDurationType.Instant;
        effect.IsActive = true;
        if (!isInstant)
        {
            _effects.Add(effect);
            UpdateProcessing();
        }

        definition.OnApplied(this, effect);
        EmitSignal(SignalName.EffectApplied, effect);

        if (isInstant && effect.IsActive)
        {
            Remove(effect, StatusEffectRemovalReason.Expired);
        }
    }

    private void Refreshed(StatusEffectInstance effect)
    {
        effect.Definition.OnRefreshed(this, effect);
        EmitSignal(SignalName.EffectRefreshed, effect);
    }

    private static int ClampStacks(StatusEffectDefinition definition, int stacks)
    {
        return definition.MaxStacks > 0 ? Math.Min(stacks, definition.MaxStacks) : stacks;
    }

    // Negative: the definition's duration.
    private static void Restart(StatusEffectInstance effect, double duration)
    {
        if (effect.IsTimed)
        {
            effect.Duration = duration >= 0 ? duration : effect.Definition.Duration;
            effect.RemainingTime = effect.Duration;
        }
    }

    // Duration grows with the time added, so RemainingTime / Duration stays a 0..1 progress.
    private static void Extend(StatusEffectInstance effect, double seconds)
    {
        if (effect.IsTimed)
        {
            effect.RemainingTime += seconds;
            effect.Duration += Math.Max(seconds, 0);
        }
    }

    private void TimeChanged(StatusEffectInstance effect)
    {
        if (effect.RemainingTime <= 0)
        {
            Remove(effect, StatusEffectRemovalReason.Expired);
        }
        else
        {
            Refreshed(effect);
        }
    }

    private void Remove(StatusEffectInstance effect, StatusEffectRemovalReason reason)
    {
        _effects.Remove(effect);
        UpdateProcessing();
        effect.IsActive = false;
        effect.Definition.OnRemoved(this, effect, reason);
        EmitSignal(SignalName.EffectRemoved, effect, (int)reason);
    }

    // With no effect to count down, or in another mode, the callbacks are switched off.
    private void UpdateProcessing()
    {
        var hasEffects = _effects.Count > 0;
        SetProcess(hasEffects && UpdateMode == UpdateMode.Process);
        SetPhysicsProcess(hasEffects && UpdateMode == UpdateMode.Physics);
    }
}
