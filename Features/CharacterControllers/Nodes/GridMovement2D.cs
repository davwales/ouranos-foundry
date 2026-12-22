#nullable enable

using System.Collections.Generic;
using System.Linq;
using Godot;
using Ouranos.Foundry.Core.Utils;
using Ouranos.Foundry.Features.CharacterControllers.Types;

namespace Ouranos.Foundry.Features.CharacterControllers.Nodes;

/// <summary>
/// Moves from cell to cell of a grid, smoothly interpolated. A step only starts if the
/// body's own collision shape fits in the next cell, so tile maps and static bodies block
/// it without any setup.
/// </summary>
[GlobalClass]
[Icon("res://addons/ouranos_foundry/Assets/icons/foundry_node.svg")]
public partial class GridMovement2D : MovementProfile2D
{
    [Export]
    public Vector2 CellSize { get; private set; } = new(16f, 16f);

    /// <summary>
    /// World position of the top-left corner of cell (0, 0).
    /// </summary>
    [Export]
    public Vector2 Origin { get; private set; }

    /// <summary>
    /// Cells per second. A diagonal step takes as long as an orthogonal one.
    /// </summary>
    [Export]
    public float Speed { get; private set; } = 6f;

    [Export]
    public bool AllowDiagonal { get; private set; }

    /// <summary>
    /// The body arrived on a cell centre.
    /// </summary>
    [Signal]
    public delegate void CellReachedEventHandler(Vector2I cell);

    // The cells still to visit on the way to _routeTarget.
    private readonly Queue<Vector2I> _route = new();
    private Vector2I? _routeTarget;
    private AStarGrid2D? _pathfinder;
    private Vector2I _nextCell;
    private float _stepProgress;

    /// <summary>
    /// The cell the body stands on, or is stepping out of while <see cref="IsMoving"/>.
    /// </summary>
    public Vector2I CurrentCell { get; private set; }

    public bool IsMoving { get; private set; }

    public override float ExternalForceScale => 0f;

    public override void Enter(CharacterController2D body)
    {
        SnapToCell(body);
    }

    public override void Move(CharacterController2D body, MovementInput input, double delta)
    {
        SnapIfPlaced(body);

        // In steps, so that leftover distance carries into the next step of a chain.
        var budget = Speed * (float)delta;
        while (IsMoving || TryStartStep(body, input))
        {
            var advance = Mathf.Min(budget, 1f - _stepProgress);
            _stepProgress += advance;
            budget -= advance;

            if (_stepProgress < 1f - Mathf.Epsilon)
            {
                body.GlobalPosition = StepPosition();
                return;
            }

            CurrentCell = _nextCell;
            IsMoving = false;
            body.GlobalPosition = CellToWorld(CurrentCell);
            EmitSignal(SignalName.CellReached, CurrentCell);
            SnapIfPlaced(body);

            if (budget <= 0)
            {
                return;
            }
        }
    }

    public override bool HasArrived(CharacterController2D body, Vector2 target)
    {
        return !IsMoving && CurrentCell == WorldToCell(target);
    }

    /// <summary>
    /// Routes targets around obstacles with the game's own grid, whose cell coordinates
    /// must be this profile's. Null goes back to walking the straight line.
    /// </summary>
    public void SetPathfinder(AStarGrid2D? grid)
    {
        _pathfinder = grid;
        ClearRoute();
    }

    public Vector2I WorldToCell(Vector2 worldPosition)
    {
        return (Vector2I)((worldPosition - Origin) / CellSize).Floor();
    }

    /// <summary>
    /// The world position of the cell's centre.
    /// </summary>
    public Vector2 CellToWorld(Vector2I cell)
    {
        return Origin + (cell + new Vector2(0.5f, 0.5f)) * CellSize;
    }

    private void SnapToCell(CharacterController2D body)
    {
        body.Velocity = Vector2.Zero;
        CurrentCell = WorldToCell(body.GlobalPosition);
        body.GlobalPosition = CellToWorld(CurrentCell);
        IsMoving = false;
        ClearRoute();
    }

    // Something else moved the body since the last tick (a spawn, a door, a respawn), so its
    // cell is no longer CurrentCell. Within half a cell it still is, which leaves room for
    // rounding under a transformed parent.
    private void SnapIfPlaced(CharacterController2D body)
    {
        var halfCell = Mathf.Min(CellSize.X, CellSize.Y) / 2f;
        if (body.GlobalPosition.DistanceTo(StepPosition()) > halfCell)
        {
            SnapToCell(body);
        }
    }

    // Where this profile last put the body.
    private Vector2 StepPosition()
    {
        var from = CellToWorld(CurrentCell);
        return IsMoving ? from.Lerp(CellToWorld(_nextCell), _stepProgress) : from;
    }

    private bool TryStartStep(CharacterController2D body, MovementInput input)
    {
        var step = NextStep(input);
        if (step == Vector2I.Zero)
        {
            return false;
        }

        var next = CurrentCell + step;
        if (body.TestMove(body.GlobalTransform, CellToWorld(next) - body.GlobalPosition))
        {
            // Blocked: give up on this route until the target moves to another cell.
            _route.Clear();
            return false;
        }

        _nextCell = next;
        _stepProgress = 0f;
        IsMoving = true;
        return true;
    }

    private Vector2I NextStep(MovementInput input)
    {
        if (input.Direction != Vector2.Zero)
        {
            ClearRoute();
            return ToStep(input.Direction);
        }

        if (input.Target is not { } target)
        {
            ClearRoute();
            return Vector2I.Zero;
        }

        var targetCell = WorldToCell(target);
        if (targetCell != _routeTarget)
        {
            PlanRoute(targetCell);
        }

        while (_route.TryPeek(out var waypoint))
        {
            if (waypoint != CurrentCell)
            {
                return Orthogonalize((waypoint - CurrentCell).Sign());
            }

            _route.Dequeue();
        }

        return Vector2I.Zero;
    }

    private void PlanRoute(Vector2I targetCell)
    {
        ClearRoute();
        _routeTarget = targetCell;

        IEnumerable<Vector2I> cells = Bresenham.GetPoints(CurrentCell, targetCell);
        if (_pathfinder is not null)
        {
            var reachable =
                _pathfinder.IsInBoundsv(CurrentCell) && _pathfinder.IsInBoundsv(targetCell);
            cells = reachable ? _pathfinder.GetIdPath(CurrentCell, targetCell) : [];
        }

        foreach (var cell in cells.Skip(1))
        {
            _route.Enqueue(cell);
        }
    }

    private void ClearRoute()
    {
        _route.Clear();
        _routeTarget = null;
    }

    private Vector2I ToStep(Vector2 direction)
    {
        if (AllowDiagonal)
        {
            // Eight 45° sectors.
            return (Vector2I)direction.Normalized().Round();
        }

        return Mathf.Abs(direction.X) >= Mathf.Abs(direction.Y)
            ? new Vector2I(Mathf.Sign(direction.X), 0)
            : new Vector2I(0, Mathf.Sign(direction.Y));
    }

    // Without diagonals, a diagonal step is taken as a horizontal step and then a vertical one.
    private Vector2I Orthogonalize(Vector2I step)
    {
        return AllowDiagonal || step.X == 0 ? step : new Vector2I(step.X, 0);
    }
}
