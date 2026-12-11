#nullable enable

using System.Collections.Generic;
using Godot;
using Ouranos.Foundry.Core.Types;

namespace Ouranos.Foundry.Core.Nodes;

/// <summary>
/// Reuses instances of <c>Scene</c> instead of instantiating and freeing them: projectiles,
/// hit effects, pickups, floating text. <c>Get</c> hands one out and <c>Release</c> (or
/// <c>Recycle</c>, from the node itself) takes it back.
/// <para>
/// An idle node stays in the tree as a child of the pool, hidden and with processing
/// disabled, which also takes its collision objects out of the physics world. A node in use
/// is a child of the pool too unless <c>Get</c> is given another parent. A reused node keeps
/// the state it was released with: reset it in <see cref="IPoolable"/>, or in
/// <c>on_taken_from_pool()</c> / <c>on_returned_to_pool()</c> from GDScript.
/// </para>
/// </summary>
[GlobalClass]
[Icon("res://addons/ouranos_foundry/Assets/icons/foundry_node.svg")]
public partial class NodePool : Node
{
    /// <summary>The metadata a pooled node carries: the pool it belongs to.</summary>
    public static readonly StringName PoolMeta = "foundry_node_pool";

    private static readonly StringName _processModeMeta = "foundry_node_pool_process_mode";
    private static readonly StringName _takenMethod = "on_taken_from_pool";
    private static readonly StringName _returnedMethod = "on_returned_to_pool";

    [Export]
    public PackedScene? Scene { get; private set; }

    /// <summary>How many nodes to create up front, in <c>_Ready</c>, so the first uses don't hitch.</summary>
    [Export(PropertyHint.Range, "0,256,1,or_greater")]
    public int Prewarm { get; private set; }

    /// <summary>The most nodes the pool keeps, in use and idle together. 0: no limit.</summary>
    [Export(PropertyHint.Range, "0,256,1,or_greater")]
    public int MaxSize { get; private set; }

    /// <summary>What <c>Get</c> does when all <c>MaxSize</c> nodes are in use.</summary>
    [Export]
    public PoolOverflow Overflow { get; private set; } = PoolOverflow.Grow;

    /// <summary>
    /// Releases every node this long after it is taken, for fire-and-forget effects. 0: a
    /// node stays out until it is released. <c>ReleaseAfter</c> sets it per node.
    /// </summary>
    [Export(PropertyHint.Range, "0,60,0.01,or_greater,suffix:s")]
    public double Lifetime { get; private set; }

    [Signal]
    public delegate void TakenEventHandler(Node node);

    [Signal]
    public delegate void ReleasedEventHandler(Node node);

    private readonly Stack<Node> _available = new();

    // Oldest first, for PoolOverflow.ReuseOldest.
    private readonly List<Node> _active = [];
    private readonly List<(Node Node, double TimeLeft)> _expiring = [];
    private readonly List<Node> _expired = [];

    // Nodes whose Recycle is waiting for the end of the frame.
    private readonly HashSet<Node> _recycling = [];

    /// <summary>Nodes handed out and not yet released.</summary>
    public int ActiveCount
    {
        get
        {
            Prune();
            return _active.Count;
        }
    }

    /// <summary>Idle nodes, ready to be handed out.</summary>
    public int AvailableCount => _available.Count;

    /// <summary>The pool <paramref name="node"/> came from, or null.</summary>
    public static NodePool? GetPool(Node node)
    {
        return
            node.HasMeta(PoolMeta)
            && node.GetMeta(PoolMeta).AsGodotObject() is NodePool pool
            && IsInstanceValid(pool)
            ? pool
            : null;
    }

    /// <summary>
    /// A drop-in for <c>QueueFree()</c> in a scene that may be pooled: gives
    /// <paramref name="node"/> back to its pool at the end of the frame, or frees it when it
    /// didn't come from one. Safe in physics callbacks, and harmless to call twice.
    /// </summary>
    public static void Recycle(Node node)
    {
        if (!IsInstanceValid(node))
        {
            return;
        }

        if (GetPool(node) is { } pool)
        {
            pool.QueueRelease(node);
        }
        else
        {
            node.QueueFree();
        }
    }

