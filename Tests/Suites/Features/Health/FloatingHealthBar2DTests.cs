using GdUnit4;
using Godot;
using Ouranos.Foundry.Features.Health.Nodes;
using Shouldly;

namespace Ouranos.Foundry.Tests.Features.Health;

[TestSuite]
[RequireGodotRuntime]
public class FloatingHealthBar2DTests
{
    private static (Node root, HealthComponent component, FloatingHealthBar2D bar) CreateBar(
        float displayDuration = 2f,
        float fadeDuration = 0.5f,
        FloatingHealthBar2D? bar = null
    )
    {
        bar ??= new FloatingHealthBar2D();
        bar.With(FloatingHealthBar2D.PropertyName.DisplayDuration, displayDuration)
            .With(FloatingHealthBar2D.PropertyName.FadeDuration, fadeDuration);
        return HealthUiTestScene.Create(bar);
    }

    [TestCase]
    public void Ready_BuildsACentredBarAndStartsHidden()
    {
        // Arrange / Act
        var (root, _, bar) = CreateBar();

        // Assert
        var built = bar.Bar.ShouldBeOfType<ProgressBar>();
        built.Position.ShouldBe(-bar.BarSize / 2f);
        built.Size.ShouldBe(bar.BarSize);
        built
            .GetThemeStylebox("fill")
            .ShouldBeOfType<StyleBoxFlat>()
            .BgColor.ShouldBe(bar.FillColor);
        built.Value.ShouldBe(100d);
        bar.Visible.ShouldBeFalse();
        bar.IsProcessing().ShouldBeFalse();

        root.Free();
    }

    [TestCase]
    public void Damage_ShowsTheBarThenFadesItOutAndStopsProcessing()
    {
        // Arrange
        var (root, component, bar) = CreateBar(displayDuration: 2f, fadeDuration: 0.5f);

        // Act
        component.Damage(30f);
        var shown = (bar.Visible, bar.Modulate.A, bar.IsProcessing());
        bar._Process(2.25);
        var fading = (bar.Visible, bar.Modulate.A);
        bar._Process(0.3);

        // Assert
        bar.Bar.ShouldNotBeNull().Value.ShouldBe(70d);
        shown.ShouldBe((true, 1f, true));
        fading.Visible.ShouldBeTrue();
        fading.A.ShouldBe(0.5f, 0.001f);
        bar.Visible.ShouldBeFalse();
        bar.Modulate.A.ShouldBe(1f);
        bar.IsProcessing().ShouldBeFalse();

        root.Free();
    }

    [TestCase]
    public void Damage_WhileFading_ShowsTheBarInFullAgain()
    {
        // Arrange
        var (root, component, bar) = CreateBar();
        component.Damage(10f);
        bar._Process(2.25);

        // Act
        component.Damage(10f);

        // Assert
        bar.Modulate.A.ShouldBe(1f);
        bar._Process(1.9);
        bar.Modulate.A.ShouldBe(1f);

        root.Free();
    }

    [TestCase]
    public void Heal_UpdatesTheBarWithoutShowingIt()
    {
        // Arrange
        var (root, component, bar) = CreateBar();
        component.SetHealth(50f);

        // Act
        component.Heal(20f);

        // Assert
        bar.Bar.ShouldNotBeNull().Value.ShouldBe(70d);
        bar.Visible.ShouldBeFalse();

        root.Free();
    }

    [TestCase]
    public void DisplayDuration_Zero_ShowsTheBarWheneverHealthIsBelowMax()
    {
        // Arrange
        var (root, component, bar) = CreateBar(displayDuration: 0f);
        var atFull = bar.Visible;

        // Act
        component.Damage(30f);
        var hurt = (bar.Visible, bar.IsProcessing());
        component.Heal(30f);

        // Assert
        atFull.ShouldBeFalse();
        hurt.ShouldBe((true, false));
        bar.Visible.ShouldBeFalse();

        root.Free();
    }

    [TestCase]
    public void Ready_WithABarOfYourOwn_DrivesItAndBuildsNothing()
    {
        // Arrange
        var custom = new TextureProgressBar();
        var bar = new FloatingHealthBar2D().With(FloatingHealthBar2D.PropertyName.Bar, custom);
        bar.AddChild(custom);

        // Act
        var (root, component, _) = CreateBar(bar: bar);
        component.Damage(25f);

        // Assert
        bar.GetChildCount().ShouldBe(1);
        custom.Value.ShouldBe(75d);

        root.Free();
    }

    [TestCase]
    public void MonitorHealthComponent_Null_HidesTheBarAndStopsListening()
    {
        // Arrange
        var (root, component, bar) = CreateBar();
        component.Damage(10f);

        // Act
        bar.MonitorHealthComponent(null);
        component.Damage(10f);

        // Assert
        bar.Visible.ShouldBeFalse();
        bar.IsProcessing().ShouldBeFalse();
        bar.Bar.ShouldNotBeNull().Value.ShouldBe(0d);

        root.Free();
    }

    [TestCase]
    public void EnterTree_AfterLeavingTheTree_KeepsUpdating()
    {
        // Arrange
        var (root, component, bar) = CreateBar();
        root.RemoveChild(bar);
        component.Damage(40f);

        // Act
        root.AddChild(bar);
        var onReturn = bar.Bar.ShouldNotBeNull().Value;
        component.Damage(10f);

        // Assert
        onReturn.ShouldBe(60d);
        bar.Bar.Value.ShouldBe(50d);
        bar.Visible.ShouldBeTrue();

        root.Free();
    }

    [TestCase]
    public void EnterTree_WhenTheTargetWasFreedMeanwhile_HidesWithoutThrowing()
    {
        // Arrange
        var (root, component, bar) = CreateBar();
        component.Damage(10f);
        root.RemoveChild(bar);
        component.Free();

        // Act
        root.AddChild(bar);

        // Assert
        bar.Visible.ShouldBeFalse();
        bar.Target.ShouldBeNull();

        root.Free();
    }
}
