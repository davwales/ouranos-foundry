using System.Linq;
using GdUnit4;
using Godot;
using Ouranos.Foundry.Core.Types;
using Ouranos.Foundry.Features.Abilities.Nodes;
using Ouranos.Foundry.Features.Abilities.Resources;
using Shouldly;

namespace Ouranos.Foundry.Tests.Features.Abilities;

[TestSuite]
[RequireGodotRuntime]
public class AbilityBarTests
{
    private static (Node root, AbilityComponent component, AbilityBar bar) CreateBar(
        bool clickable = true
    )
    {
        var root = new Node();
        var component = new AbilityComponent().With(
            AbilityComponent.PropertyName.UpdateMode,
            (int)UpdateMode.Manual
        );
        var bar = new AbilityBar()
            .With(AbilityBar.PropertyName.Target, component)
            .With(AbilityBar.PropertyName.Clickable, clickable);
        root.AddChild(component);
        root.AddChild(bar);
        return (root, component, bar);
    }

    private static AbilityDefinition MakeAbility(
        string id = "fireball",
        string displayName = "Fireball",
        float cost = 0f,
        double cooldown = 12,
        int maxCharges = 1
    )
    {
        return new AbilityDefinition
        {
            Id = id,
            DisplayName = displayName,
            Description = "Hurls fire.",
            Cost = cost,
            CostType = "mana",
            Cooldown = cooldown,
            MaxCharges = maxCharges,
        };
    }

    // A removed entry stays a child until the end of the frame.
    private static Button[] Entries(AbilityBar bar)
    {
        return [.. bar.GetChildren().Where(child => !child.IsQueuedForDeletion()).Cast<Button>()];
    }

    private static string LabelText(Node entry)
    {
        return entry.GetNode<Label>("Label").Text;
    }

    [TestCase]
    public void Ready_WhenTargetHasAbilities_ShowsAnEntryForEachInGrantOrder()
    {
        // Arrange
        var (root, component, bar) = CreateBar();
        component.Grant(MakeAbility(id: "fireball"));
        component.Grant(MakeAbility(id: "dash", displayName: ""));

        // Act
        bar._Ready();

        // Assert
        bar.GetChildCount().ShouldBe(2);
        bar.GetChild<Button>(0).Text.ShouldBe("Fireball");
        bar.GetChild<Button>(1).Text.ShouldBe("dash");

        root.Free();
    }

    [TestCase]
    public void AbilityGranted_AddsAnEntryWithNameAndTooltip()
    {
        // Arrange
        var (root, component, bar) = CreateBar();
        bar._Ready();

        // Act
        component.Grant(MakeAbility(cost: 20f, cooldown: 2.5));

        // Assert
        bar.GetChildCount().ShouldBe(1);
        var entry = bar.GetChild<Button>(0);
        entry.Text.ShouldBe("Fireball");
        entry.TooltipText.ShouldBe("Fireball\nHurls fire.\nCost: 20 mana\nCooldown: 2.5");
        entry.Disabled.ShouldBeFalse();
        LabelText(entry).ShouldBe("");

        root.Free();
    }

    [TestCase]
    public void AbilityGranted_WithAnIcon_ShowsTheIconInsteadOfTheName()
    {
        // Arrange
        var (root, component, bar) = CreateBar();
        bar._Ready();
        var definition = MakeAbility();
        definition.Icon = new GradientTexture2D();

        // Act
        component.Grant(definition);

        // Assert
        var entry = bar.GetChild<Button>(0);
        entry.Icon.ShouldBe(definition.Icon);
        entry.Text.ShouldBe("");

        root.Free();
    }

    [TestCase]
    public void AbilityRevoked_RemovesItsEntry()
    {
        // Arrange
        var (root, component, bar) = CreateBar();
        bar._Ready();
        component.Grant(MakeAbility(id: "fireball"));
        component.Grant(MakeAbility(id: "dash", displayName: "Dash"));

        // Act
        component.Revoke("fireball");

        // Assert
        Entries(bar).Single().Text.ShouldBe("Dash");

        root.Free();
    }

