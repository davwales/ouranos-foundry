#nullable enable

using System;
using System.Collections.Generic;
using System.Linq;
using Godot;
using Ouranos.Foundry.Core.Utils;

namespace Ouranos.Foundry.Core.Types;

/// <summary>
/// The global list of watched values that a debug overlay (the <c>DebugConsole</c>
/// feature's <c>DebugOverlay</c>, or your own) shows, so any code can watch a value without a
/// reference to the overlay:
/// <code>DebugWatches.Watch(this, "Health", () =&gt; health.CurrentHealth);</code>
/// Watching a label that is already watched replaces its getter. Getters run on the main
/// thread whenever the overlay refreshes, so keep them cheap.
/// </summary>
public static class DebugWatches
{
    private static readonly object Gate = new();
    private static readonly List<Entry> Watches = [];

    public static int Count => Live().Count;

    /// <summary>
    /// Shows <paramref name="label"/> with the value <paramref name="getter"/> returns until
    /// the returned registration is disposed. If the getter is a method of a Godot object (or
    /// a lambda capturing only <c>this</c>) that is freed, the watch goes with it.
    /// </summary>
    public static IDisposable Watch(string label, Func<object?> getter)
    {
        return Watch(null, label, getter);
    }

    /// <summary>
    /// Like <see cref="Watch(string, Func{object})"/>, but also ends when
    /// <paramref name="owner"/> exits the tree.
    /// </summary>
    public static IDisposable Watch(Node? owner, string label, Func<object?> getter)
    {
        ArgumentNullException.ThrowIfNull(getter);
        return Add(new Entry(label, getter), owner, getter.Target as GodotObject);
    }

    /// <summary>
    /// Watches the value a Godot <see cref="Callable"/> returns, e.g. a GDScript lambda.
    /// Ends when the callable's object is freed or, if it is a node, exits the tree.
    /// </summary>
    public static IDisposable Watch(string label, Callable getter)
    {
        var watch = new Entry(label, () => getter.Call().ToString());
        return Add(watch, getter.Target as Node, getter.Target);
    }

    /// <summary>Stops watching <paramref name="label"/>.</summary>
    public static void Unwatch(string label)
    {
        foreach (var watch in Live().Where(watch => watch.Label == label))
        {
            watch.Dispose();
        }
    }

    /// <summary>
    /// The live watches and their current values, formatted, in the order they were first
    /// watched. A getter that throws shows its error message instead.
    /// </summary>
    public static IReadOnlyList<(string Label, string Value)> Read()
    {
        return
        [
            .. Live()
                .Select(watch =>
                {
                    try
                    {
                        return (watch.Label, DebugArguments.Format(watch.Getter()));
                    }
                    catch (Exception e)
                    {
                        return (watch.Label, $"<{e.Message}>");
                    }
                }),
        ];
    }

    private static Entry Add(Entry watch, Node? owner, GodotObject? target)
    {
        lock (Gate)
        {
            Watches.RemoveAll(other => !other.IsLive);
            var index = Watches.FindIndex(other => other.Label == watch.Label);
            if (index >= 0)
            {
                Watches[index].Replaced = true;
                Watches[index] = watch;
            }
            else
            {
                Watches.Add(watch);
            }
        }

        watch.Track(owner, target);
        return watch;
    }

    private static List<Entry> Live()
    {
        lock (Gate)
        {
            return [.. Watches.Where(watch => watch.IsLive)];
        }
    }

    private static void Remove(Entry watch)
    {
        lock (Gate)
        {
            Watches.Remove(watch);
        }
    }

    private sealed class Entry(string label, Func<object?> getter) : IDisposable
    {
        private Node? _owner;
        private GodotObject? _target;
        private Callable _onOwnerExiting;
        private bool _disposed;

        public string Label { get; } = label;

        public Func<object?> Getter { get; } = getter;

        // Set when a newer watch of the same label took this one's place.
        public bool Replaced { get; set; }

        public bool IsLive =>
            !_disposed
            && !Replaced
            && (_owner is null || GodotObject.IsInstanceValid(_owner))
            && (_target is null || GodotObject.IsInstanceValid(_target));

        public void Track(Node? owner, GodotObject? target)
        {
            _owner = owner;
            _target = target;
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
            Remove(this);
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
}
