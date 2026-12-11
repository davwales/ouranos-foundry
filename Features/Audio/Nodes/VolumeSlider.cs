#nullable enable

using Godot;

namespace Ouranos.Foundry.Features.Audio.Nodes;

/// <summary>
/// A slider for one audio bus's volume, from 0 (silent) to 1. It writes to the bus as it
/// moves and follows changes made elsewhere, such as a loaded save, so a settings menu
/// needs no code. Works with or without an <see cref="AudioManager"/>.
/// </summary>
[GlobalClass]
[Icon("res://addons/ouranos_foundry/Assets/icons/foundry_node.svg")]
public partial class VolumeSlider : HSlider
{
    [Export]
    public StringName Bus { get; private set; } = "Master";

    // What a new HSlider has before any script or scene touches it.
    private const double GodotMaxValue = 100;
    private const double GodotStep = 1;

    private int _busIndex = -1;

    public VolumeSlider()
    {
        // This runs when the script is attached, which is after the scene loader has set the
        // properties saved above `script`. So a default goes in only where the value is still
        // Godot's own, and whatever the scene set is kept.
        if (MaxValue == GodotMaxValue)
        {
            MaxValue = 1;
        }

        if (Step == GodotStep)
        {
            Step = 0.01;
        }

        if (CustomMinimumSize == Vector2.Zero)
        {
            CustomMinimumSize = new Vector2(160, 0);
        }
    }

    public override void _Ready()
    {
        ValueChanged += OnValueChanged;
    }

    public override void _ExitTree()
    {
        ValueChanged -= OnValueChanged;
    }

    public override void _Process(double delta)
    {
        // Resolved every frame, so buses added after _Ready (e.g. by an AudioManager) and
        // layout changes are picked up.
        _busIndex = AudioServer.GetBusIndex(Bus);
        Editable = _busIndex >= 0;
        if (_busIndex < 0)
        {
            return;
        }

        var volume = AudioServer.GetBusVolumeLinear(_busIndex);
        if (Mathf.Abs(volume - Value) > Step / 2)
        {
            SetValueNoSignal(volume);
        }
    }

    private void OnValueChanged(double value)
    {
        if (_busIndex >= 0)
        {
            AudioServer.SetBusVolumeLinear(_busIndex, (float)value);
        }
    }
}
