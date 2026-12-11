#nullable enable

using System;
using System.IO;
using System.Text;
using Godot;

namespace Ouranos.Foundry.Features.Persistence.Utils;

/// <summary>
/// The layout of a save file on disk: a plain JSON header line, then the body an encoder
/// produced. Reads and writes it, without knowing what the data means or how it is encoded.
/// Touches no Godot object but the dictionaries it is given, so it runs on any thread.
/// </summary>
internal static class SaveFile
{
    // The layout of the file itself, as opposed to the game's data version.
    // 2 added the header line; a format 1 file is the body alone.
    public const int Format = 2;
    public const string BackupSuffix = ".bak";

    public const string FormatKey = "format";
    public const string VersionKey = "version";
    public const string SavedAtKey = "saved_at";
    public const string MetadataKey = "metadata";
    public const string DataKey = "data";

    private const string TempSuffix = ".tmp";

    /// <summary>
    /// Writes <paramref name="file"/> as a header line (everything but its data) followed by
    /// what <paramref name="encode"/> returns. The bytes go to a temp file that is flushed
    /// and then swapped in: a crash mid-write leaves the previous save intact, and with
    /// <paramref name="keepBackup"/> the swap keeps it as the backup.
    /// </summary>
    public static void Write(
        string path,
        Godot.Collections.Dictionary<string, Variant> file,
        Func<Godot.Collections.Dictionary<string, Variant>, byte[]> encode,
        bool keepBackup
    )
    {
        var header = file.Duplicate();
        header.Remove(DataKey);
        var headerLine = Json.Stringify(Json.FromNative(header)) + "\n";
        byte[] bytes = [.. Encoding.UTF8.GetBytes(headerLine), .. encode(file)];

        if (Path.GetDirectoryName(path) is { } directory)
        {
            Directory.CreateDirectory(directory);
        }

        var tempPath = path + TempSuffix;
        using (var stream = File.Create(tempPath))
        {
            stream.Write(bytes);
            stream.Flush(flushToDisk: true);
        }

        if (keepBackup && File.Exists(path))
        {
            File.Replace(tempPath, path, path + BackupSuffix);
        }
        else
        {
            File.Move(tempPath, path, overwrite: true);
        }
    }

    /// <summary>The whole file, decoded. Throws when it can't be read.</summary>
    public static Godot.Collections.Dictionary<string, Variant> Read(
        string path,
        Func<byte[], Godot.Collections.Dictionary<string, Variant>> decode
    )
    {
        return decode(Body(File.ReadAllBytes(path)));
    }

    /// <summary>The header fields, from the first line alone when the file has a header line.</summary>
    public static Godot.Collections.Dictionary<string, Variant> ReadHeader(
        string path,
        Func<byte[], Godot.Collections.Dictionary<string, Variant>> decode
    )
    {
        string? line;
        using (var reader = new StreamReader(path, Encoding.UTF8))
        {
            line = reader.ReadLine();
        }

        // A format 1 JSON save is one line holding everything, header fields included.
        return ParseHeader(line) ?? Read(path, decode);
    }

    /// <summary>Copies into a String-keyed dictionary, whether the source was typed or not.</summary>
    public static Godot.Collections.Dictionary<string, Variant> ToStringDictionary(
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

    // What the encoder wrote: the bytes after the header line, or all of them in a format 1 file.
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
}
