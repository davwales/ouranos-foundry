using System.Collections.Generic;
using GdUnit4;
using Ouranos.Foundry.Core.Types;
using Ouranos.Foundry.Features.Abilities.Nodes;
using Ouranos.Foundry.Features.Abilities.Resources;
using Ouranos.Foundry.Features.Abilities.Types;
using Shouldly;

namespace Ouranos.Foundry.Tests.Features.Abilities;

[TestSuite]
[RequireGodotRuntime]
public class AbilityChargeTests
{
    /// <summary>
    /// A manually advanced component holding "jump", with a pool wired through the cost
    /// delegates and a log of its signals and payments.
    /// </summary>
    private static (
        TunableAbilityComponent component,
        AbilityInstance ability,
        float[] pool,
        List<string> log
    ) CreateComponent(
        ChargeCostMode costMode = ChargeCostMode.Fixed,
        float cost = 0f,
        double minChargeTime = 0,
        double maxChargeTime = 2,
        float pool = 100f
    )
    {
        var log = new List<string>();
        float[] remaining = [pool];
        var component = new TunableAbilityComponent().With(
            AbilityComponent.PropertyName.UpdateMode,
            (int)UpdateMode.Manual
        );
        component.CostCheck = (_, amount) => remaining[0] >= amount;
        component.CostPayer = (_, amount) =>
        {
            remaining[0] -= amount;
            log.Add($"Paid({amount})");
        };
        component.ChargeStarted += ability => log.Add($"ChargeStarted({ability.Id})");
        component.ChargeCancelled += ability => log.Add($"ChargeCancelled({ability.Id})");
        component.AbilityActivated += ability =>
            log.Add($"Activated({ability.Id},{ability.ChargeTime},{ability.Charge})");
        component.ActivationFailed += (ability, reason) =>
            log.Add($"Failed({ability.Id},{reason})");

        var instance = component.Grant(
            new AbilityDefinition
            {
                Id = "jump",
                Cost = cost,
                CostMode = costMode,
                MinChargeTime = minChargeTime,
                MaxChargeTime = maxChargeTime,
            }
        )!;
        return (component, instance, remaining, log);
    }

    // ---- Begin, release and cancel ----

    [TestCase]
    public void BeginCharge_StartsTheHoldAndEmitsChargeStarted()
    {
        // Arrange
        var (component, ability, _, log) = CreateComponent();

        // Act
        var began = component.BeginCharge("jump");
        component.Advance(0.5);

        // Assert
        began.ShouldBeTrue();
        ability.IsCharging.ShouldBeTrue();
        ability.ChargeTime.ShouldBe(0.5d);
        ability.Charge.ShouldBe(0.25f);
        log.ShouldBe(["ChargeStarted(jump)"]);

        component.Free();
    }

    [TestCase]
    public void BeginCharge_WhenAlreadyHeld_ReturnsFalseAndKeepsTheHold()
    {
        // Arrange
        var (component, ability, _, log) = CreateComponent();
        component.BeginCharge("jump");
        component.Advance(1);

        // Act
        var began = component.BeginCharge("jump");

        // Assert
        began.ShouldBeFalse();
        ability.ChargeTime.ShouldBe(1d);
        log.ShouldBe(["ChargeStarted(jump)"]);

        component.Free();
    }

    [TestCase]
    public void BeginCharge_WhenActivationIsNotAllowed_EmitsActivationFailed()
    {
        // Arrange
        var (component, ability, _, log) = CreateComponent();
        component.SetEnabled(false);

        // Act
        var began = component.BeginCharge("jump");

        // Assert
        began.ShouldBeFalse();
        ability.IsCharging.ShouldBeFalse();
        log.ShouldBe(["Failed(jump,Blocked)"]);

        component.Free();
    }

