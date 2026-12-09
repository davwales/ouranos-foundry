#nullable enable

using Godot;
using Ouranos.Foundry.Features.Quests.Types;

namespace Ouranos.Foundry.Features.Quests.Resources;

/// <summary>
/// Something to do a number of times or a value to reach: one objective of a
/// <see cref="QuestDefinition"/>, and the base of an <see cref="AchievementDefinition"/>.
/// It progresses from the events reported to its tracker. Subclass it and override
/// <see cref="Matches"/> and <see cref="GetAmount"/> for an objective with its own rules.
/// </summary>
[GlobalClass]
public partial class ObjectiveDefinition : Resource
{
    /// <summary>
    /// Identifies the objective within its quest, or the achievement on its tracker.
    /// </summary>
    [Export]
    public StringName Id { get; set; } = "";

    /// <summary>
    /// What to do, as shown to the player, e.g. "Slay wolves".
    /// </summary>
    [Export]
    public string Description { get; set; } = "";

    /// <summary>
    /// The event that moves the objective on, e.g. "enemy_defeated". Empty: only the
    /// tracker's own methods do.
    /// </summary>
    [Export]
    public StringName EventName { get; set; } = "";

    /// <summary>
    /// If set, only events whose payload is this text count, e.g. "wolf".
    /// </summary>
    [Export]
    public string Subject { get; set; } = "";

    [Export]
    public ObjectiveMode Mode { get; set; }

    /// <summary>
    /// The progress at which the objective is complete.
    /// </summary>
    [Export(PropertyHint.Range, "1,100,1,or_greater")]
    public float Target { get; set; } = 1;

    /// <summary>
    /// Whether a reported event moves the objective on. The default compares the name with
    /// <see cref="EventName"/> and, if there is a <see cref="Subject"/>, the payload with it.
    /// </summary>
    public virtual bool Matches(StringName eventName, Variant payload)
    {
        return !EventName.IsEmpty
            && eventName == EventName
            && (Subject.Length == 0 || payload.AsString() == Subject);
    }

    /// <summary>
    /// How much a matching event counts for. The default is the payload if it's a number,
    /// and otherwise 1.
    /// </summary>
    public virtual float GetAmount(Variant payload)
    {
        return payload.VariantType is Variant.Type.Int or Variant.Type.Float
            ? payload.AsSingle()
            : 1;
    }
}
