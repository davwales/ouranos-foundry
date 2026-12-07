#nullable enable

using Godot;

namespace Ouranos.Foundry.Core.Resources;

/// <summary>
/// One kind of damage, such as fire, plasma or poison. Save one <c>.tres</c> per type and
/// reference it wherever damage is dealt or resisted. Compare types by reference
/// (<c>hit.DamageType == Fire</c>): Godot loads each <c>.tres</c> path once, so every
/// reference to it is the same instance. Subclass it to add an icon, a colour or a
/// resistance group.
/// </summary>
[GlobalClass]
public partial class DamageTypeDefinition : Resource
{
    /// <summary>A stable name for saves, logs and lookups by name.</summary>
    [Export]
    public StringName Id { get; set; } = "";

    [Export]
    public string DisplayName { get; set; } = "";
}
