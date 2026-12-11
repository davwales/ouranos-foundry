using System.Collections.Generic;
using GdUnit4;
using Ouranos.Foundry.Core.Types;
using Shouldly;

namespace Ouranos.Foundry.Tests.Core.Types;

[TestSuite]
public class ObjectPoolTests
{
    private sealed class Probe : IPoolable
    {
        public List<string> Log { get; } = [];

        public void OnTakenFromPool()
        {
            Log.Add("taken");
        }

        public void OnReturnedToPool()
        {
            Log.Add("returned");
        }
    }

    [TestCase]
    public void Get_WhenEmpty_CreatesAnObject()
    {
        // Arrange
        var pool = new ObjectPool<List<int>>(() => []);

        // Act
        var list = pool.Get();

        // Assert
        list.ShouldNotBeNull();
        pool.ActiveCount.ShouldBe(1);
        pool.AvailableCount.ShouldBe(0);
    }

    [TestCase]
    public void Get_AfterRelease_ReusesTheObject()
    {
        // Arrange
        var pool = new ObjectPool<List<int>>(() => []);
        var first = pool.Get();
        pool.Release(first);

        // Act
        var second = pool.Get();

        // Assert
        second.ShouldBeSameAs(first);
        pool.ActiveCount.ShouldBe(1);
        pool.AvailableCount.ShouldBe(0);
    }

    [TestCase]
    public void Release_WhenAlreadyReleased_ReturnsFalseAndKeepsOneCopy()
    {
        // Arrange
        var pool = new ObjectPool<List<int>>(() => []);
        var list = pool.Get();
        pool.Release(list);

        // Act
        var released = pool.Release(list);

        // Assert
        released.ShouldBeFalse();
        pool.AvailableCount.ShouldBe(1);
        pool.ActiveCount.ShouldBe(0);
    }

    [TestCase]
    public void GetAndRelease_WithCallbacks_RunThem()
    {
        // Arrange
        var pool = new ObjectPool<List<int>>(
            () => [],
            onGet: list => list.Add(1),
            onRelease: list => list.Clear()
        );

        // Act
        var list = pool.Get();
        var whileOut = list.Count;
        pool.Release(list);

        // Assert
        whileOut.ShouldBe(1);
        list.ShouldBeEmpty();
    }

    [TestCase]
    public void GetAndRelease_WithAPoolable_CallItsHooks()
    {
        // Arrange
        var pool = new ObjectPool<Probe>(() => new Probe());

        // Act
        var probe = pool.Get();
        pool.Release(probe);
        pool.Get();

        // Assert
        probe.Log.ShouldBe(["taken", "returned", "taken"]);
    }

    [TestCase]
    public void Release_BeyondMaxSize_DropsTheObject()
    {
        // Arrange
        var pool = new ObjectPool<List<int>>(() => [], maxSize: 1);
        var first = pool.Get();
        var second = pool.Get();

        // Act
        pool.Release(first);
        pool.Release(second);

        // Assert
        pool.AvailableCount.ShouldBe(1);
        pool.Get().ShouldBeSameAs(first);
    }

    [TestCase]
    public void Prewarm_CreatesIdleObjectsUpToMaxSize()
    {
        // Arrange
        var created = 0;
        var pool = new ObjectPool<List<int>>(
            () =>
            {
                created++;
                return [];
            },
            maxSize: 3
        );

        // Act
        pool.Prewarm(5);

        // Assert
        pool.AvailableCount.ShouldBe(3);
        created.ShouldBe(3);
    }

    [TestCase]
    public void Clear_DropsIdleObjects()
    {
        // Arrange
        var pool = new ObjectPool<List<int>>(() => []);
        pool.Prewarm(2);

        // Act
        pool.Clear();

        // Assert
        pool.AvailableCount.ShouldBe(0);
    }
}
