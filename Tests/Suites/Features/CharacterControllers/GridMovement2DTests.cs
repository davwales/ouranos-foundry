using System;
using System.Collections.Generic;
using System.Linq;
using System.Threading.Tasks;
using GdUnit4;
using Godot;
using Ouranos.Foundry.Features.CharacterControllers.Nodes;
using Shouldly;

namespace Ouranos.Foundry.Tests.Features.CharacterControllers;

/// <summary>
/// 16 px cells and a 10 px body. At the default 6 cells per second a step takes 10 ticks.
/// </summary>
[TestSuite]
[RequireGodotRuntime]
public class GridMovement2DTests
{
    private const int TicksPerStep = 10;

    private static (CharacterController2D body, GridMovement2D grid, List<Vector2I> reached) Create(
        PhysicsTestWorld world,
        bool allowDiagonal = false,
        float speed = 6f,
        Vector2 start = default
    )
    {
        var grid = new GridMovement2D()
            .With(GridMovement2D.PropertyName.AllowDiagonal, allowDiagonal)
            .With(GridMovement2D.PropertyName.Speed, speed);
        var reached = new List<Vector2I>();
        grid.CellReached += reached.Add;
        return (world.AddControllerAt(start, grid), grid, reached);
    }

    // A wall filling one cell.
    private static void BlockCell(PhysicsTestWorld world, GridMovement2D grid, Vector2I cell)
    {
        world.AddWall(grid.CellToWorld(cell), grid.CellSize);
    }

    private static bool AreOrthogonalNeighbours(Vector2I a, Vector2I b)
    {
        return Math.Abs(a.X - b.X) + Math.Abs(a.Y - b.Y) == 1;
    }

    // ---- Cells ----

    [TestCase]
    public void Enter_SnapsTheBodyToTheCentreOfItsCell()
    {
        // Arrange
        var world = new PhysicsTestWorld();

        // Act
        var (body, grid, reached) = Create(world, start: new Vector2(20f, -3f));

        // Assert
        grid.CurrentCell.ShouldBe(new Vector2I(1, -1));
        body.Position.ShouldBe(new Vector2(24f, -8f));
        grid.IsMoving.ShouldBeFalse();
        reached.ShouldBeEmpty();

        world.Free();
    }

    [TestCase]
    public void WorldToCellAndCellToWorld_UseCellSizeAndOrigin()
    {
        // Arrange
        var grid = new GridMovement2D()
            .With(GridMovement2D.PropertyName.CellSize, new Vector2(32f, 16f))
            .With(GridMovement2D.PropertyName.Origin, new Vector2(100f, 50f));

        // Act & Assert
        grid.WorldToCell(new Vector2(100f, 50f)).ShouldBe(new Vector2I(0, 0));
        grid.WorldToCell(new Vector2(163.9f, 81.9f)).ShouldBe(new Vector2I(1, 1));
        grid.WorldToCell(new Vector2(99f, 49f)).ShouldBe(new Vector2I(-1, -1));
        grid.CellToWorld(new Vector2I(2, 1)).ShouldBe(new Vector2(180f, 74f));
        grid.WorldToCell(grid.CellToWorld(new Vector2I(-3, 7))).ShouldBe(new Vector2I(-3, 7));

        grid.Free();
    }

    // ---- Steps ----

    [TestCase]
    public async Task Move_WithADirection_StepsSmoothlyToTheNextCell()
    {
        // Arrange
        var world = new PhysicsTestWorld();
        var (body, grid, reached) = Create(world);
        await PhysicsTestWorld.EnterPhysicsFrame();

        // Act
        body.SetMoveDirection(Vector2.Right);
        PhysicsTestWorld.Tick(body, TicksPerStep / 2);
        var halfway = (body.Position, grid.IsMoving, grid.CurrentCell, Reached: reached.Count);
        PhysicsTestWorld.Tick(body, TicksPerStep / 2);

        // Assert
        halfway.Position.X.ShouldBe(16f, 0.01f);
        halfway.IsMoving.ShouldBeTrue();
        halfway.CurrentCell.ShouldBe(Vector2I.Zero);
        halfway.Reached.ShouldBe(0);
        body.Position.X.ShouldBe(24f, 0.01f);
        grid.CurrentCell.ShouldBe(new Vector2I(1, 0));
        reached.ShouldBe([new Vector2I(1, 0)]);
        body.ActualVelocity.X.ShouldBe(96f, 0.1f);

        world.Free();
    }

