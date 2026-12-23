using System.Collections.Generic;
using System.Threading.Tasks;
using GdUnit4;
using Godot;
using Ouranos.Foundry.Features.Combat.Nodes;
using Ouranos.Foundry.Features.Combat.Resources;
using Shouldly;

namespace Ouranos.Foundry.Tests.Features.Combat;

/// <summary>
/// The projectile and its targets are in the tree, so every flight is swept through the
/// real physics space. Each test steps the projectile by hand: one call is one frame.
/// </summary>
[TestSuite]
[RequireGodotRuntime]
public partial class Projectile2DTests
{
    private const double Frame = 1.0 / 60;

    private static Projectile2D CreateProjectile(
        float speed = 600f,
        float maxRange = 0f,
        int pierce = 1,
        Shape2D? shape = null
    )
    {
        var hitbox = new Hitbox2D();
        hitbox.AddChild(
            new CollisionShape2D { Shape = shape ?? new CircleShape2D { Radius = 4f } }
        );

        var projectile = new Projectile2D()
            .With(Projectile2D.PropertyName.Speed, speed)
            .With(Projectile2D.PropertyName.MaxRange, maxRange)
            .With(Projectile2D.PropertyName.Pierce, pierce)
            .With(Projectile2D.PropertyName.FreeOnStop, false);
        projectile.AddChild(hitbox);
        return projectile;
    }

    /// <summary>
    /// A hurtbox <paramref name="width"/> wide, inside its own parent like a character's.
    /// </summary>
    private static Hurtbox2D CreateTarget(float x, float width = 4f, string team = "")
    {
        var hurtbox = new Hurtbox2D().With(Hurtbox2D.PropertyName.Team, team);
        hurtbox.AddChild(CreateBox(width));

        var target = new Node2D { Position = new Vector2(x, 0f) };
        target.AddChild(hurtbox);
        return hurtbox;
    }

    private static StaticBody2D CreateWall(float x)
    {
        var wall = new StaticBody2D { Position = new Vector2(x, 0f) };
        wall.AddChild(CreateBox(4f));
        return wall;
    }

    /// <summary>
    /// A body 20 wide on the default layer, with a hurtbox below its collision shape.
    /// </summary>
    private static Hurtbox2D AddHurtboxTo(CollisionObject2D body, float x, float width)
    {
        var hurtbox = new Hurtbox2D();
        hurtbox.AddChild(CreateBox(width));
        body.AddChild(CreateBox(20f));
        body.AddChild(hurtbox);
        body.Position = Vector2.Right * x;
        return hurtbox;
    }

    private static CollisionShape2D CreateBox(float width)
    {
        return new CollisionShape2D
        {
            Shape = new RectangleShape2D { Size = new Vector2(width, 100f) },
        };
    }

    /// <summary>
    /// Puts the nodes in the tree (a hurtbox by way of its parent) and lets the physics
    /// space pick them up.
    /// </summary>
    private static async Task<Node2D> CreateWorld(params Node[] nodes)
    {
        var world = new Node2D();
        foreach (var node in nodes)
        {
            world.AddChild(node is Hurtbox2D ? node.GetParent() : node);
        }

        var tree = (SceneTree)Engine.GetMainLoop();
        tree.Root.AddChild(world);
        await tree.ToSignal(tree, SceneTree.SignalName.PhysicsFrame);
        await tree.ToSignal(tree, SceneTree.SignalName.PhysicsFrame);
        return world;
    }

    private static List<Hurtbox2D> RecordHits(Projectile2D projectile)
    {
        var hits = new List<Hurtbox2D>();
        projectile.Hit += hit => hits.Add((Hurtbox2D)hit.Hurtbox!);
        return hits;
    }

    // ---- Launch ----

    [TestCase]
    public async Task Ready_BeforeLaunch_HitsNothing()
    {
        // Arrange / Act
        var projectile = CreateProjectile();
        var world = await CreateWorld(projectile);

        // Assert
        projectile.IsFlying.ShouldBeFalse();
        projectile.IsPhysicsProcessing().ShouldBeFalse();
        projectile.Hitbox.ShouldNotBeNull();
        projectile.Hitbox.IsActive.ShouldBeFalse();

        world.Free();
    }

