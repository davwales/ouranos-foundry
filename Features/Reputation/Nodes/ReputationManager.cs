#nullable enable

using System.Collections.Generic;
using System.Linq;
using Godot;
using Ouranos.Foundry.Core.Types;
using Ouranos.Foundry.Features.Reputation.Resources;
using Ouranos.Foundry.Features.Reputation.Types;

namespace Ouranos.Foundry.Features.Reputation.Nodes;

/// <summary>
/// The player's standing with every <see cref="ReputationScopeDefinition"/>: regions,
/// factions, towns, characters. A change counts fully at its scope and partly up and down
/// its line of parents and children (see <see cref="ReputationLedger"/>), and each scope
/// whose standing moves emits <c>ReputationChanged</c>, and <c>TierChanged</c> when it
/// crosses into another <see cref="ReputationTierDefinition"/>.
/// </summary>
[GlobalClass]
[Icon("res://addons/ouranos_foundry/Assets/icons/foundry_node.svg")]
public partial class ReputationManager : Node, ISaveable
{
    private const string ChangesKey = "changes";
    private const string PinsKey = "pins";

    /// <summary>
    /// The key a <c>SaveManager</c> stores the standings under. Empty: this node's path.
    /// </summary>
    [Export]
    public string SaveKey { get; private set; } = "";

    /// <summary>
    /// The scopes to track, in any order. Their parents are tracked too, listed or not. Read
    /// once, the first time the manager is used; add more later with <see cref="AddScope"/>.
    /// </summary>
    [Export]
    public Godot.Collections.Array<ReputationScopeDefinition> Scopes { get; private set; } = [];

    /// <summary>The tiers every scope's standing is named by, in any order. May be empty.</summary>
    [Export]
    public Godot.Collections.Array<ReputationTierDefinition> Tiers { get; private set; } = [];

    /// <summary>
    /// <paramref name="source"/> is what was passed to <c>Change</c>; null for a pin, unpin
    /// or load.
    /// </summary>
    [Signal]
    public delegate void ReputationChangedEventHandler(
        StringName scope,
        float previous,
        float current,
        Variant source
    );

    [Signal]
    public delegate void TierChangedEventHandler(
        StringName scope,
        ReputationTierDefinition previous,
        ReputationTierDefinition current
    );

    private readonly Dictionary<StringName, ReputationScopeDefinition> _scopes = [];
    private readonly Dictionary<string, ReputationTierDefinition> _tiers = [];
    private ReputationLedger? _ledger;

    private ReputationLedger Ledger => _ledger ??= CreateLedger();

    public bool HasScope(StringName scope)
    {
        return Ledger.HasScope(scope);
    }

    /// <summary>
    /// Starts tracking a scope and any of its parents that aren't tracked yet, e.g. for a
    /// character spawned at runtime. Returns false, with an error, if it can't be added.
    /// Add scopes before loading a save that has standings for them.
    /// </summary>
    public bool AddScope(ReputationScopeDefinition? definition)
    {
        var ledger = Ledger;
        var line = new List<ReputationScopeDefinition>();
        for (var scope = definition; scope is not null; scope = scope.Parent)
        {
            if (line.Contains(scope))
            {
                GD.PushError(
                    $"ReputationManager '{Name}': scope '{scope.Id}' is its own ancestor."
                );
                return false;
            }

            line.Add(scope);
        }

        if (line.Count == 0 || line.Any(scope => scope.Id.IsEmpty))
        {
            GD.PushError($"ReputationManager '{Name}': every scope needs a definition with an Id.");
            return false;
        }

        if (line.Any(scope => _scopes.TryGetValue(scope.Id, out var tracked) && tracked != scope))
        {
            GD.PushError(
                $"ReputationManager '{Name}': two different scopes share an Id in the line of '{line[0].Id}'."
            );
            return false;
        }

        // Parents first.
        foreach (var scope in Enumerable.Reverse(line))
        {
            if (_scopes.TryAdd(scope.Id, scope))
            {
                ledger.AddScope(scope.Id, scope.Parent?.Id, scope.InheritFactor, scope.BaseValue);
            }
        }

        return true;
    }

