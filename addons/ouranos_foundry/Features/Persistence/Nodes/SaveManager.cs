#nullable enable

using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Text;
using System.Threading.Tasks;
using Godot;
using Ouranos.Foundry.Core.Types;
using Ouranos.Foundry.Features.Persistence.Types;

namespace Ouranos.Foundry.Features.Persistence.Nodes;

/// <summary>
/// Writes every <c>ISaveable</c> into a named save slot and restores them from it. Saveables
/// are the nodes in <c>SaveGroup</c> (none when it is empty) plus any object passed to
/// <c>Register</c>. A slot is one
/// file under <c>SaveDirectory</c>, written atomically (temp file, then rename) with the
/// save it replaces kept as a backup, and with a versioned header that a load menu reads
/// without parsing the rest; older saves go through <c>Migrate</c> before they are loaded.
/// <c>SaveAsync</c> does the encoding and writing off the main thread.
/// <para>
/// The manager keeps the data of the last save or load, so entries whose saveable isn't
/// present (another level, an unspawned node) are carried into the next save rather than
/// dropped. With <c>RestoreOnEnter</c> they are applied to group nodes as those enter the
/// tree, e.g. after a scene change; <c>Restore</c> and <c>RestoreAll</c> do it by hand.
/// <c>ClearData</c> forgets them when a new game starts. Use it as an autoload, or as a node
/// in a scene.
/// </para>
/// <para>
/// A group node without <c>ISaveable</c>, such as a GDScript node, is saved through its
/// <c>save()</c> and <c>load(data)</c> methods, under its <c>save_key</c> property or its path.
/// </para>
/// </summary>
[GlobalClass]
[Icon("res://addons/ouranos_foundry/Assets/icons/foundry_node.svg")]
public partial class SaveManager : Node
{
    public const string DefaultSaveGroup = "saveable";

    /// <summary>Every manager in the tree is in this group; see <c>Find</c>.</summary>
    public const string Group = "save_manager";

    // The layout of the file itself, as opposed to Version, the game's data version.
    // 2 added the header line; a format 1 file is the body alone.
    private const int FileFormat = 2;
    private const string BackupSuffix = ".bak";
    private const string TempSuffix = ".tmp";
    private const string BackupKey = "backup";

    private const string FormatKey = "format";
    private const string VersionKey = "version";
    private const string SavedAtKey = "saved_at";
    private const string MetadataKey = "metadata";
    private const string DataKey = "data";

    /// <summary>Where slot files are written. <c>user://</c> paths are per user and game.</summary>
    [Export]
    public string SaveDirectory { get; private set; } = "user://saves";

    [Export]
    public string FileExtension { get; private set; } = "json";

    /// <summary>
    /// Nodes in this group that implement <c>ISaveable</c> are saved and loaded. Empty: only
    /// what is passed to <c>Register</c>, for a manager with a narrower job than the game
    /// save, such as a settings file.
    /// </summary>
    [Export]
    public string SaveGroup { get; private set; } = DefaultSaveGroup;

    /// <summary>
    /// The game's save data version, written into every save. Raise it when the shape of the
    /// saved data changes, and upgrade older saves in <c>Migrate</c>.
    /// </summary>
    [Export]
    public int Version { get; private set; } = 1;

    /// <summary>
    /// Restores each <c>SaveGroup</c> node from the held data when it enters the tree, once
    /// its <c>_Ready</c> has run: load a slot, change scene, and the new scene's nodes pick
    /// up their saved state. A node that is moved and enters the tree again is left alone.
    /// </summary>
    [Export]
    public bool RestoreOnEnter { get; private set; }

    /// <summary>
    /// Keeps the save a slot held before the last one as <c>&lt;file&gt;.bak</c>. <c>Load</c>
    /// and <c>GetSlotInfo</c> fall back to it when the slot's file can't be read.
    /// </summary>
    [Export]
    public bool KeepBackup { get; private set; } = true;

    [Signal]
    public delegate void SavedEventHandler(string slot);

    [Signal]
    public delegate void LoadedEventHandler(string slot);

    [Signal]
    public delegate void SaveFailedEventHandler(string slot, string error);

    [Signal]
    public delegate void LoadFailedEventHandler(string slot, string error);

    private readonly List<ISaveable> _registered = [];

    // SaveKey to entry, from the last save or load.
    private Godot.Collections.Dictionary<string, Variant> _data = [];