    [TestCase]
    public async Task Move_WhenInputStopsMidStep_FinishesTheStep()
    {
        // Arrange
        var world = new PhysicsTestWorld();
        var (body, grid, _) = Create(world);
        await PhysicsTestWorld.EnterPhysicsFrame();
        body.SetMoveDirection(Vector2.Down);
        PhysicsTestWorld.Tick(body, 3);

        // Act
        body.Stop();
        PhysicsTestWorld.Tick(body, 30);

        // Assert
        body.Position.ShouldBe(new Vector2(8f, 24f));
        grid.IsMoving.ShouldBeFalse();

        world.Free();
    }

    [TestCase]
    public async Task Move_WhileInputIsHeld_ChainsStepsWithoutLosingDistance()
    {
        // Arrange: 7 cells per second doesn't divide into whole ticks per step.
        var world = new PhysicsTestWorld();
        var (body, _, reached) = Create(world, speed: 7f);
        await PhysicsTestWorld.EnterPhysicsFrame();

        // Act
        body.SetMoveDirection(Vector2.Right);
        PhysicsTestWorld.Tick(body, 30);

        // Assert: half a second covers three and a half cells.
        body.Position.X.ShouldBe(8f + 3.5f * 16f, 0.01f);
        reached.ShouldBe([new Vector2I(1, 0), new Vector2I(2, 0), new Vector2I(3, 0)]);

        world.Free();
    }

    [TestCase]
    public async Task Move_WithADiagonalDirection_StepsAlongTheDominantAxis()
    {
        // Arrange
        var world = new PhysicsTestWorld();
        var (body, grid, _) = Create(world);
        await PhysicsTestWorld.EnterPhysicsFrame();

        // Act
        body.SetMoveDirection(new Vector2(0.5f, -1f));
        PhysicsTestWorld.Tick(body, TicksPerStep);

        // Assert
        grid.CurrentCell.ShouldBe(new Vector2I(0, -1));

        world.Free();
    }

    [TestCase]
    public async Task Move_WithAllowDiagonal_StepsDiagonally()
    {
        // Arrange
        var world = new PhysicsTestWorld();
        var (body, grid, _) = Create(world, allowDiagonal: true);
        await PhysicsTestWorld.EnterPhysicsFrame();

        // Act
        body.SetMoveDirection(new Vector2(1f, 1f));
        PhysicsTestWorld.Tick(body, TicksPerStep);

        // Assert
        grid.CurrentCell.ShouldBe(new Vector2I(1, 1));
        body.Position.X.ShouldBe(24f, 0.01f);
        body.Position.Y.ShouldBe(24f, 0.01f);

        world.Free();
    }

    [TestCase]
    public async Task Move_IntoABlockedCell_DoesNotStartTheStep()
    {
        // Arrange
        var world = new PhysicsTestWorld();
        var (body, grid, reached) = Create(world);
        BlockCell(world, grid, new Vector2I(1, 0));
        await PhysicsTestWorld.EnterPhysicsFrame();

        // Act
        body.SetMoveDirection(Vector2.Right);
        PhysicsTestWorld.Tick(body, TicksPerStep);
        var afterPushing = (body.Position, grid.IsMoving);
        body.SetMoveDirection(Vector2.Down);
        PhysicsTestWorld.Tick(body, TicksPerStep);

        // Assert: blocked to the right, but free to walk down past the wall.
        afterPushing.Position.ShouldBe(new Vector2(8f, 8f));
        afterPushing.IsMoving.ShouldBeFalse();
        reached.ShouldBe([new Vector2I(0, 1)]);

        world.Free();
    }

    // ---- Targets ----

