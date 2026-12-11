using System.Collections.Generic;
using System.Threading.Tasks;
using GdUnit4;
using Godot;
using Ouranos.Foundry.Core.Nodes;
using Ouranos.Foundry.Core.Types;
using Shouldly;

namespace Ouranos.Foundry.Tests.Core.Nodes;

[TestSuite]
[RequireGodotRuntime]
public class NodePoolTests
{
    private static Node TreeRoot => ((SceneTree)Engine.GetMainLoop()).Root;

    private static PackedScene Pack(Node node)
    {
        var scene = new PackedScene();
        scene.Pack(node).ShouldBe(Error.Ok);
        node.Free();
        return scene;
    }

    // In the tree, as a child of a root that the test frees.
    private static (Node root, NodePool pool) CreatePool(
        int prewarm = 0,
        int maxSize = 0,
        PoolOverflow overflow = PoolOverflow.Grow,
        double lifetime = 0,
        Node? template = null
    )
    {
        var root = new Node();
        var pool = new NodePool()
            .With(NodePool.PropertyName.Scene, Pack(template ?? new PoolableProbe()))
            .With(NodePool.PropertyName.Prewarm, prewarm)
            .With(NodePool.PropertyName.MaxSize, maxSize)
            .With(NodePool.PropertyName.Overflow, (int)overflow)
            .With(NodePool.PropertyName.Lifetime, lifetime);
        root.AddChild(pool);
        TreeRoot.AddChild(root);
        return (root, pool);
    }

    [TestCase]
    public void Get_WhenEmpty_InstantiatesTheSceneUnderThePool()
    {
        // Arrange
        var (root, pool) = CreatePool();

        // Act
        var node = pool.Get();

        // Assert
        node.ShouldBeOfType<PoolableProbe>();
        node.GetParent().ShouldBe(pool);
        NodePool.GetPool(node).ShouldBe(pool);
        pool.ActiveCount.ShouldBe(1);
        pool.AvailableCount.ShouldBe(0);

        root.Free();
    }

    [TestCase]
    public void Get_WithoutAScene_ReturnsNull()
    {
        // Arrange
        var pool = new NodePool();
        TreeRoot.AddChild(pool);

        // Act
        var node = pool.Get();

        // Assert
        node.ShouldBeNull();

        pool.Free();
    }

    [TestCase]
    public void Ready_WithPrewarm_CreatesIdleNodes()
    {
        // Arrange / Act
        var (root, pool) = CreatePool(prewarm: 3);

        // Assert
        pool.AvailableCount.ShouldBe(3);
        pool.ActiveCount.ShouldBe(0);
        pool.GetChildCount().ShouldBe(3);
        pool.GetChild<Node2D>(0).Visible.ShouldBeFalse();

        root.Free();
    }

    [TestCase]
    public void Release_HidesAndDisablesTheNode_AndGetRestoresIt()
    {
        // Arrange
        var (root, pool) = CreatePool(
            template: new PoolableProbe { ProcessMode = Node.ProcessModeEnum.Always }
        );
        var node = pool.Get<PoolableProbe>().ShouldNotBeNull();

        // Act
        var released = pool.Release(node);
        var idleMode = node.ProcessMode;
        var idleVisible = node.Visible;
        var again = pool.Get();

        // Assert
        released.ShouldBeTrue();
        idleMode.ShouldBe(Node.ProcessModeEnum.Disabled);
        idleVisible.ShouldBeFalse();
        again.ShouldBe(node);
        node.ProcessMode.ShouldBe(Node.ProcessModeEnum.Always);
        node.Visible.ShouldBeTrue();
        pool.ActiveCount.ShouldBe(1);

        root.Free();
    }

    [TestCase]
    public void Get_WithAParent_PutsTheNodeThereAndReleaseBringsItBack()
    {
        // Arrange
        var (root, pool) = CreatePool(prewarm: 1);
        var level = new Node2D();
        root.AddChild(level);

        // Act
        var node = pool.Get(level).ShouldNotBeNull();
        var parentWhileOut = node.GetParent();
        pool.Release(node);

        // Assert
        parentWhileOut.ShouldBe(level);
        node.GetParent().ShouldBe(pool);

        root.Free();
    }

    [TestCase]
    public void GetAndRelease_WithAPoolable_CallItsHooksAndEmitSignals()
    {
        // Arrange
        var (root, pool) = CreatePool();
        var log = new List<string>();
        pool.Taken += _ => log.Add("Taken");
        pool.Released += _ => log.Add("Released");

        // Act
        var probe = pool.Get<PoolableProbe>().ShouldNotBeNull();
        pool.Release(probe);
        pool.Get();

        // Assert
        probe.TakenCount.ShouldBe(2);
        probe.ReturnedCount.ShouldBe(1);
        log.ShouldBe(["Taken", "Released", "Taken"]);

        root.Free();
    }