    // The last background write. Each one starts after the one before, so two saves never
    // write the same files at once.
    private Task _writes = Task.CompletedTask;

    /// <summary>
    /// The first manager in the tree, e.g. the autoload, or null. Managers are found in tree
    /// order, so list the game's manager before one with a narrower job (settings).
    /// </summary>
    public static SaveManager? Find(SceneTree tree)
    {
        return tree.GetFirstNodeInGroup(Group) as SaveManager;
    }

    public override void _EnterTree()
    {
        AddToGroup(Group);
        if (RestoreOnEnter)
        {
            GetTree().NodeAdded += OnNodeAdded;
        }
    }

    public override void _ExitTree()
    {
        if (RestoreOnEnter)
        {
            GetTree().NodeAdded -= OnNodeAdded;
        }

        // A save in flight when the game quits or the manager is freed still reaches the disk.
        _writes.Wait();
    }

    /// <summary>
    /// Adds a saveable that isn't a node in <c>SaveGroup</c>, such as a plain C# object or a
    /// resource. Call <c>Unregister</c> when it goes away.
    /// </summary>
    public void Register(ISaveable saveable)
    {
        if (!_registered.Contains(saveable))
        {
            _registered.Add(saveable);
        }
    }

    public void Unregister(ISaveable saveable)
    {
        _registered.Remove(saveable);
    }

    /// <summary>
    /// Saves every saveable into <paramref name="slot"/>, replacing what was there.
    /// <paramref name="metadata"/> (play time, location, …) is stored in the header, where
    /// <c>GetSlotInfo</c> reads it for a load menu. Emits <c>Saved</c> or <c>SaveFailed</c>.
    /// The held data is updated as soon as every saveable has been read, as by <c>Capture</c>.
    /// </summary>
    public bool Save(string slot, Godot.Collections.Dictionary<string, Variant>? metadata = null)
    {
        if (Collect(slot, metadata) is not { } write)
        {
            return false;
        }

        _writes.Wait();
        return Finish(slot, write.Run(this));
    }

    /// <summary>
    /// <c>Save</c> without the hitch, for autosaves and large worlds: the saveables are read
    /// now, on the main thread, and the file is encoded and written on a worker thread.
    /// <c>Saved</c> or <c>SaveFailed</c> is emitted on the main thread when it is done.
    /// Saves are written in the order they were asked for, and <c>Load</c> waits for them.
    /// </summary>
    public async Task<bool> SaveAsync(
        string slot,
        Godot.Collections.Dictionary<string, Variant>? metadata = null
    )
    {
        if (Collect(slot, metadata) is not { } write)
        {
            return false;
        }

        // The worker gets a copy: the held data may change while it encodes.
        write = write with { Contents = write.Contents.Duplicate(true) };
        var task = _writes.ContinueWith(_ => write.Run(this), TaskScheduler.Default);
        _writes = task;
        return Finish(slot, await task);
    }

    /// <summary>
    /// Loads <paramref name="slot"/> into every saveable that has an entry in it. Saveables
    /// without one are left as they are. A saveable that throws doesn't stop the others; the
    /// load then reports every failure in <c>LoadFailed</c> and returns false.
    /// </summary>
    public bool Load(string slot)
    {
        try
        {
            var path = GetGlobalSlotPath(slot);
            _writes.Wait();
            if (!File.Exists(path))
            {
                throw new FileNotFoundException($"No save in slot '{slot}'.");
            }

            _data = ReadData(ReadFile(slot, path));
        }
        catch (Exception e)
        {
            GD.PushError($"SaveManager: loading slot '{slot}' failed: {e}");
            EmitSignal(SignalName.LoadFailed, slot, e.Message);
            return false;
        }

        var errors = RestorePresent();
        if (errors.Count > 0)
        {
            EmitSignal(SignalName.LoadFailed, slot, string.Join("\n", errors));
            return false;
        }

        EmitSignal(SignalName.Loaded, slot);
        return true;
    }

    /// <summary>
    /// Loads the held entry of a saveable that appeared after the last <c>Load</c>, such as a
    /// node in a newly entered level. Returns false when there is no entry or it fails to load.
    /// </summary>
    public bool Restore(ISaveable saveable)
    {
        return ResolveKey(saveable) is { } key && TryRestore(key, saveable, out _);
    }

