using System.Collections.Generic;
using System.Threading.Tasks;
using GdUnit4;
using Godot;
using Ouranos.Foundry.Core.Resources;
using Ouranos.Foundry.Features.Combat.Nodes;
using Ouranos.Foundry.Features.Combat.Resources;
using Shouldly;

namespace Ouranos.Foundry.Tests.Features.Combat;

[TestSuite]
[RequireGodotRuntime]
public partial class Hitbox2DTests
{
    private static Hitbox2D CreateHitbox(
        string team = "",
        bool startActive = true,
        double rehitInterval = 0
    )
    {
        var hitbox = new Hitbox2D()
            .With(Hitbox2D.PropertyName.Team, team)
            .With(Hitbox2D.PropertyName.StartActive, startActive)
            .With(Hitbox2D.PropertyName.RehitInterval, rehitInterval);
        hitbox._Ready();
        return hitbox;
    }

    private static Hurtbox2D CreateHurtbox(string team = "", double invulnerability = 0)
    {
        var hurtbox = new Hurtbox2D()
            .With(Hurtbox2D.PropertyName.Team, team)
            .With(Hurtbox2D.PropertyName.InvulnerabilityDuration, invulnerability);
        hurtbox._Ready();
        return hurtbox;
    }

    /// <summary>
    /// Parents the nodes to a new node, like the areas of one character.
    /// </summary>
    private static Node CreateEntity(params Node[] children)
    {
        var entity = new Node();
        foreach (var child in children)
        {
            entity.AddChild(child);
        }

        return entity;
    }

    // ---- Defaults ----

    [TestCase]
    public void Ready_WhenStartActiveIsFalse_StaysInactive()
    {
        // Arrange / Act
        var hitbox = CreateHitbox(startActive: false);

        // Assert
        hitbox.IsActive.ShouldBeFalse();
        hitbox.IsPhysicsProcessing().ShouldBeFalse();

        hitbox.Free();
    }

    [TestCase]
    public void Ready_WhenActivatedBeforehand_KeepsThatActivation()
    {
        // Arrange
        var hitbox = new Hitbox2D();
        hitbox.Activate(0.5);

        // Act
        hitbox._Ready();
        hitbox._PhysicsProcess(0.5);

        // Assert
        hitbox.IsActive.ShouldBeFalse();

        hitbox.Free();
    }

    // ---- Payload ----

    [TestCase]
    public void TryHit_WhenItLands_DeliversTheSamePayloadToBothSides()
    {
        // Arrange
        var fire = new DamageTypeDefinition { Id = "fire" };
        var hitbox = CreateHitbox()
            .With(Hitbox2D.PropertyName.Damage, 7f)
            .With(Hitbox2D.PropertyName.DamageType, fire);
        var hurtbox = CreateHurtbox();
        HitData? landed = null;
        HitData? received = null;
        hitbox.HitLanded += hit => landed = hit;
        hurtbox.HitReceived += hit => received = hit;

        // Act
        var result = hitbox.TryHit(hurtbox);

        // Assert
        result.ShouldBeTrue();
        received.ShouldNotBeNull();
        landed.ShouldBe(received);
        received.Amount.ShouldBe(7f);
        received.DamageType.ShouldBeSameAs(fire);
        received.Hitbox.ShouldBe(hitbox);
        received.Hurtbox.ShouldBe(hurtbox);

        hitbox.Free();
        hurtbox.Free();
    }

    [TestCase]
    public void TryHit_WhenSourceIsSet_CreditsIt()
    {
        // Arrange
        var hitbox = CreateHitbox();
        var owner = CreateEntity(hitbox);
        hitbox.Owner = owner;
        var hurtbox = CreateHurtbox();
        var attacker = new Node();
        hitbox.SetSource(attacker);
        HitData? received = null;
        hurtbox.HitReceived += hit => received = hit;

        // Act
        hitbox.TryHit(hurtbox);

        // Assert
        received.ShouldNotBeNull();
        received.Source.ShouldBe(attacker);

        owner.Free();
        hurtbox.Free();
        attacker.Free();
    }