    [TestCase]
    public async Task MoveTo_WithoutAPathfinder_WalksTheStraightLineInOrthogonalSteps()
    {
        // Arrange
        var world = new PhysicsTestWorld();
        var (body, grid, reached) = Create(world);
        var arrived = 0;
        body.TargetReached += () => arrived++;
        await PhysicsTestWorld.EnterPhysicsFrame();

        // Act: anywhere inside cell (3, 2) counts.
        body.MoveTo(grid.CellToWorld(new Vector2I(3, 2)) + new Vector2(5f, -6f));
        PhysicsTestWorld.Tick(body, 8 * TicksPerStep);

        // Assert
        grid.CurrentCell.ShouldBe(new Vector2I(3, 2));
        body.Position.ShouldBe(grid.CellToWorld(new Vector2I(3, 2)));
        reached.Count.ShouldBe(5);
        reached
            .Prepend(Vector2I.Zero)
            .Zip(reached, AreOrthogonalNeighbours)
            .ShouldAllBe(orthogonal => orthogonal);
        arrived.ShouldBe(1);
        body.MoveTarget.ShouldBeNull();

        world.Free();
    }

    [TestCase]
    public async Task MoveTo_WithAllowDiagonal_TakesTheDiagonalStepsOfTheLine()
    {
        // Arrange
        var world = new PhysicsTestWorld();
        var (body, grid, reached) = Create(world, allowDiagonal: true);
        await PhysicsTestWorld.EnterPhysicsFrame();

        // Act
        body.MoveTo(grid.CellToWorld(new Vector2I(3, 2)));
        PhysicsTestWorld.Tick(body, 8 * TicksPerStep);

        // Assert
        grid.CurrentCell.ShouldBe(new Vector2I(3, 2));
        reached.Count.ShouldBe(3);

        world.Free();
    }

    [TestCase]
    public async Task MoveTo_WithoutAPathfinder_StopsAtTheFirstBlockedStep()
    {
        // Arrange
        var world = new PhysicsTestWorld();
        var (body, grid, reached) = Create(world);
        BlockCell(world, grid, new Vector2I(2, 0));
        var arrived = 0;
        body.TargetReached += () => arrived++;
        await PhysicsTestWorld.EnterPhysicsFrame();

        // Act
        body.MoveTo(grid.CellToWorld(new Vector2I(4, 0)));
        PhysicsTestWorld.Tick(body, 8 * TicksPerStep);

        // Assert
        reached.ShouldBe([new Vector2I(1, 0)]);
        grid.IsMoving.ShouldBeFalse();
        arrived.ShouldBe(0);
        body.MoveTarget.ShouldNotBeNull();

        world.Free();
    }

    [TestCase]
    public async Task MoveTo_AfterBeingBlocked_PlansAgainWhenTheTargetCellChanges()
    {
        // Arrange
        var world = new PhysicsTestWorld();
        var (body, grid, _) = Create(world);
        BlockCell(world, grid, new Vector2I(1, 0));
        await PhysicsTestWorld.EnterPhysicsFrame();
        body.MoveTo(grid.CellToWorld(new Vector2I(3, 0)));
        PhysicsTestWorld.Tick(body, TicksPerStep);

        // Act
        body.MoveTo(grid.CellToWorld(new Vector2I(0, 2)));
        PhysicsTestWorld.Tick(body, 3 * TicksPerStep);

        // Assert
        grid.CurrentCell.ShouldBe(new Vector2I(0, 2));

        world.Free();
    }

    [TestCase]
    public async Task MoveTo_WithAPathfinder_FollowsItsPathAroundObstacles()
    {
        // Arrange: a wall across x = 2 with its only gap at the bottom row.
        var world = new PhysicsTestWorld();
        var (body, grid, reached) = Create(world);
        var pathfinder = new AStarGrid2D
        {
            Region = new Rect2I(0, 0, 5, 4),
            DiagonalMode = AStarGrid2D.DiagonalModeEnum.Never,
        };
        pathfinder.Update();
        for (var y = 0; y < 3; y++)
        {
            pathfinder.SetPointSolid(new Vector2I(2, y));
            BlockCell(world, grid, new Vector2I(2, y));
        }

        grid.SetPathfinder(pathfinder);
        var arrived = 0;
        body.TargetReached += () => arrived++;
        await PhysicsTestWorld.EnterPhysicsFrame();

        // Act
        body.MoveTo(grid.CellToWorld(new Vector2I(4, 0)));
        PhysicsTestWorld.Tick(body, 12 * TicksPerStep);

        // Assert: down to the gap, through it and back up.
        grid.CurrentCell.ShouldBe(new Vector2I(4, 0));
        reached.Count.ShouldBe(10);
        reached.ShouldContain(new Vector2I(2, 3));
        arrived.ShouldBe(1);

        world.Free();
    }

