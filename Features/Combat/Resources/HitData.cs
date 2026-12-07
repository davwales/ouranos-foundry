#nullable enable

using Godot;
using Ouranos.Foundry.Core.Resources;

namespace Ouranos.Foundry.Features.Combat.Resources;

/// <summary>
/// One hit: created by the hitbox, offered to the hurtbox, then carried by
/// <c>HitReceived</c> and <c>HitLanded</c>. Both signals carry the same instance.
/// </summary>
[GlobalClass]
public partial class HitData : Resource
{
    public HitData() { }

    public HitData(
        Node hitbox,
        Node hurtbox,
        float amount,
        DamageTypeDefinition? damageType,
        GodotObject? source
    )
    {
        Hitbox = hitbox;
        Hurtbox = hurtbox;
        Amount = amount;
        DamageType = damageType;
        Source = source;
    }

    /// <summary>
    /// Settable so a <c>CreateHit</c> or <c>ReceiveHit</c> override can scale it.
    /// </summary>
    public float Amount { get; set; }

    /// <summary>
    /// Null: untyped. Compare by reference against your own <c>DamageTypeDefinition</c>s.
    /// </summary>
    public DamageTypeDefinition? DamageType { get; set; }

    /// <summary>
    /// Who gets credit for the hit. A freed node stays referenced, so check
    /// <c>GodotObject.IsInstanceValid</c> before using it later.
    /// </summary>
    public GodotObject? Source { get; set; }

    /// <summary>
    /// The <c>Hitbox2D</c> or <c>Hitbox3D</c> that dealt the hit.
    /// </summary>
    public Node? Hitbox { get; }

    /// <summary>
    /// The <c>Hurtbox2D</c> or <c>Hurtbox3D</c> that was hit.
    /// </summary>
    public Node? Hurtbox { get; }
}
