#nullable enable

using System;
using Godot;
using Ouranos.Foundry.Core.Nodes;
using Ouranos.Foundry.Core.Resources;
using Ouranos.Foundry.Core.Types;
using Ouranos.Foundry.Core.Utils;

namespace Ouranos.Foundry.Features.Health.Nodes;

[GlobalClass]
[Icon("res://addons/ouranos_foundry/Assets/icons/foundry_node.svg")]
public partial class HealthComponent : Node, ISaveable
{
    /// <summary>
    /// The key a <c>SaveManager</c> stores this component under. Empty: its node path.
    /// </summary>
    [Export]
    public string SaveKey { get; private set; } = "";

    [Export]
    public float BaseMaxHealth { get; private set; } = 100f;

    /// <summary>
    /// -1 = full health on spawn, any positive value = explicit starting health.
    /// </summary>
    [Export]
    public float StartingHealth { get; private set; } = -1f;

    /// <summary>
    /// A stat block whose <c>MaxHealthStat</c> is the max health, instead of
    /// <c>BaseMaxHealth</c>: the entity spawns at full stat-derived health, and the component
    /// follows the stat as gear and effects change it. Health above a lowered max is clamped
    /// at the end of the frame.
    /// </summary>
    [Export]
    public StatBlock? Stats { get; private set; }

    [Export]
    public StringName MaxHealthStat { get; private set; } = "max_health";

    /// <summary>
    /// If assigned, called every time MaxHealth is read, ahead of <c>Stats</c> and
    /// <c>BaseMaxHealth</c>. Call <c>RefreshMaxHealth</c> when what it reads changes.
    /// </summary>
    public Func<float>? MaxHealthProvider { get; set; }

    [Export]
    public bool IsInvulnerable { get; private set; }

    [Export]
    public bool AllowRevival { get; private set; }

    public float MaxHealth => MaxHealthProvider?.Invoke() ?? StatMaxHealth ?? BaseMaxHealth;

    private float? StatMaxHealth =>
        Stats is not null && Stats.HasStat(MaxHealthStat) ? Stats.GetValue(MaxHealthStat) : null;

    private float _currentHealth;
    private bool _isClampQueued;

    // isDead is ALWAYS derived: _currentHealth <= 0.0f. Never stored independently.

    public float CurrentHealth => _currentHealth;

    public bool IsDead => _currentHealth <= 0f;

    public float HealthFraction => MaxHealth > 0f ? _currentHealth / MaxHealth : 0f;

    [Signal]
    public delegate void MaxHealthChangedEventHandler(float max);

    [Signal]
    public delegate void HealthChangedEventHandler(float current, float max);

    [Signal]
    public delegate void HealthIncreasedEventHandler(
        float amount,
        float current,
        GodotObject? source
    );

    /// <summary><paramref name="damageType"/> is null for untyped damage and for <c>Kill</c>.</summary>
    [Signal]
    public delegate void HealthDecreasedEventHandler(
        float amount,
        float current,
        GodotObject? source,
        DamageTypeDefinition? damageType
    );

    [Signal]
    public delegate void HealthDepletedEventHandler();

    [Signal]
    public delegate void HealthRestoredEventHandler();

    public override void _EnterTree()
    {
        Stats?.StatChanged += OnStatChanged;
    }

    public override void _ExitTree()
    {
        if (Stats is not null && IsInstanceValid(Stats))
        {
            Stats.StatChanged -= OnStatChanged;
        }
    }

    public override void _Ready()
    {
        base._Ready();

        if (Stats is not null && StatMaxHealth is null)
        {
            GD.PushError(
                $"HealthComponent '{Name}': Stats has no '{MaxHealthStat}' stat; using BaseMaxHealth."
            );
        }

        if (StartingHealth < 0f)
        {
            _currentHealth = MaxHealth;
        }
        else
        {
            _currentHealth = Mathf.Clamp(StartingHealth, 0f, MaxHealth);
        }

        EmitSignal(SignalName.MaxHealthChanged, MaxHealth);
        EmitSignal(SignalName.HealthChanged, _currentHealth, MaxHealth);
    }

