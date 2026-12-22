using System.Collections.Generic;
using GdUnit4;
using Godot;
using Ouranos.Foundry.Core.Nodes;
using Ouranos.Foundry.Core.Resources;
using Ouranos.Foundry.Features.Health.Nodes;
using Shouldly;

namespace Ouranos.Foundry.Tests.Features.Health;

[TestSuite]
[RequireGodotRuntime]
public class HealthComponentTests
{
    private static (Node root, HealthComponent component) CreateComponent(
        float baseMaxHealth = 100f,
        float startingHealth = -1f
    )
    {
        var root = new Node();
        var component = new HealthComponent()
            .With(HealthComponent.PropertyName.BaseMaxHealth, baseMaxHealth)
            .With(HealthComponent.PropertyName.StartingHealth, startingHealth);
        root.AddChild(component);
        return (root, component);
    }

    [TestCase]
    public void Damage_WhenAmountPositive_ShouldReduceHealthAndReturnDamage()
    {
        // Arrange
        var (root, component) = CreateComponent();
        component._Ready();

        // Act
        var result = component.Damage(30f);

        // Assert
        result.ShouldBe(30f);
        component.CurrentHealth.ShouldBe(70f);

        root.Free();
    }

    [TestCase]
    public void Damage_WhenAmountExceedsHealth_ShouldClampAndReturnRemaining()
    {
        // Arrange
        var (root, component) = CreateComponent(baseMaxHealth: 100f, startingHealth: 10f);
        component._Ready();

        // Act
        var result = component.Damage(30f);

        // Assert
        result.ShouldBe(10f);
        component.CurrentHealth.ShouldBe(0f);

        root.Free();
    }

    [TestCase]
    public void Damage_WhenDead_ShouldReturnZeroAndNotChangeHealth()
    {
        // Arrange
        var (root, component) = CreateComponent(startingHealth: 0f);
        component._Ready();

        // Act
        var result = component.Damage(10f);

        // Assert
        result.ShouldBe(0f);
        component.CurrentHealth.ShouldBe(0f);

        root.Free();
    }

    [TestCase]
    public void Damage_WhenInvulnerable_ShouldReturnZeroAndNotReduceHealth()
    {
        // Arrange
        var (root, component) = CreateComponent();
        component._Ready();
        component.SetInvulnerable(true);

        // Act
        var result = component.Damage(30f);

        // Assert
        result.ShouldBe(0f);
        component.CurrentHealth.ShouldBe(100f);
        component.IsInvulnerable.ShouldBe(true);

        root.Free();
    }

    [TestCase]
    public void Damage_WhenAmountZeroOrNegative_ShouldReturnZero()
    {
        // Arrange
        var (root, component) = CreateComponent();
        component._Ready();

        // Act
        var resultZero = component.Damage(0f);
        var resultNegative = component.Damage(-5f);

        // Assert
        resultZero.ShouldBe(0f);
        resultNegative.ShouldBe(0f);

        root.Free();
    }

    [TestCase]
    public void Heal_WhenAmountPositive_ShouldIncreaseHealthAndReturnHealing()
    {
        // Arrange
        var (root, component) = CreateComponent(startingHealth: 30f);
        component._Ready();

        // Act
        var result = component.Heal(20f);

        // Assert
        result.ShouldBe(20f);
        component.CurrentHealth.ShouldBe(50f);

        root.Free();
    }

    [TestCase]
    public void Heal_WhenWouldExceedMax_ShouldClampAndReturnActual()
    {
        // Arrange
        var (root, component) = CreateComponent(startingHealth: 90f);
        component._Ready();

        // Act
        var result = component.Heal(50f);

        // Assert
        result.ShouldBe(10f);
        component.CurrentHealth.ShouldBe(100f);

        root.Free();
    }

    [TestCase]
    public void Heal_WhenDeadWithoutRevival_ShouldReturnZero()
    {
        // Arrange
        var (root, component) = CreateComponent(startingHealth: 0f);
        component._Ready();
        component.Set(HealthComponent.PropertyName.AllowRevival, false);

        // Act
        var result = component.Heal(50f);

        // Assert
        result.ShouldBe(0f);
        component.CurrentHealth.ShouldBe(0f);
        component.AllowRevival.ShouldBe(false);

        root.Free();
    }

    [TestCase]
    public void Heal_WhenDeadWithRevival_ShouldRestoreHealth()
    {
        // Arrange
        var (root, component) = CreateComponent(startingHealth: 0f);
        component._Ready();
        component.Set(HealthComponent.PropertyName.AllowRevival, true);

        // Act
        var result = component.Heal(50f);

        // Assert
        result.ShouldBe(50f);
        component.CurrentHealth.ShouldBe(50f);
        component.AllowRevival.ShouldBe(true);

        root.Free();
    }

    [TestCase]
    public void Heal_WhenAlreadyAtMax_ShouldReturnZero()
    {
        // Arrange
        var (root, component) = CreateComponent();
        component._Ready();

        // Act
        var result = component.Heal(20f);

        // Assert
        result.ShouldBe(0f);
        component.CurrentHealth.ShouldBe(100f);

        root.Free();
    }