    [TestCase]
    public void Pressed_ActivatesTheAbility()
    {
        // Arrange
        var (root, component, bar) = CreateBar();
        bar._Ready();
        var ability = component.Grant(MakeAbility())!;

        // Act
        bar.GetChild<Button>(0).EmitSignal(BaseButton.SignalName.Pressed);

        // Assert
        ability.IsReady.ShouldBeFalse();

        root.Free();
    }

    [TestCase]
    public void Pressed_WhenAHandlerRevokesTheAbility_RemovesTheEntrySafely()
    {
        // Arrange
        var (root, component, bar) = CreateBar();
        bar._Ready();
        component.Grant(MakeAbility());
        component.AbilityActivated += ability => component.Revoke(ability.Id);

        // Act
        bar.GetChild<Button>(0).EmitSignal(BaseButton.SignalName.Pressed);

        // Assert
        Entries(bar).ShouldBeEmpty();

        root.Free();
    }

    [TestCase]
    public void Pressed_WhenNotClickable_DoesNothing()
    {
        // Arrange
        var (root, component, bar) = CreateBar(clickable: false);
        bar._Ready();
        var ability = component.Grant(MakeAbility())!;

        // Act
        bar.GetChild<Button>(0).EmitSignal(BaseButton.SignalName.Pressed);

        // Assert
        ability.IsReady.ShouldBeTrue();

        root.Free();
    }

    [TestCase]
    public void ButtonHeld_WhenTheAbilityIsCharged_ChargesItAndShowsTheCharge()
    {
        // Arrange
        var (root, component, bar) = CreateBar();
        bar._Ready();
        var definition = MakeAbility();
        definition.MaxChargeTime = 2;
        var ability = component.Grant(definition)!;
        var entry = bar.GetChild<Button>(0);
        var charge = entry.GetNode<Control>("Charge");

        // Act
        entry.EmitSignal(BaseButton.SignalName.ButtonDown);
        component.Advance(0.5);
        bar._Process(0);
        var visibleWhileHeld = charge.Visible;
        var widthWhileHeld = charge.AnchorRight;
        entry.EmitSignal(BaseButton.SignalName.ButtonUp);
        bar._Process(0);

        // Assert
        visibleWhileHeld.ShouldBeTrue();
        widthWhileHeld.ShouldBe(0.25f);
        charge.Visible.ShouldBeFalse();
        ability.IsReady.ShouldBeFalse();

        root.Free();
    }

    [TestCase]
    public void Process_WhileOnCooldown_DisablesTheButtonAndShowsSweepAndCountdown()
    {
        // Arrange
        var (root, component, bar) = CreateBar();
        bar._Ready();
        component.Grant(MakeAbility(cooldown: 12));
        var entry = bar.GetChild<Button>(0);
        var sweep = entry.GetNode<Control>("Sweep");

        // Act
        component.Activate("fireball");
        component.Advance(3);
        bar._Process(0);
        var disabledOnCooldown = entry.Disabled;
        var sweepOnCooldown = sweep.AnchorTop;
        var labelOnCooldown = LabelText(entry);
        component.Advance(9);
        bar._Process(0);

        // Assert
        disabledOnCooldown.ShouldBeTrue();
        sweepOnCooldown.ShouldBe(0.25f);
        labelOnCooldown.ShouldBe("9.0");
        entry.Disabled.ShouldBeFalse();
        sweep.AnchorTop.ShouldBe(1f);
        LabelText(entry).ShouldBe("");

        root.Free();
    }

    [TestCase]
    public void Process_WhenTheAbilityCannotBePaid_DisablesTheButton()
    {
        // Arrange
        var (root, component, bar) = CreateBar();
        bar._Ready();
        var mana = 0f;
        component.CostCheck = (_, cost) => mana >= cost;
        component.Grant(MakeAbility(cost: 20f));
        var entry = bar.GetChild<Button>(0);

        // Act
        var disabledWhenPoor = entry.Disabled;
        mana = 50f;
        bar._Process(0);

        // Assert
        disabledWhenPoor.ShouldBeTrue();
        entry.Disabled.ShouldBeFalse();

        root.Free();
    }