    public void SetInvulnerable(bool isInvulnerable)
    {
        IsInvulnerable = isInvulnerable;
    }

    public float RefreshMaxHealth()
    {
        var max = MaxHealth;
        var clamped = 0f;

        if (_currentHealth > max)
        {
            clamped = _currentHealth - max;
            _currentHealth = max;
        }

        EmitSignal(SignalName.MaxHealthChanged, max);
        EmitSignal(SignalName.HealthChanged, _currentHealth, max);

        return clamped;
    }

    public float SetBaseMaxHealth(float value, bool clampCurrent = true)
    {
        BaseMaxHealth = Mathf.Max(1f, value);

        if (clampCurrent && _currentHealth > MaxHealth)
        {
            _currentHealth = MaxHealth;
        }

        EmitSignal(SignalName.MaxHealthChanged, MaxHealth);
        EmitSignal(SignalName.HealthChanged, _currentHealth, MaxHealth);
        return MaxHealth;
    }

    /// <summary>
    /// Deals damage and returns the amount actually removed. Does nothing when dead or
    /// invulnerable. <paramref name="source"/> (the attacker, effect or hazard) and
    /// <paramref name="damageType"/> (null: untyped) are passed to
    /// <see cref="ModifyDamage"/> and carried by <c>HealthDecreased</c>.
    /// </summary>
    public float Damage(
        float amount,
        GodotObject? source = null,
        DamageTypeDefinition? damageType = null
    )
    {
        if (amount <= 0f || IsDead || IsInvulnerable)
        {
            return 0f;
        }

        amount = ModifyDamage(amount, source, damageType);

        return amount > 0f ? Decrease(Mathf.Min(amount, _currentHealth), source, damageType) : 0f;
    }

    /// <summary>
    /// Heals and returns the amount actually restored. Does nothing when dead, unless
    /// <see cref="AllowRevival"/> is set; use <see cref="Revive"/> to bring the dead back.
    /// </summary>
    public float Heal(float amount, GodotObject? source = null)
    {
        if (amount <= 0f || (IsDead && !AllowRevival))
        {
            return 0f;
        }

        amount = Mathf.Min(ModifyHeal(amount, source), MaxHealth - _currentHealth);

        return amount > 0f ? Increase(amount, source) : 0f;
    }

    /// <summary>
    /// Removes all remaining health, ignoring invulnerability and <see cref="ModifyDamage"/>
    /// (kill planes, executes, debug commands). Returns the amount removed: 0 if already dead.
    /// </summary>
    public float Kill(GodotObject? source = null)
    {
        return IsDead ? 0f : Decrease(_currentHealth, source, null);
    }

    /// <summary>
    /// Brings a dead entity back with <paramref name="health"/>, or full health when it is
    /// zero or negative. Works whatever <see cref="AllowRevival"/> says and skips
    /// <see cref="ModifyHeal"/>. Returns false if the entity is alive.
    /// </summary>
    public bool Revive(float health = -1f, GodotObject? source = null)
    {
        if (!IsDead)
        {
            return false;
        }

        var max = MaxHealth;
        var amount = health > 0f ? Mathf.Min(health, max) : max;

        return amount > 0f && Increase(amount, source) > 0f;
    }

    /// <summary>
    /// Sets health directly, clamped to 0..<see cref="MaxHealth"/>: respawns, pooled reuse,
    /// scripted moments. It isn't damage or healing, so it skips invulnerability and the
    /// modify hooks and emits only <c>HealthChanged</c>, plus <c>HealthDepleted</c> or
    /// <c>HealthRestored</c> when it kills or revives.
    /// </summary>
    public void SetHealth(float value)
    {
        Assign(Mathf.Clamp(value, 0f, MaxHealth));
    }

    public void ResetToFull()
    {
        SetHealth(MaxHealth);
    }

    /// <summary>
    /// Adjusts incoming damage before it is applied: armour, resistances by
    /// <paramref name="damageType"/>, shields, "survive at 1 HP". Return 0 or less to
    /// negate it. Not called while dead or invulnerable, or by <see cref="Kill"/>.
    /// </summary>
    protected virtual float ModifyDamage(
        float amount,
        GodotObject? source,
        DamageTypeDefinition? damageType
    )
    {
        return amount;
    }