    [TestCase]
    public void MaxHealth_WhenProviderAssigned_ShouldUseProviderValue()
    {
        // Arrange
        var (root, component) = CreateComponent(baseMaxHealth: 100f);
        component.MaxHealthProvider = () => 200f;

        // Act
        var max = component.MaxHealth;

        // Assert
        max.ShouldBe(200f);

        root.Free();
    }

    [TestCase]
    public void MaxHealth_WhenProviderNull_ShouldUseBaseMaxHealth()
    {
        // Arrange
        var (root, component) = CreateComponent(baseMaxHealth: 100f);
        component.MaxHealthProvider = null;

        // Act
        var max = component.MaxHealth;

        // Assert
        max.ShouldBe(100f);

        root.Free();
    }

    [TestCase]
    public void StartingHealth_WhenNegative_ShouldInitializeToMaxHealth()
    {
        // Arrange
        var (root, component) = CreateComponent(baseMaxHealth: 100f, startingHealth: -1f);

        // Act
        component._Ready();

        // Assert
        component.CurrentHealth.ShouldBe(100f);

        root.Free();
    }

    [TestCase]
    public void StartingHealth_WhenPositive_ShouldInitializeToSpecifiedValue()
    {
        // Arrange
        var (root, component) = CreateComponent(baseMaxHealth: 100f, startingHealth: 50f);

        // Act
        component._Ready();

        // Assert
        component.CurrentHealth.ShouldBe(50f);

        root.Free();
    }

    [TestCase]
    public void StartingHealth_WhenExceedsMax_ShouldClampToMax()
    {
        // Arrange
        var (root, component) = CreateComponent(baseMaxHealth: 100f, startingHealth: 200f);

        // Act
        component._Ready();

        // Assert
        component.CurrentHealth.ShouldBe(100f);

        root.Free();
    }

    [TestCase]
    public void Serialize_ShouldReturnCorrectDictionary()
    {
        // Arrange
        var (root, component) = CreateComponent(startingHealth: 70f);
        component._Ready();

        // Act
        var data = component.Serialize();

        // Assert
        data.ContainsKey("current_health").ShouldBeTrue();
        data.ContainsKey("max_health").ShouldBeTrue();
        data["current_health"].As<float>().ShouldBe(70f);
        data["max_health"].As<float>().ShouldBe(100f);

        root.Free();
    }

    [TestCase]
    public void Deserialize_WhenValidData_ShouldRestoreState()
    {
        // Arrange
        var (root, component) = CreateComponent();
        component._Ready();

        var data = new Godot.Collections.Dictionary<string, Variant>
        {
            { "current_health", 50f },
            { "max_health", 100f },
            { "is_dead", false },
        };

        // Act
        component.Deserialize(data);

        // Assert
        component.CurrentHealth.ShouldBe(50f);

        root.Free();
    }

    [TestCase]
    public void Deserialize_WhenHealthExceedsMax_ShouldClampToMax()
    {
        // Arrange
        var (root, component) = CreateComponent();

        var data = new Godot.Collections.Dictionary<string, Variant>
        {
            { "current_health", 150f },
            { "max_health", 100f },
        };

        // Act
        component.Deserialize(data);

        // Assert
        component.CurrentHealth.ShouldBe(100f);

        root.Free();
    }

    [TestCase]
    public void Deserialize_WhenHealthKeyMissing_KeepsCurrentHealth()
    {
        // Arrange
        var (root, component) = CreateComponent(startingHealth: 70f);
        component._Ready();
        var signals = Record(component);

        // Act
        component.Deserialize([]);

        // Assert
        component.CurrentHealth.ShouldBe(70f);
        signals.ShouldBeEmpty();

        root.Free();
    }

    [TestCase]
    public void Deserialize_IsDeadKey_ShouldBeIgnored()
    {
        // Arrange
        var (root, component) = CreateComponent();

        var data = new Godot.Collections.Dictionary<string, Variant> { { "current_health", 50f } };

        // Act
        component.Deserialize(data);

        // Assert
        component.CurrentHealth.ShouldBe(50f);
        component.IsDead.ShouldBeFalse();

        root.Free();
    }

    [TestCase]
    public void IsDead_WhenHealthAboveZero_ShouldBeFalse()
    {
        // Arrange
        var (root, component) = CreateComponent(startingHealth: 50f);
        component._Ready();

        // Act & Assert
        component.IsDead.ShouldBeFalse();

        root.Free();
    }

    [TestCase]
    public void IsDead_WhenHealthZero_ShouldBeTrue()
    {
        // Arrange
        var (root, component) = CreateComponent(startingHealth: 0f);
        component._Ready();

        // Act & Assert
        component.IsDead.ShouldBeTrue();

        root.Free();
    }

