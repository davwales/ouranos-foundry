#nullable enable

using System;
using System.Collections.Generic;
using System.Linq;

namespace Ouranos.Foundry.Features.Reputation.Types;

/// <summary>
/// Standing per scope, where scopes form a tree of any depth (region → city → character,
/// faction → rank, …). It is the logic behind <c>ReputationManager</c>, for use in plain C#.
/// <para>
/// A change counts fully at its own scope and partly along its line: every step up to a
/// parent or down to a child multiplies it by the child's inherit factor. It never moves
/// sideways, so helping a character raises its city a little and leaves the next city alone,
/// while helping a city raises everyone in it a little. Base values carry down the same way.
/// </para>
/// </summary>
public sealed class ReputationLedger
{
    private readonly Dictionary<string, Scope> _scopes = [];
    private (string Id, float MinValue)[] _tiers = [];

    /// <summary>
    /// Raised once per scope whose standing moved, including scopes that share in a change
    /// made elsewhere on their line.
    /// </summary>
    public event Action<ReputationChange>? Changed;

    public IReadOnlyCollection<string> Scopes => _scopes.Keys;

    public bool HasScope(string scope)
    {
        return _scopes.ContainsKey(scope);
    }

    /// <summary>
    /// Adds a scope. A parent has to be added before its children. Changes already made to
    /// its ancestors carry down to it at once. <paramref name="inheritFactor"/> is the share
    /// that passes between the scope and its parent, in both directions.
    /// </summary>
    public void AddScope(
        string id,
        string? parent = null,
        float inheritFactor = 0.5f,
        float baseValue = 0f
    )
    {
        if (_scopes.ContainsKey(id))
        {
            throw new ArgumentException($"Scope '{id}' was already added.", nameof(id));
        }

        _scopes[id] = new Scope(id, parent is null ? null : Find(parent), inheritFactor, baseValue);
    }

    /// <summary>
    /// Names ranges of standing. A tier covers its <c>MinValue</c> up to the next tier's; the
    /// lowest tier also covers everything below it.
    /// </summary>
    public void SetTiers(IEnumerable<(string Id, float MinValue)> tiers)
    {
        _tiers = [.. tiers.OrderBy(tier => tier.MinValue)];
    }

    /// <summary>The scope's own value plus its share of the rest of its line, or its pinned value.</summary>
    public float Get(string scope)
    {
        return Get(Find(scope));
    }

    /// <summary>The tier the scope's standing falls in. Null when no tiers are set.</summary>
    public string? GetTier(string scope)
    {
        return TierFor(Get(scope));
    }

    /// <summary>The tier a standing of <paramref name="value"/> falls in. Null when no tiers are set.</summary>
    public string? TierFor(float value)
    {
        return _tiers.Length == 0
            ? null
            : _tiers.LastOrDefault(tier => value >= tier.MinValue, _tiers[0]).Id;
    }

    public void Change(string scope, float delta, object? source = null)
    {
        var target = Find(scope);
        Mutate(source, () => Add(target, delta));
    }

    /// <summary>
    /// Fixes the scope's standing at <paramref name="value"/>, whatever happens on its line
    /// ("this character likes you regardless"). Changes are still recorded and apply again
    /// after <see cref="Unpin"/>.
    /// </summary>
    public void Pin(string scope, float value)
    {
        var target = Find(scope);
        Mutate(null, () => target.Pin = value);
    }

    public void Unpin(string scope)
    {
        var target = Find(scope);
        Mutate(null, () => target.Pin = null);
    }

    public bool IsPinned(string scope)
    {
        return Find(scope).Pin is not null;
    }

    /// <summary>The total changed directly at each scope, for saving. Unchanged scopes are left out.</summary>
    public Dictionary<string, float> GetChanges()
    {
        return _scopes
            .Values.Where(scope => scope.Delta != 0f)
            .ToDictionary(scope => scope.Id, scope => scope.Delta);
    }

    /// <summary>The pinned value of each pinned scope, for saving.</summary>
    public Dictionary<string, float> GetPins()
    {
        var pins = new Dictionary<string, float>();
        foreach (var scope in _scopes.Values)
        {
            if (scope.Pin is { } pin)
            {
                pins[scope.Id] = pin;
            }
        }

        return pins;
    }

    /// <summary>
    /// Replaces every change and pin with saved ones, as returned by <see cref="GetChanges"/>
    /// and <see cref="GetPins"/>. Entries for scopes the ledger doesn't have are ignored.
    /// </summary>
    public void Restore(
        IEnumerable<KeyValuePair<string, float>> changes,
        IEnumerable<KeyValuePair<string, float>> pins
    )
    {
        Mutate(null, () =>
        {
            foreach (var scope in _scopes.Values)
            {
                scope.Delta = 0f;
                scope.Raised = 0f;
                scope.Pin = null;
            }

            foreach (var (id, delta) in changes)
            {
                if (_scopes.TryGetValue(id, out var scope))
                {
                    Add(scope, delta);
                }
            }

            foreach (var (id, pin) in pins)
            {
                if (_scopes.TryGetValue(id, out var scope))
                {
                    scope.Pin = pin;
                }
            }
        });
    }

    private static float Get(Scope scope)
    {
        if (scope.Pin is { } pin)
        {
            return pin;
        }

        var value = scope.BaseValue + scope.Delta + scope.Raised;
        var share = 1f;
        for (var child = scope; child.Parent is { } parent; child = parent)
        {
            share *= child.InheritFactor;
            value += share * (parent.BaseValue + parent.Delta);
        }

        return value;
    }

    private static void Add(Scope scope, float delta)
    {
        scope.Delta += delta;
        for (var child = scope; child.Parent is { } parent; child = parent)
        {
            delta *= child.InheritFactor;
            parent.Raised += delta;
        }
    }

    private Scope Find(string scope)
    {
        return _scopes.TryGetValue(scope, out var found)
            ? found
            : throw new ArgumentException($"Unknown scope '{scope}'.", nameof(scope));
    }

    private void Mutate(object? source, Action mutate)
    {
        var before = _scopes.Values.Select(scope => (Scope: scope, Value: Get(scope))).ToArray();
        mutate();
        foreach (var (scope, previous) in before)
        {
            var current = Get(scope);
            if (!current.Equals(previous))
            {
                Changed?.Invoke(new ReputationChange(scope.Id, previous, current, source));
            }
        }
    }

    private sealed class Scope(string id, Scope? parent, float inheritFactor, float baseValue)
    {
        public string Id { get; } = id;

        public Scope? Parent { get; } = parent;

        public float InheritFactor { get; } = inheritFactor;

        public float BaseValue { get; } = baseValue;

        /// <summary>The total changed directly at this scope.</summary>
        public float Delta { get; set; }

        /// <summary>The share of changes made at descendants.</summary>
        public float Raised { get; set; }

        public float? Pin { get; set; }
    }
}