    [TestCase]
    public void GetAndRelease_WithAGDScriptNode_CallItsHookMethods()
    {
        // Arrange
        var script = new GDScript
        {
            SourceCode = """
                extends Node

                var taken := 0
                var returned := 0

                func on_taken_from_pool() -> void:
                    taken += 1

                func on_returned_to_pool() -> void:
                    returned += 1
                """,
        };
        script.Reload();
        var template = new Node();
        template.SetScript(script);
        var (root, pool) = CreatePool(template: template);

        // Act
        var node = pool.Get().ShouldNotBeNull();
        pool.Release(node);

        // Assert
        node.Get("taken").AsInt32().ShouldBe(1);
        node.Get("returned").AsInt32().ShouldBe(1);

        root.Free();
    }

    [TestCase]
    public void Release_WhenAlreadyReleased_ReturnsFalse()
    {
        // Arrange
        var (root, pool) = CreatePool();
        var node = pool.Get().ShouldNotBeNull();
        pool.Release(node);

        // Act
        var released = pool.Release(node);

        // Assert
        released.ShouldBeFalse();
        pool.AvailableCount.ShouldBe(1);

        root.Free();
    }

    [TestCase]
    public void Release_WithAForeignNode_ReturnsFalseAndLeavesItAlone()
    {
        // Arrange
        var (root, pool) = CreatePool();
        var stranger = new Node2D();
        root.AddChild(stranger);

        // Act
        var released = pool.Release(stranger);

        // Assert
        released.ShouldBeFalse();
        stranger.GetParent().ShouldBe(root);
        stranger.Visible.ShouldBeTrue();
        pool.AvailableCount.ShouldBe(0);

        root.Free();
    }

    [TestCase]
    public void Get_WhenFullAndOverflowIsGrow_CreatesAnExtraNodeThatIsFreedOnRelease()
    {
        // Arrange
        var (root, pool) = CreatePool(maxSize: 2, overflow: PoolOverflow.Grow);
        var first = pool.Get().ShouldNotBeNull();
        pool.Get();

        // Act
        var extra = pool.Get().ShouldNotBeNull();
        var activeWhenOver = pool.ActiveCount;
        pool.Release(extra);
        pool.Release(first);

        // Assert
        activeWhenOver.ShouldBe(3);
        extra.IsQueuedForDeletion().ShouldBeTrue();
        first.IsQueuedForDeletion().ShouldBeFalse();
        pool.ActiveCount.ShouldBe(1);
        pool.AvailableCount.ShouldBe(1);

        root.Free();
    }

    [TestCase]
    public void Get_WhenFullAndOverflowIsReuseOldest_HandsOutTheOldestAgain()
    {
        // Arrange
        var (root, pool) = CreatePool(maxSize: 2, overflow: PoolOverflow.ReuseOldest);
        var oldest = pool.Get<PoolableProbe>().ShouldNotBeNull();
        pool.Get();

        // Act
        var reused = pool.Get();

        // Assert
        reused.ShouldBe(oldest);
        oldest.ReturnedCount.ShouldBe(1);
        oldest.TakenCount.ShouldBe(2);
        pool.ActiveCount.ShouldBe(2);

        root.Free();
    }

    [TestCase]
    public void Get_WhenFullAndOverflowIsRefuse_ReturnsNull()
    {
        // Arrange
        var (root, pool) = CreatePool(maxSize: 1, overflow: PoolOverflow.Refuse);
        var only = pool.Get().ShouldNotBeNull();

        // Act
        var refused = pool.Get();
        pool.Release(only);
        var afterRelease = pool.Get();

        // Assert
        refused.ShouldBeNull();
        afterRelease.ShouldBe(only);

        root.Free();
    }

    [TestCase]
    public void Get_WhenAnActiveNodeWasFreed_NoLongerCountsIt()
    {
        // Arrange
        var (root, pool) = CreatePool(maxSize: 1, overflow: PoolOverflow.Refuse);
        pool.Get().ShouldNotBeNull().Free();

        // Act
        var node = pool.Get();

        // Assert
        node.ShouldNotBeNull();
        pool.ActiveCount.ShouldBe(1);

        root.Free();
    }

