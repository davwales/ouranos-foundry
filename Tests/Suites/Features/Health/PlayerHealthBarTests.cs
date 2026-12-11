using GdUnit4;
using Godot;
using Ouranos.Foundry.Features.Health.Nodes;
using Shouldly;

namespace Ouranos.Foundry.Tests.Features.Health;

[TestSuite]
[RequireGodotRuntime]
public class PlayerHealthBarTests
{
    private static (Node root, HealthComponent component, PlayerHealthBar bar) CreateBar(
        float catchUpDuration = 0.5f,
        float catchUpDelay = 0f,
        float startingHealth = -1f,
        PlayerHealthBar? bar = null
    )
    {
        bar ??= new PlayerHealthBar();
        bar.With(PlayerHealthBar.PropertyName.CatchUpDuration, catchUpDuration)
            .With(PlayerHealthBar.PropertyName.CatchUpDelay, catchUpDelay);
        return HealthUiTestScene.Create(bar, startingHealth: startingHealth);
    }

    private static (double main, double lag) Values(PlayerHealthBar bar)
    {
        return (bar.Bar.ShouldNotBeNull().Value, bar.LagBar.ShouldNotBeNull().Value);
    }

    [TestCase]
    public void Ready_WithNothingAssigned_BuildsBothBarsFromTheColors()
    {
        // Arrange / Act
        var (root, _, bar) = CreateBar(startingHealth: 40f);

        // Assert
        Values(bar).ShouldBe((40d, 40d));
        bar.Bar.ShouldNotBeNull().MaxValue.ShouldBe(100d);
        bar.CustomMinimumSize.ShouldBe(bar.BarSize);
        bar.Bar.GetThemeStylebox("fill")
            .ShouldBeOfType<StyleBoxFlat>()
            .BgColor.ShouldBe(bar.FillColor);
        bar.LagBar.ShouldNotBeNull()
            .GetThemeStylebox("fill")
            .ShouldBeOfType<StyleBoxFlat>()
            .BgColor.ShouldBe(bar.LagColor);
        bar.IsProcessing().ShouldBeFalse();

        root.Free();
    }

    [TestCase]
    public void Ready_WithABarOfYourOwn_DrivesItAndBuildsNothing()
    {
        // Arrange
        var custom = new TextureProgressBar();
        var bar = new PlayerHealthBar().With(PlayerHealthBar.PropertyName.Bar, custom);
        bar.AddChild(custom);

        // Act
        var (root, component, _) = CreateBar(bar: bar);
        component.Damage(25f);

        // Assert
        bar.GetChildCount().ShouldBe(1);
        bar.LagBar.ShouldBeNull();
        custom.MaxValue.ShouldBe(100d);
        custom.Value.ShouldBe(75d);

        root.Free();
    }

    [TestCase]
    public void Damage_DropsTheMainBarAtOnceAndTheLagBarOverTheCatchUpDuration()
    {
        // Arrange: a full bar empties in 0.5 s, so 0.1 s is 20 health.
        var (root, component, bar) = CreateBar(catchUpDuration: 0.5f);

        // Act
        component.Damage(50f);
        var onHit = Values(bar);
        bar._Process(0.1);
        var catchingUp = Values(bar);
        bar._Process(1);

        // Assert
        onHit.ShouldBe((50d, 100d));
        catchingUp.main.ShouldBe(50d);
        catchingUp.lag.ShouldBe(80d, 0.001);
        Values(bar).ShouldBe((50d, 50d));
        bar.IsProcessing().ShouldBeFalse();

        root.Free();
    }

    [TestCase]
    public void Damage_WithACatchUpDelay_HoldsTheLagBarFirst()
    {
        // Arrange
        var (root, component, bar) = CreateBar(catchUpDuration: 0.5f, catchUpDelay: 0.3f);
        component.Damage(50f);

        // Act
        bar._Process(0.2);
        bar._Process(0.2);
        var held = Values(bar).lag;
        bar._Process(0.1);

        // Assert
        held.ShouldBe(100d);
        Values(bar).lag.ShouldBe(80d, 0.001);

        root.Free();
    }

    [TestCase]
    public void Damage_WithoutACatchUpDuration_MovesBothBarsAtOnce()
    {
        // Arrange
        var (root, component, bar) = CreateBar(catchUpDuration: 0f);

        // Act
        component.Damage(50f);

        // Assert
        Values(bar).ShouldBe((50d, 50d));
        bar.IsProcessing().ShouldBeFalse();

        root.Free();
    }

    [TestCase]
    public void Heal_AboveTheLagBar_MovesBothBarsAtOnce()
    {
        // Arrange
        var (root, component, bar) = CreateBar();
        component.Damage(50f);
        bar._Process(0.2);

        // Act
        component.Heal(30f);

        // Assert
        Values(bar).ShouldBe((80d, 80d));

        root.Free();
    }

    [TestCase]
    public void MaxHealthChanged_UpdatesTheRange()
    {
        // Arrange
        var (root, component, bar) = CreateBar();

        // Act
        component.SetBaseMaxHealth(50f);

        // Assert
        bar.Bar.ShouldNotBeNull().MaxValue.ShouldBe(50d);
        bar.LagBar.ShouldNotBeNull().MaxValue.ShouldBe(50d);
        Values(bar).main.ShouldBe(50d);

        root.Free();
    }

    [TestCase]
    public void MonitorHealthComponent_Null_EmptiesTheBarsAndStopsListening()
    {
        // Arrange
        var (root, component, bar) = CreateBar();

        // Act
        bar.MonitorHealthComponent(null);
        component.Damage(20f);

        // Assert
        Values(bar).ShouldBe((0d, 0d));
        bar.IsProcessing().ShouldBeFalse();

        root.Free();
    }

    [TestCase]
    public void EnterTree_AfterLeavingTheTree_ShowsTheCurrentHealthWithoutLag()
    {
        // Arrange
        var (root, component, bar) = CreateBar();
        root.RemoveChild(bar);
        component.Damage(40f);

        // Act
        root.AddChild(bar);
        var onReturn = Values(bar);
        component.Damage(10f);

        // Assert
        onReturn.ShouldBe((60d, 60d));
        Values(bar).ShouldBe((50d, 60d));

        root.Free();
    }
}
