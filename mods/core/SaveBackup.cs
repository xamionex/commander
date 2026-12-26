using System;
using System.IO;
using System.Linq;

namespace Commander
{
    /// <summary>Copies the save file of a character before Commander changes it. Keeps the newest few copies of every slot.</summary>
    internal static class SaveBackup
    {
        public const string FolderName = "Commander backups";
        private const int Keep = 10;

        /// <summary>
        /// The copies go next to a savedata folder, or into a folder beside the save when the game has no savedata folder.
        /// Steam Cloud syncs at most 50 files for Salt and Sacrifice and counts everything in savedata, so they must stay out of it.
        /// </summary>
        public static string FolderFor(string save)
        {
            var saves = Path.GetDirectoryName(Path.GetFullPath(save));
            bool inSaveData = string.Equals(Path.GetFileName(saves), "savedata", StringComparison.OrdinalIgnoreCase);
            return Path.Combine(inSaveData ? Path.GetDirectoryName(saves) : saves, FolderName);
        }

        /// <summary>
        /// Returns the new copy, or null when there is nothing new to copy.
        /// Throws when the save can't be copied, because then nothing should be changed.
        /// </summary>
        public static string Make(string save)
        {
            if (save == null || !File.Exists(save)) return null;
            var folder = FolderFor(save);
            Directory.CreateDirectory(folder);
            var slot = Path.GetFileNameWithoutExtension(save);
            // The names have the date in them, so sorting by name sorts by age.
            var copies = Directory.GetFiles(folder, slot + " *.slv").OrderBy(f => f, StringComparer.Ordinal).ToList();
            var data = File.ReadAllBytes(save);
            if (copies.Count > 0 && File.ReadAllBytes(copies.Last()).SequenceEqual(data)) return null;
            var copy = Path.Combine(folder, slot + " " + DateTime.Now.ToString("yyyy-MM-dd HH-mm-ss") + ".slv");
            File.WriteAllBytes(copy, data);
            copies.Add(copy);
            foreach (var old in copies.Take(copies.Count - Keep)) File.Delete(old);
            return copy;
        }
    }
}
