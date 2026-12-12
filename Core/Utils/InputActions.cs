#nullable enable

using Godot;

namespace Ouranos.Foundry.Core.Utils;

internal static class InputActions
{
    /// <summary>
    /// True if <paramref name="action"/> is named and in the Input Map. With
    /// <paramref name="warnFor"/>, a named action that is missing is reported as that
    /// node's: pass it where the check runs once, not for every event.
    /// </summary>
    public static bool Exists(StringName? action, Node? warnFor = null)
    {
        if (action is null || action.IsEmpty)
        {
            return false;
        }

        if (InputMap.HasAction(action))
        {
            return true;
        }

        if (warnFor is not null)
        {
            GD.PushWarning(
                $"{warnFor.GetType().Name} '{warnFor.Name}': no '{action}' action in the Input "
                    + "Map; ignoring it."
            );
        }

        return false;
    }
}