    [TestCase]
    public void HealthFraction_ShouldReturnRatioOfCurrentToMax()
    {
        // Arrange
        var (root, component) = CreateComponent(startingHealth: 30f);
        component._Ready();

        // Act & Assert
        component.HealthFraction.ShouldBe(0.3f);

        root.Free();
    }

    [TestCase]
    public void HealthFraction_WhenDead_ShouldReturnZero()
    {
        // Arrange
        var (root, component) = CreateComponent(startingHealth: 0f);
        component._Ready();

        // Act & Assert
        component.HealthFraction.ShouldBe(0f);

        root.Free();
    }

    [TestCase]
    public void HealthFraction_WhenMaxHealthIsZero_ShouldReturnZero()
    {
        // Arrange
        var (root, component) = CreateComponent(baseMaxHealth: 0f);
        component.MaxHealthProvider = () => 0f;
        component._Ready();

        // Act & Assert
        component.HealthFraction.ShouldBe(0f);

        root.Free();
    }

    [TestCase]
    public void RefreshMaxHealth_WhenCurrentWithinMax_ShouldEmitSignalsAndReturnZero()
    {
        // Arrange
        var (root, component) = CreateComponent(baseMaxHealth: 100f, startingHealth: 50f);
        component._Ready();

        float? receivedMax = null;
        float? receivedChangedCurrent = null;
        float? receivedChangedMax = null;
        component.MaxHealthChanged += max => receivedMax = max;
        component.HealthChanged += (current, max) =>
        {
            receivedChangedCurrent = current;
            receivedChangedMax = max;
        };

        // Act
        var clamped = component.RefreshMaxHealth();

        // Assert
        clamped.ShouldBe(0f);
        receivedMax.ShouldBe(100f);
        receivedChangedCurrent.ShouldBe(50f);
        receivedChangedMax.ShouldBe(100f);

        root.Free();
    }

    [TestCase]
    public void RefreshMaxHealth_WhenCurrentExceedsMax_ShouldClampAndReturnAmountClamped()
    {
        // Arrange
        var (root, component) = CreateComponent(baseMaxHealth: 100f, startingHealth: 100f);
        component._Ready();
        component.MaxHealthProvider = () => 60f;

        // Act
        var clamped = component.RefreshMaxHealth();

        // Assert
        clamped.ShouldBe(40f);
        component.CurrentHealth.ShouldBe(60f);

        root.Free();
    }

    [TestCase]
    public void SetBaseMaxHealth_ShouldUpdateBaseAndReturnNewMax()
    {
        // Arrange
        var (root, component) = CreateComponent(baseMaxHealth: 100f, startingHealth: 50f);
        component._Ready();

        // Act
        var newMax = component.SetBaseMaxHealth(200f);

        // Assert
        newMax.ShouldBe(200f);
        component.BaseMaxHealth.ShouldBe(200f);

        root.Free();
    }

    [TestCase]
    public void SetBaseMaxHealth_ShouldEnforceMinimumOfOne()
    {
        // Arrange
        var (root, component) = CreateComponent();
        component._Ready();

        // Act
        var newMax = component.SetBaseMaxHealth(-10f);

        // Assert
        newMax.ShouldBe(1f);
        component.BaseMaxHealth.ShouldBe(1f);

        root.Free();
    }

    [TestCase]
    public void SetBaseMaxHealth_WithClampCurrent_ShouldClampHealth()
    {
        // Arrange
        var (root, component) = CreateComponent(baseMaxHealth: 100f, startingHealth: 80f);
        component._Ready();

        // Act
        component.SetBaseMaxHealth(50f, clampCurrent: true);

        // Assert
        component.CurrentHealth.ShouldBe(50f);

        root.Free();
    }

    [TestCase]
    public void SetBaseMaxHealth_WithoutClampCurrent_ShouldNotClampHealth()
    {
        // Arrange
        var (root, component) = CreateComponent(baseMaxHealth: 100f, startingHealth: 80f);
        component._Ready();

        // Act
        component.SetBaseMaxHealth(50f, clampCurrent: false);

        // Assert
        component.CurrentHealth.ShouldBe(80f);

        root.Free();
    }

    [TestCase]
    public void SetBaseMaxHealth_ShouldEmitMaxHealthChangedSignal()
    {
        // Arrange
        var (root, component) = CreateComponent();
        component._Ready();

        float? receivedMax = null;
        component.MaxHealthChanged += max => receivedMax = max;

        // Act
        component.SetBaseMaxHealth(200f);

        // Assert
        receivedMax.ShouldBe(200f);

        root.Free();
    }

    [TestCase]
    public void Ready_ShouldEmitMaxHealthChangedSignal()
    {
        // Arrange
        var (root, component) = CreateComponent(baseMaxHealth: 100f, startingHealth: 70f);
        float? receivedMax = null;
        component.MaxHealthChanged += max => receivedMax = max;

        // Act
        component._Ready();

        // Assert
        receivedMax.ShouldBe(100f);

        root.Free();
    }

