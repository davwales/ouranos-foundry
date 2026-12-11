using Godot;
using Ouranos.Foundry.Core.Nodes;
using Ouranos.Foundry.Core.Types;

namespace Ouranos.Foundry.Demos.Pooling;

/// <summary>
/// Sprays bullets from a <see cref="NodePool"/> and shows how many are in use and idle.
/// Lower the pool size below what the fire rate needs to see each overflow policy.
/// </summary>
public partial class PoolingDemo : Node2D
{
    private const float BulletSpeed = 260f;

    [Export]
    public NodePool? Bullets { get; private set; }

    [Export]
    public Label? Stats { get; private set; }

    [Export]
    public Slider? FireRate { get; private set; }

    [Export]
    public SpinBox? MaxSize { get; private set; }

    [Export]
    public OptionButton? Overflow { get; private set; }

    private double _toFire;
    private float _angle;
    private int _created;
    private int _refused;

    public override void _Ready()
    {
        if (Bullets is null || MaxSize is null || Overflow is null)
        {
            GD.PushError("PoolingDemo: Bullets, MaxSize and Overflow must be assigned.");
            SetProcess(false);
            return;
        }

        Bullets.ChildEnteredTree += OnBulletCreated;
        _created = Bullets.GetChildCount();

        foreach (var policy in System.Enum.GetValues<PoolOverflow>())
        {
            Overflow.AddItem(policy.ToString(), (int)policy);
        }

        // The pool's exports are fixed at runtime for a game; the demo edits them the way
        // the inspector would.
        MaxSize.Value = Bullets.MaxSize;
        Overflow.Selected = (int)Bullets.Overflow;
        MaxSize.ValueChanged += OnMaxSizeChanged;
        Overflow.ItemSelected += OnOverflowSelected;

        DebugWatches.Watch(this, "Bullets in use", () => Bullets.ActiveCount);
    }

    public override void _ExitTree()
    {
        if (Bullets is null || MaxSize is null || Overflow is null)
        {
            return;
        }

        Bullets.ChildEnteredTree -= OnBulletCreated;
        MaxSize.ValueChanged -= OnMaxSizeChanged;
        Overflow.ItemSelected -= OnOverflowSelected;
    }

    public override void _Process(double delta)
    {
        if (Bullets is null)
        {
            return;
        }

        _toFire += (FireRate?.Value ?? 60) * delta;
        for (; _toFire >= 1; _toFire--)
        {
            Fire(Bullets);
        }

        Stats?.Text =
            $"In use: {Bullets.ActiveCount}   Idle: {Bullets.AvailableCount}   "
            + $"Instantiated: {_created}   Refused: {_refused}";
    }

    private void Fire(NodePool pool)
    {
        _angle += 0.21f;
        var bullet = pool.Get<PooledBullet>();
        if (bullet is null)
        {
            _refused++;
            return;
        }

        bullet.Launch(
            GetViewportRect().GetCenter(),
            Vector2.FromAngle(_angle) * BulletSpeed,
            Color.FromHsv(_angle / Mathf.Tau % 1f, 0.6f, 1f)
        );
    }

    private void OnBulletCreated(Node bullet)
    {
        // A bullet that isn't ready yet is new, not one moving back from another parent.
        if (!bullet.IsNodeReady())
        {
            _created++;
        }
    }

    private void OnMaxSizeChanged(double value)
    {
        Bullets?.Set(NodePool.PropertyName.MaxSize, (int)value);
    }

    private void OnOverflowSelected(long index)
    {
        Bullets?.Set(NodePool.PropertyName.Overflow, (int)index);
    }
}
