#nullable enable

using System;
using Godot;

namespace Ouranos.Foundry.Core.Utils;

/// <summary>
/// An entry in one of Core's global registries (<c>EventBus</c>, <c>DebugCommands</c>,
/// <c>DebugWatches</c>). It ends when it is disposed, when its owner exits the tree, or when
/// the owner or the handler's Godot object is freed.
/// </summary>
internal class OwnedRegistration : IDisposable
{
    private Node? _owner;
    private GodotObject? _target;
    private Callable _onOwnerExiting;
    private Action? _remove;
    private bool _disposed;

    public virtual bool IsLive =>
        !_disposed
        && (_owner is null || GodotObject.IsInstanceValid(_owner))
        && (_target is null || GodotObject.IsInstanceValid(_target));

    /// <summary>
    /// Starts tracking. <paramref name="remove"/> takes the entry out of its registry; it runs
    /// once, on the first of the ends above that calls <c>Dispose</c>.
    /// </summary>
    public void Watch(Node? owner, GodotObject? target, Action remove)
    {
        _owner = owner;
        _target = target;
        _remove = remove;
        if (owner is not null)
        {
            _onOwnerExiting = Callable.From(Dispose);
            owner.Connect(
                Node.SignalName.TreeExiting,
                _onOwnerExiting,
                (uint)GodotObject.ConnectFlags.OneShot
            );
        }
    }

    public void Dispose()
    {
        if (_disposed)
        {
            return;
        }

        _disposed = true;
        _remove?.Invoke();
        if (
            _owner is not null
            && GodotObject.IsInstanceValid(_owner)
            && _owner.IsConnected(Node.SignalName.TreeExiting, _onOwnerExiting)
        )
        {
            _owner.Disconnect(Node.SignalName.TreeExiting, _onOwnerExiting);
        }
    }
}
