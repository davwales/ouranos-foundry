#nullable enable

using System;
using System.Collections.Generic;
using System.Linq;
using Godot;
using Ouranos.Foundry.Features.Health.Utils;
using Range = Godot.Range;

namespace Ouranos.Foundry.Features.Health.Nodes;

/// <summary>
/// A list of health bars, one row per registered component: a party, a boss's parts. The
/// built-in row is a label and a flat bar; override <see cref="CreateRow"/> and
/// <see cref="UpdateRow"/> for your own.
/// </summary>
[GlobalClass]
[Icon("res://addons/ouranos_foundry/Assets/icons/foundry_node.svg")]
public partial class GroupedHealthManager : Control
{
    private const string LabelName = "Label";
    private const string BarName = "Bar";

    [Export]
    public HealthComponent? Target { get; private set; }

    /// <summary>
    /// The row's text: <c>{Name}</c>, <c>{Current}</c>, <c>{Max}</c> and <c>{Fraction}</c>
    /// (a percentage) are replaced.
    /// </summary>
    [Export]
    public string LabelFormat { get; private set; } = "{Name}";

    /// <summary>The look of the built-in rows.</summary>
    [ExportGroup("Built-in Row")]
    [Export]
    public float LabelWidth { get; private set; } = 70f;

    [Export]
    public int FontSize { get; private set; } = 14;

    [Export]
    public Vector2 BarSize { get; private set; } = new(130, 16);

    [Export]
    public Color FillColor { get; private set; } = Colors.Red;

    [Export]
    public Color BackgroundColor { get; private set; } = new(0.15f, 0.15f, 0.15f);

    private readonly Dictionary<HealthComponent, BarEntry> _entries = [];

    // Every registered component, in order. A row exists only while both the manager and
    // the component are in the tree; the registration outlives it.
    private readonly List<(HealthComponent Component, string? Label)> _registered = [];
    private VBoxContainer? _container;

    public override void _Ready()
    {
        _container = new VBoxContainer
        {
            SizeFlagsHorizontal = SizeFlags.Fill,
            SizeFlagsVertical = SizeFlags.Fill,
        };
        AddChild(_container);

        CustomMinimumSize = CustomMinimumSize.Max(new Vector2(LabelWidth + BarSize.X, 0));

        if (Target is not null)
        {
            MonitorHealthComponent(Target);
        }

        // Components registered before this node was ready, e.g. from their own _Ready.
        foreach (var (component, label) in _registered.ToArray())
        {
            ShowRow(component, label);
        }
    }

    public void MonitorHealthComponent(HealthComponent? healthNode)
    {
        if (healthNode is null)
        {
            return;
        }

        RegisterComponent(healthNode);
    }

    public override void _EnterTree()
    {
        // _Ready runs only once, so bring the rows back when the manager is re-added.
        if (IsNodeReady())
        {
            RestoreRows();
        }
    }

    /// <summary>
    /// Adds a row for <paramref name="component"/>. The row is removed while the component
    /// or the manager is out of the tree and returns when both are back (pooling, a
    /// reparented HUD). The registration lasts until <c>UnregisterComponent</c> or the
    /// component is freed.
    /// </summary>
    public void RegisterComponent(HealthComponent component, string? label = null)
    {
        _registered.RemoveAll(entry => !IsInstanceValid(entry.Component));
        if (!_registered.Exists(entry => entry.Component == component))
        {
            _registered.Add((component, label));
            component.Connect(Node.SignalName.TreeEntered, RestoreRowsCallable);
        }

        ShowRow(component, label);
    }

    // Bound to this node, so Godot drops the connection when either side is freed.
    private Callable RestoreRowsCallable => new(this, MethodName.RestoreRows);

    private void RestoreRows()
    {
        if (!IsInsideTree())
        {
            return;
        }

        _registered.RemoveAll(entry => !IsInstanceValid(entry.Component));
        foreach (var (component, label) in _registered)
        {
            if (component.IsInsideTree())
            {
                ShowRow(component, label);
            }
        }
    }

    private void ShowRow(HealthComponent component, string? label)
    {
        if (_container is null || _entries.ContainsKey(component))
        {
            return;
        }

        string entityName = label ?? component.GetParent()?.Name ?? "Entity";
        var row = CreateRow(component, entityName);
        _container.AddChild(row);

        Action treeHandler = () => HideRow(component);
        var treeCallable = Callable.From(treeHandler);
        component.Connect(Node.SignalName.TreeExiting, treeCallable);

        var connection = new HealthMonitorConnection();
        _entries[component] = new BarEntry(
            row,
            row.FindChild(BarName, owned: false) as Range,
            row.FindChild(LabelName, owned: false) as Label,
            connection,
            treeCallable
        );
        connection.Monitor(component, (_, _) => UpdateRow(row, component, entityName));
    }

    /// <summary>
    /// Builds the row for a component. The default is a label named "Label" beside a
    /// <c>ProgressBar</c> named "Bar"; a row of your own with a <c>Label</c> and any
    /// <c>Range</c> under those names is kept up to date by the default
    /// <see cref="UpdateRow"/>.
    /// </summary>
    protected virtual Control CreateRow(HealthComponent component, string entityName)
    {
        var row = new HBoxContainer();

        var label = new Label
        {
            Name = LabelName,
            CustomMinimumSize = new Vector2(LabelWidth, 0),
            ClipText = true,
        };
        label.AddThemeFontSizeOverride("font_size", FontSize);
        row.AddChild(label);

        var bar = HealthBars.Create(BarSize, FillColor, BackgroundColor);
        bar.Name = BarName;
        bar.SizeFlagsVertical = SizeFlags.ShrinkCenter;
        row.AddChild(bar);

        return row;
    }

    /// <summary>
    /// Shows the component's health on its row, whenever it changes. The default fills the
    /// row's "Bar" and writes <c>LabelFormat</c> into its "Label".
    /// </summary>
    protected virtual void UpdateRow(Control row, HealthComponent component, string entityName)
    {
        if (!_entries.TryGetValue(component, out var entry))
        {
            return;
        }

        HealthBars.Show(entry.Bar, component.CurrentHealth, component.MaxHealth);
        entry
            .Label
            ?.Text = LabelFormat
                .Replace("{Name}", entityName)
                .Replace("{Current}", component.CurrentHealth.ToString("F0"))
                .Replace("{Max}", component.MaxHealth.ToString("F0"))
                .Replace("{Fraction}", $"{component.HealthFraction * 100f:F0}%");
    }

    public void UnregisterComponent(HealthComponent component)
    {
        if (_registered.RemoveAll(entry => entry.Component == component) > 0)
        {
            component.Disconnect(Node.SignalName.TreeEntered, RestoreRowsCallable);
        }

        HideRow(component);
    }

    private void HideRow(HealthComponent component)
    {
        if (!_entries.TryGetValue(component, out var entry))
        {
            return;
        }

        entry.Connection.Disconnect();
        component.Disconnect(Node.SignalName.TreeExiting, entry.TreeExitingCallable);
        // Detach now so the row disappears this frame; QueueFree alone defers removal.
        entry.Row.GetParent()?.RemoveChild(entry.Row);
        entry.Row.QueueFree();
        _entries.Remove(component);
    }

    public override void _ExitTree()
    {
        foreach (var component in _entries.Keys.ToList())
        {
            HideRow(component);
        }
    }

    private sealed record BarEntry(
        Control Row,
        Range? Bar,
        Label? Label,
        HealthMonitorConnection Connection,
        Callable TreeExitingCallable
    );
}
