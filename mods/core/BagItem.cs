using System;
using System.Collections.Generic;

namespace Commander
{
    /// <summary>One place in the bag or storage of a player.</summary>
    public sealed class BagItem
    {
        /// <summary>Position in the list of the game.</summary>
        public int Slot;
        public string Name;
        public int Count, Level;
        /// <summary>The most that fit in this place. 1 for gear, where every copy has its own place.</summary>
        public int Most = 1;
        /// <summary>Worn or held right now, so it has to stay.</summary>
        public bool Worn;
        public bool Stored;

        public Dictionary<string, object> ToJson()
        {
            return JsonWriter.Obj("slot", Slot, "name", Name, "count", Math.Max(0, Count), "level", Math.Max(0, Level), "most", Most, "worn", Worn, "stored", Stored);
        }
    }
}