    /// <summary>
    /// Adjusts incoming healing before it is applied: healing bonuses, anti-heal debuffs.
    /// Return 0 or less to negate it.
    /// </summary>
    protected virtual float ModifyHeal(float amount, GodotObject? source)
    {
        return amount;
    }

    public virtual Godot.Collections.Dictionary<string, Variant> Serialize()
    {
        return new Godot.Collections.Dictionary<string, Variant>
        {
            { "current_health", _currentHealth },
            { "max_health", MaxHealth },
        };
    }

    /// <summary>
    /// Restores health saved by <see cref="Serialize"/>, emitting <c>HealthDepleted</c> or
    /// <c>HealthRestored</c> if that kills or revives. Data without a health value changes nothing.
    /// </summary>
    public virtual void Deserialize(Godot.Collections.Dictionary<string, Variant> data)
    {
        if (!data.TryGetValue("current_health", out var saved))
        {
            return;
        }

        var health = Mathf.Max(saved.As<float>(), 0f);

        // Whatever a provider or stat block reads (equipment, effects) may not be loaded
        // yet, so its max can't be trusted here. RefreshMaxHealth clamps once it is, as does
        // the end of a frame in which the stat changed.
        var isMaxFixed = MaxHealthProvider is null && StatMaxHealth is null;
        Assign(isMaxFixed ? Mathf.Min(health, MaxHealth) : health);
    }

    private void OnStatChanged(StringName statId, float oldValue, float newValue)
    {
        if (statId != MaxHealthStat || MaxHealthProvider is not null)
        {
            return;
        }

        EmitSignal(SignalName.MaxHealthChanged, MaxHealth);
        EmitSignal(SignalName.HealthChanged, _currentHealth, MaxHealth);

        // Health above the new max is clamped at the end of the frame, not here: a load, or
        // a swap of gear, lowers the stat on its way to a value that may be higher again.
        if (!_isClampQueued)
        {
            _isClampQueued = true;
            CallDeferred(MethodName.ClampToMaxHealth);
        }
    }

    private void ClampToMaxHealth()
    {
        _isClampQueued = false;
        if (_currentHealth > MaxHealth)
        {
            RefreshMaxHealth();
        }
    }

    private float Decrease(float amount, GodotObject? source, DamageTypeDefinition? damageType)
    {
        _currentHealth -= amount;

        // Decided before the signals below: a handler that deals the killing blow emits
        // HealthDepleted from its own Damage call, and this one must not repeat it.
        var depleted = IsDead;

        EmitSignal(
            SignalName.HealthDecreased,
            amount,
            _currentHealth,
            NullableVariant.From(source),
            NullableVariant.From(damageType)
        );
        EmitSignal(SignalName.HealthChanged, _currentHealth, MaxHealth);

        if (depleted)
        {
            EmitSignal(SignalName.HealthDepleted);
        }

        return amount;
    }

    private float Increase(float amount, GodotObject? source)
    {
        var restored = IsDead;
        _currentHealth += amount;

        EmitSignal(
            SignalName.HealthIncreased,
            amount,
            _currentHealth,
            NullableVariant.From(source)
        );
        EmitSignal(SignalName.HealthChanged, _currentHealth, MaxHealth);

        if (restored)
        {
            EmitSignal(SignalName.HealthRestored);
        }

        return amount;
    }

    private void Assign(float health)
    {
        if (Mathf.IsEqualApprox(health, _currentHealth))
        {
            return;
        }

        var wasDead = IsDead;
        _currentHealth = health;

        EmitSignal(SignalName.HealthChanged, _currentHealth, MaxHealth);

        if (IsDead != wasDead)
        {
            EmitSignal(wasDead ? SignalName.HealthRestored : SignalName.HealthDepleted);
        }
    }

    Godot.Collections.Dictionary<string, Variant> ISaveable.Save()
    {
        return Serialize();
    }

    void ISaveable.Load(Godot.Collections.Dictionary<string, Variant> data)
    {
        Deserialize(data);
    }
}
