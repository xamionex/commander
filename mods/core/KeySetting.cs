using System;
using System.Linq;

namespace Commander
{
    /// <summary>A key that the game or another mod reacts to.</summary>
    public sealed class KeyUse
    {
        public string Key = "";
        /// <summary>What it does. Empty when nobody knows, and then it is not sure that it does anything.</summary>
        public string What = "";
        public string By = "";
    }

    /// <summary>Reads keys out of the settings of other mods.</summary>
    public static class KeySetting
    {
        /// <summary>
        /// The key in this value, or null when it is not a key setting. A setting that is empty or switched off has the key "".
        /// So does a combination like Shift and T, because a kit has a single key and never gets in its way.
        /// There are two formats: "LeftShift|T|-28|-17|1" is keyboard modifier, key, controller modifier, button and on or off.
        /// The other one has only key names, like "F4" or "LeftControl + M".
        /// </summary>
        /// <param name="aboutKeys">Whether the setting says that it is about keys. A word like "Left" alone could mean anything.</param>
        public static string Parse(string value, bool aboutKeys, Func<string, bool> isKey)
        {
            bool Known(string name) { return IsNone(name) || isKey(name); }

            var parts = value.Split('|').Select(p => p.Trim()).ToArray();
            if (parts.Length == 4 || parts.Length == 5)
            {
                if (!Known(parts[0]) || !Known(parts[1]) || !int.TryParse(parts[2], out _) || !int.TryParse(parts[3], out _)) return null;
                bool off = parts.Length == 5 && parts[4] == "0";
                return off || !IsNone(parts[0]) || IsNone(parts[1]) ? "" : parts[1];
            }
            var names = value.Split('+').Select(p => p.Trim()).ToArray();
            if (!aboutKeys || !names.All(Known)) return null;
            return names.Length > 1 || IsNone(names[0]) ? "" : names[0];
        }

        private static bool IsNone(string name) { return name.Length == 0 || name == "0" || name.Equals("none", StringComparison.OrdinalIgnoreCase); }
    }
}