    public override void _Ready()
    {
        // Not simply off: an earlier node's _Ready may already have taken a timed node.
        SetProcess(_expiring.Count > 0);

        var count = MaxSize > 0 ? Mathf.Min(Prewarm, MaxSize) : Prewarm;
        while (_available.Count < count && Create(this) is { } node)
        {
            Store(node);
        }
    }

    public override void _Process(double delta)
    {
        Prune();
        for (var i = _expiring.Count - 1; i >= 0; i--)
        {
            var (node, timeLeft) = _expiring[i];
            _expiring[i] = (node, timeLeft - delta);
            if (timeLeft <= delta)
            {
                _expired.Add(node);
            }
        }

        // Release edits _expiring, so it runs after the loop over it.
        foreach (var node in _expired)
        {
            ReleaseIfActive(node);
        }

        _expired.Clear();
        SetProcess(_expiring.Count > 0);
    }

    /// <summary>
    /// Hands out a node, as a child of <paramref name="parent"/> (null: of the pool, which
    /// puts a <c>Node2D</c> or <c>Node3D</c> in world space). Returns null when the pool is
    /// full and <c>Overflow</c> is <c>Refuse</c>, or when it has no <c>Scene</c>.
    /// </summary>
    public Node? Get(Node? parent = null)
    {
        parent ??= this;
        var node = TakeAvailable();
        if (node is null && MaxSize > 0 && ActiveCount >= MaxSize)
        {
            switch (Overflow)
            {
                case PoolOverflow.Refuse:
                    return null;
                case PoolOverflow.ReuseOldest:
                    Release(_active[0]);
                    node = TakeAvailable();
                    break;
            }
        }

        node ??= Create(parent);
        if (node is null)
        {
            return null;
        }

        MoveTo(node, parent);
        Activate(node);
        _active.Add(node);
        if (Lifetime > 0)
        {
            Expire(node, Lifetime);
        }

        if (node is IPoolable poolable)
        {
            poolable.OnTakenFromPool();
        }
        else if (node.HasMethod(_takenMethod))
        {
            node.Call(_takenMethod);
        }

        EmitSignal(SignalName.Taken, node);
        return node;
    }

    /// <summary><c>Get</c>, cast. Null also when the scene's root isn't a <typeparamref name="T"/>.</summary>
    public T? Get<T>(Node? parent = null)
        where T : Node
    {
        var node = Get(parent);
        if (node is T typed)
        {
            return typed;
        }

        if (node is not null)
        {
            GD.PushError(
                $"NodePool '{Name}': its nodes are {node.GetType().Name}, not {typeof(T).Name}."
            );
            Release(node);
        }

        return null;
    }

    /// <summary>
    /// Takes a node back now. Returns false, with an error, for a node that is already
    /// released or isn't this pool's. In a physics callback use <c>Recycle</c>, which waits
    /// for the end of the frame.
    /// </summary>
    public bool Release(Node node)
    {
        if (!IsInstanceValid(node))
        {
            Prune();
            return false;
        }

        if (!_active.Remove(node))
        {
            GD.PushError(
                GetPool(node) == this
                    ? $"NodePool '{Name}': '{node.Name}' is already released."
                    : $"NodePool '{Name}': '{node.Name}' doesn't belong to this pool."
            );
            return false;
        }

        _expiring.RemoveAll(entry => entry.Node == node);
        _recycling.Remove(node);

        if (node is IPoolable poolable)
        {
            poolable.OnReturnedToPool();
        }
        else if (node.HasMethod(_returnedMethod))
        {
            node.Call(_returnedMethod);
        }

        EmitSignal(SignalName.Released, node);

        if (MaxSize > 0 && _active.Count + _available.Count >= MaxSize)
        {
            // Made by PoolOverflow.Grow, over the limit.
            Deactivate(node);
            node.QueueFree();
        }
        else
        {
            Store(node);
        }

        return true;
    }