    [TestCase]
    public void Ready_ShouldEmitHealthChangedSignal()
    {
        // Arrange
        var (root, component) = CreateComponent(baseMaxHealth: 100f, startingHealth: 70f);
        float? receivedCurrent = null;
        float? receivedMax = null;
        component.HealthChanged += (current, max) =>
        {
            receivedCurrent = current;
            receivedMax = max;
        };

        // Act
        component._Ready();

        // Assert
        receivedCurrent.ShouldBe(70f);
        receivedMax.ShouldBe(100f);

        root.Free();
    }

    [TestCase]
    public void Ready_WithDefaultStartingHealth_ShouldEmitHealthChangedAtMax()
    {
        // Arrange
        var (root, component) = CreateComponent(baseMaxHealth: 100f, startingHealth: -1f);
        float? receivedCurrent = null;
        component.HealthChanged += (current, _) => receivedCurrent = current;

        // Act
        component._Ready();

        // Assert
        receivedCurrent.ShouldBe(100f);

        root.Free();
    }

    [TestCase]
    public void IsInvulnerable_WhenSetViaExport_ShouldBlockDamage()
    {
        // Arrange
        var (root, component) = CreateComponent();
        component._Ready();
        component.SetInvulnerable(true);

        // Act
        var result = component.Damage(30f);

        // Assert
        result.ShouldBe(0f);
        component.CurrentHealth.ShouldBe(100f);

        root.Free();
    }

    [TestCase]
    public void AllowRevival_WhenSetViaExport_ShouldEnableHealingWhenDead()
    {
        // Arrange
        var (root, component) = CreateComponent(startingHealth: 0f);
        component._Ready();
        component.Set(HealthComponent.PropertyName.AllowRevival, true);

        // Act
        var result = component.Heal(50f);

        // Assert
        result.ShouldBe(50f);
        component.CurrentHealth.ShouldBe(50f);

        root.Free();
    }

    [TestCase]
    public void Damage_ShouldEmitHealthDecreasedSignal()
    {
        // Arrange
        var (root, component) = CreateComponent();
        component._Ready();

        float? receivedAmount = null;
        float? receivedCurrent = null;
        component.HealthDecreased += (amount, current, _, _) =>
        {
            receivedAmount = amount;
            receivedCurrent = current;
        };

        // Act
        component.Damage(30f);

        // Assert
        receivedAmount.ShouldBe(30f);
        receivedCurrent.ShouldBe(70f);

        root.Free();
    }

    [TestCase]
    public void Damage_ShouldEmitHealthChangedSignal()
    {
        // Arrange
        var (root, component) = CreateComponent();
        component._Ready();

        float? receivedCurrent = null;
        float? receivedMax = null;
        component.HealthChanged += (current, max) =>
        {
            receivedCurrent = current;
            receivedMax = max;
        };

        // Act
        component.Damage(30f);

        // Assert
        receivedCurrent.ShouldBe(70f);
        receivedMax.ShouldBe(100f);

        root.Free();
    }

    [TestCase]
    public void Damage_WhenHealthReachesZero_ShouldEmitHealthDepletedSignal()
    {
        // Arrange
        var (root, component) = CreateComponent(startingHealth: 10f);
        component._Ready();

        var depletedFired = false;
        component.HealthDepleted += () => depletedFired = true;

        // Act
        component.Damage(10f);

        // Assert
        depletedFired.ShouldBeTrue();

        root.Free();
    }

    [TestCase]
    public void Damage_WhenAHandlerDealsTheKillingBlow_EmitsHealthDepletedOnce()
    {
        // Arrange
        var (root, component) = CreateComponent(startingHealth: 30f);
        component._Ready();

        var depleted = 0;
        component.HealthDepleted += () => depleted++;
        component.HealthDecreased += (_, current, _, _) =>
        {
            // An execute threshold: finish off anything left under 25 health.
            if (current is > 0f and < 25f)
            {
                component.Damage(current);
            }
        };

        // Act
        component.Damage(10f);

        // Assert
        component.IsDead.ShouldBeTrue();
        depleted.ShouldBe(1);

        root.Free();
    }

    [TestCase]
    public void Heal_ShouldEmitHealthIncreasedSignal()
    {
        // Arrange
        var (root, component) = CreateComponent(startingHealth: 30f);
        component._Ready();

        float? receivedAmount = null;
        float? receivedCurrent = null;
        component.HealthIncreased += (amount, current, _) =>
        {
            receivedAmount = amount;
            receivedCurrent = current;
        };

        // Act
        component.Heal(20f);

        // Assert
        receivedAmount.ShouldBe(20f);
        receivedCurrent.ShouldBe(50f);

        root.Free();
    }

    [TestCase]
    public void Heal_WhenReviving_ShouldEmitHealthRestoredSignal()
    {
        // Arrange
        var (root, component) = CreateComponent(startingHealth: 0f);
        component._Ready();
        component.Set(HealthComponent.PropertyName.AllowRevival, true);

        var restoredFired = false;
        component.HealthRestored += () => restoredFired = true;

        // Act
        component.Heal(50f);

        // Assert
        restoredFired.ShouldBeTrue();

        root.Free();
    }