    [TestCase]
    public async Task MoveTo_WithAPathfinderAndDiagonalPath_StillOnlyStepsOrthogonally()
    {
        // Arrange: the pathfinder's default allows diagonals; the profile doesn't.
        var world = new PhysicsTestWorld();
        var (body, grid, reached) = Create(world);
        var pathfinder = new AStarGrid2D { Region = new Rect2I(0, 0, 4, 4) };
        pathfinder.Update();
        grid.SetPathfinder(pathfinder);
        await PhysicsTestWorld.EnterPhysicsFrame();

        // Act
        body.MoveTo(grid.CellToWorld(new Vector2I(2, 2)));
        PhysicsTestWorld.Tick(body, 6 * TicksPerStep);

        // Assert
        grid.CurrentCell.ShouldBe(new Vector2I(2, 2));
        reached.Count.ShouldBe(4);

        world.Free();
    }

    [TestCase]
    public async Task MoveTo_OutsideThePathfindersRegion_StaysPut()
    {
        // Arrange
        var world = new PhysicsTestWorld();
        var (body, grid, reached) = Create(world);
        var pathfinder = new AStarGrid2D { Region = new Rect2I(0, 0, 3, 3) };
        pathfinder.Update();
        grid.SetPathfinder(pathfinder);
        await PhysicsTestWorld.EnterPhysicsFrame();

        // Act
        body.MoveTo(grid.CellToWorld(new Vector2I(9, 0)));
        PhysicsTestWorld.Tick(body, 3 * TicksPerStep);

        // Assert
        reached.ShouldBeEmpty();
        grid.CurrentCell.ShouldBe(Vector2I.Zero);

        world.Free();
    }

    [TestCase]
    public async Task SetPathfinder_WithNull_GoesBackToTheStraightLine()
    {
        // Arrange
        var world = new PhysicsTestWorld();
        var (body, grid, _) = Create(world);
        var pathfinder = new AStarGrid2D { Region = new Rect2I(0, 0, 1, 1) };
        pathfinder.Update();
        grid.SetPathfinder(pathfinder);
        await PhysicsTestWorld.EnterPhysicsFrame();

        // Act
        grid.SetPathfinder(null);
        body.MoveTo(grid.CellToWorld(new Vector2I(2, 0)));
        PhysicsTestWorld.Tick(body, 3 * TicksPerStep);

        // Assert
        grid.CurrentCell.ShouldBe(new Vector2I(2, 0));

        world.Free();
    }

    // ---- Forces ----

    [TestCase]
    public async Task ApplyExternalForce_IsIgnored()
    {
        // Arrange
        var world = new PhysicsTestWorld();
        var (body, _, _) = Create(world);
        await PhysicsTestWorld.EnterPhysicsFrame();

        // Act
        body.ApplyExternalForce(new Vector2(900f, 0f));
        PhysicsTestWorld.Tick(body, 10);

        // Assert
        body.ExternalVelocity.ShouldBe(Vector2.Zero);
        body.Position.ShouldBe(new Vector2(8f, 8f));

        world.Free();
    }

    // ---- Positioned from code ----

