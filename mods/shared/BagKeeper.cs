using System.Collections.Generic;
using System.Linq;

namespace Commander
{
    /// <summary>Shows the app what a player carries, and changes or removes it.</summary>
    internal sealed class BagKeeper
    {
        private const int MostNames = 4;

        private readonly GameHost _host;
        private readonly ItemGiver _items;
        private int _sentPlayer = -1, _sentHash;

        public BagKeeper(GameHost host, ItemGiver items)
        {
            _host = host;
            _items = items;
        }

        /// <summary>The app has nothing yet, so send the bag again.</summary>
        public void Forget() { _sentPlayer = -1; }

        /// <summary>Send the bag to the app when something in it changed.</summary>
        public void Send(Person person)
        {
            int hash = Items.BagHash(person);
            if (person.Id == _sentPlayer && hash == _sentHash) return;
            _sentPlayer = person.Id;
            _sentHash = hash;
            var items = Items.Bag(person).Where(i => _items.Find(i.Name) != null).Select(i => i.ToJson()).ToArray();
            _host.Link.Send(JsonWriter.Obj("type", "bag", "player", person.Id, "items", items));
        }

        /// <summary>Set the amount or level of items. Levels stop at the highest one of each item.</summary>
        public string Change(Person person, Request request)
        {
            var changed = new List<string>();
            foreach (var wish in request.List("items"))
            {
                var item = Find(person, wish);
                if (item == null) continue;
                var kind = _items.Find(item.Name);
                int count = wish.Has("count") ? wish.Whole("count", 1, item.Most) : item.Count;
                int level = wish.Has("level") ? kind.LimitLevel(wish.Whole("level", 0, int.MaxValue)) : item.Level;
                if (count == item.Count && level == item.Level) continue;
                Items.Change(person, item, count, level);
                changed.Add(kind.Title + (count == item.Count ? "" : ", amount " + count) + (level == item.Level ? "" : ", level " + level));
            }
            if (changed.Count == 0) throw new Refusal("Nothing was changed");
            Items.Refresh(person);
            return "Changed " + (changed.Count == 1 ? changed[0] : changed.Count + " items");
        }

        /// <summary>Remove items. Things that the player wears stay, and so do flasks, which only get empty.</summary>
        public string Take(Person person, Request request)
        {
            var taken = new List<string>();
            var emptied = new List<string>();
            var worn = new List<string>();
            foreach (var wish in request.List("items"))
            {
                var item = Find(person, wish);
                if (item == null) continue;
                var title = _items.Find(item.Name).Title;
                if (item.Worn)
                {
                    worn.Add(title);
                    continue;
                }
                Items.Change(person, item, 0, item.Level);
                if (Find(person, wish) != null) emptied.Add(title);
                else taken.Add(item.Count > 1 ? item.Count + "x " + title : title);
            }
            Items.Refresh(person);
            var kept = worn.Count == 0 ? "" : "Can't be removed while equipped: " + Names(worn);
            var parts = new List<string>();
            if (taken.Count > 0) parts.Add("Removed " + (taken.Count == 1 ? taken[0] : taken.Count + " items"));
            if (emptied.Count > 0) parts.Add("Empty until you rest: " + Names(emptied));
            if (parts.Count == 0) throw new Refusal(kept == "" ? "These items are not there anymore" : kept);
            if (kept != "") parts.Add(kept);
            return string.Join(". ", parts);
        }

        private static string Names(List<string> names)
        {
            int more = names.Count - MostNames;
            return string.Join(", ", names.Take(MostNames)) + (more > 0 ? " and " + more + " more" : "");
        }

        /// <summary>The place that the app means, only when the same item is still in it.</summary>
        private BagItem Find(Person person, Request wish)
        {
            // The menus of the games remember places in the bag, and an empty one can crash them.
            if (Api.InMenu(person)) throw new Refusal("Close the menu in the game first");
            int slot = wish.Whole("slot", 0, int.MaxValue);
            var name = wish.Text("name");
            return _items.Find(name) == null ? null : Items.Bag(person).FirstOrDefault(i => i.Slot == slot && i.Name == name);
        }
    }
}