    /// <summary>
    /// Releases <paramref name="node"/> in <paramref name="seconds"/>, unless it is released
    /// sooner. Replaces the time left from <c>Lifetime</c> or an earlier call. The countdown
    /// pauses with the pool.
    /// </summary>
    public void ReleaseAfter(Node node, double seconds)
    {
        if (!_active.Contains(node))
        {
            GD.PushError($"NodePool '{Name}': '{node.Name}' is not in use.");
            return;
        }

        _expiring.RemoveAll(entry => entry.Node == node);
        Expire(node, seconds);
    }

    /// <summary>Takes back every node in use, e.g. when a level restarts.</summary>
    public void ReleaseAll()
    {
        Prune();
        foreach (var node in _active.ToArray())
        {
            ReleaseIfActive(node);
        }
    }

    /// <summary>Makes a new node when none is idle. The default instantiates <c>Scene</c>.</summary>
    protected virtual Node? CreateInstance()
    {
        if (Scene is null)
        {
            GD.PushError($"NodePool '{Name}': no Scene to instantiate.");
            return null;
        }

        return Scene.Instantiate();
    }

    /// <summary>
    /// Switches a node on as it is handed out. The default restores its process mode,
    /// shows it and puts its collision objects back in the physics world.
    /// </summary>
    protected virtual void Activate(Node node)
    {
        if (node.HasMeta(_processModeMeta))
        {
            node.ProcessMode = (ProcessModeEnum)node.GetMeta(_processModeMeta).AsInt32();
        }

        SetVisible(node, true);

        // Physics doesn't notice a collision object that comes back where it was until it
        // moves, so a pickup respawning in place would be missed. Setting the transform,
        // even to the same value, tells it.
        switch (node)
        {
            case Node2D node2D:
                node2D.Transform = node2D.Transform;
                break;
            case Node3D node3D:
                node3D.Transform = node3D.Transform;
                break;
        }
    }

    /// <summary>
    /// Switches a node off while it is idle. The default disables its processing, which
    /// also removes its collision objects from the physics world, and hides it.
    /// </summary>
    protected virtual void Deactivate(Node node)
    {
        node.SetMeta(_processModeMeta, (int)node.ProcessMode);
        node.ProcessMode = ProcessModeEnum.Disabled;
        SetVisible(node, false);
    }

    private static void SetVisible(Node node, bool visible)
    {
        switch (node)
        {
            case CanvasItem item:
                item.Visible = visible;
                break;
            case Node3D node3D:
                node3D.Visible = visible;
                break;
            case CanvasLayer layer:
                layer.Visible = visible;
                break;
        }
    }

    private Node? Create(Node parent)
    {
        var node = CreateInstance();
        if (node is null)
        {
            return null;
        }

        node.SetMeta(PoolMeta, this);
        parent.AddChild(node);
        return node;
    }

    private void Store(Node node)
    {
        Deactivate(node);
        MoveTo(node, this);
        _available.Push(node);
    }

    private Node? TakeAvailable()
    {
        while (_available.TryPop(out var node))
        {
            if (IsInstanceValid(node))
            {
                return node;
            }
        }

        return null;
    }

    private void Expire(Node node, double seconds)
    {
        _expiring.Add((node, seconds));
        SetProcess(true);
    }

    private void QueueRelease(Node node)
    {
        if (_recycling.Add(node))
        {
            CallDeferred(MethodName.ReleaseRecycled, node);
        }
    }

    // A node released, and perhaps handed out again, since its Recycle is left alone.
    private void ReleaseRecycled(Node node)
    {
        if (_recycling.Remove(node))
        {
            ReleaseIfActive(node);
        }
    }

    // For deferred and timed releases, which may find the node already back or freed.
    private void ReleaseIfActive(Node node)
    {
        if (IsInstanceValid(node) && _active.Contains(node))
        {
            Release(node);
        }
    }

    // Drops nodes that were freed while in use.
    private void Prune()
    {
        _active.RemoveAll(static node => !IsInstanceValid(node));
        _expiring.RemoveAll(static entry => !IsInstanceValid(entry.Node));
    }

    private static void MoveTo(Node node, Node parent)
    {
        var current = node.GetParent();
        if (current == parent)
        {
            return;
        }

        current?.RemoveChild(node);
        parent.AddChild(node);
    }
}
