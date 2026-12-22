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
        if (source is not null && GodotObject.IsInstanceValid(source))
        {
            return source;
        }

        return hitbox.Owner ?? hitbox;
    }

    /// <summary>
    /// True when the hurtbox is the hitbox's sibling or belongs to one of its ancestors
    /// (the hurtbox's parent is also an ancestor of the hitbox), or when it is somewhere
    /// under the hitbox's explicit <paramref name="source"/>, e.g. a projectile's shooter.
    /// </summary>
    public static bool IsOwnHurtbox(Node hitbox, Node? source, Node hurtbox)
    {
        var parent = hurtbox.GetParent();
        if (parent is not null && parent.IsAncestorOf(hitbox))
        {
            return true;
        }

        return IsUnderSource(source, hurtbox);
    }

    /// <summary>
    /// True when <paramref name="node"/> is <paramref name="source"/> or somewhere under
    /// it: a projectile neither hits nor is stopped by whoever fired it.
    /// </summary>
    public static bool IsUnderSource(Node? source, Node node)
    {
        return source is not null
            && GodotObject.IsInstanceValid(source)
            && (source == node || source.IsAncestorOf(node));
    }

    /// <summary>
    /// The first physics frame in which an area's overlaps are those of its position now.
    /// They come from the physics step that ends each frame, so until then they are those of
    /// wherever it was before it was moved.
    /// </summary>
    internal static ulong FirstFrameWithOverlapsFromNow()
    {
        return Engine.GetPhysicsFrames() + (Engine.IsInPhysicsFrame() ? 1ul : 2ul);
    }

    private static bool IsNeutral(StringName? team)
    {
        return team is null || team.IsEmpty;
    }
}
