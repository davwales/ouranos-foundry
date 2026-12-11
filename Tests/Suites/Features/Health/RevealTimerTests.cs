using GdUnit4;
using Ouranos.Foundry.Features.Health.Utils;
using Shouldly;

namespace Ouranos.Foundry.Tests.Features.Health;

[TestSuite]
public class RevealTimerTests
{
    [TestCase]
    public void Advance_ThroughDisplayAndFade_HoldsThenFadesToZero()
    {
        // Arrange
        var timer = new RevealTimer();
        timer.Start(displayDuration: 2, fadeDuration: 0.5);

        // Act
        var shown = timer.Advance(1.9);
        var halfFaded = timer.Advance(0.35);
        var gone = timer.Advance(0.5);

        // Assert
        shown.ShouldBe(1f);
        halfFaded.ShouldBe(0.5f, 0.001f);
        gone.ShouldBe(0f);
        timer.IsRunning.ShouldBeFalse();
    }

    [TestCase]
    public void Alpha_BeforeStartAndAfterStop_IsZero()
    {
        // Arrange
        var timer = new RevealTimer();
        var before = timer.Alpha;
        timer.Start(1, 1);

        // Act
        timer.Stop();

        // Assert
        before.ShouldBe(0f);
        timer.Alpha.ShouldBe(0f);
        timer.IsRunning.ShouldBeFalse();
    }

    [TestCase]
    public void Advance_WithoutAFade_CutsOffAfterTheDisplayTime()
    {
        // Arrange
        var timer = new RevealTimer();
        timer.Start(displayDuration: 1, fadeDuration: 0);

        // Act
        var shown = timer.Advance(0.9);
        var gone = timer.Advance(0.2);

        // Assert
        shown.ShouldBe(1f);
        gone.ShouldBe(0f);
    }
}