    [TestCase]
    public void SignalOrder_Damage_ShouldBeDecreasedThenChanged()
    {
        // Arrange
        var (root, component) = CreateComponent();
        component._Ready();

        var signalOrder = new List<string>();
        component.HealthDecreased += (_, _, _, _) => signalOrder.Add("health_decreased");
        component.HealthChanged += (_, _) => signalOrder.Add("health_changed");

        // Act
        component.Damage(30f);

        // Assert
        signalOrder.Count.ShouldBe(2);
        signalOrder[0].ShouldBe("health_decreased");
        signalOrder[1].ShouldBe("health_changed");

        root.Free();
    }

    [TestCase]
    public void SignalOrder_Damage_WhenHealthReachesZero_ShouldBeDecreasedThenChangedThenDepleted()
    {
        // Arrange
        var (root, component) = CreateComponent(startingHealth: 30f);
        component._Ready();

        var signalOrder = new List<string>();
        component.HealthDecreased += (_, _, _, _) => signalOrder.Add("health_decreased");
        component.HealthChanged += (_, _) => signalOrder.Add("health_changed");
        component.HealthDepleted += () => signalOrder.Add("health_depleted");

        // Act
        component.Damage(30f);

        // Assert
        signalOrder.Count.ShouldBe(3);
        signalOrder[0].ShouldBe("health_decreased");
        signalOrder[1].ShouldBe("health_changed");
        signalOrder[2].ShouldBe("health_depleted");

        root.Free();
    }

    [TestCase]
    public void SignalOrder_Heal_WhenReviving_ShouldBeIncreasedThenChangedThenRestored()
    {
        // Arrange
        var (root, component) = CreateComponent(startingHealth: 0f);
        component._Ready();
        component.Set(HealthComponent.PropertyName.AllowRevival, true);

        var signalOrder = new List<string>();
        component.HealthIncreased += (_, _, _) => signalOrder.Add("health_increased");
        component.HealthChanged += (_, _) => signalOrder.Add("health_changed");
        component.HealthRestored += () => signalOrder.Add("health_restored");

        // Act
        component.Heal(50f);

        // Assert
        signalOrder.Count.ShouldBe(3);
        signalOrder[0].ShouldBe("health_increased");
        signalOrder[1].ShouldBe("health_changed");
        signalOrder[2].ShouldBe("health_restored");

        root.Free();
    }

    [TestCase]
    public void Damage_ShouldForwardSourceInHealthDecreasedSignal()
    {
        // Arrange
        var (root, component) = CreateComponent();
        component._Ready();

        var source = new Node();
        root.AddChild(source);

        GodotObject? receivedSource = null;
        component.HealthDecreased += (_, _, source, _) => receivedSource = source;

        // Act
        component.Damage(30f, source);

        // Assert
        receivedSource.ShouldBe(source);

        root.Free();
    }

    [TestCase]
    public void SetBaseMaxHealth_WithMaxHealthProvider_ShouldUseProviderMax()
    {
        // Arrange
        var (root, component) = CreateComponent(baseMaxHealth: 100f);
        component._Ready();
        component.MaxHealthProvider = () => 200f;

        // Act
        var newMax = component.SetBaseMaxHealth(50f);

        // Assert
        newMax.ShouldBe(200f);
        component.BaseMaxHealth.ShouldBe(50f);

        root.Free();
    }

    [TestCase]
    public void Deserialize_ShouldEmitHealthChangedSignal()
    {
        // Arrange
        var (root, component) = CreateComponent(baseMaxHealth: 100f);
        component._Ready();

        float? receivedCurrent = null;
        float? receivedMax = null;
        component.HealthChanged += (current, max) =>
        {
            receivedCurrent = current;
            receivedMax = max;
        };

        var data = new Godot.Collections.Dictionary<string, Variant> { { "current_health", 50f } };

        // Act
        component.Deserialize(data);

        // Assert
        receivedCurrent.ShouldBe(50f);
        receivedMax.ShouldBe(100f);

        root.Free();
    }

    [TestCase]
    public void RefreshMaxHealth_WhenNothingChanged_ShouldStillEmitSignals()
    {
        // Arrange
        var (root, component) = CreateComponent(baseMaxHealth: 100f, startingHealth: 50f);
        component._Ready();

        var maxHealthChangedFired = false;
        var healthChangedFired = false;
        component.MaxHealthChanged += _ => maxHealthChangedFired = true;
        component.HealthChanged += (_, _) => healthChangedFired = true;

        // Act
        component.RefreshMaxHealth();

        // Assert
        maxHealthChangedFired.ShouldBeTrue();
        healthChangedFired.ShouldBeTrue();

        root.Free();
    }

    [TestCase]
    public void Deserialize_WhenSavedDeadWhileAlive_EmitsHealthDepleted()
    {
        // Arrange
        var (root, component) = CreateComponent();
        component._Ready();
        var signals = Record(component);

        // Act
        component.Deserialize(new() { { "current_health", 0f } });

        // Assert
        component.IsDead.ShouldBeTrue();
        signals.ShouldBe(["changed", "depleted"]);

        root.Free();
    }

