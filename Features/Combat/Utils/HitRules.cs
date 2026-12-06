#nullable enable

using Godot;

namespace Ouranos.Foundry.Features.Combat.Utils;

/// <summary>
/// The default rules for who may hit whom and who gets the credit, shared by the 2D and 3D hitboxes.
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
    /// True when the hurtbox is the hitbox's sibling or belongs to one of its ancestors:
    /// the hurtbox's parent is also an ancestor of the hitbox.
    /// </summary>
    public static bool IsOwnHurtbox(Node hitbox, Node hurtbox)
    {
        var parent = hurtbox.GetParent();
        return parent is not null && parent.IsAncestorOf(hitbox);
    }

    private static bool IsNeutral(StringName? team)
    {
        return team is null || team.IsEmpty;
    }
}
