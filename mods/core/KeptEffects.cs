using System;
using System.Collections.Generic;
using System.Linq;

namespace Commander
{
    /// <summary>The effects that one character keeps, by the numbers of the game.</summary>
    public sealed class KeptBy
    {
        public const string UntilDeath = "death", Persistent = "persistent";

        /// <summary>The save slot. Every slot has one character at a time.</summary>
        public readonly string Save;
        public readonly string Name;
        /// <summary>Seconds that this character was played, from the last time that it was loaded.</summary>
        public double PlayTime;
        private readonly Dictionary<int, string> _how = new Dictionary<int, string>();

        public KeptBy(string save, string name)
        {
            Save = save;
            Name = name;
        }

        /// <summary>UntilDeath, Persistent, or empty when this effect is not kept.</summary>
        public string How(int id) { return _how.TryGetValue(id, out var how) ? how : ""; }
        public int[] All { get { return _how.Keys.ToArray(); } }
        public int[] Lasting { get { return _how.Where(e => e.Value == Persistent).Select(e => e.Key).OrderBy(id => id).ToArray(); } }

        public void Keep(int id, string how)
        {
            if (how != UntilDeath && how != Persistent) throw new Refusal("This version of the mod can't keep an effect like this");
            _how[id] = how;
        }

        public void End(int id) { _how.Remove(id); }

        /// <summary>The character died or left the world. Returns whether that ended something.</summary>
        public bool EndUntilDeath()
        {
            var over = _how.Where(e => e.Value == UntilDeath).Select(e => e.Key).ToList();
            foreach (int id in over) _how.Remove(id);
            return over.Count > 0;
        }
    }

    /// <summary>Remembers the kept effects of all characters. Only the persistent ones go into the file.</summary>
    public sealed class KeptEffects
    {
        private readonly Dictionary<string, KeptBy> _saves = new Dictionary<string, KeptBy>();

        /// <summary>A character was loaded. Someone with another name or less time than before is a new one in the same slot, and starts with nothing.</summary>
        public KeptBy Enter(string save, string name, double playTime)
        {
            // The time goes through a file, so it can be off by a little.
            if (!_saves.TryGetValue(save, out var kept) || kept.Name != name || playTime < kept.PlayTime - 1) _saves[save] = kept = new KeptBy(save, name);
            kept.PlayTime = playTime;
            return kept;
        }

        public string Write()
        {
            var characters = _saves.Values.Where(k => k.Lasting.Length > 0).OrderBy(k => k.Save, StringComparer.Ordinal);
            return JsonWriter.Write(JsonWriter.Obj("characters", characters.Select(k => JsonWriter.Obj("save", k.Save, "name", k.Name, "play_time", Math.Floor(k.PlayTime),
                "effects", k.Lasting.Select(id => JsonWriter.Obj("id", id)).ToArray())).ToArray()));
        }

        public void Read(string text)
        {
            _saves.Clear();
            var file = MiniJson.AsObject(MiniJson.Parse(text)) ?? throw new FormatException("it is not a list of effects");
            foreach (var character in new Request(file).List("characters"))
            {
                var kept = new KeptBy(character.Text("save"), character.Text("name")) { PlayTime = character.Number("play_time", 0, double.MaxValue) };
                foreach (var effect in character.List("effects")) kept.Keep(effect.Whole("id", 0, 1000), KeptBy.Persistent);
                _saves[kept.Save] = kept;
            }
        }
    }
}
