#nullable enable

using System;

namespace Ouranos.Foundry.Features.Quests.Types;

/// <summary>
/// How far one objective has come towards its target: the logic behind every quest
/// objective and achievement. The value only rises, and stops at the target.
/// </summary>
public sealed class ObjectiveProgress
{
    public ObjectiveProgress(ObjectiveMode mode = ObjectiveMode.Count, float target = 1)
    {
        Mode = mode;
        Target = Math.Max(target, 0);
    }

    public ObjectiveMode Mode { get; }

    /// <summary>
    /// At least 0. With 0 the objective is complete from the start.
    /// </summary>
    public float Target { get; }

    /// <summary>
    /// 0..<see cref="Target"/>.
    /// </summary>
    public float Value { get; private set; }

    public bool IsComplete => Value >= Target;

    /// <summary>
    /// 0..1 towards the target.
    /// </summary>
    public float Fraction => Target > 0 ? Value / Target : 1;

    /// <summary>
    /// Adds <paramref name="amount"/> (<see cref="ObjectiveMode.Count"/>) or raises the
    /// value to it (<see cref="ObjectiveMode.Reach"/>). Returns whether the value changed:
    /// an amount of 0 or less, or one below what was already reached, changes nothing.
    /// </summary>
    public bool Apply(float amount)
    {
        var previous = Value;
        Set(Mode == ObjectiveMode.Count ? Value + Math.Max(amount, 0) : Math.Max(Value, amount));
        return Value > previous;
    }

    /// <summary>
    /// Replaces the value, e.g. from a save. It's kept within 0..<see cref="Target"/>.
    /// </summary>
    public void Set(float value)
    {
        Value = Math.Clamp(value, 0, Target);
    }
}
