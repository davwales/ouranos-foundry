using GdUnit4;
using Godot;
using Ouranos.Foundry.Core.Utils;
using Shouldly;

namespace Ouranos.Foundry.Tests.Core.Utils;

[TestSuite]
[RequireGodotRuntime]
public class NullableVariantTests
{
    [TestCase]
    public void From_Null_ReturnsNil()
    {
        NullableVariant.From(null).VariantType.ShouldBe(Variant.Type.Nil);
    }

    [TestCase]
    public void From_Object_ReturnsTheObject()
    {
        // Arrange
        var node = new Node();

        // Act
        var variant = NullableVariant.From(node);

        // Assert
        variant.AsGodotObject().ShouldBe(node);
        node.Free();
    }

    [TestCase]
    public void From_FreedObject_ReturnsNil()
    {
        // Arrange
        var node = new Node();
        node.Free();

        // Act
        var variant = NullableVariant.From(node);

        // Assert
        variant.VariantType.ShouldBe(Variant.Type.Nil);
    }
}
