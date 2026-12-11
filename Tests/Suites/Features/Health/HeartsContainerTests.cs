using System.Collections.Generic;
using System.Linq;
using GdUnit4;
using Godot;
using Ouranos.Foundry.Features.Health.Nodes;
using Ouranos.Foundry.Features.Health.Types;
using Shouldly;

namespace Ouranos.Foundry.Tests.Features.Health;

[TestSuite]
[RequireGodotRuntime]
public class HeartsContainerTests
{
    private static (Node root, HealthComponent component, HeartsContainer hearts) CreateHearts(
        float maxHealth = 60f,
        float startingHealth = -1f,
        float healthPointsPerHeart = 20f,
        HeartsContainer? hearts = null
    )
    {
        hearts ??= new HeartsContainer();
        hearts.With(HeartsContainer.PropertyName.HealthPointsPerHeart, healthPointsPerHeart);
        return HealthUiTestScene.Create(hearts, maxHealth, startingHealth);
    }

    // Without textures a heart is tinted with its state's colour.
    private static List<HeartState> States(HeartsContainer hearts)
    {
        return
        [
            .. hearts
                .GetChildren()
                .Cast<TextureRect>()
                .Select(heart =>
                    heart.SelfModulate == hearts.FullColor ? HeartState.Full
                    : heart.SelfModulate == hearts.HalfColor ? HeartState.Half
                    : HeartState.Empty
                ),
        ];
    }

    [TestCase]
    public void GetHeartState_RoundsUpToTheNextHalfHeart()
    {
        // Arrange / Act / Assert: 20 health per heart.
        HeartsContainer.GetHeartState(0f, 20f, 0).ShouldBe(HeartState.Empty);
        HeartsContainer.GetHeartState(1f, 20f, 0).ShouldBe(HeartState.Half);
        HeartsContainer.GetHeartState(9f, 20f, 0).ShouldBe(HeartState.Half);
        HeartsContainer.GetHeartState(10f, 20f, 0).ShouldBe(HeartState.Half);
        HeartsContainer.GetHeartState(11f, 20f, 0).ShouldBe(HeartState.Full);
        HeartsContainer.GetHeartState(20f, 20f, 1).ShouldBe(HeartState.Empty);
        HeartsContainer.GetHeartState(21f, 20f, 1).ShouldBe(HeartState.Half);
        HeartsContainer.GetHeartState(60f, 20f, 2).ShouldBe(HeartState.Full);
        HeartsContainer.GetHeartState(50f, 0f, 0).ShouldBe(HeartState.Empty);
    }

    [TestCase]
    public void Ready_WithATarget_ShowsAHeartPerHealthPointsPerHeart()
    {
        // Arrange / Act
        var (root, _, hearts) = CreateHearts(maxHealth: 70f, startingHealth: 30f);

        // Assert: 70 / 20 rounds up to four hearts.
        States(hearts)
            .ShouldBe([HeartState.Full, HeartState.Half, HeartState.Empty, HeartState.Empty]);
        hearts.GetChild<Control>(0).CustomMinimumSize.ShouldBe(hearts.HeartSize);

        root.Free();
    }

    [TestCase]
    public void HealthChanged_WhenBarelyAlive_StillShowsHalfAHeart()
    {
        // Arrange
        var (root, component, hearts) = CreateHearts();

        // Act
        component.Damage(59f);
        var alive = States(hearts);
        component.Damage(1f);

        // Assert
        alive.ShouldBe([HeartState.Half, HeartState.Empty, HeartState.Empty]);
        States(hearts).ShouldBe([HeartState.Empty, HeartState.Empty, HeartState.Empty]);

        root.Free();
    }

    [TestCase]
    public void HealthChanged_KeepsTheHeartControlsAndUpdatesThem()
    {
        // Arrange
        var (root, component, hearts) = CreateHearts();
        var first = hearts.GetChild(0);

        // Act
        component.Damage(30f);
        component.Heal(10f);

        // Assert
        hearts.GetChild(0).ShouldBe(first);
        States(hearts).ShouldBe([HeartState.Full, HeartState.Full, HeartState.Empty]);

        root.Free();
    }

    [TestCase]
    public void MaxHealthChanged_AddsAndRemovesHearts()
    {
        // Arrange
        var (root, component, hearts) = CreateHearts();

        // Act
        component.SetBaseMaxHealth(100f);
        var grown = hearts.GetChildCount();
        component.SetBaseMaxHealth(40f);

        // Assert
        grown.ShouldBe(5);
        States(hearts).ShouldBe([HeartState.Full, HeartState.Full]);

        root.Free();
    }

    [TestCase]
    public void HealthPointsPerHeart_WhenNotPositive_ShowsNoHearts()
    {
        // Arrange / Act
        var (root, _, hearts) = CreateHearts(healthPointsPerHeart: 0f);

        // Assert
        hearts.GetChildCount().ShouldBe(0);

        root.Free();
    }

    [TestCase]
    public void Textures_WhenAssigned_AreShownUntinted()
    {
        // Arrange
        var full = new GradientTexture1D();
        var empty = new GradientTexture1D();
        var hearts = new HeartsContainer()
            .With(HeartsContainer.PropertyName.FullTexture, full)
            .With(HeartsContainer.PropertyName.EmptyTexture, empty);

        // Act: 30 of 60 is a full, a half and an empty heart.
        var (root, _, _) = CreateHearts(startingHealth: 30f, hearts: hearts);

        // Assert: without a HalfTexture, a half heart shows the full one.
        var rects = hearts.GetChildren().Cast<TextureRect>().ToList();
        rects.Select(rect => rect.Texture).ShouldBe([full, full, empty]);
        rects.ShouldAllBe(rect => rect.SelfModulate == Colors.White);

        root.Free();
    }

    [TestCase]
    public void MonitorHealthComponent_Null_ClearsTheHeartsAndStopsListening()
    {
        // Arrange
        var (root, component, hearts) = CreateHearts();

        // Act
        hearts.MonitorHealthComponent(null);
        component.Damage(20f);

        // Assert
        hearts.GetChildCount().ShouldBe(0);
        hearts.Target.ShouldBeNull();

        root.Free();
    }

    [TestCase]
    public void EnterTree_AfterLeavingTheTree_KeepsUpdating()
    {
        // Arrange
        var (root, component, hearts) = CreateHearts();
        root.RemoveChild(hearts);
        component.Damage(40f);

        // Act
        root.AddChild(hearts);
        var onReturn = States(hearts);
        component.Damage(10f);

        // Assert
        onReturn.ShouldBe([HeartState.Full, HeartState.Empty, HeartState.Empty]);
        States(hearts).ShouldBe([HeartState.Half, HeartState.Empty, HeartState.Empty]);

        root.Free();
    }
}