    [TestCase]
    public void Deserialize_WhenSavedAliveWhileDead_EmitsHealthRestored()
    {
        // Arrange
        var (root, component) = CreateComponent();
        component._Ready();
        component.Kill();
        var signals = Record(component);

        // Act
        component.Deserialize(new() { { "current_health", 40f } });

        // Assert
        component.CurrentHealth.ShouldBe(40f);
        signals.ShouldBe(["changed", "restored"]);

        root.Free();
    }

    [TestCase]
    public void Deserialize_WithMaxHealthProvider_DoesNotClampUntilRefreshed()
    {
        // Arrange: the provider's inputs (e.g. a stat block) load after the health does.
        var (root, component) = CreateComponent(baseMaxHealth: 100f);
        component._Ready();
        var providedMax = 100f;
        component.MaxHealthProvider = () => providedMax;

        // Act
        component.Deserialize(new() { { "current_health", 150f } });
        var beforeProviderLoaded = component.CurrentHealth;
        providedMax = 120f;
        component.RefreshMaxHealth();

        // Assert
        beforeProviderLoaded.ShouldBe(150f);
        component.CurrentHealth.ShouldBe(120f);

        root.Free();
    }

    [TestCase]
    public void Damage_ForwardsDamageTypeToSignal_NullWhenOmitted()
    {
        // Arrange
        var (root, component) = CreateComponent();
        component._Ready();
        var types = new List<DamageTypeDefinition?>();
        component.HealthDecreased += (_, _, _, damageType) => types.Add(damageType);

        // Act
        component.Damage(10f, damageType: ArmouredHealth.Fire);
        component.Damage(10f);

        // Assert
        types.Count.ShouldBe(2);
        types[0].ShouldBeSameAs(ArmouredHealth.Fire);
        types[1].ShouldBeNull();

        root.Free();
    }

    [TestCase]
    public void Damage_WhenSubclassReducesIt_AppliesAndReportsTheModifiedAmount()
    {
        // Arrange
        var (root, component) = CreateArmoured();
        component.FireResistance = 0.5f;
        var decreased = 0f;
        component.HealthDecreased += (amount, _, _, _) => decreased = amount;

        // Act
        var dealt = component.Damage(40f, damageType: ArmouredHealth.Fire);

        // Assert
        dealt.ShouldBe(20f);
        decreased.ShouldBe(20f);
        component.CurrentHealth.ShouldBe(80f);

        root.Free();
    }

    [TestCase]
    public void Damage_WhenSubclassNegatesIt_ChangesNothing()
    {
        // Arrange
        var (root, component) = CreateArmoured();
        component.FireResistance = 1f;
        var signals = Record(component);

        // Act
        var dealt = component.Damage(40f, damageType: ArmouredHealth.Fire);

        // Assert
        dealt.ShouldBe(0f);
        component.CurrentHealth.ShouldBe(100f);
        signals.ShouldBeEmpty();

        root.Free();
    }

    [TestCase]
    public void Damage_WhenSubclassCapsIt_SurvivesAtOneHealth()
    {
        // Arrange
        var (root, component) = CreateArmoured();
        component.SurvivesLethalHits = true;

        // Act
        var dealt = component.Damage(500f);

        // Assert
        dealt.ShouldBe(99f);
        component.CurrentHealth.ShouldBe(1f);
        component.IsDead.ShouldBeFalse();

        root.Free();
    }

    [TestCase]
    public void Damage_PassesSourceAndTypeToModifyDamage()
    {
        // Arrange
        var (root, component) = CreateArmoured();
        var attacker = new Node();
        root.AddChild(attacker);

        // Act
        component.Damage(10f, attacker, ArmouredHealth.Poison);

        // Assert
        component.LastDamageSource.ShouldBe(attacker);
        component.LastDamageType.ShouldBeSameAs(ArmouredHealth.Poison);

        root.Free();
    }

    [TestCase]
    public void Damage_WhenInvulnerable_DoesNotCallModifyDamage()
    {
        // Arrange
        var (root, component) = CreateArmoured();
        component.SetInvulnerable(true);

        // Act
        component.Damage(10f, damageType: ArmouredHealth.Poison);

        // Assert
        component.ModifyDamageCalls.ShouldBe(0);

        root.Free();
    }

    [TestCase]
    public void Heal_WhenSubclassScalesIt_AppliesTheModifiedAmountClampedToMax()
    {
        // Arrange
        var (root, component) = CreateArmoured(startingHealth: 50f);
        component.HealingMultiplier = 2f;

        // Act
        var first = component.Heal(10f);
        var second = component.Heal(100f);

        // Assert
        first.ShouldBe(20f);
        second.ShouldBe(30f);
        component.CurrentHealth.ShouldBe(100f);

        root.Free();
    }

