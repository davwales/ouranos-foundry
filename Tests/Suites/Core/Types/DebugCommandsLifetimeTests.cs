using System.Linq;
using GdUnit4;
using Godot;
using Ouranos.Foundry.Core.Nodes;
using Ouranos.Foundry.Core.Types;
using Ouranos.Foundry.Core.Utils;
using Shouldly;

namespace Ouranos.Foundry.Tests.Core.Types;

[TestSuite]
[RequireGodotRuntime]
public class DebugCommandsLifetimeTests
{
    private static Node AddToTree(Node node)
    {
        ((SceneTree)Engine.GetMainLoop()).Root.AddChild(node);
        return node;
    }

    [TestCase]
    public void Register_WithOwner_EndsWhenTheOwnerExitsTheTree()
    {
        // Arrange
        var owner = AddToTree(new Node());
        DebugCommands.Register(owner, "dcl_owned", "", () => "hi");
        DebugWatches.Watch(owner, "dcl_owned_watch", () => 1);
        var before = DebugCommands.Has("dcl_owned");

        // Act
        owner.GetParent().RemoveChild(owner);

        // Assert
        before.ShouldBeTrue();
        DebugCommands.Has("dcl_owned").ShouldBeFalse();
        DebugWatches.Read().Any(watch => watch.Label == "dcl_owned_watch").ShouldBeFalse();

        owner.Free();
    }

    [TestCase]
    public void Register_MethodOfAFreedNode_IsDropped()
    {
        // Arrange
        var node = new Node { Name = "Named" };
        using var registration = DebugCommands.Register("dcl_freed", "", node.GetName);
        var before = DebugCommands.Execute("dcl_freed").Output;

        // Act
        node.Free();

        // Assert
        before.ShouldBe("Named");
        DebugCommands.Has("dcl_freed").ShouldBeFalse();
    }

    [TestCase]
    public void Register_Callable_PassesParsedArguments()
    {
        // Arrange
        string? received = null;
        var callable = Callable.From(
            (Variant number, Variant real, Variant flag, Variant text) =>
            {
                received =
                    $"{number.VariantType}:{number} {real.VariantType}:{real} {flag.VariantType}:{flag} {text.VariantType}:{text}";
                return "done";
            }
        );
        using var registration = DebugCommands.Register("dcl_callable", "", callable);

        // Act
        var result = DebugCommands.Execute("dcl_callable 3 1.5 true word");

        // Assert
        result.ShouldBe(DebugCommandResult.Ok("done"));
        received.ShouldBe("Int:3 Float:1.5 Bool:true String:word");
    }

    [TestCase]
    public void RegisterToggle_WithOwner_LeavesWhenTheOwnerExits()
    {
        // Arrange
        var a = AddToTree(new Node());
        var b = AddToTree(new Node());
        var bValues = new System.Collections.Generic.List<bool>();
        DebugCommands.RegisterToggle(a, "dcl_toggle", "", _ => { });
        DebugCommands.RegisterToggle(b, "dcl_toggle", "", bValues.Add);

        // Act
        a.GetParent().RemoveChild(a);
        DebugCommands.Execute("dcl_toggle off");
        b.GetParent().RemoveChild(b);

        // Assert
        bValues.ShouldBe([true, false]);
        DebugCommands.Has("dcl_toggle").ShouldBeFalse();

        a.Free();
        b.Free();
    }

    [TestCase]
    public void StateDebugLabels_InAReleaseBuild_AreHiddenUnlessEnabledInRelease()
    {
        // Arrange
        DebugBuild.Override = false;
        var root = AddToTree(new Node());
        var label = new StateDebugLabel();
        var label3D = new StateDebugLabel3D();
        var kept = new StateDebugLabel().With(StateDebugLabel.PropertyName.EnabledInRelease, true);

        // Act
        root.AddChild(label);
        root.AddChild(label3D);
        var registered = DebugCommands.Has("state_labels");
        root.AddChild(kept);

        // Assert
        label.Visible.ShouldBeFalse();
        label3D.Visible.ShouldBeFalse();
        registered.ShouldBeFalse();
        kept.Visible.ShouldBeTrue();
        kept.Text.ShouldBe("State: (none)");

        root.Free();
        DebugBuild.Override = null;
    }

    [TestCase]
    public void StateDebugLabels_ShareTheStateLabelsToggle()
    {
        // Arrange
        var root = AddToTree(new Node());
        var label = new StateDebugLabel();
        var label3D = new StateDebugLabel3D();
        root.AddChild(label);
        root.AddChild(label3D);

        // Act
        DebugCommands.Execute("state_labels off");
        var hidden = !label.Visible && !label3D.Visible;
        DebugCommands.Execute("state_labels");

        // Assert
        hidden.ShouldBeTrue();
        label.Visible.ShouldBeTrue();
        label3D.Visible.ShouldBeTrue();

        root.Free();
        DebugCommands.Has("state_labels").ShouldBeFalse();
    }
}