    [TestCase]
    public async Task Launch_SetsUpTheFlightAndTheHitbox()
    {
        // Arrange
        var projectile = CreateProjectile(speed: 200f);
        var shooter = new Node2D();
        var world = await CreateWorld(projectile, shooter);

        // Act
        projectile.Launch(new Vector2(10f, 20f), Vector2.Down * 5f, shooter, "player");

        // Assert
        projectile.IsFlying.ShouldBeTrue();
        projectile.GlobalPosition.ShouldBe(new Vector2(10f, 20f));
        projectile.Velocity.ShouldBe(Vector2.Down * 200f);
        projectile.GlobalRotation.ShouldBe(Mathf.Pi / 2f, 0.001f);
        projectile.Hitbox.ShouldNotBeNull();
        projectile.Hitbox.IsActive.ShouldBeTrue();
        projectile.Hitbox.Source.ShouldBe(shooter);
        projectile.Hitbox.Team.ShouldBe((StringName)"player");

        world.Free();
    }

    // ---- Sweeping ----

    [TestCase]
    public async Task PhysicsProcess_WhenFasterThanTheTargetIsWide_StillHitsIt()
    {
        // Arrange: 1000 units a frame, past a target 4 wide.
        var projectile = CreateProjectile(speed: 60_000f);
        var target = CreateTarget(x: 300f);
        var world = await CreateWorld(projectile, target);
        var hits = RecordHits(projectile);
        HitData? received = null;
        target.HitReceived += hit => received = hit;

        // Act
        projectile.Launch(Vector2.Zero, Vector2.Right);
        projectile._PhysicsProcess(Frame);

        // Assert
        hits.ShouldBe([target]);
        received.ShouldNotBeNull();
        received.Hitbox.ShouldBe(projectile.Hitbox);
        projectile.IsFlying.ShouldBeFalse();
        projectile.GlobalPosition.X.ShouldBeInRange(290f, 300f);

        world.Free();
    }

    [TestCase]
    public async Task PhysicsProcess_WhenNothingIsInTheWay_MovesByItsSpeed()
    {
        // Arrange
        var projectile = CreateProjectile(speed: 600f);
        var world = await CreateWorld(projectile);

        // Act
        projectile.Launch(Vector2.Zero, Vector2.Right);
        projectile._PhysicsProcess(0.5);

        // Assert
        projectile.GlobalPosition.X.ShouldBe(300f, 0.01f);
        projectile.IsFlying.ShouldBeTrue();

        world.Free();
    }

    // ---- Pierce ----

    [TestCase]
    public async Task PhysicsProcess_WhenPierceIsTwo_HitsTwoTargetsInOrderAndStops()
    {
        // Arrange
        var projectile = CreateProjectile(speed: 60_000f, pierce: 2);
        var near = CreateTarget(x: 100f);
        var middle = CreateTarget(x: 200f);
        var far = CreateTarget(x: 300f);
        var world = await CreateWorld(projectile, far, near, middle);
        var hits = RecordHits(projectile);

        // Act
        projectile.Launch(Vector2.Zero, Vector2.Right);
        projectile._PhysicsProcess(Frame);

        // Assert
        hits.ShouldBe([near, middle]);
        projectile.IsFlying.ShouldBeFalse();
        projectile.GlobalPosition.X.ShouldBeInRange(190f, 200f);

        world.Free();
    }

    [TestCase]
    public async Task PhysicsProcess_WhenPierceIsNotUsedUp_KeepsFlying()
    {
        // Arrange
        var projectile = CreateProjectile(speed: 60_000f, pierce: 2);
        var target = CreateTarget(x: 100f);
        var world = await CreateWorld(projectile, target);
        var hits = RecordHits(projectile);

        // Act
        projectile.Launch(Vector2.Zero, Vector2.Right);
        projectile._PhysicsProcess(Frame);

        // Assert
        hits.ShouldBe([target]);
        projectile.IsFlying.ShouldBeTrue();
        projectile.GlobalPosition.X.ShouldBe(1000f, 0.01f);

        world.Free();
    }