    [TestCase]
    public void ReleaseAfter_WhenTheTimeHasPassed_ReleasesTheNode()
    {
        // Arrange
        var (root, pool) = CreatePool();
        var node = pool.Get().ShouldNotBeNull();
        pool.ReleaseAfter(node, 1.0);

        // Act
        pool._Process(0.6);
        var activeBefore = pool.ActiveCount;
        pool._Process(0.6);

        // Assert
        activeBefore.ShouldBe(1);
        pool.ActiveCount.ShouldBe(0);
        pool.AvailableCount.ShouldBe(1);
        pool.IsProcessing().ShouldBeFalse();

        root.Free();
    }

    [TestCase]
    public void ReleaseAfter_WhenReleasedSoonerAndTakenAgain_DoesNotReleaseTheNewUse()
    {
        // Arrange
        var (root, pool) = CreatePool();
        var node = pool.Get().ShouldNotBeNull();
        pool.ReleaseAfter(node, 1.0);
        pool.Release(node);
        pool.Get().ShouldBe(node);

        // Act
        pool._Process(2.0);

        // Assert
        pool.ActiveCount.ShouldBe(1);

        root.Free();
    }

    [TestCase]
    public void Lifetime_WhenSet_ReleasesEveryNodeAfterIt()
    {
        // Arrange
        var (root, pool) = CreatePool(lifetime: 0.5);
        pool.Get();
        pool._Process(0.3);
        pool.Get();

        // Act
        pool._Process(0.3);
        var afterFirst = pool.ActiveCount;
        pool._Process(0.3);

        // Assert
        afterFirst.ShouldBe(1);
        pool.ActiveCount.ShouldBe(0);

        root.Free();
    }

    [TestCase]
    public void ReleaseAll_TakesBackEveryNode()
    {
        // Arrange
        var (root, pool) = CreatePool();
        pool.Get();
        pool.Get();

        // Act
        pool.ReleaseAll();

        // Assert
        pool.ActiveCount.ShouldBe(0);
        pool.AvailableCount.ShouldBe(2);

        root.Free();
    }

    [TestCase]
    public async Task Recycle_WithAPooledNode_ReleasesItAtTheEndOfTheFrame()
    {
        // Arrange
        var (root, pool) = CreatePool();
        var node = pool.Get().ShouldNotBeNull();

        // Act
        NodePool.Recycle(node);
        NodePool.Recycle(node);
        var activeSameFrame = pool.ActiveCount;
        await TestWait.Until(() => pool.ActiveCount == 0);

        // Assert
        activeSameFrame.ShouldBe(1);
        pool.AvailableCount.ShouldBe(1);
        node.IsQueuedForDeletion().ShouldBeFalse();

        root.Free();
    }

    private static Area2D MakeArea()
    {
        var area = new Area2D();
        var shape = new CollisionShape2D { Shape = new CircleShape2D { Radius = 10f } };
        area.AddChild(shape);
        shape.Owner = area;
        return area;
    }

    [TestCase]
    public async Task ReleaseAndGet_TakeTheNodesCollisionObjectsOutOfThePhysicsWorldAndBack()
    {
        // Arrange
        var (root, pool) = CreatePool(template: MakeArea());
        var detector = MakeArea();
        root.AddChild(detector);
        var node = pool.Get().ShouldNotBeNull();
        await TestWait.Until(detector.HasOverlappingAreas);

        // Act: released, then taken again without being moved.
        pool.Release(node);
        await TestWait.Until(() => !detector.HasOverlappingAreas());
        pool.Get().ShouldBe(node);
        await TestWait.Until(detector.HasOverlappingAreas);

        // Assert: reaching this line is the assertion; each wait fails after a timeout.
        root.Free();
    }

    [TestCase]
    public async Task Recycle_WhenTheNodeIsReleasedAndTakenAgainFirst_LeavesTheNewUseAlone()
    {
        // Arrange
        var (root, pool) = CreatePool();
        var node = pool.Get().ShouldNotBeNull();

        // Act
        NodePool.Recycle(node);
        pool.Release(node);
        pool.Get().ShouldBe(node);
        var tree = (SceneTree)Engine.GetMainLoop();
        await tree.ToSignal(tree, SceneTree.SignalName.ProcessFrame);
        await tree.ToSignal(tree, SceneTree.SignalName.ProcessFrame);

        // Assert
        pool.ActiveCount.ShouldBe(1);

        root.Free();
    }

    [TestCase]
    public void Recycle_WithANodeFromNoPool_FreesIt()
    {
        // Arrange
        var node = new Node();
        TreeRoot.AddChild(node);

        // Act
        NodePool.Recycle(node);

        // Assert
        node.IsQueuedForDeletion().ShouldBeTrue();
    }
}