    [TestCase]
    public void ReleaseCharge_ActivatesWithTheChargeStillSetAndClearsItAfterwards()
    {
        // Arrange
        var (component, ability, _, log) = CreateComponent();
        component.BeginCharge("jump");
        component.Advance(1.5);

        // Act
        var activated = component.ReleaseCharge("jump");

        // Assert
        activated.ShouldBeTrue();
        log.ShouldBe(["ChargeStarted(jump)", "Activated(jump,1.5,0.75)"]);
        ability.IsCharging.ShouldBeFalse();
        ability.ChargeTime.ShouldBe(0d);
        ability.Charge.ShouldBe(0f);

        component.Free();
    }

    [TestCase]
    public void ReleaseCharge_HeldPastMaxChargeTime_ActivatesAtFullCharge()
    {
        // Arrange
        var (component, _, _, log) = CreateComponent(maxChargeTime: 2);
        component.BeginCharge("jump");
        component.Advance(10);

        // Act
        component.ReleaseCharge("jump");

        // Assert
        log.ShouldContain("Activated(jump,2,1)");

        component.Free();
    }

    [TestCase]
    public void ReleaseCharge_BeforeMinChargeTime_CancelsInsteadOfActivating()
    {
        // Arrange
        var (component, ability, pool, log) = CreateComponent(cost: 10f, minChargeTime: 0.5);
        component.BeginCharge("jump");
        component.Advance(0.4);

        // Act
        var activated = component.ReleaseCharge("jump");

        // Assert
        activated.ShouldBeFalse();
        ability.IsCharging.ShouldBeFalse();
        ability.IsReady.ShouldBeTrue();
        pool[0].ShouldBe(100f);
        log.ShouldBe(["ChargeStarted(jump)", "ChargeCancelled(jump)"]);

        component.Free();
    }

    [TestCase]
    public void ReleaseCharge_AtMinChargeTime_Activates()
    {
        // Arrange
        var (component, _, _, _) = CreateComponent(minChargeTime: 0.5);
        component.BeginCharge("jump");
        component.Advance(0.5);

        // Act
        var activated = component.ReleaseCharge("jump");

        // Assert
        activated.ShouldBeTrue();

        component.Free();
    }

    [TestCase]
    public void ReleaseCharge_WhenNotHeld_ReturnsFalseWithoutSignal()
    {
        // Arrange
        var (component, _, _, log) = CreateComponent();

        // Act
        var activated = component.ReleaseCharge("jump");

        // Assert
        activated.ShouldBeFalse();
        log.ShouldBeEmpty();

        component.Free();
    }

    [TestCase]
    public void ReleaseCharge_WhenBlockedDuringTheHold_FailsAndEndsTheHold()
    {
        // Arrange
        var (component, ability, _, log) = CreateComponent();
        component.BeginCharge("jump");
        component.Advance(1);
        component.SetEnabled(false);

        // Act
        var activated = component.ReleaseCharge("jump");

        // Assert
        activated.ShouldBeFalse();
        ability.IsCharging.ShouldBeFalse();
        log.ShouldBe(["ChargeStarted(jump)", "Failed(jump,Blocked)"]);

        component.Free();
    }

    [TestCase]
    public void ReleaseCharge_WhenAHandlerBeginsTheNextHold_KeepsIt()
    {
        // Arrange
        var (component, ability, _, _) = CreateComponent();
        component.AbilityActivated += activated => component.BeginCharge(activated.Id);
        component.BeginCharge("jump");
        component.Advance(1);

        // Act
        component.ReleaseCharge("jump");

        // Assert
        ability.IsCharging.ShouldBeTrue();
        ability.ChargeTime.ShouldBe(0d);

        component.Free();
    }