    /// <summary>
    /// Applies the held data to every saveable present, without reading a file. Returns
    /// false when a saveable fails to load.
    /// </summary>
    public bool RestoreAll()
    {
        return RestorePresent().Count == 0;
    }

    /// <summary>
    /// Takes the state of every saveable present into the held data, without writing a file.
    /// Call it before leaving a scene whose state should be there on the way back (travel
    /// between levels): its nodes are restored from it, and the next <c>Save</c> includes it.
    /// Returns false when a saveable fails to save; the others are still captured.
    /// </summary>
    public bool Capture()
    {
        var succeeded = true;
        foreach (var (key, saveable) in CollectSaveables())
        {
            try
            {
                _data[key] = saveable.Save();
            }
            catch (Exception e)
            {
                GD.PushError($"SaveManager: capturing '{key}' failed: {e}");
                succeeded = false;
            }
        }

        return succeeded;
    }

    /// <summary>Forgets the held data, e.g. when a new game starts.</summary>
    public void ClearData()
    {
        _data = [];
    }

    /// <summary>
    /// Forgets the held entry of one saveable, e.g. an enemy that was destroyed, so later
    /// saves no longer carry it. Returns false when there was none.
    /// </summary>
    public bool Forget(string key)
    {
        return _data.Remove(key);
    }

    /// <summary>False, with an error, when <paramref name="slot"/> isn't a valid name.</summary>
    public bool HasSave(string slot)
    {
        _writes.Wait();
        return TryGetGlobalSlotPath(slot) is { } path && File.Exists(path);
    }

    /// <summary>
    /// Deletes the slot's save and its backup. Returns false when there was no save, or it
    /// couldn't be deleted.
    /// </summary>
    public bool DeleteSave(string slot)
    {
        _writes.Wait();
        if (TryGetGlobalSlotPath(slot) is not { } path || !File.Exists(path))
        {
            return false;
        }

        try
        {
            File.Delete(path);
            File.Delete(path + BackupSuffix);
            return true;
        }
        catch (Exception e)
        {
            GD.PushError($"SaveManager: deleting slot '{slot}' failed: {e.Message}");
            return false;
        }
    }

    /// <summary>The names of the saved slots, in ordinal order.</summary>
    public string[] GetSlots()
    {
        _writes.Wait();
        var directory = ProjectSettings.GlobalizePath(SaveDirectory);
        if (!Directory.Exists(directory))
        {
            return [];
        }

        return
        [
            .. Directory
                .EnumerateFiles(directory, $"*.{FileExtension}")
                .Select(Path.GetFileNameWithoutExtension)
                .OfType<string>()
                .Order(StringComparer.Ordinal),
        ];
    }

    /// <summary>
    /// A slot's header, or null when the slot is empty or unreadable. Reads the header line
    /// only, so listing many large slots is cheap.
    /// </summary>
    public SaveSlotInfo? GetSlotInfo(string slot)
    {
        var header = GetSlotHeader(slot);
        if (header.Count == 0)
        {
            return null;
        }

        return new SaveSlotInfo(
            slot,
            header[VersionKey].AsInt32(),
            DateTimeOffset.FromUnixTimeSeconds(header[SavedAtKey].AsInt64()).UtcDateTime,
            ToStringDictionary(header[MetadataKey], MetadataKey),
            header[BackupKey].AsBool()
        );
    }

    /// <summary>
    /// <c>GetSlotInfo</c> for GDScript: <c>version</c>, <c>saved_at</c> (Unix seconds, UTC),
    /// <c>metadata</c> and <c>backup</c> (true when the slot's header is unreadable and this
    /// describes its backup), or an empty dictionary when the slot is empty or unreadable.
    /// </summary>
    public Godot.Collections.Dictionary<string, Variant> GetSlotHeader(string slot)
    {
        _writes.Wait();
        if (TryGetGlobalSlotPath(slot) is not { } path || !File.Exists(path))
        {
            return [];
        }

        foreach (var isBackup in (bool[])[false, true])
        {
            try
            {
                var file = ReadHeader(isBackup ? path + BackupSuffix : path);
                return new()
                {
                    [VersionKey] = file[VersionKey].AsInt32(),
                    [SavedAtKey] = file[SavedAtKey].AsInt64(),
                    [MetadataKey] = ToStringDictionary(file[MetadataKey], MetadataKey),
                    [BackupKey] = isBackup,
                };
            }
            catch (Exception e) when (!isBackup)
            {
                GD.PushWarning($"SaveManager: can't read slot '{slot}': {e.Message}");
            }
            catch (Exception)
            {
                // No usable backup either.
            }
        }

        return [];
    }

