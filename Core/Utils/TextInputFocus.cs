#nullable enable

using Godot;

namespace Ouranos.Foundry.Core.Utils;

/// <summary>
/// Tells whether the keyboard is busy typing text, so gameplay can ignore it:
/// <c>Input.IsActionPressed</c> and the other polling calls see every held key, whichever
/// control the key press went to. True while the player types in a console, a chat box or a
/// name field.
/// </summary>
public static class TextInputFocus
{
    /// <summary>
    /// True while a text field has the keyboard in <paramref name="node"/>'s viewport or in
    /// the root window. False for a node outside the tree.
    /// </summary>
    public static bool IsTyping(Node node)
    {
        if (!node.IsInsideTree())
        {
            return false;
        }

        var viewport = node.GetViewport();
        if (IsTextEntry(viewport.GuiGetFocusOwner()))
        {
            return true;
        }

        var root = node.GetTree().Root;
        return root != viewport && IsTextEntry(root.GuiGetFocusOwner());
    }

    /// <summary>
    /// True for a control that turns key presses into text right now: a <c>LineEdit</c> being
    /// edited (so also a <c>SpinBox</c>) or an editable <c>TextEdit</c>.
    /// </summary>
    public static bool IsTextEntry(Control? control)
    {
        return control switch
        {
            LineEdit line => line.IsEditing(),
            TextEdit text => text.Editable,
            _ => false,
        };
    }
}
