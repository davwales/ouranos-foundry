#nullable enable

using Godot;
using Ouranos.Foundry.Core.Utils;
using Ouranos.Foundry.Features.CharacterControllers.Types;

namespace Ouranos.Foundry.Features.CharacterControllers.Nodes;

/// <summary>
/// Reads the player's intent from Input Map actions and the mouse. The defaults are
/// Godot's built-in <c>ui_*</c> actions, which cover the arrow keys, the d-pad and the
/// left stick. An empty action name disables that input.
/// </summary>
[GlobalClass]
[Icon("res://addons/ouranos_foundry/Assets/icons/foundry_node.svg")]
public partial class InputHandlerComponent : Node
{
    [Export]
    public StringName LeftAction { get; private set; } = "ui_left";

    [Export]
    public StringName RightAction { get; private set; } = "ui_right";

    [Export]
    public StringName UpAction { get; private set; } = "ui_up";

    [Export]
    public StringName DownAction { get; private set; } = "ui_down";

    [Export]
    public StringName JumpAction { get; private set; } = "ui_accept";

    /// <summary>
    /// Holding this button makes the mouse position the target. <c>None</c> disables it.
    /// </summary>
    [Export]
    public MouseButton TargetButton { get; private set; } = MouseButton.Left;

    /// <summary>
    /// Stick deadzone for the direction. Negative uses the actions' own deadzones.
    /// </summary>
    [Export]
    public float Deadzone { get; private set; } = 0.2f;

    /// <summary>
    /// Report no direction and no jump while the player types in a text field (a console, a
    /// chat box, a name entry), so that typing <c>d</c> doesn't walk the character. Mouse
    /// targets still work.
    /// </summary>
    [Export]
    public bool IgnoreActionsWhileTyping { get; private set; } = true;

    private bool _actionsChecked;
    private bool _left;
    private bool _right;
    private bool _up;
    private bool _down;
    private bool _jump;
    private bool _targetHeld;
    private Vector2? _pendingTarget;

    public override void _UnhandledInput(InputEvent @event)
    {
        // Unhandled only, so that clicking on UI doesn't move the character.
        if (
            TargetButton != MouseButton.None
            && @event is InputEventMouseButton { Pressed: true } click
            && click.ButtonIndex == TargetButton
        )
        {
            _targetHeld = true;
            _pendingTarget = ToWorld(click.Position);
        }
    }

    /// <summary>
    /// The input for this physics tick. <see cref="MovementInput.Target"/> is only set
    /// while the player asks for a destination: on a click, and for as long as the button
    /// is held. Override for AI, replays or networked input.
    /// </summary>
    public virtual MovementInput Read()
    {
        CheckActions();

        var target = _pendingTarget;
        _pendingTarget = null;
        if (_targetHeld)
        {
            _targetHeld = Input.IsMouseButtonPressed(TargetButton);
            if (_targetHeld)
            {
                target = ToWorld(GetViewport().GetMousePosition());
            }
        }

        if (IgnoreActionsWhileTyping && TextInputFocus.IsTyping(this))
        {
            return new MovementInput(Vector2.Zero, target);
        }

        return new MovementInput(
            ReadDirection(),
            target,
            _jump && Input.IsActionJustPressed(JumpAction),
            _jump && Input.IsActionPressed(JumpAction)
        );
    }

    /// <summary>
    /// Reports a destination on the next <see cref="Read"/>, e.g. from a gamepad-driven
    /// virtual cursor or a touch.
    /// </summary>
    public void SetTarget(Vector2 worldPosition)
    {
        _pendingTarget = worldPosition;
    }

    private Vector2 ReadDirection()
    {
        if (_left && _right && _up && _down)
        {
            return Input.GetVector(LeftAction, RightAction, UpAction, DownAction, Deadzone);
        }

        return new Vector2(
            Strength(_right, RightAction) - Strength(_left, LeftAction),
            Strength(_down, DownAction) - Strength(_up, UpAction)
        ).LimitLength();
    }

    private static float Strength(bool enabled, StringName action)
    {
        return enabled ? Input.GetActionStrength(action) : 0f;
    }

    // Once, so that a misspelt action warns a single time rather than erroring every tick.
    private void CheckActions()
    {
        if (_actionsChecked)
        {
            return;
        }

        _actionsChecked = true;
        _left = IsUsable(LeftAction);
        _right = IsUsable(RightAction);
        _up = IsUsable(UpAction);
        _down = IsUsable(DownAction);
        _jump = IsUsable(JumpAction);
    }

    private bool IsUsable(StringName? action)
    {
        if (action is null || action.IsEmpty)
        {
            return false;
        }

        if (InputMap.HasAction(action))
        {
            return true;
        }

        GD.PushWarning(
            $"InputHandlerComponent '{Name}': no '{action}' action in the Input Map; ignoring it."
        );
        return false;
    }

    // Viewport to world coordinates, so that targets are right under a Camera2D.
    private Vector2 ToWorld(Vector2 viewportPosition)
    {
        return IsInsideTree()
            ? GetViewport().GetCanvasTransform().AffineInverse() * viewportPosition
            : viewportPosition;
    }
}