    [TestCase]
    public void TryHit_WhenSourceIsNull_CreditsTheOwner()
    {
        // Arrange
        var hitbox = CreateHitbox();
        var owner = CreateEntity(hitbox);
        hitbox.Owner = owner;
        var hurtbox = CreateHurtbox();
        HitData? received = null;
        hurtbox.HitReceived += hit => received = hit;

        // Act
        hitbox.TryHit(hurtbox);

        // Assert
        received.ShouldNotBeNull();
        received.Source.ShouldBe(owner);

        owner.Free();
        hurtbox.Free();
    }

    [TestCase]
    public void TryHit_WhenSourceIsNullAndThereIsNoOwner_CreditsTheHitbox()
    {
        // Arrange
        var hitbox = CreateHitbox();
        var hurtbox = CreateHurtbox();
        HitData? received = null;
        hurtbox.HitReceived += hit => received = hit;

        // Act
        hitbox.TryHit(hurtbox);

        // Assert
        received.ShouldNotBeNull();
        received.Source.ShouldBe(hitbox);

        hitbox.Free();
        hurtbox.Free();
    }

    [TestCase]
    public void SetDamage_BeforeAHit_ChangesItsAmount()
    {
        // Arrange
        var hitbox = CreateHitbox();
        var hurtbox = CreateHurtbox();
        HitData? received = null;
        hurtbox.HitReceived += hit => received = hit;

        // Act
        hitbox.SetDamage(42f);
        hitbox.TryHit(hurtbox);

        // Assert
        received.ShouldNotBeNull();
        received.Amount.ShouldBe(42f);

        hitbox.Free();
        hurtbox.Free();
    }

    // ---- Teams ----

    [TestCase("player", "enemy", true)]
    [TestCase("player", "player", false)]
    [TestCase("", "enemy", true)]
    [TestCase("player", "", true)]
    [TestCase("", "", true)]
    public void TryHit_AcrossTeams_FollowsTheTeamRule(string hitTeam, string hurtTeam, bool lands)
    {
        // Arrange
        var hitbox = CreateHitbox(team: hitTeam);
        var hurtbox = CreateHurtbox(team: hurtTeam);

        // Act
        var result = hitbox.TryHit(hurtbox);

        // Assert
        result.ShouldBe(lands);

        hitbox.Free();
        hurtbox.Free();
    }

    [TestCase]
    public void SetTeam_ToTheHurtboxTeam_StopsTheHit()
    {
        // Arrange
        var hitbox = CreateHitbox(team: "player");
        var hurtbox = CreateHurtbox(team: "enemy");

        // Act
        hitbox.SetTeam("enemy");
        var whileAllied = hitbox.TryHit(hurtbox);
        hurtbox.SetTeam("player");
        var afterDefecting = hitbox.TryHit(hurtbox);

        // Assert
        whileAllied.ShouldBeFalse();
        afterDefecting.ShouldBeTrue();

        hitbox.Free();
        hurtbox.Free();
    }

    // ---- Self-hits ----

    [TestCase]
    public void TryHit_WhenTheHurtboxIsASibling_DoesNotHit()
    {
        // Arrange
        var hitbox = CreateHitbox();
        var hurtbox = CreateHurtbox();
        var entity = CreateEntity(hitbox, hurtbox);

        // Act
        var result = hitbox.TryHit(hurtbox);

        // Assert
        result.ShouldBeFalse();

        entity.Free();
    }

    [TestCase]
    public void TryHit_WhenTheHitboxIsNestedUnderTheHurtboxParent_DoesNotHit()
    {
        // Arrange
        var hitbox = CreateHitbox();
        var hurtbox = CreateHurtbox();
        var pivot = CreateEntity(hitbox);
        var entity = CreateEntity(pivot, hurtbox);

        // Act
        var result = hitbox.TryHit(hurtbox);

        // Assert
        result.ShouldBeFalse();

        entity.Free();
    }

    [TestCase]
    public void TryHit_BetweenInlineEntitiesWithTheSameOwner_Hits()
    {
        // Arrange
        var hitbox = CreateHitbox();
        var hurtbox = CreateHurtbox();
        var level = CreateEntity(CreateEntity(hitbox), CreateEntity(hurtbox));
        hitbox.Owner = level;
        hurtbox.Owner = level;

        // Act
        var result = hitbox.TryHit(hurtbox);

        // Assert
        result.ShouldBeTrue();

        level.Free();
    }