    // ---- Teams and source ----

    [TestCase]
    public async Task PhysicsProcess_WhenTheTargetIsOnItsTeam_FliesThrough()
    {
        // Arrange
        var projectile = CreateProjectile(speed: 60_000f);
        var ally = CreateTarget(x: 100f, team: "player");
        var enemy = CreateTarget(x: 200f, team: "enemy");
        var world = await CreateWorld(projectile, ally, enemy);
        var hits = RecordHits(projectile);

        // Act
        projectile.Launch(Vector2.Zero, Vector2.Right, null, "player");
        projectile._PhysicsProcess(Frame);

        // Assert
        hits.ShouldBe([enemy]);

        world.Free();
    }

    [TestCase]
    public async Task PhysicsProcess_WhenLaunchedFromInsideItsSource_IgnoresTheSource()
    {
        // Arrange: the shooter is a body with a hurtbox, and the projectile starts inside it.
        var shooter = CreateWall(x: 0f);
        var shooterHurtbox = new Hurtbox2D();
        shooterHurtbox.AddChild(CreateBox(4f));
        shooter.AddChild(shooterHurtbox);
        var projectile = CreateProjectile(speed: 600f);
        var world = await CreateWorld(projectile, shooter);
        var hits = RecordHits(projectile);

        // Act
        projectile.Launch(Vector2.Zero, Vector2.Right, shooter);
        projectile._PhysicsProcess(0.5);

        // Assert
        hits.ShouldBeEmpty();
        projectile.IsFlying.ShouldBeTrue();
        projectile.GlobalPosition.X.ShouldBe(300f, 0.01f);

        world.Free();
    }

    // ---- Walls ----

    [TestCase]
    public async Task PhysicsProcess_WhenAWallIsInTheWay_StopsThereAndSparesWhatIsBehind()
    {
        // Arrange
        var projectile = CreateProjectile(speed: 60_000f);
        var wall = CreateWall(x: 200f);
        var target = CreateTarget(x: 300f);
        var world = await CreateWorld(projectile, wall, target);
        var hits = RecordHits(projectile);
        Node? blockedBy = null;
        projectile.Blocked += collider => blockedBy = collider;

        // Act
        projectile.Launch(Vector2.Zero, Vector2.Right);
        projectile._PhysicsProcess(Frame);

        // Assert
        blockedBy.ShouldBe(wall);
        hits.ShouldBeEmpty();
        projectile.IsFlying.ShouldBeFalse();
        projectile.Hitbox.ShouldNotBeNull();
        projectile.Hitbox.IsActive.ShouldBeFalse();
        projectile.GlobalPosition.X.ShouldBeInRange(190f, 200f);

        world.Free();
    }

    [TestCase]
    public async Task PhysicsProcess_WhenTheWallIsNotOnTheWorldMask_FliesThrough()
    {
        // Arrange
        var projectile = CreateProjectile(speed: 60_000f)
            .With(Projectile2D.PropertyName.WorldMask, 2);
        var wall = CreateWall(x: 200f);
        var world = await CreateWorld(projectile, wall);

        // Act
        projectile.Launch(Vector2.Zero, Vector2.Right);
        projectile._PhysicsProcess(Frame);

        // Assert
        projectile.IsFlying.ShouldBeTrue();
        projectile.GlobalPosition.X.ShouldBe(1000f, 0.01f);

        world.Free();
    }

    [TestCase]
    public async Task PhysicsProcess_WhenAStepEndsFlushAgainstAWall_StopsThere()
    {
        // Arrange: 4 units a frame with a nose 8 ahead, so the tenth step ends exactly on
        // the wall's face at 48.
        var projectile = CreateProjectile(
            speed: 240f,
            shape: new RectangleShape2D { Size = new Vector2(16f, 6f) }
        );
        var wall = CreateWall(x: 50f);
        var target = CreateTarget(x: 80f);
        var world = await CreateWorld(projectile, wall, target);
        var hits = RecordHits(projectile);
        Node? blockedBy = null;
        projectile.Blocked += collider => blockedBy = collider;

        // Act
        projectile.Launch(Vector2.Zero, Vector2.Right);
        for (var frame = 0; frame < 30 && projectile.IsFlying; frame++)
        {
            projectile._PhysicsProcess(Frame);
        }

        // Assert
        blockedBy.ShouldBe(wall);
        hits.ShouldBeEmpty();
        projectile.GlobalPosition.X.ShouldBeInRange(36f, 44f);

        world.Free();
    }

