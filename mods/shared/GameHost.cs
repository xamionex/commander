using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;

namespace Commander
{
    /// <summary>Someone who plays on this PC.</summary>
    internal sealed class Person
    {
        public readonly int Id;
        public readonly string Name;
        public readonly Player Player;
        public readonly Character Character;

        public Person(int id, string name, Player player, Character character)
        {
            Id = id;
            Name = string.IsNullOrEmpty(name) ? "Player " + (id + 1) : name;
            Player = player;
            Character = character;
        }
    }

    /// <summary>
    /// Takes the wishes of the app and carries them out in the running game.
    /// Every wish goes through Do, which refuses it when no save is loaded and copies the save before the first change.
    /// The parts that differ between the games are in Api and the other classes of each game.
    /// </summary>
    internal sealed class GameHost
    {
        private const double ReportSeconds = 0.1, KeyCheckSeconds = 5;
        private const int MaxMessages = 6, MaxShown = 80;

        public static GameHost Instance;

        public readonly LiveLink Link;
        private readonly Action<string> _log;
        private readonly Dictionary<string, Func<Person, Request, string>> _commands = new Dictionary<string, Func<Person, Request, string>>();
        private readonly List<KeyValuePair<string, double>> _messages = new List<KeyValuePair<string, double>>();
        /// <summary>Players whose save was copied since the world was entered.</summary>
        private readonly HashSet<int> _copied = new HashSet<int>();
        private readonly ItemGiver _items;
        private readonly BagKeeper _bag;
        private readonly KitKeeper _kits;
        private readonly UsedKeys _usedKeys;
        /// <summary>The player that the app shows. Kits given with a key go to them too.</summary>
        private int _watched = -1;
        private bool _inWorld;
        /// <summary>An app has connected and does not know the items yet.</summary>
        private bool _newApp;
        private string _sentState;
        private double _nextReport, _nextKeyCheck;

        public GameHost(string folder, Action<string> log)
        {
            Instance = this;
            _log = log;
            _items = new ItemGiver(this);
            _bag = new BagKeeper(this, _items);
            _kits = new KitKeeper(this, Path.Combine(folder, "kits.json"));
            _usedKeys = new UsedKeys(this, Path.Combine(folder, "keys.json"));
            _commands["give"] = _items.Give;
            _commands["change"] = _bag.Change;
            _commands["take"] = _bag.Take;
            Directory.CreateDirectory(folder);
            Link = new LiveLink(Path.Combine(folder, "link.json"), log);
            Link.Start();
            _kits.Load();
        }

        /// <summary>Called on every frame, also in menus.</summary>
        public void Frame()
        {
            bool inWorld = Api.SaveLoaded;
            if (_inWorld && !inWorld) LeaveWorld();
            if (!_inWorld && inWorld) EnterWorld();
            _inWorld = inWorld;
            for (var message = Link.Receive(); message != null; message = Link.Receive()) OnMessage(message);
            _kits.Update(Watched);
            if (Now < _nextReport) return;
            _nextReport = Now + ReportSeconds;
            SendState(false);
            if (!Api.Ready) return;
            if (_newApp) SendLists();
            else if (Link.Connected) _bag.Send(Watched);
            if (Now < _nextKeyCheck) return;
            _nextKeyCheck = Now + KeyCheckSeconds;
            _usedKeys.Send(false);
        }

        private Person Watched
        {
            get
            {
                var people = Api.NotReady() == null ? Api.People() : new List<Person>();
                return people.FirstOrDefault(p => p.Id == _watched) ?? people.FirstOrDefault();
            }
        }

        private void EnterWorld()
        {
            _items.Forget();
            if (Link.Connected && !_newApp) _items.Send(false);
        }

        private void SendLists()
        {
            _newApp = false;
            _items.Send(true);
            _usedKeys.Send(true);
            _bag.Forget();
        }

        private void LeaveWorld()
        {
            _copied.Clear();
            _messages.Clear();
        }

        private void OnMessage(Dictionary<string, object> message)
        {
            var request = new Request(message);
            switch (request.Text("type"))
            {
                case "hello":
                    SendState(true);
                    _newApp = true;
                    break;
                case "watch": _watched = request.Whole("player", 0, 3); break;
                case "kits": _kits.Load(); break;
                case "do":
                    bool done = Do(request.Text("what"), request.Whole("player", 0, 3), request, out string answer);
                    Link.Send(JsonWriter.Obj("type", "done", "id", request.Number("id", 0, int.MaxValue), "ok", done, "text", answer));
                    break;
            }
        }

        /// <summary>The only way to change something in the game. Returns whether it worked and what to tell the player.</summary>
        public bool Do(string what, int player, Request request, out string answer)
        {
            try
            {
                if (!_commands.TryGetValue(what, out var command)) throw new Refusal("This version of the mod can't do that");
                var reason = Api.NotReady();
                if (reason != null) throw new Refusal(reason);
                var person = Api.People().FirstOrDefault(p => p.Id == player) ?? throw new Refusal("This player is not in the game");
                CopySave(person);
                answer = command(person, request);
                return true;
            }
            catch (Refusal refusal)
            {
                answer = refusal.Message;
                return false;
            }
            catch (Exception e)
            {
                Log("Something went wrong with " + what + ": " + e);
                answer = "This did not work, the log has more about it";
                return false;
            }
        }

        private void CopySave(Person person)
        {
            if (_copied.Contains(person.Id)) return;
            try
            {
                var copy = SaveBackup.Make(Api.SaveFile(person.Player));
                if (copy != null) Log("Copied the save of " + person.Name + " to " + copy);
            }
            catch (Exception e) when (e is IOException || e is UnauthorizedAccessException)
            {
                throw new Refusal("Your save could not be copied, so nothing was changed: " + e.Message);
            }
            _copied.Add(person.Id);
        }

        private void SendState(bool always)
        {
            var people = Api.SaveLoaded ? Api.People() : new List<Person>();
            var state = JsonWriter.Obj("type", "state", "game", Api.Game, "version", PluginInfo.PluginVersion,
                "why_not", Api.NotReady() ?? "",
                "players", people.Select(p => JsonWriter.Obj("id", p.Id, "name", p.Name)).ToArray());
            var text = JsonWriter.Write(state);
            if (!always && text == _sentState) return;
            _sentState = text;
            Link.Send(state);
        }

        public void Log(string message)
        {
            _log(message);
            Link?.Send(JsonWriter.Obj("type", "log", "text", message));
        }

        /// <summary>Show a line on the screen of the game.</summary>
        public void Show(string text, double seconds)
        {
            // The game fonts only have these characters for sure, and more than this is wider than the screen.
            text = new string(text.Select(c => c >= ' ' && c <= '~' ? c : '?').ToArray());
            if (text.Length > MaxShown) text = text.Substring(0, MaxShown - 3) + "...";
            _messages.RemoveAll(m => m.Key == text);
            if (_messages.Count >= MaxMessages) _messages.RemoveAt(0);
            _messages.Add(new KeyValuePair<string, double>(text, Now + seconds));
        }

        public void Draw()
        {
            _messages.RemoveAll(m => m.Value <= Now);
            if (_messages.Count > 0) Api.DrawLines(_messages.Select(m => m.Key).ToArray());
        }

        private static double Now { get { return System.Diagnostics.Stopwatch.GetTimestamp() / (double)System.Diagnostics.Stopwatch.Frequency; } }
    }
}