    [TestCase]
    public void MonitorAbilityComponent_WhenNull_ClearsEntriesAndStopsListening()
    {
        // Arrange
        var (root, component, bar) = CreateBar();
        bar._Ready();
        component.Grant(MakeAbility(id: "fireball"));

        // Act
        bar.MonitorAbilityComponent(null);
        component.Grant(MakeAbility(id: "dash"));

        // Assert
        Entries(bar).ShouldBeEmpty();

        root.Free();
    }

    [TestCase]
    public void FormatLabel_FormatsChargesAndRemainingTime()
    {
        // Arrange
        var component = new AbilityComponent();
        var single = component.Grant(MakeAbility(id: "single", cooldown: 10))!;
        var charged = component.Grant(MakeAbility(id: "charged", cooldown: 10, maxCharges: 3))!;

        // Act
        var singleReady = AbilityBar.FormatLabel(single);
        var chargedFull = AbilityBar.FormatLabel(charged);
        component.Activate("single");
        component.Activate("charged");
        var singleFresh = AbilityBar.FormatLabel(single);
        component.Advance(0.03125);
        var singleJustUnderTen = AbilityBar.FormatLabel(single);
        component.Advance(0.46875);
        var singleUnderTen = AbilityBar.FormatLabel(single);
        var chargedRecharging = AbilityBar.FormatLabel(charged);

        // Assert
        singleReady.ShouldBe("");
        chargedFull.ShouldBe("x3");
        singleFresh.ShouldBe("10");
        singleJustUnderTen.ShouldBe("10");
        singleUnderTen.ShouldBe("9.5");
        chargedRecharging.ShouldBe("x2 9.5");

        component.Free();
    }

    [TestCase]
    public void ExitTree_WithEntries_FreesThemAndStopsListening()
    {
        // Arrange
        var (root, component, bar) = CreateBar();
        var tree = (SceneTree)Engine.GetMainLoop();
        tree.Root.AddChild(root);
        component.Grant(MakeAbility(id: "fireball"));

        // Act
        root.RemoveChild(bar);
        component.Grant(MakeAbility(id: "dash"));

        // Assert
        bar.GetChildCount().ShouldBe(1);
        bar.GetChild(0).IsQueuedForDeletion().ShouldBeTrue();

        bar.Free();
        root.Free();
    }

    [TestCase]
    public void EnterTree_AfterLeavingTheTree_ShowsTheAbilitiesAndKeepsUpdating()
    {
        // Arrange
        var (root, component, bar) = CreateBar();
        ((SceneTree)Engine.GetMainLoop()).Root.AddChild(root);
        component.Grant(MakeAbility(id: "fireball"));

        // Act
        root.RemoveChild(bar);
        var shownWhileAway = Entries(bar).Length;
        component.Grant(MakeAbility(id: "dash"));
        root.AddChild(bar);
        component.Grant(MakeAbility(id: "blink"));

        // Assert
        shownWhileAway.ShouldBe(0);
        Entries(bar).Length.ShouldBe(3);

        root.Free();
    }

    // ---- Loadout ----

    private static AbilityLoadout AddLoadout(Node root, AbilityComponent component)
    {
        var loadout = new AbilityLoadout()
            .With(AbilityLoadout.PropertyName.Target, component)
            .With(
                AbilityLoadout.PropertyName.Slots,
                new Godot.Collections.Array<AbilitySlotDefinition>
                {
                    new() { Id = "q" },
                    new() { Id = "w" },
                }
            )
            .With(AbilityLoadout.PropertyName.AutoEquip, false);
        root.AddChild(loadout);
        loadout._Ready();
        return loadout;
    }

