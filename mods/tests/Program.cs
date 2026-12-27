using System;
using System.Collections.Generic;
using System.Globalization;
using System.IO;
using System.Linq;
using System.Net.Sockets;
using System.Text;
using System.Threading;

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
            Reports();
            KeySettings();
            Ground();
            SaveCopies();
            Kept();
            Connection();
            Console.WriteLine(_failed == 0 ? "Everything works" : _failed + " failed");
            return _failed == 0 ? 0 : 1;
        }

        private static bool Throws<T>(Action action) where T : Exception
        {
            try { action(); }
            catch (T) { return true; }
            return false;
        }

        private static Request Parse(string json) { return new Request(MiniJson.AsObject(MiniJson.Parse(json))); }

        private static void Json()
        {
            var text = JsonWriter.Write(JsonWriter.Obj("b", 1.5, "a", "x\"\n", "list", new[] { 1, 2 }, "none", null, "on", true));
            Check("JSON is written with sorted keys", text == "{\"a\":\"x\\\"\\n\",\"b\":1.5,\"list\":[1,2],\"none\":null,\"on\":true}");
            Check("JSON is read back the same", JsonWriter.Write(MiniJson.Parse(text)) == text);
            Check("endless brackets are refused", Throws<FormatException>(() => MiniJson.Parse(new string('[', 1000000))));
            Check("many short lists are fine", MiniJson.AsArray(MiniJson.Parse("[" + string.Join(",", Enumerable.Repeat("[[1]]", 1000)) + "]")).Count == 1000);
        }

        private static void Kept()
        {
            var all = new KeptEffects();
            var kept = all.Enter("dat1", "A", 100);
            kept.Keep(3, KeptBy.UntilDeath);
            kept.Keep(5, KeptBy.Persistent);
            Check("an effect is kept the way it was given last", kept.How(3) == KeptBy.UntilDeath && kept.How(5) == KeptBy.Persistent && kept.How(4) == "");
            Check("an unknown way is refused", Throws<Refusal>(() => kept.Keep(4, "x")));
            Check("death ends only what lasts until death", kept.EndUntilDeath() && kept.All.SequenceEqual(new[] { 5 }) && !kept.EndUntilDeath());
            kept.Keep(3, KeptBy.UntilDeath);
            var text = all.Write();
            Check("only persistent effects are written", !text.Contains("\"id\":3") && text.Contains("\"id\":5"));
            KeptEffects Read() { var read = new KeptEffects(); read.Read(text); return read; }
            Check("they come back for the same character", Read().Enter("dat1", "A", 100).Lasting.SequenceEqual(new[] { 5 }) && Read().Enter("dat1", "A", 5000).All.Length == 1);
            Check("a new character in the same slot has none", Read().Enter("dat1", "B", 200).All.Length == 0 && Read().Enter("dat1", "A", 0).All.Length == 0);
            Check("another slot has none", Read().Enter("dat2", "A", 200).All.Length == 0);
            kept.End(5);
            Check("a cleared effect is not written", !all.Write().Contains("dat1"));
            Check("a broken file is noticed", Throws<FormatException>(() => new KeptEffects().Read("[]")));
        }

        private static void Requests()
        {
            var request = Parse("{\"count\":1e12,\"less\":-5,\"name\":\"x\",\"half\":2.9,\"items\":[{\"name\":\"a\"},7,{\"name\":\"b\"}]}");
            Check("numbers stay in their limits", request.Whole("count", 1, 999) == 999 && request.Whole("less", 0, 10) == 0);
            Check("half items are rounded down", request.Whole("half", 1, 99) == 2);
            Check("a missing number is the smallest one", request.Whole("nothing", 1, 99) == 1);
            Check("a missing text is empty", request.Text("nothing") == "" && !request.Has("nothing"));
            var odd = Parse("{\"text\":\"5\",\"flag\":true,\"none\":null}");
            Check("what is no number is refused", Throws<Refusal>(() => odd.Whole("text", 1, 99)) && Throws<Refusal>(() => odd.Whole("flag", 0, 1)));
            Check("null is the same as missing", !odd.Has("none") && odd.Whole("none", 1, 99) == 1);
            Check("only objects of a list count", string.Join(",", request.List("items").Select(i => i.Text("name"))) == "a,b");
        }

        private static string Report(params (string title, int asked, Given given)[] items)
        {
            var report = new GiveReport();
            foreach (var item in items) report.Add(item.title, item.asked, item.given);
            return (report.Any ? "" : "refused: ") + report;
        }

        private static void Reports()
        {
            Check("one item", Report(("Axe", 1, new Given { Bag = 1 })) == "Gave Axe");
            Check("several of one", Report(("Axe", 5, new Given { Bag = 5 })) == "Gave 5x Axe");
            Check("into storage", Report(("Axe", 5, new Given { Stored = 5 })) == "Put 5x Axe into storage");
            Check("some of them in storage", Report(("Firebomb", 99, new Given { Bag = 10, Stored = 89 })) == "Gave 99x Firebomb, 89 of them are in storage");
            Check("fewer than asked", Report(("Axe", 5, new Given { Bag = 3, Why = "your bag is full" })) == "Gave 3x Axe. Not everything worked: only 3 of 5 Axe (your bag is full)");
            Check("a higher level", Report(("Flask", 1, new Given { NewLevel = 8, Why = "you can't carry more than 3" })) == "Flask is now level 8");
            Check("nothing", Report(("Key", 1, new Given { Why = "you already have it" })) == "refused: Nothing was given. Key (you already have it)");
            Check("many items", Report(("A", 1, new Given { Bag = 1 }), ("B", 1, new Given { Bag = 1 }), ("Key", 1, new Given { Why = "you already have it" }))
                == "Gave 2 different items. Not everything worked: Key (you already have it)");
            var many = Enumerable.Range(1, 6).Select(i => ("K" + i, 1, new Given { Why = "x" })).ToArray();
            Check("a long list is cut", Report(many) == "refused: Nothing was given. K1 (x), K2 (x), K3 (x), K4 (x) and 2 more");
        }

        private static void KeySettings()
        {
            var keys = new HashSet<string> { "LeftShift", "LeftControl", "T", "F4", "Left" };
            string Read(string value, bool aboutKeys = true) { return KeySetting.Parse(value, aboutKeys, keys.Contains); }
            Check("a single key is found", Read("F4") == "F4" && Read("|F4|-28|-17|1", false) == "F4" && Read("None|T|0|0") == "T");
            Check("combinations are no single key", Read("LeftControl + T") == "" && Read("LeftShift|T|-28|-17|1") == "");
            Check("a setting that is off has no key", Read("") == "" && Read("None") == "" && Read("|F4|-28|-17|0") == "");
            Check("other settings are no keys", Read("fast") == null && Read("Left", false) == null && Read("a|b|c|d") == null);
        }

        /// <summary>Flat ground at height 1000, with walls, a cliff and a door where a test wants them.</summary>
        private static List<FreeGround.Spot> Spots(int count, bool right = true, float rightWall = float.MaxValue, float leftWall = float.MinValue, float cliff = float.MaxValue, float door = float.MaxValue, float reach = 0f)
        {
            return FreeGround.Find(500f, 1000f, right, count, reach, (x, y) => x >= rightWall || x <= leftWall, (x, y) => x >= cliff ? 5000f : 1000f, (x, y) => x >= door ? 2 : 0);
        }

        private static void Ground()
        {
            var spots = Spots(3);
            Check("new monsters stand in front with space between them", spots.Count == 3 && spots[0].X > 700f && spots[1].X - spots[0].X >= 90f && spots[2].X > spots[1].X);
            Check("looking left puts them on the left", Spots(2, false).All(s => s.X < 300f));
            Check("with a wall in front they stand behind", Spots(2, rightWall: 600f).All(s => s.X < 300f));
            Check("nobody is put below a cliff", Spots(5, cliff: 900f).All(s => s.X < 900f && s.Y == 1000f));
            Check("nobody is put on the other side of a door", Spots(5, door: 900f).All(s => s.X > 700f && s.X < 900f));
            Check("right in front of a door they stand behind", Spots(2, door: 520f).All(s => s.X < 300f));
            Check("little room means several on one spot", Spots(5, cliff: 900f).Count == 5);
            var narrow = Spots(2, rightWall: 600f, leftWall: 400f);
            Check("without any room they stand at the player", narrow.Count == 2 && narrow.All(s => s.X == 500f && s.Y == 1000f));
            Check("a big one has more distance", Spots(1, reach: 300f)[0].X >= 860f);
            Check("but it is still near enough to notice the player", Spots(1, reach: 900f)[0].X < 1000f);
            Check("with little room in front it stands behind", Spots(1, rightWall: 800f, reach: 300f)[0].X <= 140f);
            Check("with little room everywhere it comes as near as others", Math.Abs(Spots(1, rightWall: 800f, leftWall: 200f, reach: 300f)[0].X - 724f) <= 32f);
            var stairs = FreeGround.Find(500f, 1000f, true, 1, 0f, (x, y) => false, (x, y) => 1000f - (x - 500f) / 2f, (x, y) => 0);
            Check("the ground can go up", stairs[0].Y < 900f);
        }

        private static void SaveCopies()
        {
            var home = Path.Combine(Path.GetTempPath(), "commander-tests-" + Guid.NewGuid().ToString("N"));
            try
            {
                var saves = Path.Combine(home, "savedata");
                Directory.CreateDirectory(saves);
                var save = Path.Combine(saves, "dat3.slv");
                var first = Encoding.UTF8.GetBytes("first");
                var copy = SaveBackup.Make(save, first);
                Check("the copy is next to savedata, not inside", copy != null && Path.GetDirectoryName(copy) == Path.Combine(home, "Commander backups"));
                Check("the copy is the same", copy != null && File.ReadAllText(copy) == "first");
                Check("the same save is not copied twice", SaveBackup.Make(save, first) == null);
                Check("nothing else is left behind", Directory.GetFiles(Path.GetDirectoryName(copy)).Length == 1);
                Check("without savedata the copies go beside the save", SaveBackup.FolderFor(Path.Combine(home, "SaltAndSanctuary", "dat0.slv")) == Path.Combine(home, "SaltAndSanctuary", "Commander backups"));

                var folder = SaveBackup.FolderFor(save);
                File.Delete(copy);
                for (int i = 0; i < 14; i++) File.WriteAllText(Path.Combine(folder, "dat3 2020-01-01 00-00-" + i.ToString("00") + ".slv"), i.ToString());
                File.WriteAllText(Path.Combine(folder, "dat30 2019-01-01 00-00-00.slv"), "other slot");
                // Thailand counts the years from another one, and the names have to stay in order.
                CultureInfo.CurrentCulture = new CultureInfo("th-TH");
                copy = SaveBackup.Make(save, first);
                CultureInfo.CurrentCulture = CultureInfo.InvariantCulture;
                Check("the date is the same in every country", Path.GetFileName(copy).StartsWith("dat3 " + DateTime.Now.Year + "-"));
                var left = Directory.GetFiles(folder, "dat3 *.slv").Select(Path.GetFileName).OrderBy(f => f, StringComparer.Ordinal).ToArray();
                Check("the newest 10 copies stay", left.Length == 10 && left[0] == "dat3 2020-01-01 00-00-05.slv");
                Check("copies of other slots stay", File.Exists(Path.Combine(folder, "dat30 2019-01-01 00-00-00.slv")));

                Directory.Delete(folder, true);
                File.WriteAllText(folder, "a file where the folder should be");
                Check("a copy that fails is reported", Throws<IOException>(() => SaveBackup.Make(save, first)));
            }
            finally
            {
                Directory.Delete(home, true);
            }
        }

        /// <summary>The other end of the connection.</summary>
        private sealed class App : IDisposable
        {
            private readonly TcpClient _client;
            private readonly StreamReader _reader;

            public App(int port, string token)
            {
                _client = new TcpClient("127.0.0.1", port);
                _client.GetStream().ReadTimeout = 3000;
                _reader = new StreamReader(_client.GetStream());
                Send(JsonWriter.Write(JsonWriter.Obj("token", token)));
            }

            public void Send(string line)
            {
                var writer = new StreamWriter(_client.GetStream()) { NewLine = "\n" };
                writer.WriteLine(line);
                writer.Flush();
            }

            /// <summary>The next line, or null when the mod has closed the connection.</summary>
            public string Line() { return _reader.ReadLine(); }

            public void Dispose() { _client.Dispose(); }
        }

        /// <summary>What the mod gets next from the app.</summary>
        private static string Next(LiveLink link)
        {
            Dictionary<string, object> message = null;
            SpinWait.SpinUntil(() => (message = link.Receive()) != null, 3000);
            return MiniJson.Str(MiniJson.Field(message, "type"));
        }

        private static void Connection()
        {
            var file = Path.GetTempFileName();
            try
            {
                var link = new LiveLink(file, Console.WriteLine);
                link.Start();
                var info = Parse(File.ReadAllText(file));
                int port = info.Whole("port", 0, 65535);
                using (var stranger = new App(port, "guess")) Check("without the token the connection ends", stranger.Line() == null && !link.Connected);
                using var first = new App(port, info.Text("token"));
                Check("the mod hears about the app", Next(link) == "hello" && link.Connected);
                link.Send(JsonWriter.Obj("type", "state"));
                first.Send("{\"type\":\"do\"}");
                Check("messages arrive on both sides", first.Line() == "{\"type\":\"state\"}" && Next(link) == "do");
                using var second = new App(port, info.Text("token"));
                Check("the newest app wins", Next(link) == "hello" && first.Line() == null);
                link.End(JsonWriter.Obj("why_not", "broken"));
                link.Send(JsonWriter.Obj("type", "state"));
                Check("after the end the app hears why", second.Line() == "{\"why_not\":\"broken\"}");
                using var third = new App(port, info.Text("token"));
                Check("an app that connects later hears it too, and nothing else is sent", second.Line() == null && third.Line() == "{\"why_not\":\"broken\"}");
            }
            finally
            {
                File.Delete(file);
            }
        }
    }
}