    [TestCase]
    public void CancelCharge_EndsTheHoldWithoutActivatingOrPaying()
    {
        // Arrange
        var (component, ability, pool, log) = CreateComponent(cost: 10f);
        component.BeginCharge("jump");
        component.Advance(1);

        // Act
        var cancelled = component.CancelCharge("jump");
        var cancelledAgain = component.CancelCharge("jump");

        // Assert
        cancelled.ShouldBeTrue();
        cancelledAgain.ShouldBeFalse();
        ability.IsCharging.ShouldBeFalse();
        ability.ChargeTime.ShouldBe(0d);
        ability.IsReady.ShouldBeTrue();
        pool[0].ShouldBe(100f);
        log.ShouldBe(["ChargeStarted(jump)", "ChargeCancelled(jump)"]);

        component.Free();
    }

    [TestCase]
    public void Revoke_WhileHeld_CancelsTheCharge()
    {
        // Arrange
        var (component, _, _, log) = CreateComponent();
        component.BeginCharge("jump");

        // Act
        component.Revoke("jump");

        // Assert
        log.ShouldBe(["ChargeStarted(jump)", "ChargeCancelled(jump)"]);

        component.Free();
    }

    [TestCase]
    public void Advance_WhenRevokedMidStepAndHeldAgainByAHandler_SkipsTheHold()
    {
        // Arrange
        var (component, _, _, _) = CreateComponent();
        component.Grant(new AbilityDefinition { Id = "dash", Cooldown = 1 });
        var aim = component.Grant(new AbilityDefinition { Id = "aim", MaxChargeTime = 2 })!;
        component.Activate("dash");
        component.BeginCharge("aim");
        component.AbilityReady += _ => component.Revoke("aim");
        component.ChargeCancelled += cancelled => component.BeginCharge(cancelled.Id);

        // Act
        component.Advance(1);

        // Assert
        component.HasAbility("aim").ShouldBeFalse();
        aim.ChargeTime.ShouldBe(0d);

        component.Free();
    }

    // ---- Cost modes ----

    [TestCase]
    public void Fixed_PaysTheFullCostOnReleaseWhateverTheCharge()
    {
        // Arrange
        var (component, _, pool, log) = CreateComponent(ChargeCostMode.Fixed, cost: 40f);
        component.BeginCharge("jump");
        component.Advance(0.5);
        var poolWhileHeld = pool[0];

        // Act
        component.ReleaseCharge("jump");

        // Assert
        poolWhileHeld.ShouldBe(100f);
        pool[0].ShouldBe(60f);
        log.ShouldBe(["ChargeStarted(jump)", "Paid(40)", "Activated(jump,0.5,0.25)"]);

        component.Free();
    }

    [TestCase]
    public void Fixed_WhenTheCostCannotBePaid_DoesNotStartTheHold()
    {
        // Arrange
        var (component, ability, _, log) = CreateComponent(
            ChargeCostMode.Fixed,
            cost: 40f,
            pool: 30f
        );

        // Act
        var began = component.BeginCharge("jump");

        // Assert
        began.ShouldBeFalse();
        ability.IsCharging.ShouldBeFalse();
        log.ShouldBe(["Failed(jump,CannotPay)"]);

        component.Free();
    }

    [TestCase]
    public void Scaled_PaysTheCostTimesTheChargeOnRelease()
    {
        // Arrange
        var (component, _, pool, log) = CreateComponent(ChargeCostMode.Scaled, cost: 40f);
        component.BeginCharge("jump");
        component.Advance(0.5);

        // Act
        component.ReleaseCharge("jump");

        // Assert
        pool[0].ShouldBe(90f);
        log.ShouldBe(["ChargeStarted(jump)", "Paid(10)", "Activated(jump,0.5,0.25)"]);

        component.Free();
    }

    [TestCase]
    public void Scaled_StopsChargingAtWhatThePoolCanPay()
    {
        // Arrange
        var (component, ability, pool, _) = CreateComponent(
            ChargeCostMode.Scaled,
            cost: 40f,
            maxChargeTime: 4,
            pool: 20f
        );
        component.BeginCharge("jump");

        // Act: each step would add a quarter of the cost; only two can be paid.
        for (var i = 0; i < 4; i++)
        {
            component.Advance(1);
        }

        var chargeReached = ability.Charge;
        component.ReleaseCharge("jump");

        // Assert
        chargeReached.ShouldBe(0.5f);
        pool[0].ShouldBe(0f);

        component.Free();
    }

