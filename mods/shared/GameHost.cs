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

        /// <summary>Why nothing can be done with a dead character, or null.</summary>
        public string WhyDead { get { return Character.hp <= 0f || Character.dyingFrame > 0f ? "Not while " + (Id == Api.MainPlayer ? "you are" : Name + " is") + " dead" : null; } }
    }

    /// <summary>Something that the app can ask for.</summary>
    internal sealed class Wish
    {
        /// <summary>Does it and returns what to tell the player.</summary>
        public readonly Func<Person, Request, string> Run;
        /// <summary>Why this one can't be done right now while others can, or null.</summary>
        public Func<string> WhyNot = () => null;
        /// <summary>Changes nothing in the game.</summary>
        public bool OnlyLooks;

        public Wish(Func<Person, Request, string> run) { Run = run; }
    }

    /// <summary>
    /// Takes the wishes of the app and carries them out in the running game.
    /// Every wish goes through Do, which refuses it when no save is loaded and copies the save before the first change.
    /// The parts that differ between the games are in Api and the other classes of each game.
    /// </summary>
    internal sealed class GameHost
    {
        private const double ReportSeconds = 0.1, SlowReportSeconds = 1, KeyCheckSeconds = 5;
        private const int MaxMessages = 6, MaxShown = 80;

        public static GameHost Instance;

        public readonly LiveLink Link;
        private readonly Action<string> _log;
        private readonly Dictionary<string, Wish> _wishes;
        private readonly List<KeyValuePair<string, double>> _messages = new List<KeyValuePair<string, double>>();
        /// <summary>Saves that were copied since the world was entered.</summary>
        private readonly HashSet<string> _copied = new HashSet<string>();
        private readonly ItemGiver _items;
        private readonly BagKeeper _bag;
        private readonly KitKeeper _kits;
        private readonly MonsterKeeper _monsters;
        private readonly EffectKeeper _keeper;
        private readonly EffectGiver _effects;
        private readonly Traveler _travel;
        private readonly UsedKeys _usedKeys;
        /// <summary>The player that the app shows. Kits given with a key go to them too.</summary>
        private int _watched = -1;
        private bool _inWorld;
        /// <summary>An app has connected and does not know the items yet.</summary>
        private bool _newApp;
        private string _sentState;
        private double _nextReport, _nextSlowReport, _nextKeyCheck;

        public GameHost(string folder, Action<string> log)
        {
            Instance = this;
            _log = log;
            _items = new ItemGiver(this);
            _bag = new BagKeeper(this, _items);
            _kits = new KitKeeper(this, Path.Combine(folder, "kits.json"));
            _monsters = new MonsterKeeper(this);
            _keeper = new EffectKeeper(this, Path.Combine(folder, "effects.json"));
            _effects = new EffectGiver(this, _keeper);
            _travel = new Traveler(this);
            _usedKeys = new UsedKeys(this, Path.Combine(folder, "keys.json"));
            _wishes = new Dictionary<string, Wish>
            {
                ["give"] = new Wish(_items.Give),
                ["change"] = new Wish(_bag.Change),
                ["take"] = new Wish(_bag.Take),
                ["spawn"] = new Wish(_monsters.Spawn) { WhyNot = WhyNoMonsters },
                ["kill"] = new Wish(_monsters.Kill) { WhyNot = WhyNoMonsters },
                ["effect"] = new Wish(_effects.Give),
                ["clear"] = new Wish(_effects.Clear),
                ["travel"] = new Wish(_travel.Go) { WhyNot = Traveler.WhyNot },
                ["jump"] = new Wish(_travel.Jump) { WhyNot = Traveler.WhyNot },
                ["where"] = new Wish(_travel.Where) { OnlyLooks = true }
            };
            Directory.CreateDirectory(folder);
            Link = new LiveLink(Path.Combine(folder, "link.json"), log);
            Link.Start();
            _kits.Load();
            _keeper.Load();
        }

        /// <summary>Called on every frame, also in menus.</summary>
        public void Frame()
        {
            bool inWorld = Api.SaveLoaded;
            if (_inWorld && !inWorld) LeaveWorld();
            if (!_inWorld && inWorld) EnterWorld();
            _inWorld = inWorld;
            _keeper.Update(Now);
            for (var message = Link.Receive(); message != null; message = Link.Receive()) OnMessage(message);
            var person = Watched;
            _kits.Update(person);
            if (Now < _nextReport) return;
            _nextReport = Now + ReportSeconds;
            SendState(false);
            if (!Api.Ready) return;
            if (_newApp) SendLists();
            else if (Link.Connected && person != null) SendPlayer(person);
            if (Now < _nextKeyCheck) return;
            _nextKeyCheck = Now + KeyCheckSeconds;
            _usedKeys.Send(false);
        }

        /// <summary>What changes while someone plays. Most of it takes longer to look up than the bag, so it comes less often.</summary>
        private void SendPlayer(Person person)
        {
            _bag.Send(person);
            if (Now < _nextSlowReport) return;
            _nextSlowReport = Now + SlowReportSeconds;
            _effects.SendActive(person);
            _travel.Send();
        }

        /// <summary>The app drops all of this when somebody else gets everything or nobody plays anymore, so send it again.</summary>
        private void ForgetPlayer()
        {
            _bag.Forget();
            _effects.Forget();
            _travel.Forget();
            _nextSlowReport = 0;
        }

        /// <summary>Null while nothing can be changed.</summary>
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
            if (!Link.Connected || _newApp) return;
            _items.Send(false);
            _monsters.Send(false);
        }

        private void SendLists()
        {
            _newApp = false;
            _items.Send(true);
            _monsters.Send(true);
            _effects.SendKinds();
            _usedKeys.Send(true);
            ForgetPlayer();
        }

        private void LeaveWorld()
        {
            _copied.Clear();
            _messages.Clear();
            Online.SetUsed(false);
        }

        private void OnMessage(Dictionary<string, object> message)
        {
            var request = new Request(message);
            try
            {
                switch (request.Text("type"))
                {
                    case "hello":
                        SendState(true);
                        _newApp = true;
                        break;
                    case "watch":
                        _watched = request.Whole("player", 0, 3);
                        ForgetPlayer();
                        break;
                    case "kits": _kits.Load(); break;
                    case "do":
                        bool done = Do(request.Text("what"), request.Whole("player", 0, 3), request, out string answer);
                        Link.Send(JsonWriter.Obj("type", "done", "id", request.Number("id", 0, int.MaxValue), "ok", done, "text", answer));
                        break;
                }
            }
            catch (Refusal refusal)
            {
                Log("The app sent something odd: " + refusal.Message);
            }
        }

        /// <summary>The only way to change something in the game. Returns whether it worked and what to tell the player.</summary>
        public bool Do(string what, int player, Request request, out string answer)
        {
            try
            {
                if (!_wishes.TryGetValue(what, out var wish)) throw new Refusal("This version of the mod can't do that");
                var reason = Api.NotReady() ?? wish.WhyNot();
                if (reason != null) throw new Refusal(reason);
                var person = Api.People().FirstOrDefault(p => p.Id == player) ?? throw new Refusal("This player is not in the game");
                if (person.WhyDead != null) throw new Refusal(person.WhyDead);
                // Some wishes, like traveling, change everyone on this PC.
                if (!wish.OnlyLooks) foreach (var anyone in Api.People()) CopySave(anyone);
                answer = wish.Run(person, request);
                if (!wish.OnlyLooks) Online.SetUsed(true);
                // Show in the app right away what changed.
                _nextSlowReport = 0;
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

        private static string WhyNoMonsters() { return Online.Active && !Online.IsHost ? "Only the host can add and kill monsters" : null; }

        private void CopySave(Person person)
        {
            var save = Api.SaveFile(person.Player);
            if (_copied.Contains(save)) return;
            try
            {
                var data = ReadSave(save);
                var copy = data == null ? null : SaveBackup.Make(save, data);
                if (copy != null) Log("Copied the save of " + person.Name + " to " + copy);
            }
            catch (Exception e) when (e is IOException || e is UnauthorizedAccessException)
            {
                throw new Refusal("Your save could not be copied, so nothing was changed: " + e.Message);
            }
            _copied.Add(save);
        }

        /// <summary>
        /// Null when there is no save yet. The games write their saves on another thread, and they can't handle that a file is in use.
        /// Sanctuary drops a save that has to wait for more than a second, so everything else happens later.
        /// </summary>
        private static byte[] ReadSave(string save)
        {
            if (!Api.HoldSaving()) throw new Refusal("The game is still saving. Try again in a moment");
            try { return File.Exists(save) ? File.ReadAllBytes(save) : null; }
            finally { Api.AllowSaving(); }
        }

        private void SendState(bool always)
        {
            bool loaded = Api.SaveLoaded;
            var people = loaded ? Api.People() : new List<Person>();
            // Someone else who joins later can have the same number.
            if (people.All(p => p.Id != _watched)) _watched = -1;
            if (people.Count == 0) ForgetPlayer();
            var reason = Api.NotReady();
            var state = JsonWriter.Obj("type", "state", "game", Api.Game, "version", PluginInfo.PluginVersion, "why_not", reason ?? "",
                "why_no_monsters", reason ?? WhyNoMonsters() ?? "", "why_no_travel", reason ?? Traveler.WhyNot() ?? "", "area", loaded ? Travel.Area : "",
                "players", people.Select(p => JsonWriter.Obj("id", p.Id, "name", p.Name)).ToArray());
            var text = JsonWriter.Write(state);
            if (!always && text == _sentState) return;
            _sentState = text;
            Link.Send(state);
        }

        /// <summary>Tell the app that nothing works anymore, or it would wait for answers forever.</summary>
        public void Stop(string reason) { Link.End(JsonWriter.Obj("type", "state", "game", Api.Game, "version", PluginInfo.PluginVersion, "why_not", reason)); }

        public void Log(string message)
        {
            _log(message);
            Link?.Send(JsonWriter.Obj("type", "log", "text", message));
        }

        /// <summary>Show a line on the screen of the game.</summary>
        public void Show(string text, double seconds)
        {
            // The fonts of the games have the letters of all their languages, but no emojis that the name of a kit can have.
            text = new string(text.Select(c => c >= ' ' && c <= '~' || c > '~' && (char.IsLetterOrDigit(c) || char.IsPunctuation(c)) ? c : '?').ToArray());
            // More than this is wider than the screen.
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

        public static double Now { get { return System.Diagnostics.Stopwatch.GetTimestamp() / (double)System.Diagnostics.Stopwatch.Frequency; } }
    }
}
