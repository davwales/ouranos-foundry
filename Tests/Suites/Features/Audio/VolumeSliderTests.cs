using GdUnit4;
using Godot;
using Ouranos.Foundry.Features.Audio.Nodes;
using Shouldly;

namespace Ouranos.Foundry.Tests.Features.Audio;

[TestSuite]
[RequireGodotRuntime]
public class VolumeSliderTests
{
    private const string TestBus = "VolumeSliderTestBus";

    private static VolumeSlider CreateSlider()
    {
        AudioServer.AddBus();
        AudioServer.SetBusName(AudioServer.BusCount - 1, TestBus);
        var slider = new VolumeSlider().With(VolumeSlider.PropertyName.Bus, TestBus);
        ((SceneTree)Engine.GetMainLoop()).Root.AddChild(slider);
        slider._Process(0);
        return slider;
    }

    private static void Cleanup(VolumeSlider slider)
    {
        slider.Free();
        AudioServer.RemoveBus(AudioServer.GetBusIndex(TestBus));
    }

    [TestCase]
    public void Scene_WhenMinimumWidthIsSetBeforeScript_KeepsTheSceneWidth()
    {
        // Arrange
        var scene = ResourceLoader.Load<PackedScene>("res://Fixtures/VolumeSliderNarrow.tscn");

        // Act
        var slider = scene.Instantiate<VolumeSlider>();
        try
        {
            // Assert
            slider.CustomMinimumSize.X.ShouldBe(60f);
            slider.Size.X.ShouldBe(60f);
        }
        finally
        {
            slider.Free();
        }
    }

    [TestCase]
    public void Scene_WhenStepIsSetBeforeScript_KeepsTheSceneStepAndDefaultsTheRest()
    {
        // Arrange
        var scene = ResourceLoader.Load<PackedScene>("res://Fixtures/VolumeSliderNarrow.tscn");

        // Act
        var slider = scene.Instantiate<VolumeSlider>();
        try
        {
            // Assert
            slider.Step.ShouldBe(0.05);
            slider.MaxValue.ShouldBe(1);
        }
        finally
        {
            slider.Free();
        }
    }

    [TestCase]
    public void Constructor_WhenNothingIsConfigured_AppliesTheDefaults()
    {
        // Act
        var slider = new VolumeSlider();
        try
        {
            // Assert
            slider.MinValue.ShouldBe(0);
            slider.MaxValue.ShouldBe(1);
            slider.Step.ShouldBe(0.01);
            slider.CustomMinimumSize.ShouldBe(new Vector2(160, 0));
        }
        finally
        {
            slider.Free();
        }
    }

    [TestCase]
    public void Value_WhenChanged_SetsTheBusVolume()
    {
        // Arrange
        var slider = CreateSlider();

        // Act
        slider.Value = 0.4;

        // Assert
        AudioServer.GetBusVolumeLinear(AudioServer.GetBusIndex(TestBus)).ShouldBe(0.4f, 0.001f);

        Cleanup(slider);
    }

    [TestCase]
    public void Process_WhenTheBusChangesElsewhere_FollowsIt()
    {
        // Arrange
        var slider = CreateSlider();
        slider.Value.ShouldBe(1d);

        // Act
        AudioServer.SetBusVolumeLinear(AudioServer.GetBusIndex(TestBus), 0.2f);
        slider._Process(0);

        // Assert
        slider.Value.ShouldBe(0.2, 0.001);

        Cleanup(slider);
    }

    [TestCase]
    public void Process_WhenTheBusIsMissing_DisablesTheSlider()
    {
        // Arrange
        var slider = new VolumeSlider().With(VolumeSlider.PropertyName.Bus, "NoSuchBus");
        ((SceneTree)Engine.GetMainLoop()).Root.AddChild(slider);

        // Act
        slider._Process(0);

        // Assert
        slider.Editable.ShouldBeFalse();

        slider.Free();
    }
}