    [TestCase]
    public void MonitorLoadout_ShowsAnEntryPerSlotWithTheEmptyOnesDisabled()
    {
        // Arrange
        var (root, component, bar) = CreateBar();
        var loadout = AddLoadout(root, component);
        component.Grant(MakeAbility(id: "fireball", cooldown: 0));
        component.Grant(MakeAbility(id: "dash", displayName: "Dash"));
        loadout.Equip("w", "fireball");

        // Act
        bar.MonitorLoadout(loadout);

        // Assert
        var entries = Entries(bar);
        entries.Select(entry => entry.Text).ShouldBe(["", "Fireball"]);
        entries[0].Disabled.ShouldBeTrue();
        entries[0].TooltipText.ShouldBe("q");
        entries[1].Disabled.ShouldBeFalse();

        root.Free();
    }

    [TestCase]
    public void Ready_WhenLoadoutIsSet_ShowsItsSlotsInsteadOfTheTargetsAbilities()
    {
        // Arrange
        var (root, component, bar) = CreateBar();
        var loadout = AddLoadout(root, component);
        bar.Set(AbilityBar.PropertyName.Loadout, loadout);
        component.Grant(MakeAbility(id: "fireball"));
        component.Grant(MakeAbility(id: "dash"));
        component.Grant(MakeAbility(id: "leap"));

        // Act
        bar._Ready();

        // Assert
        Entries(bar).Length.ShouldBe(2);

        root.Free();
    }

    [TestCase]
    public void SlotChanged_ReplacesOnlyThatSlotsEntryInPlace()
    {
        // Arrange
        var (root, component, bar) = CreateBar();
        var loadout = AddLoadout(root, component);
        component.Grant(MakeAbility(id: "fireball"));
        component.Grant(MakeAbility(id: "dash", displayName: "Dash"));
        loadout.Equip("w", "fireball");
        bar.MonitorLoadout(loadout);
        var untouched = Entries(bar)[1];

        // Act
        loadout.Equip("q", "dash");

        // Assert
        var entries = Entries(bar);
        entries.Select(entry => entry.Text).ShouldBe(["Dash", "Fireball"]);
        entries[1].ShouldBe(untouched);

        root.Free();
    }

    [TestCase]
    public void Pressed_WhenShowingALoadout_ActivatesTheSlotsAbility()
    {
        // Arrange
        var (root, component, bar) = CreateBar();
        var loadout = AddLoadout(root, component);
        var fireball = component.Grant(MakeAbility(id: "fireball"))!;
        loadout.Equip("q", "fireball");
        bar.MonitorLoadout(loadout);

        // Act
        Entries(bar)[0].EmitSignal(BaseButton.SignalName.Pressed);
        bar._Process(0);

        // Assert
        fireball.IsReady.ShouldBeFalse();
        Entries(bar)[0].Disabled.ShouldBeTrue();
        LabelText(Entries(bar)[0]).ShouldBe("12");

        root.Free();
    }

    [TestCase]
    public void Process_WhenTheAbilityWasRevokedWhileTheLoadoutWasOutOfTheTree_DisablesItsEntry()
    {
        // Arrange
        var (root, component, bar) = CreateBar();
        ((SceneTree)Engine.GetMainLoop()).Root.AddChild(root);
        var loadout = AddLoadout(root, component);
        component.Grant(MakeAbility(id: "fireball"));
        loadout.Equip("q", "fireball");
        bar.MonitorLoadout(loadout);

        // Act
        root.RemoveChild(loadout);
        component.Revoke("fireball");
        bar._Process(0);

        // Assert
        Entries(bar)[0].Disabled.ShouldBeTrue();

        loadout.Free();
        root.Free();
    }

    [TestCase]
    public void MonitorAbilityComponent_AfterALoadout_ShowsEveryAbilityAgain()
    {
        // Arrange
        var (root, component, bar) = CreateBar();
        var loadout = AddLoadout(root, component);
        component.Grant(MakeAbility(id: "fireball"));
        component.Grant(MakeAbility(id: "dash"));
        component.Grant(MakeAbility(id: "leap"));
        bar.MonitorLoadout(loadout);

        // Act
        bar.MonitorAbilityComponent(component);
        loadout.Equip("q", "fireball");

        // Assert
        bar.Loadout.ShouldBeNull();
        Entries(bar).Length.ShouldBe(3);

        root.Free();
    }
}