    /// <summary>The scope's own value plus its share of the rest of its line, or its pinned value.</summary>
    public float GetStanding(StringName scope)
    {
        return Check(scope) ? Ledger.Get(scope) : 0f;
    }

    /// <summary>The tier the scope's standing falls in. Null if there are no tiers.</summary>
    public ReputationTierDefinition? GetTier(StringName scope)
    {
        return Check(scope) ? TierFor(Ledger.Get(scope)) : null;
    }

    /// <summary>
    /// Raises or lowers the standing with a scope. Its parents and children share in it.
    /// <paramref name="source"/> is passed on to <c>ReputationChanged</c>: a quest, a
    /// character, a reason to show the player.
    /// </summary>
    public void Change(StringName scope, float delta, Variant source = default)
    {
        if (Check(scope))
        {
            Ledger.Change(scope, delta, source);
        }
    }

    /// <summary>
    /// Fixes the scope's standing at <paramref name="value"/>, whatever happens on its line.
    /// Changes are still recorded and apply again after <see cref="Unpin"/>.
    /// </summary>
    public void Pin(StringName scope, float value)
    {
        if (Check(scope))
        {
            Ledger.Pin(scope, value);
        }
    }

    public void Unpin(StringName scope)
    {
        if (Check(scope))
        {
            Ledger.Unpin(scope);
        }
    }

    public bool IsPinned(StringName scope)
    {
        return Check(scope) && Ledger.IsPinned(scope);
    }

    public virtual Godot.Collections.Dictionary<string, Variant> Save()
    {
        return new()
        {
            [ChangesKey] = new Godot.Collections.Dictionary<string, float>(Ledger.GetChanges()),
            [PinsKey] = new Godot.Collections.Dictionary<string, float>(Ledger.GetPins()),
        };
    }

    /// <summary>Replaces every change and pin. Saved scopes the manager doesn't have are ignored.</summary>
    public virtual void Load(Godot.Collections.Dictionary<string, Variant> data)
    {
        Ledger.Restore(ReadValues(data, ChangesKey), ReadValues(data, PinsKey));
    }

    private static Godot.Collections.Dictionary<string, float> ReadValues(
        Godot.Collections.Dictionary<string, Variant> data,
        string key
    )
    {
        return data.TryGetValue(key, out var values)
            ? values.AsGodotDictionary<string, float>()
            : [];
    }

    private bool Check(StringName scope)
    {
        if (Ledger.HasScope(scope))
        {
            return true;
        }

        GD.PushError($"ReputationManager '{Name}' has no scope '{scope}'.");
        return false;
    }

    private ReputationTierDefinition? TierFor(float value)
    {
        return Ledger.TierFor(value) is { } id ? _tiers[id] : null;
    }

    private ReputationLedger CreateLedger()
    {
        _ledger = new ReputationLedger();
        foreach (var tier in Tiers)
        {
            if (tier is null || tier.Id.IsEmpty || !_tiers.TryAdd(tier.Id, tier))
            {
                GD.PushError($"ReputationManager '{Name}': every tier needs a unique Id.");
            }
        }

        _ledger.SetTiers(_tiers.Select(tier => (tier.Key, tier.Value.MinValue)));
        foreach (var scope in Scopes)
        {
            AddScope(scope);
        }

        _ledger.Changed += OnLedgerChanged;
        return _ledger;
    }

    private void OnLedgerChanged(ReputationChange change)
    {
        EmitSignal(
            SignalName.ReputationChanged,
            change.Scope,
            change.Previous,
            change.Current,
            change.Source as Variant? ?? default
        );

        var previous = TierFor(change.Previous);
        var current = TierFor(change.Current);
        if (previous is not null && current is not null && previous != current)
        {
            EmitSignal(SignalName.TierChanged, change.Scope, previous, current);
        }
    }
}