    /// <summary>The slot's file path, e.g. <c>user://saves/slot1.json</c>.</summary>
    public string GetSlotPath(string slot)
    {
        if (string.IsNullOrEmpty(slot) || !slot.IsValidFileName())
        {
            throw new ArgumentException($"'{slot}' is not a valid slot name.", nameof(slot));
        }

        return $"{SaveDirectory.TrimEnd('/')}/{slot}.{FileExtension}";
    }

    /// <summary>
    /// Upgrades the data of a save written with an older <c>Version</c>.
    /// <paramref name="data"/> maps each SaveKey to its entry dictionary. The default
    /// returns it unchanged.
    /// </summary>
    protected virtual Godot.Collections.Dictionary<string, Variant> Migrate(
        Godot.Collections.Dictionary<string, Variant> data,
        int fromVersion
    )
    {
        return data;
    }

    /// <summary>
    /// Turns a save file into bytes. The default writes JSON with Godot's
    /// <c>JSON.from_native</c> encoding, which keeps every value's type (int or float,
    /// <c>Vector2I</c>, packed arrays) and drops objects. Override for another format. It
    /// runs on a worker thread during <c>SaveAsync</c>, so it must not touch the scene tree.
    /// The header line that <c>GetSlotInfo</c> reads is written separately, as plain JSON.
    /// </summary>
    protected virtual byte[] Encode(Godot.Collections.Dictionary<string, Variant> file)
    {
        return Encoding.UTF8.GetBytes(Json.Stringify(Json.FromNative(file)));
    }

    /// <summary>Reads what <c>Encode</c> wrote. Throws when the bytes are not a save file.</summary>
    protected virtual Godot.Collections.Dictionary<string, Variant> Decode(byte[] bytes)
    {
        using var json = new Json();
        if (json.Parse(Encoding.UTF8.GetString(bytes)) != Error.Ok)
        {
            throw new FormatException(
                $"Invalid JSON at line {json.GetErrorLine()}: {json.GetErrorMessage()}"
            );
        }

        return ToStringDictionary(Json.ToNative(json.Data), "The save file");
    }

    private Godot.Collections.Dictionary<string, Variant> ReadData(
        Godot.Collections.Dictionary<string, Variant> file
    )
    {
        var format = file[FormatKey].AsInt32();
        if (format > FileFormat)
        {
            throw new FormatException(
                $"The save uses file format {format}; this version of Foundry reads up to {FileFormat}."
            );
        }

        var version = file[VersionKey].AsInt32();
        if (version > Version)
        {
            throw new FormatException(
                $"The save is from data version {version}, newer than this game's {Version}."
            );
        }

        var data = ToStringDictionary(file[DataKey], DataKey);
        return version < Version ? Migrate(data, version) : data;
    }

    private void OnNodeAdded(Node node)
    {
        // A node that is already ready was moved, not created: its state is newer than the save.
        if (string.IsNullOrEmpty(SaveGroup) || node.IsNodeReady() || !node.IsInGroup(SaveGroup))
        {
            return;
        }

        // After the node's own _Ready, so its start-up values don't replace the saved ones.
        node.Connect(
            Node.SignalName.Ready,
            Callable.From(() =>
            {
                if (AsSaveable(node) is { } saveable)
                {
                    Restore(saveable);
                }
            }),
            (uint)ConnectFlags.OneShot
        );
    }

    // Every failure, as "key: message".
    private List<string> RestorePresent()
    {
        var errors = new List<string>();
        foreach (var (key, saveable) in CollectSaveables())
        {
            if (!TryRestore(key, saveable, out var error) && error is not null)
            {
                errors.Add(error);
            }
        }

        return errors;
    }

    private bool TryRestore(string key, ISaveable saveable, out string? error)
    {
        error = null;
        if (!_data.TryGetValue(key, out var entry))
        {
            return false;
        }

        try
        {
            saveable.Load(ToStringDictionary(entry, $"The entry '{key}'"));
            return true;
        }
        catch (Exception e)
        {
            GD.PushError($"SaveManager: loading '{key}' failed: {e}");
            error = $"{key}: {e.Message}";
            return false;
        }
    }

