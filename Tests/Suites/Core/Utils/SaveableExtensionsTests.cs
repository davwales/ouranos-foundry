using GdUnit4;
using Godot;
using Ouranos.Foundry.Core.Nodes;
using Ouranos.Foundry.Core.Types;
using Ouranos.Foundry.Core.Utils;
using Shouldly;

namespace Ouranos.Foundry.Tests.Core.Utils;

[TestSuite]
[RequireGodotRuntime]
public partial class SaveableExtensionsTests
{
    private partial class FixedKeyNode : Node, ISaveable
    {
        public string SaveKey => "fixed";

        public Godot.Collections.Dictionary<string, Variant> Save()
        {
            return [];
        }

        public void Load(Godot.Collections.Dictionary<string, Variant> data) { }
    }

    [TestCase]
    public void SetSaveKey_OnAShippedNode_SetsIt()
    {
        // Arrange
        var stats = new StatBlock();

        // Act
        stats.SetSaveKey("ally/stats");

        // Assert
        stats.SaveKey.ShouldBe("ally/stats");

        stats.Free();
    }

    [TestCase]
    public void SetSaveKey_WhenTheKeyIsFixedInCode_LeavesIt()
    {
        // Arrange
        var node = new FixedKeyNode();

        // Act
        node.SetSaveKey("other");

        // Assert
        node.SaveKey.ShouldBe("fixed");

        node.Free();
    }
}
