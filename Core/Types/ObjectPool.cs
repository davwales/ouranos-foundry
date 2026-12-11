#nullable enable

using System;
using System.Collections.Generic;

namespace Ouranos.Foundry.Core.Types;

/// <summary>
/// Reuses plain C# objects (path nodes, command buffers, scratch lists) instead of
/// allocating them over and over. For scene nodes use <c>NodePool</c>.
/// <para>
/// Objects that implement <see cref="IPoolable"/> get its hooks; <c>onGet</c> and
/// <c>onRelease</c> do the same job for types you can't change, e.g.
/// <c>new ObjectPool&lt;List&lt;int&gt;&gt;(() =&gt; [], onRelease: list =&gt; list.Clear())</c>.
/// Not thread-safe: use one pool per thread, or lock around it.
/// </para>
/// </summary>
/// <param name="create">Makes a new object when none is available.</param>
/// <param name="onGet">Runs on every object handed out, before <c>OnTakenFromPool</c>.</param>
/// <param name="onRelease">Runs on every object that comes back, after <c>OnReturnedToPool</c>.</param>
/// <param name="maxSize">How many idle objects to keep; the rest are left to the GC. 0: no limit.</param>
public sealed class ObjectPool<T>(
    Func<T> create,
    Action<T>? onGet = null,
    Action<T>? onRelease = null,
    int maxSize = 0
)
    where T : class
{
    private readonly Stack<T> _available = new();

    // Catches a double release without walking the stack.
    private readonly HashSet<T> _availableSet = new(ReferenceEqualityComparer.Instance);

    /// <summary>Idle objects, ready to be handed out.</summary>
    public int AvailableCount => _available.Count;

    /// <summary>Objects handed out and not yet released.</summary>
    public int ActiveCount { get; private set; }

    public T Get()
    {
        if (!_available.TryPop(out var item))
        {
            item = create();
        }

        _availableSet.Remove(item);
        ActiveCount++;
        onGet?.Invoke(item);
        (item as IPoolable)?.OnTakenFromPool();
        return item;
    }

    /// <summary>
    /// Gives an object back. Returns false, changing nothing, when it is already in the pool.
    /// An object the pool didn't create is adopted.
    /// </summary>
    public bool Release(T item)
    {
        if (_availableSet.Contains(item))
        {
            return false;
        }

        ActiveCount = Math.Max(ActiveCount - 1, 0);
        (item as IPoolable)?.OnReturnedToPool();
        onRelease?.Invoke(item);
        Keep(item);
        return true;
    }

    /// <summary>Creates objects ahead of time until <paramref name="count"/> are idle.</summary>
    public void Prewarm(int count)
    {
        var target = maxSize > 0 ? Math.Min(count, maxSize) : count;
        while (_available.Count < target)
        {
            Keep(create());
        }
    }

    /// <summary>Drops every idle object.</summary>
    public void Clear()
    {
        _available.Clear();
        _availableSet.Clear();
    }

    private void Keep(T item)
    {
        if (maxSize <= 0 || _available.Count < maxSize)
        {
            _available.Push(item);
            _availableSet.Add(item);
        }
    }
}
