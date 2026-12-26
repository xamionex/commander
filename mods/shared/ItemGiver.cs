using System.Collections.Generic;
using System.Linq;

namespace Commander
{
    /// <summary>Tells the app which items the running game has, and gives them.</summary>
    internal sealed class ItemGiver
    {
        /// <summary>The game shows this many new items at once. More kinds than that get one line instead of a long queue.</summary>
        private const int MostShown = 6;
        /// <summary>Every copy of a weapon or armor takes its own place in the bag, so this keeps a slip from flooding it.</summary>
        private const int MostPieces = 1000;

        private readonly GameHost _host;
        private Dictionary<string, ItemKind> _kinds;
        private int _language = -1;
        private string _sent;

        public ItemGiver(GameHost host) { _host = host; }

        /// <summary>Read the items again the next time, because other mods can change them while the game runs.</summary>
        public void Forget() { _kinds = null; }

        private Dictionary<string, ItemKind> Kinds
        {
            get
            {
                if (_kinds == null || _language != Items.Language)
                {
                    _language = Items.Language;
                    _kinds = Items.All().ToDictionary(k => k.Name);
                }
                return _kinds;
            }
        }

        public ItemKind Find(string name) { return Kinds.TryGetValue(name, out var kind) ? kind : null; }

        /// <summary>Send the list to the app when it is new or changed. The app has nothing yet when <paramref name="fresh"/> is set.</summary>
        public void Send(bool fresh)
        {
            var message = JsonWriter.Obj("type", "catalog", "items", Kinds.Values.Select(k => k.ToJson()).ToArray());
            var text = JsonWriter.Write(message);
            if (!fresh && text == _sent) return;
            _sent = text;
            _host.Link.Send(message);
        }

        public string Give(Person person, Request request)
        {
            bool store = request.Flag("store");
            var report = new GiveReport();
            var wishes = new List<KeyValuePair<ItemKind, Request>>();
            foreach (var item in request.List("items"))
            {
                var kind = Find(item.Text("name"));
                if (kind == null) report.Add(item.Text("name"), 1, new Given { Why = "this game doesn't have it" });
                else wishes.Add(new KeyValuePair<ItemKind, Request>(kind, item));
            }
            int pieces = wishes.Where(w => !w.Key.Stacks).Sum(w => w.Value.Whole("count", 1, w.Key.Most));
            if (pieces > MostPieces) throw new Refusal("This would be " + pieces + " pieces of gear. Give at most " + MostPieces + " at once");

            bool show = wishes.Count <= MostShown;
            foreach (var wish in wishes)
            {
                var kind = wish.Key;
                int count = wish.Value.Whole("count", 1, kind.Most);
                var given = kind.Most == 1 && Items.Count(person, kind) > 0
                    ? new Given { Why = "you already have it" }
                    : Items.Give(person, kind, count, kind.LimitLevel(wish.Value.Whole("level", 0, int.MaxValue)), store, show);
                report.Add(kind.Title, count, given);
            }
            if (!report.Any) throw new Refusal(report.ToString());
            Items.Refresh(person);
            // Kits have a name. It also tells the player that the key worked.
            var name = request.Text("name");
            if (name != "" || !show) _host.Show((name == "" ? "Commander" : name) + ": " + report.Short, 4);
            return report.ToString();
        }
    }
}