    [TestCase]
    public void TryHit_WhenTheHitboxSitsNextToAnotherEntity_HitsIt()
    {
        // Arrange
        var hazard = CreateHitbox();
        var hurtbox = CreateHurtbox();
        var level = CreateEntity(hazard, CreateEntity(hurtbox));

        // Act
        var result = hazard.TryHit(hurtbox);

        // Assert
        result.ShouldBeTrue();

        level.Free();
    }

    [TestCase]
    public void TryHit_WhenTheHurtboxIsNestedDeeperThanTheHitboxAncestors_IsLeftToTeams()
    {
        // Arrange
        var hitbox = CreateHitbox(team: "player");
        var hurtbox = CreateHurtbox();
        var entity = CreateEntity(hitbox, CreateEntity(hurtbox));

        // Act
        var withoutTeam = hitbox.TryHit(hurtbox);
        hurtbox.SetTeam("player");
        hitbox.Activate();
        var withTeam = hitbox.TryHit(hurtbox);

        // Assert
        withoutTeam.ShouldBeTrue();
        withTeam.ShouldBeFalse();

        entity.Free();
    }

    [TestCase]
    public void TryHit_WhenTheHurtboxBelongsToTheSource_DoesNotHit()
    {
        // Arrange
        var projectile = CreateHitbox();
        var hurtbox = CreateHurtbox();
        var shooter = CreateEntity(hurtbox);
        projectile.SetSource(shooter);

        // Act
        var result = projectile.TryHit(hurtbox);

        // Assert
        result.ShouldBeFalse();

        projectile.Free();
        shooter.Free();
    }

    // ---- Activation ----

    [TestCase]
    public void TryHit_WhenInactive_DoesNotHit()
    {
        // Arrange
        var hitbox = CreateHitbox(startActive: false);
        var hurtbox = CreateHurtbox();
        var received = 0;
        hurtbox.HitReceived += _ => received++;

        // Act
        var beforeActivation = hitbox.TryHit(hurtbox);
        hitbox.Activate();
        hitbox.Deactivate();
        var afterDeactivation = hitbox.TryHit(hurtbox);

        // Assert
        beforeActivation.ShouldBeFalse();
        afterDeactivation.ShouldBeFalse();
        received.ShouldBe(0);

        hitbox.Free();
        hurtbox.Free();
    }

    [TestCase]
    public void TryHit_TwiceInOneActivation_HitsOnce()
    {
        // Arrange
        var hitbox = CreateHitbox();
        var hurtbox = CreateHurtbox();
        var other = CreateHurtbox();
        var landed = 0;
        hitbox.HitLanded += _ => landed++;

        // Act
        var first = hitbox.TryHit(hurtbox);
        hitbox._PhysicsProcess(10);
        var second = hitbox.TryHit(hurtbox);
        var otherTarget = hitbox.TryHit(other);

        // Assert
        first.ShouldBeTrue();
        second.ShouldBeFalse();
        otherTarget.ShouldBeTrue();
        landed.ShouldBe(2);

        hitbox.Free();
        hurtbox.Free();
        other.Free();
    }

    [TestCase]
    public void Activate_AfterAHit_HitsTheSameHurtboxAgain()
    {
        // Arrange
        var hitbox = CreateHitbox();
        var hurtbox = CreateHurtbox();
        hitbox.TryHit(hurtbox);

        // Act
        hitbox.Activate();
        var result = hitbox.TryHit(hurtbox);

        // Assert
        result.ShouldBeTrue();

        hitbox.Free();
        hurtbox.Free();
    }

    [TestCase]
    public void Activate_WithDuration_DeactivatesAfterThatMuchPhysicsTime()
    {
        // Arrange
        var hitbox = CreateHitbox(startActive: false);
        var hurtbox = CreateHurtbox();

        // Act
        hitbox.Activate(0.5);
        hitbox._PhysicsProcess(0.25);
        var activeMidway = hitbox.IsActive;
        var processingMidway = hitbox.IsPhysicsProcessing();
        hitbox._PhysicsProcess(0.25);

        // Assert
        activeMidway.ShouldBeTrue();
        processingMidway.ShouldBeTrue();
        hitbox.IsActive.ShouldBeFalse();
        hitbox.IsPhysicsProcessing().ShouldBeFalse();
        hitbox.TryHit(hurtbox).ShouldBeFalse();

        hitbox.Free();
        hurtbox.Free();
    }

