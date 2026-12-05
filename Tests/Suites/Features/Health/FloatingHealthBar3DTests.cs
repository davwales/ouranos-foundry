using GdUnit4;
using Godot;
using Ouranos.Foundry.Features.Health.Nodes;
using Shouldly;

namespace Ouranos.Foundry.Tests.Features.Health;

[TestSuite]
[RequireGodotRuntime]
public class FloatingHealthBar3DTests
{
    private static (Node3D entity, HealthComponent component, FloatingHealthBar3D bar) CreateBar()
    {
        var entity = new Node3D();
        var component = new HealthComponent();
        var bar = new FloatingHealthBar3D().With(
            FloatingHealthBar3D.PropertyName.Target,
            component
        );
        entity.AddChild(component);
        entity.AddChild(bar);
        ((SceneTree)Engine.GetMainLoop()).Root.AddChild(entity);
        return (entity, component, bar);
    }

    private static float FillWidth(FloatingHealthBar3D bar)
    {
        return bar.GetChild<SubViewport>(0).GetChild<ColorRect>(1).Size.X;
    }

    [TestCase]
    public void Ready_StartsHiddenAndFull()
    {
        // Arrange & Act
        var (entity, _, bar) = CreateBar();

        // Assert
        bar.Visible.ShouldBeFalse();
        FillWidth(bar).ShouldBe(bar.BarSize.X, 0.01f);

        entity.Free();
    }

    [TestCase]
    public void HealthDecreased_ShowsTheBarAtTheNewFill()
    {
        // Arrange
        var (entity, component, bar) = CreateBar();

        // Act
        component.Damage(25f);

        // Assert
        bar.Visible.ShouldBeTrue();
        FillWidth(bar).ShouldBe(bar.BarSize.X * 0.75f, 0.01f);

        entity.Free();
    }

    [TestCase]
    public void MonitorHealthComponent_Null_HidesTheBarAndStopsUpdating()
    {
        // Arrange
        var (entity, component, bar) = CreateBar();
        component.Damage(25f);

        // Act
        bar.MonitorHealthComponent(null);
        component.Damage(25f);

        // Assert
        bar.Visible.ShouldBeFalse();
        FillWidth(bar).ShouldBe(bar.BarSize.X * 0.75f, 0.01f);

        entity.Free();
    }

    [TestCase]
    public void EnterTree_AfterLeavingTheTree_KeepsUpdating()
    {
        // Arrange
        var (entity, component, bar) = CreateBar();
        var parent = entity.GetParent();

        // Act
        parent.RemoveChild(entity);
        parent.AddChild(entity);
        component.Damage(50f);

        // Assert
        bar.Visible.ShouldBeTrue();
        FillWidth(bar).ShouldBe(bar.BarSize.X * 0.5f, 0.01f);

        entity.Free();
    }
}
