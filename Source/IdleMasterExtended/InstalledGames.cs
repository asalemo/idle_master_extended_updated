using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Security;
using System.Text.RegularExpressions;
using Microsoft.Win32;

namespace IdleMasterExtended
{
    internal static class InstalledGames
    {
        private static readonly Regex Fields = new Regex(@"^\s*""(?<key>path|appid|name|StateFlags)""\s+""(?<value>(?:\\.|[^""\\])*)""", RegexOptions.Multiline | RegexOptions.IgnoreCase);

        private static bool Unavailable(Exception ex)
        {
            return ex is IOException || ex is UnauthorizedAccessException || ex is SecurityException;
        }

        internal static List<Badge> Scan() => Scan(requireComplete: false);

        internal static int[] ReadIndexedApps(string section)
        {
            var apps = Regex.Match(section, @"(?i)""apps""\s*\{(?<list>[^{}]*)\}");
            if (!apps.Success) return null;
            return Regex.Matches(apps.Groups["list"].Value, @"(?m)^\s*""(\d+)""\s+""\d+""")
                .Cast<Match>().Select(match => int.Parse(match.Groups[1].Value)).ToArray();
        }

        internal static List<Badge> Scan(bool requireComplete, ISet<int> unavailable = null)
        {
            string steam = Registry.GetValue(@"HKEY_CURRENT_USER\Software\Valve\Steam", "SteamPath", null) as string
                ?? Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.ProgramFilesX86), "Steam");
            var libraries = new Dictionary<string, string>(StringComparer.OrdinalIgnoreCase) { [steam] = null };
            try
            {
                string config = File.ReadAllText(Path.Combine(steam, "steamapps", "libraryfolders.vdf"));
                var paths = Fields.Matches(config).Cast<Match>()
                    .Where(field => string.Equals(field.Groups["key"].Value, "path", StringComparison.OrdinalIgnoreCase)).ToList();
                for (int i = 0; i < paths.Count; i++)
                {
                    var path = paths[i];
                    int end = i + 1 == paths.Count ? config.Length : paths[i + 1].Index;
                    libraries[path.Groups["value"].Value.Replace(@"\\", @"\")] =
                        requireComplete ? config.Substring(path.Index, end - path.Index) : null;
                }
            }
            catch (Exception ex) when (!requireComplete && Unavailable(ex)) { /* The default library may still be available. */ }

            var games = new Dictionary<int, Badge>();
            foreach (var library in libraries)
            {
                string[] files;
                try { files = Directory.GetFiles(Path.Combine(library.Key, "steamapps"), "appmanifest_*.acf"); }
                catch (Exception ex) when (unavailable != null && library.Value != null &&
                    (ex is DirectoryNotFoundException || ex is DriveNotFoundException))
                {
                    // A disconnected library can still have installed games. Exclude its last known entries.
                    var indexed = ReadIndexedApps(library.Value);
                    if (indexed == null) throw;
                    unavailable.UnionWith(indexed);
                    continue;
                }
                catch (Exception ex) when (!requireComplete && Unavailable(ex)) { continue; }

                foreach (string file in files)
                {
                    string text;
                    try { text = File.ReadAllText(file); }
                    catch (Exception ex) when (!requireComplete && Unavailable(ex)) { continue; }
                    int id = 0, flags = 0;
                    bool hasFlags = false;
                    string name = null;
                    foreach (Match field in Fields.Matches(text))
                    {
                        string value = field.Groups["value"].Value;
                        switch (field.Groups["key"].Value.ToLowerInvariant())
                        {
                            case "appid": int.TryParse(value, out id); break;
                            case "stateflags": hasFlags = int.TryParse(value, out flags); break;
                            case "name": name = value.Replace("\\\"", "\""); break;
                        }
                    }
                    if (requireComplete && (id <= 0 || !hasFlags))
                        throw new InvalidDataException("A Steam app manifest did not report installation state.");
                    if (id > 0 && (flags & 4) != 0 && (requireComplete || !string.IsNullOrWhiteSpace(name)))
                        games[id] = new Badge { AppId = id, Name = name };
                }
            }
            return games.Values.OrderBy(b => b.Name, StringComparer.CurrentCultureIgnoreCase).ToList();
        }
    }
}