    [TestCase]
    public void Activate_WithoutDuration_StaysActive()
    {
        // Arrange
        var hitbox = CreateHitbox(startActive: false);

        // Act
        hitbox.Activate();
        hitbox._PhysicsProcess(100_000);

        // Assert
        hitbox.IsActive.ShouldBeTrue();

        hitbox.Free();
    }

    // ---- Rehit interval ----

    [TestCase]
    public void TryHit_WithRehitInterval_HitsAgainOnceItElapses()
    {
        // Arrange
        var hitbox = CreateHitbox(rehitInterval: 0.5);
        var hurtbox = CreateHurtbox();
        hitbox.TryHit(hurtbox);

        // Act
        hitbox._PhysicsProcess(0.25);
        var beforeInterval = hitbox.TryHit(hurtbox);
        hitbox._PhysicsProcess(0.25);
        var afterInterval = hitbox.TryHit(hurtbox);
        var straightAfter = hitbox.TryHit(hurtbox);

        // Assert
        beforeInterval.ShouldBeFalse();
        afterInterval.ShouldBeTrue();
        straightAfter.ShouldBeFalse();

        hitbox.Free();
        hurtbox.Free();
    }

    // ---- Rejected hits ----

    [TestCase]
    public void TryHit_WhenTheHurtboxIsInvulnerable_IsNotRecorded()
    {
        // Arrange
        var hitbox = CreateHitbox();
        var hurtbox = CreateHurtbox();
        var landed = 0;
        hitbox.HitLanded += _ => landed++;
        hurtbox.StartInvulnerability(0.5);

        // Act
        var whileInvulnerable = hitbox.TryHit(hurtbox);
        hurtbox._PhysicsProcess(0.5);
        var afterwards = hitbox.TryHit(hurtbox);

        // Assert
        whileInvulnerable.ShouldBeFalse();
        afterwards.ShouldBeTrue();
        landed.ShouldBe(1);

        hitbox.Free();
        hurtbox.Free();
    }

    [TestCase]
    public void TryHit_WithTwoHitboxesAndAnInvulnerabilityWindow_OnlyTheFirstLands()
    {
        // Arrange
        var first = CreateHitbox();
        var second = CreateHitbox();
        var hurtbox = CreateHurtbox(invulnerability: 0.5);

        // Act
        var firstResult = first.TryHit(hurtbox);
        var secondResult = second.TryHit(hurtbox);

        // Assert
        firstResult.ShouldBeTrue();
        secondResult.ShouldBeFalse();

        first.Free();
        second.Free();
        hurtbox.Free();
    }

    // ---- Extension points ----

    [TestCase]
    public void CanHit_WhenOverridden_ReplacesTheDefaultRules()
    {
        // Arrange
        var hitbox = new FriendlyFireHitbox().With(Hitbox2D.PropertyName.Team, "player");
        hitbox._Ready();
        var ally = CreateHurtbox(team: "player");
        var immune = CreateHurtbox(team: "enemy");
        hitbox.Immune = immune;

        // Act
        var hitsAlly = hitbox.TryHit(ally);
        var hitsImmune = hitbox.TryHit(immune);

        // Assert
        hitsAlly.ShouldBeTrue();
        hitsImmune.ShouldBeFalse();

        hitbox.Free();
        ally.Free();
        immune.Free();
    }

    [TestCase]
    public void CreateHit_WhenOverridden_ChangesThePayload()
    {
        // Arrange
        var hitbox = new CriticalHitbox().With(Hitbox2D.PropertyName.Damage, 10f);
        hitbox._Ready();
        var hurtbox = CreateHurtbox();
        HitData? received = null;
        hurtbox.HitReceived += hit => received = hit;

        // Act
        hitbox.TryHit(hurtbox);

        // Assert
        received.ShouldNotBeNull();
        received.Amount.ShouldBe(20f);
        received.DamageType.ShouldBeSameAs(CriticalHitbox.Critical);

        hitbox.Free();
        hurtbox.Free();
    }

