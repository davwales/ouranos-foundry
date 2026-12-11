using System.Linq;
using GdUnit4;
using Godot;
using Ouranos.Foundry.Features.Health.Nodes;
using Shouldly;

namespace Ouranos.Foundry.Tests.Features.Health;

[TestSuite]
[RequireGodotRuntime]
public class FloatingHealthBar3DTests
{
    private static (Node root, HealthComponent component, FloatingHealthBar3D bar) CreateBar(
        float displayDuration = 2f
    )
    {
        var bar = new FloatingHealthBar3D().With(
            FloatingHealthBar3D.PropertyName.DisplayDuration,
            displayDuration
        );
        return HealthUiTestScene.Create(bar);
    }

    // The background quad, then the fill quad.
    private static (MeshInstance3D background, MeshInstance3D fill) Quads(FloatingHealthBar3D bar)
    {
        var quads = bar.GetChildren().OfType<MeshInstance3D>().ToList();
        quads.Count.ShouldBe(2);
        return (quads[0], quads[1]);
    }

    private static float Alpha(MeshInstance3D quad)
    {
        return quad.MaterialOverride.ShouldBeOfType<StandardMaterial3D>().AlbedoColor.A;
    }

    [TestCase]
    public void Ready_BuildsTwoQuadsAndNoViewport_AndStartsHiddenAndFull()
    {
        // Arrange / Act
        var (root, _, bar) = CreateBar();

        // Assert: 64 x 8 pixels at 0.01 m each.
        var (background, fill) = Quads(bar);
        bar.GetChildren().OfType<SubViewport>().ShouldBeEmpty();
        background.Mesh.ShouldBeOfType<QuadMesh>().Size.ShouldBe(new Vector2(0.64f, 0.08f));
        fill.Mesh.ShouldBeOfType<QuadMesh>().Size.ShouldBe(new Vector2(0.64f, 0.08f));
        bar.Fill.ShouldBe(1f);
        bar.Visible.ShouldBeFalse();
        bar.IsProcessing().ShouldBeFalse();

        root.Free();
    }

    [TestCase]
    public void Damage_ShrinksTheFillTowardsTheLeftEdgeAndShowsTheBar()
    {
        // Arrange
        var (root, component, bar) = CreateBar();

        // Act
        component.Damage(75f);

        // Assert: a quarter left, its centre a quarter-width's half from the left edge.
        var mesh = Quads(bar).fill.Mesh.ShouldBeOfType<QuadMesh>();
        bar.Fill.ShouldBe(0.25f);
        mesh.Size.X.ShouldBe(0.16f, 0.0001f);
        mesh.CenterOffset.X.ShouldBe(-0.24f, 0.0001f);
        bar.Visible.ShouldBeTrue();

        root.Free();
    }

    [TestCase]
    public void Process_AfterTheDisplayTime_FadesBothQuadsAndHides()
    {
        // Arrange
        var (root, component, bar) = CreateBar(displayDuration: 2f);
        var (background, fill) = Quads(bar);
        component.Damage(10f);

        // Act
        bar._Process(2.25);
        var fading = (Alpha(background), Alpha(fill));
        bar._Process(0.3);

        // Assert
        fading.Item1.ShouldBe(0.5f, 0.001f);
        fading.Item2.ShouldBe(0.5f, 0.001f);
        bar.Visible.ShouldBeFalse();
        bar.IsProcessing().ShouldBeFalse();

        root.Free();
    }

    [TestCase]
    public void Kill_HidesTheFillQuad()
    {
        // Arrange
        var (root, component, bar) = CreateBar();

        // Act
        component.Kill();

        // Assert
        Quads(bar).fill.Visible.ShouldBeFalse();
        bar.Fill.ShouldBe(0f);

        root.Free();
    }

    [TestCase]
    public void MonitorHealthComponent_Null_HidesTheBarAndStopsUpdating()
    {
        // Arrange
        var (root, component, bar) = CreateBar();
        component.Damage(10f);

        // Act
        bar.MonitorHealthComponent(null);
        component.Damage(10f);

        // Assert
        bar.Visible.ShouldBeFalse();
        bar.Fill.ShouldBe(0f);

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
        var onReturn = bar.Fill;
        component.Damage(10f);

        // Assert
        onReturn.ShouldBe(0.6f);
        bar.Fill.ShouldBe(0.5f);

        root.Free();
    }
}