    [TestCase]
    public async Task Move_AfterTheBodyWasPlacedElsewhere_WalksOnFromThere()
    {
        // Arrange: a wall between the old place and the new one.
        var world = new PhysicsTestWorld();
        var (body, grid, reached) = Create(world);
        BlockCell(world, grid, new Vector2I(5, 0));
        await PhysicsTestWorld.EnterPhysicsFrame();

        // Act
        body.GlobalPosition = new Vector2(165f, 5f);
        body.SetMoveDirection(Vector2.Right);
        PhysicsTestWorld.Tick(body);
        var firstTick = body.Position;
        PhysicsTestWorld.Tick(body, TicksPerStep - 1);

        // Assert
        firstTick.X.ShouldBe(168f + 1.6f, 0.01f);
        firstTick.Y.ShouldBe(8f, 0.01f);
        grid.CurrentCell.ShouldBe(new Vector2I(11, 0));
        reached.ShouldBe([new Vector2I(11, 0)]);

        world.Free();
    }

    [TestCase]
    public async Task Move_WhenPlacedElsewhereMidStep_DropsTheStep()
    {
        // Arrange
        var world = new PhysicsTestWorld();
        var (body, grid, reached) = Create(world);
        await PhysicsTestWorld.EnterPhysicsFrame();
        body.SetMoveDirection(Vector2.Right);
        PhysicsTestWorld.Tick(body, TicksPerStep / 2);

        // Act
        body.Stop();
        body.GlobalPosition = grid.CellToWorld(new Vector2I(20, 3));
        PhysicsTestWorld.Tick(body, TicksPerStep);

        // Assert
        body.Position.ShouldBe(grid.CellToWorld(new Vector2I(20, 3)));
        grid.IsMoving.ShouldBeFalse();
        reached.ShouldBeEmpty();

        world.Free();
    }

    [TestCase]
    public async Task MoveTo_WhenPlacedElsewhereOnTheWay_StillReachesTheTarget()
    {
        // Arrange
        var world = new PhysicsTestWorld();
        var (body, grid, _) = Create(world);
        var target = new Vector2I(4, 2);
        await PhysicsTestWorld.EnterPhysicsFrame();
        body.MoveTo(grid.CellToWorld(target));
        PhysicsTestWorld.Tick(body, TicksPerStep);

        // Act
        body.GlobalPosition = grid.CellToWorld(new Vector2I(8, 2));
        PhysicsTestWorld.Tick(body, 5 * TicksPerStep);

        // Assert
        grid.CurrentCell.ShouldBe(target);
        body.Position.ShouldBe(grid.CellToWorld(target));

        world.Free();
    }

    [TestCase]
    public async Task CellReached_WhenTheHandlerWarpsTheBody_WalksOnFromTheExit()
    {
        // Arrange: cell (1, 0) is a door to (30, 0). Faster than a cell per tick, so the
        // step after the warp starts in the same tick.
        var world = new PhysicsTestWorld();
        var (body, grid, reached) = Create(world, speed: 90f);
        grid.CellReached += cell =>
        {
            if (cell == new Vector2I(1, 0))
            {
                body.GlobalPosition = grid.CellToWorld(new Vector2I(30, 0));
            }
        };
        await PhysicsTestWorld.EnterPhysicsFrame();

        // Act
        body.SetMoveDirection(Vector2.Right);
        PhysicsTestWorld.Tick(body, 2);

        // Assert
        reached.ShouldBe([new Vector2I(1, 0), new Vector2I(31, 0), new Vector2I(32, 0)]);

        world.Free();
    }

    [TestCase]
    public async Task Move_UnderATransformedParent_FinishesItsSteps()
    {
        // Arrange: global positions no longer survive a round trip through the parent exactly.
        var world = new PhysicsTestWorld();
        var parent = world.Add(
            new Node2D
            {
                Position = new Vector2(1234.567f, -89.01f),
                Rotation = 0.3f,
                Scale = new Vector2(1.7f, 1.7f),
            }
        );
        var grid = new GridMovement2D();
        var body = PhysicsTestWorld.CreateController(grid);
        parent.AddChild(body);
        body.SetPhysicsProcess(false);
        var start = grid.CurrentCell;
        await PhysicsTestWorld.EnterPhysicsFrame();

        // Act
        body.SetMoveDirection(Vector2.Right);
        PhysicsTestWorld.Tick(body, 3 * TicksPerStep);

        // Assert
        grid.CurrentCell.ShouldBe(start + new Vector2I(3, 0));

        world.Free();
    }
}
