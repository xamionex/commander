using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;

namespace Commander
{
    /// <summary>Tests for the parts of the mods that need no game. Run with dotnet run --project mods/tests.</summary>
    internal static class Program
    {
        private static int _failed;

        private static void Check(string what, bool works)
        {
            Console.WriteLine((works ? "ok      " : "FAILED  ") + what);
            if (!works) _failed++;
        }

        private static int Main()
        {
            Json();
            Requests();
            SaveCopies();
            Console.WriteLine(_failed == 0 ? "Everything works" : _failed + " failed");
            return _failed == 0 ? 0 : 1;
        }

        private static Request Parse(string json) { return new Request(MiniJson.AsObject(MiniJson.Parse(json))); }

        private static void Json()
        {
            var text = JsonWriter.Write(JsonWriter.Obj("b", 1.5, "a", "x\"\n", "list", new[] { 1, 2 }, "none", null, "on", true));
            Check("JSON is written with sorted keys", text == "{\"a\":\"x\\\"\\n\",\"b\":1.5,\"list\":[1,2],\"none\":null,\"on\":true}");
            Check("JSON is read back the same", JsonWriter.Write(MiniJson.Parse(text)) == text);
        }

        private static void Requests()
        {
            var request = Parse("{\"count\":1e12,\"less\":-5,\"name\":\"x\",\"half\":2.9,\"items\":[{\"name\":\"a\"},7,{\"name\":\"b\"}]}");
            Check("numbers stay in their limits", request.Whole("count", 1, 999) == 999 && request.Whole("less", 0, 10) == 0);
            Check("half items are rounded down", request.Whole("half", 1, 99) == 2);
            Check("a missing number is the smallest one", request.Whole("nothing", 1, 99) == 1);
            Check("a missing text is empty", request.Text("nothing") == "" && !request.Has("nothing"));
            Check("only objects of a list count", string.Join(",", request.List("items").Select(i => i.Text("name"))) == "a,b");
        }

        private static void SaveCopies()
        {
            var home = Path.Combine(Path.GetTempPath(), "commander-tests-" + Guid.NewGuid().ToString("N"));
            try
            {
                var saves = Path.Combine(home, "savedata");
                Directory.CreateDirectory(saves);
                var save = Path.Combine(saves, "dat3.slv");
                Check("a save that is not there yet is no problem", SaveBackup.Make(save) == null);
                File.WriteAllText(save, "first");
                var copy = SaveBackup.Make(save);
                Check("the copy is next to savedata, not inside", copy != null && Path.GetDirectoryName(copy) == Path.Combine(home, "Commander backups"));
                Check("the copy is the same", copy != null && File.ReadAllText(copy) == "first");
                Check("the same save is not copied twice", SaveBackup.Make(save) == null);
                Check("without savedata the copies go beside the save", SaveBackup.FolderFor(Path.Combine(home, "SaltAndSanctuary", "dat0.slv")) == Path.Combine(home, "SaltAndSanctuary", "Commander backups"));

                var folder = SaveBackup.FolderFor(save);
                File.Delete(copy);
                for (int i = 0; i < 14; i++) File.WriteAllText(Path.Combine(folder, "dat3 2020-01-01 00-00-" + i.ToString("00") + ".slv"), i.ToString());
                File.WriteAllText(Path.Combine(folder, "dat30 2019-01-01 00-00-00.slv"), "other slot");
                SaveBackup.Make(save);
                var left = Directory.GetFiles(folder, "dat3 *.slv").Select(Path.GetFileName).OrderBy(f => f, StringComparer.Ordinal).ToArray();
                Check("the newest 10 copies stay", left.Length == 10 && left[0] == "dat3 2020-01-01 00-00-05.slv");
                Check("copies of other slots stay", File.Exists(Path.Combine(folder, "dat30 2019-01-01 00-00-00.slv")));

                Directory.Delete(folder, true);
                File.WriteAllText(folder, "a file where the folder should be");
                bool refused = false;
                try { SaveBackup.Make(save); }
                catch (IOException) { refused = true; }
                Check("a copy that fails is reported", refused);
            }
            finally
            {
                Directory.Delete(home, true);
            }
        }
    }
}
