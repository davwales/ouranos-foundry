#nullable enable

using Godot;

namespace Ouranos.Foundry.Core.Utils;

/// <summary>Tells whether a control that can place itself should.</summary>
internal static class ControlPlacement
{
    // The size the editor gives a control it creates, unless the control's minimum is larger.
    private const float EditorSize = 40f;

    /// <summary>
    /// True when nobody has laid the control out: it isn't in a container, and it still has the
    /// anchors, position and size of one just built in code or added in the editor. Ask before
    /// adding children, which change its minimum size.
    /// </summary>
    public static bool IsUnplaced(Control control)
    {
        var largest = control.GetMinimumSize().Max(new Vector2(EditorSize, EditorSize));
        return control.GetParent() is not Container
            && control
                is { AnchorLeft: 0, AnchorTop: 0, AnchorRight: 0, AnchorBottom: 0 }
                    and { OffsetLeft: 0, OffsetTop: 0 }
            && control.OffsetRight <= largest.X
            && control.OffsetBottom <= largest.Y;
    }
}