    [TestCase]
    public async Task PhysicsProcess_WhenLaunchedInsideAWall_IsBlockedWhereItIs()
    {
        // Arrange: the muzzle of a shooter standing against the wall is inside it.
        var projectile = CreateProjectile(speed: 600f);
        var wall = CreateWall(x: 0f);
        var target = CreateTarget(x: 50f);
        var world = await CreateWorld(projectile, wall, target);
        var hits = RecordHits(projectile);
        Node? blockedBy = null;
        projectile.Blocked += collider => blockedBy = collider;

        // Act
        projectile.Launch(Vector2.Zero, Vector2.Right);
        projectile._PhysicsProcess(0.5);

        // Assert
        blockedBy.ShouldBe(wall);
        hits.ShouldBeEmpty();
        projectile.IsFlying.ShouldBeFalse();
        projectile.GlobalPosition.ShouldBe(Vector2.Zero);

        world.Free();
    }

    // ---- Bodies with a hurtbox ----

    [TestCase]
    public async Task PhysicsProcess_WhenABodyIsAsLargeAsItsHurtbox_HitsTheHurtboxFirst()
    {
        // Arrange
        var projectile = CreateProjectile(speed: 60_000f);
        var crate = AddHurtboxTo(new StaticBody2D(), x: 200f, width: 20f);
        var world = await CreateWorld(projectile, crate);
        var hits = RecordHits(projectile);
        var blocked = 0;
        projectile.Blocked += _ => blocked++;

        // Act
        projectile.Launch(Vector2.Zero, Vector2.Right);
        projectile._PhysicsProcess(Frame);

        // Assert
        hits.ShouldBe([crate]);
        blocked.ShouldBe(0);

        world.Free();
    }

    [TestCase]
    public async Task PhysicsProcess_WhenABodyIsLeftAfterItsHurtboxWasHit_IsBlockedByIt()
    {
        // Arrange
        var projectile = CreateProjectile(speed: 60_000f, pierce: 2);
        var crate = AddHurtboxTo(new StaticBody2D(), x: 200f, width: 20f);
        var world = await CreateWorld(projectile, crate);
        var hits = RecordHits(projectile);
        Node? blockedBy = null;
        projectile.Blocked += collider => blockedBy = collider;

        // Act
        projectile.Launch(Vector2.Zero, Vector2.Right);
        projectile._PhysicsProcess(Frame);

        // Assert
        hits.ShouldBe([crate]);
        blockedBy.ShouldBe(crate.GetParent());

        world.Free();
    }

    [TestCase]
    public async Task PhysicsProcess_WhenACharacterIsLargerThanItsHurtbox_ReachesTheHurtbox()
    {
        // Arrange
        var projectile = CreateProjectile(speed: 60_000f);
        var enemy = AddHurtboxTo(new CharacterBody2D(), x: 200f, width: 4f);
        var world = await CreateWorld(projectile, enemy);
        var hits = RecordHits(projectile);

        // Act
        projectile.Launch(Vector2.Zero, Vector2.Right);
        projectile._PhysicsProcess(Frame);

        // Assert
        hits.ShouldBe([enemy]);

        world.Free();
    }

    [TestCase]
    public async Task PhysicsProcess_WhenACharactersHurtboxIsOutOfReach_IsBlockedByItsBody()
    {
        // Arrange
        var projectile = CreateProjectile(speed: 60_000f);
        var bystander = AddHurtboxTo(new CharacterBody2D(), x: 200f, width: 4f);
        bystander.CollisionLayer = 2;
        var world = await CreateWorld(projectile, bystander);
        Node? blockedBy = null;
        projectile.Blocked += collider => blockedBy = collider;

        // Act
        projectile.Launch(Vector2.Zero, Vector2.Right);
        projectile._PhysicsProcess(Frame);

        // Assert
        blockedBy.ShouldBe(bystander.GetParent());

        world.Free();
    }