    [TestCase]
    public void Heal_ForwardsSourceToSignal()
    {
        // Arrange
        var (root, component) = CreateComponent(startingHealth: 50f);
        component._Ready();
        var healer = new Node();
        root.AddChild(healer);
        GodotObject? received = null;
        component.HealthIncreased += (_, _, source) => received = source;

        // Act
        component.Heal(10f, healer);

        // Assert
        received.ShouldBe(healer);

        root.Free();
    }

    [TestCase]
    public void Kill_WhenInvulnerableAndArmoured_RemovesAllHealth()
    {
        // Arrange
        var (root, component) = CreateArmoured(startingHealth: 60f);
        component.SurvivesLethalHits = true;
        component.SetInvulnerable(true);
        var killer = new Node();
        root.AddChild(killer);
        GodotObject? receivedSource = null;
        component.HealthDecreased += (_, _, source, _) => receivedSource = source;
        var signals = Record(component);

        // Act
        var removed = component.Kill(killer);

        // Assert
        removed.ShouldBe(60f);
        component.IsDead.ShouldBeTrue();
        receivedSource.ShouldBe(killer);
        signals.ShouldBe(["decreased", "changed", "depleted"]);

        root.Free();
    }

    [TestCase]
    public void Kill_WhenAlreadyDead_DoesNothing()
    {
        // Arrange
        var (root, component) = CreateComponent();
        component._Ready();
        component.Kill();
        var signals = Record(component);

        // Act
        var removed = component.Kill();

        // Assert
        removed.ShouldBe(0f);
        signals.ShouldBeEmpty();

        root.Free();
    }

    [TestCase]
    public void Revive_WhenDeadAndRevivalDisallowed_RestoresTheGivenHealth()
    {
        // Arrange
        var (root, component) = CreateComponent();
        component._Ready();
        component.Kill();
        var healedByStrayTick = component.Heal(5f);
        var signals = Record(component);

        // Act
        var revived = component.Revive(30f);

        // Assert
        healedByStrayTick.ShouldBe(0f);
        revived.ShouldBeTrue();
        component.CurrentHealth.ShouldBe(30f);
        signals.ShouldBe(["increased", "changed", "restored"]);

        root.Free();
    }

    [TestCase]
    public void Revive_WithoutAnAmount_RestoresFullHealth()
    {
        // Arrange
        var (root, component) = CreateComponent();
        component._Ready();
        component.Kill();

        // Act
        component.Revive();

        // Assert
        component.CurrentHealth.ShouldBe(100f);

        root.Free();
    }

    [TestCase]
    public void Revive_WhenAmountExceedsMax_ClampsToMax()
    {
        // Arrange
        var (root, component) = CreateComponent();
        component._Ready();
        component.Kill();

        // Act
        component.Revive(500f);

        // Assert
        component.CurrentHealth.ShouldBe(100f);

        root.Free();
    }

    [TestCase]
    public void Revive_IgnoresModifyHeal()
    {
        // Arrange
        var (root, component) = CreateArmoured();
        component.HealingMultiplier = 0f;
        component.Kill();

        // Act
        component.Revive(30f);

        // Assert
        component.CurrentHealth.ShouldBe(30f);

        root.Free();
    }

    [TestCase]
    public void Revive_WhenAlive_DoesNothing()
    {
        // Arrange
        var (root, component) = CreateComponent(startingHealth: 40f);
        component._Ready();
        var signals = Record(component);

        // Act
        var revived = component.Revive();

        // Assert
        revived.ShouldBeFalse();
        component.CurrentHealth.ShouldBe(40f);
        signals.ShouldBeEmpty();

        root.Free();
    }

    [TestCase]
    public void SetHealth_ClampsAndEmitsOnlyHealthChanged()
    {
        // Arrange
        var (root, component) = CreateArmoured();
        component.SetInvulnerable(true);
        var signals = Record(component);

        // Act
        component.SetHealth(25f);
        var lowered = component.CurrentHealth;
        component.SetHealth(500f);

        // Assert
        lowered.ShouldBe(25f);
        component.CurrentHealth.ShouldBe(100f);
        signals.ShouldBe(["changed", "changed"]);

        root.Free();
    }

    [TestCase]
    public void SetHealth_WhenItKillsOrRevives_EmitsTheStateSignal()
    {
        // Arrange
        var (root, component) = CreateComponent();
        component._Ready();
        var signals = Record(component);

        // Act
        component.SetHealth(-10f);
        var wasDead = component.IsDead;
        component.SetHealth(10f);

        // Assert
        wasDead.ShouldBeTrue();
        component.CurrentHealth.ShouldBe(10f);
        signals.ShouldBe(["changed", "depleted", "changed", "restored"]);

        root.Free();
    }

    [TestCase]
    public void SetHealth_WhenUnchanged_EmitsNothing()
    {
        // Arrange
        var (root, component) = CreateComponent(startingHealth: 40f);
        component._Ready();
        var signals = Record(component);

        // Act
        component.SetHealth(40f);

        // Assert
        signals.ShouldBeEmpty();

        root.Free();
    }

