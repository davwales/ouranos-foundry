#nullable enable

using Godot;

namespace Ouranos.Foundry.Features.Combat.Utils;

/// <summary>
/// The default rules for who may hit whom, shared by the 2D and 3D hitboxes.
/// </summary>
public static class HitRules
{
    /// <summary>
    /// Different teams hit each other. An empty team is neutral: it hits, and is hit by,
    /// everyone.
    /// </summary>
    public static bool TeamsAllowHit(StringName? hitTeam, StringName? hurtTeam)
    {
        return IsNeutral(hitTeam) || IsNeutral(hurtTeam) || hitTeam != hurtTeam;
    }

    /// <summary>
    /// Who gets credit for a hit: <paramref name="source"/> if set, otherwise the hitbox's
    /// <c>Owner</c> (the root of the scene it was saved in), otherwise the hitbox itself.
    /// </summary>
    public static GodotObject ResolveSource(Node hitbox, Node? source)
    {
        if (GodotObject.IsInstanceValid(source))
        {
            return source!;
        }

        return hitbox.Owner ?? hitbox;
    }

    /// <summary>
    /// True when the hurtbox's <c>Owner</c> is the hitbox's <c>Owner</c> or the hit's
    /// <paramref name="source"/>. A hurtbox without an owner belongs to nobody.
    /// </summary>
    public static bool IsSameEntity(Node hitbox, GodotObject source, Node hurtbox)
    {
        var entity = hurtbox.Owner;
        return entity is not null && (entity == hitbox.Owner || entity == source);
    }

    private static bool IsNeutral(StringName? team)
    {
        return team is null || team.IsEmpty;
    }
}