    // ---- Range, lifetime and gravity ----

    [TestCase]
    public async Task PhysicsProcess_AtMaxRange_ExpiresThere()
    {
        // Arrange
        var projectile = CreateProjectile(speed: 600f, maxRange: 250f);
        var beyond = CreateTarget(x: 300f);
        var world = await CreateWorld(projectile, beyond);
        var hits = RecordHits(projectile);
        var expired = 0;
        projectile.Expired += () => expired++;

        // Act
        projectile.Launch(Vector2.Zero, Vector2.Right);
        projectile._PhysicsProcess(0.25);
        var flyingBefore = projectile.IsFlying;
        projectile._PhysicsProcess(0.25);

        // Assert
        flyingBefore.ShouldBeTrue();
        expired.ShouldBe(1);
        hits.ShouldBeEmpty();
        projectile.IsFlying.ShouldBeFalse();
        projectile.IsPhysicsProcessing().ShouldBeFalse();
        projectile.GlobalPosition.X.ShouldBe(250f, 0.01f);

        world.Free();
    }

    [TestCase]
    public async Task PhysicsProcess_AfterLifetime_Expires()
    {
        // Arrange
        var projectile = CreateProjectile().With(Projectile2D.PropertyName.Lifetime, 0.5);
        var world = await CreateWorld(projectile);
        var expired = 0;
        projectile.Expired += () => expired++;

        // Act
        projectile.Launch(Vector2.Zero, Vector2.Right);
        projectile._PhysicsProcess(0.25);
        var flyingBefore = projectile.IsFlying;
        projectile._PhysicsProcess(0.25);

        // Assert
        flyingBefore.ShouldBeTrue();
        expired.ShouldBe(1);
        projectile.IsFlying.ShouldBeFalse();

        world.Free();
    }

    [TestCase]
    public async Task PhysicsProcess_WithGravity_BendsThePath()
    {
        // Arrange
        var projectile = CreateProjectile(speed: 100f)
            .With(Projectile2D.PropertyName.Gravity, new Vector2(0f, 100f));
        var world = await CreateWorld(projectile);

        // Act
        projectile.Launch(Vector2.Zero, Vector2.Right);
        projectile._PhysicsProcess(1);

        // Assert
        projectile.Velocity.ShouldBe(new Vector2(100f, 100f));
        projectile.GlobalPosition.X.ShouldBe(100f, 0.01f);
        projectile.GlobalPosition.Y.ShouldBe(100f, 0.01f);
        projectile.GlobalRotation.ShouldBe(Mathf.Pi / 4f, 0.001f);

        world.Free();
    }

    // ---- Reuse and despawn ----

    [TestCase]
    public async Task Launch_AfterAFlightEnded_HitsTheSameTargetAgain()
    {
        // Arrange
        var projectile = CreateProjectile(speed: 60_000f, maxRange: 400f);
        var target = CreateTarget(x: 300f);
        var world = await CreateWorld(projectile, target);
        var hits = RecordHits(projectile);
        projectile.Launch(Vector2.Zero, Vector2.Right);
        projectile._PhysicsProcess(Frame);

        // Act
        projectile.Launch(Vector2.Zero, Vector2.Right);
        var flying = projectile.IsFlying;
        projectile._PhysicsProcess(Frame);

        // Assert
        flying.ShouldBeTrue();
        hits.ShouldBe([target, target]);

        world.Free();
    }

    [TestCase]
    public async Task Stop_WhenFreeOnStopIsSet_FreesTheProjectile()
    {
        // Arrange
        var projectile = CreateProjectile(speed: 600f, maxRange: 100f)
            .With(Projectile2D.PropertyName.FreeOnStop, true);
        var world = await CreateWorld(projectile);

        // Act
        projectile.Launch(Vector2.Zero, Vector2.Right);
        projectile._PhysicsProcess(1);

        // Assert
        projectile.IsQueuedForDeletion().ShouldBeTrue();

        world.Free();
    }
}