    [TestCase]
    public void Scaled_WhenGetCostIsOverridden_UsesTheAdjustedCost()
    {
        // Arrange
        var (component, _, pool, _) = CreateComponent(ChargeCostMode.Scaled, cost: 40f);
        component.CostMultiplier = 0.5f;
        component.BeginCharge("jump");
        component.Advance(1);

        // Act
        component.ReleaseCharge("jump");

        // Assert
        pool[0].ShouldBe(90f);

        component.Free();
    }

    [TestCase]
    public void Drained_PaysPerSecondWhileHeldAndNothingOnRelease()
    {
        // Arrange
        var (component, _, pool, log) = CreateComponent(
            ChargeCostMode.Drained,
            cost: 10f,
            maxChargeTime: 0
        );
        component.BeginCharge("jump");

        // Act
        component.Advance(0.5);
        component.Advance(2);
        component.ReleaseCharge("jump");

        // Assert
        pool[0].ShouldBe(75f);
        log.ShouldBe(["ChargeStarted(jump)", "Paid(5)", "Paid(20)", "Activated(jump,2.5,1)"]);

        component.Free();
    }

    [TestCase]
    public void Drained_WhenItCanNoLongerBePaid_ReleasesAutomatically()
    {
        // Arrange
        var (component, ability, pool, log) = CreateComponent(
            ChargeCostMode.Drained,
            cost: 10f,
            maxChargeTime: 0,
            pool: 25f
        );
        component.BeginCharge("jump");

        // Act
        component.Advance(1);
        component.Advance(1);
        component.Advance(1);

        // Assert
        ability.IsCharging.ShouldBeFalse();
        pool[0].ShouldBe(5f);
        log.ShouldBe(["ChargeStarted(jump)", "Paid(10)", "Paid(10)", "Activated(jump,2,1)"]);

        component.Free();
    }

    [TestCase]
    public void Drained_WhenItRunsOutBeforeMinChargeTime_CancelsTheCharge()
    {
        // Arrange
        var (component, _, _, log) = CreateComponent(
            ChargeCostMode.Drained,
            cost: 10f,
            minChargeTime: 3,
            pool: 15f
        );
        component.BeginCharge("jump");

        // Act
        component.Advance(1);
        component.Advance(1);

        // Assert
        log.ShouldBe(["ChargeStarted(jump)", "Paid(10)", "ChargeCancelled(jump)"]);

        component.Free();
    }

    [TestCase]
    public void Drained_WhenNothingCanBePaid_CancelsInsteadOfActivatingForFree()
    {
        // Arrange
        var (component, _, pool, log) = CreateComponent(
            ChargeCostMode.Drained,
            cost: 10f,
            maxChargeTime: 0,
            pool: 0f
        );
        component.BeginCharge("jump");

        // Act
        component.Advance(1);

        // Assert
        pool[0].ShouldBe(0f);
        log.ShouldBe(["ChargeStarted(jump)", "ChargeCancelled(jump)"]);

        component.Free();
    }

    // ---- Instant activation ----

    [TestCase]
    public void Activate_WithoutChargeTimes_IsFullyChargedAndPaysTheFullScaledCost()
    {
        // Arrange
        var (component, _, pool, log) = CreateComponent(
            ChargeCostMode.Scaled,
            cost: 40f,
            maxChargeTime: 0
        );

        // Act
        component.Activate("jump");

        // Assert
        pool[0].ShouldBe(60f);
        log.ShouldBe(["Paid(40)", "Activated(jump,0,1)"]);

        component.Free();
    }
}