    [TestCase]
    public void ResetToFull_WhenDead_RevivesAtMaxHealth()
    {
        // Arrange
        var (root, component) = CreateComponent();
        component._Ready();
        component.Kill();
        var signals = Record(component);

        // Act
        component.ResetToFull();

        // Assert
        component.CurrentHealth.ShouldBe(100f);
        signals.ShouldBe(["changed", "restored"]);

        root.Free();
    }

    private static (Node root, ArmouredHealth component) CreateArmoured(float startingHealth = -1f)
    {
        var root = new Node();
        var component = new ArmouredHealth().With(
            HealthComponent.PropertyName.StartingHealth,
            startingHealth
        );
        root.AddChild(component);
        component._Ready();
        return (root, component);
    }

    /// <summary>The health signals emitted from now on, in order.</summary>
    private static List<string> Record(HealthComponent component)
    {
        var signals = new List<string>();
        component.HealthIncreased += (_, _, _) => signals.Add("increased");
        component.HealthDecreased += (_, _, _, _) => signals.Add("decreased");
        component.HealthChanged += (_, _) => signals.Add("changed");
        component.HealthDepleted += () => signals.Add("depleted");
        component.HealthRestored += () => signals.Add("restored");
        return signals;
    }

    // ---- Max health from a stat block ----

    private static (Node root, StatBlock stats, HealthComponent component) CreateWithStats(
        string maxHealthStat = "max_health"
    )
    {
        var root = new Node();
        var stats = new StatBlock().With(
            StatBlock.PropertyName.Stats,
            new Godot.Collections.Array<StatDefinition>
            {
                new() { Id = "max_health", BaseValue = 250f },
            }
        );
        var component = new HealthComponent()
            .With(HealthComponent.PropertyName.Stats, stats)
            .With(HealthComponent.PropertyName.MaxHealthStat, maxHealthStat);

        // The component first: it must not depend on the block being ready before it.
        root.AddChild(component);
        root.AddChild(stats);
        ((SceneTree)Engine.GetMainLoop()).Root.AddChild(root);
        return (root, stats, component);
    }

    [TestCase]
    public void Ready_WithStats_SpawnsAtFullStatDerivedHealth()
    {
        // Arrange / Act
        var (root, _, component) = CreateWithStats();

        // Assert
        component.MaxHealth.ShouldBe(250f);
        component.CurrentHealth.ShouldBe(250f);

        root.Free();
    }

    [TestCase]
    public async System.Threading.Tasks.Task StatChanged_WithStats_UpdatesMaxHealthAndClampsCurrentAtTheEndOfTheFrame()
    {
        // Arrange
        var (root, stats, component) = CreateWithStats();
        var maxes = new List<float>();
        component.MaxHealthChanged += maxes.Add;

        // Act
        stats.SetBaseValue("max_health", 300f);
        var afterRaise = component.CurrentHealth;
        stats.SetBaseValue("max_health", 100f);
        stats.SetBaseValue("max_health", 200f);
        var sameFrame = component.CurrentHealth;
        await TestWait.Until(() => component.CurrentHealth < 250f);

        // Assert: only where the stat ended up counts, not the dip on the way.
        maxes[..3].ShouldBe([300f, 100f, 200f]);
        afterRaise.ShouldBe(250f);
        sameFrame.ShouldBe(250f);
        component.CurrentHealth.ShouldBe(200f);

        root.Free();
    }

    [TestCase]
    public void Ready_WhenStatsLacksTheStat_FallsBackToBaseMaxHealth()
    {
        // Arrange / Act
        var (root, _, component) = CreateWithStats(maxHealthStat: "vitality");

        // Assert
        component.MaxHealth.ShouldBe(100f);
        component.CurrentHealth.ShouldBe(100f);

        root.Free();
    }

    // ---- Freed sources ----

    [TestCase]
    public void Damage_WhenTheSourceWasFreed_ReportsTheDeathWithoutASource()
    {
        // Arrange: a poison outlives the enemy that applied it.
        var (root, component) = CreateComponent();
        component._Ready();
        var enemy = new Node();
        enemy.Free();
        var log = new List<string>();
        component.HealthDecreased += (amount, _, source, _) =>
            log.Add($"Decreased({amount},{(source is null ? "null" : "source")})");
        component.HealthChanged += (current, _) => log.Add($"Changed({current})");
        component.HealthDepleted += () => log.Add("Depleted");

        // Act
        component.Damage(100f, enemy);

        // Assert
        log.ShouldBe(["Decreased(100,null)", "Changed(0)", "Depleted"]);

        root.Free();
    }

    [TestCase]
    public void Heal_WhenTheSourceWasFreed_ReportsTheHealing()
    {
        // Arrange
        var (root, component) = CreateComponent(startingHealth: 50f);
        component._Ready();
        var healer = new Node();
        healer.Free();
        var healed = 0f;
        component.HealthIncreased += (amount, _, _) => healed += amount;

        // Act
        component.Heal(10f, healer);

        // Assert
        healed.ShouldBe(10f);
        component.CurrentHealth.ShouldBe(60f);

        root.Free();
    }
}