    // Registered saveables first, then the group's nodes in tree order. Skips duplicate keys.
    private List<(string Key, ISaveable Saveable)> CollectSaveables()
    {
        var saveables = _registered.ToList();
        if (IsInsideTree() && !string.IsNullOrEmpty(SaveGroup))
        {
            foreach (var node in GetTree().GetNodesInGroup(SaveGroup))
            {
                if (AsSaveable(node) is { } saveable)
                {
                    saveables.Add(saveable);
                }
                else
                {
                    GD.PushWarning(
                        $"SaveManager: {node.GetPath()} is in group '{SaveGroup}' but is not an ISaveable and has no save() and load(data) methods."
                    );
                }
            }
        }

        var byKey = new Dictionary<string, ISaveable>();
        foreach (var saveable in saveables)
        {
            if (ResolveKey(saveable) is not { } key)
            {
                continue;
            }

            if (!byKey.TryAdd(key, saveable) && !ReferenceEquals(byKey[key], saveable))
            {
                GD.PushError($"SaveManager: two saveables use the SaveKey '{key}'; skipping one.");
            }
        }

        return [.. byKey.Select(pair => (pair.Key, pair.Value))];
    }

    private static ISaveable? AsSaveable(Node node)
    {
        return node as ISaveable
            ?? (
                node.HasMethod(ScriptSaveable.SaveMethod)
                && node.HasMethod(ScriptSaveable.LoadMethod)
                    ? new ScriptSaveable(node)
                    : null
            );
    }

    private static string? ResolveKey(ISaveable saveable)
    {
        if (saveable.SaveKey is { Length: > 0 } key)
        {
            return key;
        }

        if (saveable is Node node && node.IsInsideTree())
        {
            return node.GetPath();
        }

        GD.PushError($"SaveManager: {saveable} has no SaveKey and is not a node in the tree.");
        return null;
    }

    private string GetGlobalSlotPath(string slot)
    {
        return ProjectSettings.GlobalizePath(GetSlotPath(slot));
    }

    private string? TryGetGlobalSlotPath(string slot)
    {
        try
        {
            return GetGlobalSlotPath(slot);
        }
        catch (ArgumentException e)
        {
            GD.PushError($"SaveManager: {e.Message}");
            return null;
        }
    }

    // Reads every saveable into a copy of the held data, which it then replaces. Null, after
    // reporting the failure, when the slot name is invalid or a saveable throws.
    private PendingWrite? Collect(
        string slot,
        Godot.Collections.Dictionary<string, Variant>? metadata
    )
    {
        var data = _data.Duplicate();
        string path;
        try
        {
            path = GetGlobalSlotPath(slot);
            foreach (var (key, saveable) in CollectSaveables())
            {
                data[key] = saveable.Save();
            }
        }
        catch (Exception e)
        {
            Finish(slot, e);
            return null;
        }

        _data = data;
        var file = new Godot.Collections.Dictionary<string, Variant>
        {
            [FormatKey] = FileFormat,
            [VersionKey] = Version,
            [SavedAtKey] = DateTimeOffset.UtcNow.ToUnixTimeSeconds(),
            [MetadataKey] = metadata ?? [],
            [DataKey] = data,
        };
        return new PendingWrite(path, file, KeepBackup);
    }

    // On the main thread. The manager may have been freed while a background save ran.
    private bool Finish(string slot, Exception? error)
    {
        if (error is not null)
        {
            GD.PushError($"SaveManager: saving slot '{slot}' failed: {error}");
        }

        if (IsInstanceValid(this))
        {
            if (error is null)
            {
                EmitSignal(SignalName.Saved, slot);
            }
            else
            {
                EmitSignal(SignalName.SaveFailed, slot, error.Message);
            }
        }

        return error is null;
    }

    // The slot's file, or its backup when the file is unreadable.
    private Godot.Collections.Dictionary<string, Variant> ReadFile(string slot, string path)
    {
        try
        {
            return Decode(Body(File.ReadAllBytes(path)));
        }
        catch (Exception e) when (File.Exists(path + BackupSuffix))
        {
            GD.PushWarning(
                $"SaveManager: slot '{slot}' is unreadable ({e.Message}); loading its backup."
            );
            return Decode(Body(File.ReadAllBytes(path + BackupSuffix)));
        }
    }