    [TestCase]
    public void HitLanded_WhenTheHandlerDeactivates_StopsFurtherHits()
    {
        // Arrange
        var projectile = CreateHitbox();
        var targets = new List<Hurtbox2D> { CreateHurtbox(), CreateHurtbox() };
        projectile.HitLanded += _ => projectile.Deactivate();

        // Act
        var first = projectile.TryHit(targets[0]);
        var second = projectile.TryHit(targets[1]);

        // Assert
        first.ShouldBeTrue();
        second.ShouldBeFalse();

        projectile.Free();
        targets.ForEach(target => target.Free());
    }

    private partial class FriendlyFireHitbox : Hitbox2D
    {
        public Hurtbox2D? Immune { get; set; }

        protected override bool CanHit(Hurtbox2D hurtbox)
        {
            return hurtbox != Immune;
        }
    }

    private partial class CriticalHitbox : Hitbox2D
    {
        public static readonly DamageTypeDefinition Critical = new() { Id = "critical" };

        protected override HitData CreateHit(Hurtbox2D hurtbox)
        {
            var hit = base.CreateHit(hurtbox);
            hit.Amount *= 2;
            hit.DamageType = Critical;
            return hit;
        }
    }

    // ---- Overlaps ----

    private static CollisionShape2D CreateShape()
    {
        return new CollisionShape2D { Shape = new CircleShape2D { Radius = 5f } };
    }

    /// <summary>
    /// In the tree and settled in the physics space: an inactive hitbox on a pivot, reaching
    /// right, and a target on either side of it.
    /// </summary>
    private static async Task<(
        Node2D World,
        Node2D Pivot,
        Hitbox2D Hitbox,
        List<string> Hits
    )> CreateMelee()
    {
        var world = new Node2D();
        foreach (var (name, x) in new[] { ("Left", -50f), ("Right", 50f) })
        {
            var target = new Node2D { Name = name, Position = new Vector2(x, 0f) };
            var hurtbox = new Hurtbox2D();
            hurtbox.AddChild(CreateShape());
            target.AddChild(hurtbox);
            world.AddChild(target);
        }

        var hitbox = new Hitbox2D { Position = new Vector2(50f, 0f) }.With(
            Hitbox2D.PropertyName.StartActive,
            false
        );
        hitbox.AddChild(CreateShape());
        var pivot = new Node2D();
        pivot.AddChild(hitbox);
        world.AddChild(pivot);
        var hits = new List<string>();
        hitbox.HitLanded += hit => hits.Add(((Node)hit.Hurtbox!).GetParent().Name);

        Tree.Root.AddChild(world);
        for (var i = 0; i < 3; i++)
        {
            await Tree.ToSignal(Tree, SceneTree.SignalName.PhysicsFrame);
        }

        return (world, pivot, hitbox, hits);
    }

    private static SceneTree Tree => (SceneTree)Engine.GetMainLoop();

    [TestCase(false)]
    [TestCase(true)]
    public async Task Activate_RightAfterTurning_HitsOnlyWhatIsInReachNow(bool inPhysicsFrame)
    {
        // Arrange
        var (world, pivot, hitbox, hits) = await CreateMelee();
        hitbox.Activate();
        await TestWait.Until(() => hits.Count == 1);
        hits.Clear();
        await Tree.ToSignal(
            Tree,
            inPhysicsFrame ? SceneTree.SignalName.PhysicsFrame : SceneTree.SignalName.ProcessFrame
        );

        // Act
        pivot.Rotation = Mathf.Pi;
        hitbox.Activate(0.1);
        await TestWait.Until(() => !hitbox.IsActive);

        // Assert
        hits.ShouldBe(["Left"]);

        world.Free();
    }

    [TestCase]
    public async Task Activate_ForLessThanAPhysicsFrame_StillHitsWhatItOverlaps()
    {
        // Arrange
        var (world, _, hitbox, hits) = await CreateMelee();
        await Tree.ToSignal(Tree, SceneTree.SignalName.ProcessFrame);

        // Act
        hitbox.Activate(0.001);
        await TestWait.Until(() => !hitbox.IsActive);

        // Assert
        hits.ShouldBe(["Right"]);

        world.Free();
    }
}
