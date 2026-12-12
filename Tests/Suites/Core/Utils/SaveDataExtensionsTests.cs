using GdUnit4;
using Godot;
using Ouranos.Foundry.Core.Utils;
using Shouldly;

namespace Ouranos.Foundry.Tests.Core.Utils;

[TestSuite]
[RequireGodotRuntime]
public class SaveDataExtensionsTests
{
    [TestCase]
    public void GetDictionary_WhenTheKeyIsMissing_ReturnsEmpty()
    {
        // Arrange
        var data = new Godot.Collections.Dictionary<string, Variant>();

        // Act
        var values = data.GetDictionary<float>("values");

        // Assert
        values.ShouldBeEmpty();
    }

    [TestCase]
    public void GetDictionary_WhenTheSavedDictionaryIsUntyped_ReadsItsValuesAsTheType()
    {
        // Arrange
        var data = new Godot.Collections.Dictionary<string, Variant>
        {
            ["visits"] = new Godot.Collections.Dictionary { ["start"] = 2, ["end"] = 1.0 },
        };

        // Act
        var visits = data.GetDictionary<int>("visits");

        // Assert
        visits["start"].ShouldBe(2);
        visits["end"].ShouldBe(1);
    }
}