    // The header fields, from the first line alone when the file has a header line.
    private Godot.Collections.Dictionary<string, Variant> ReadHeader(string path)
    {
        string? line;
        using (var reader = new StreamReader(path, Encoding.UTF8))
        {
            line = reader.ReadLine();
        }

        // A format 1 JSON save is one line holding everything, header fields included.
        return ParseHeader(line) ?? Decode(Body(File.ReadAllBytes(path)));
    }

    private static Godot.Collections.Dictionary<string, Variant>? ParseHeader(string? line)
    {
        using var json = new Json();
        if (string.IsNullOrEmpty(line) || json.Parse(line) != Error.Ok)
        {
            return null;
        }

        var value = Json.ToNative(json.Data);
        if (value.VariantType != Variant.Type.Dictionary)
        {
            return null;
        }

        var header = ToStringDictionary(value, "The header");
        return
            header.ContainsKey(VersionKey)
            && header.ContainsKey(SavedAtKey)
            && header.ContainsKey(MetadataKey)
            ? header
            : null;
    }

    // What Encode wrote: the bytes after the header line, or all of them in a format 1 file.
    private static byte[] Body(byte[] bytes)
    {
        var end = Array.IndexOf(bytes, (byte)'\n');
        if (end < 0)
        {
            return bytes;
        }

        var header = ParseHeader(Encoding.UTF8.GetString(bytes, 0, end));
        return header is null || header.ContainsKey(DataKey) ? bytes : bytes[(end + 1)..];
    }

    // Copies into a String-keyed dictionary, whether the source was typed or not.
    private static Godot.Collections.Dictionary<string, Variant> ToStringDictionary(
        Variant value,
        string what
    )
    {
        if (value.VariantType != Variant.Type.Dictionary)
        {
            throw new FormatException($"{what} is not a dictionary.");
        }

        var result = new Godot.Collections.Dictionary<string, Variant>();
        foreach (var (key, item) in value.AsGodotDictionary())
        {
            result[key.AsString()] = item;
        }

        return result;
    }

    // One save on its way to the disk; Run may be called on a worker thread.
    private sealed record PendingWrite(
        string TargetPath,
        Godot.Collections.Dictionary<string, Variant> Contents,
        bool KeepBackup
    )
    {
        // Null, or what went wrong.
        public Exception? Run(SaveManager manager)
        {
            try
            {
                var header = Contents.Duplicate();
                header.Remove(DataKey);
                var headerLine = Json.Stringify(Json.FromNative(header)) + "\n";
                Write([.. Encoding.UTF8.GetBytes(headerLine), .. manager.Encode(Contents)]);
                return null;
            }
            catch (Exception e)
            {
                return e;
            }
        }

        // Write and flush a temp file, then swap it in: a crash mid-write leaves the
        // previous save intact, and the swap keeps it as the backup.
        private void Write(byte[] bytes)
        {
            if (Path.GetDirectoryName(TargetPath) is { } directory)
            {
                Directory.CreateDirectory(directory);
            }

            var tempPath = TargetPath + TempSuffix;
            using (var stream = File.Create(tempPath))
            {
                stream.Write(bytes);
                stream.Flush(flushToDisk: true);
            }

            if (KeepBackup && File.Exists(TargetPath))
            {
                File.Replace(tempPath, TargetPath, TargetPath + BackupSuffix);
            }
            else
            {
                File.Move(tempPath, TargetPath, overwrite: true);
            }
        }
    }

    // A node saved through script methods instead of ISaveable, e.g. one written in GDScript.
    private sealed class ScriptSaveable(Node node) : ISaveable
    {
        public const string SaveMethod = "save";
        public const string LoadMethod = "load";
        private const string KeyProperty = "save_key";

        // The node's save_key when it has one, else its path.
        public string SaveKey =>
            node.Get(KeyProperty).AsString() is { Length: > 0 } key ? key
            : node.IsInsideTree() ? node.GetPath()
            : "";

        public Godot.Collections.Dictionary<string, Variant> Save()
        {
            return ToStringDictionary(node.Call(SaveMethod), $"{node.Name}.{SaveMethod}()");
        }

        public void Load(Godot.Collections.Dictionary<string, Variant> data)
        {
            node.Call(LoadMethod, data);
        }
    }
}
