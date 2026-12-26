using System;
using System.Collections.Generic;

namespace Commander
{
    /// <summary>One kind of item, as the app shows it.</summary>
    public sealed class ItemKind
    {
        /// <summary>The name in the files of the game. It never changes, so kits use it too.</summary>
        public string Name;
        /// <summary>Name and description in the language of the game.</summary>
        public string Title, About;
        /// <summary>Numbers of the game for the category. The app has names for them.</summary>
        public int Type, Subtype;
        /// <summary>Place of the picture in the item sheet of the game.</summary>
        public int Image;
        /// <summary>The most copies that can be given at once. 1 for things that a player has only once.</summary>
        public int Most = 99;
        /// <summary>The lowest and highest level. Both are 0 when the item has no levels.</summary>
        public int FirstLevel, LastLevel;
        /// <summary>All copies share one place in the bag.</summary>
        public bool Stacks;
        /// <summary>Can be put into the storage of the game.</summary>
        public bool Storable;
        /// <summary>Opens something in the world or belongs to the story.</summary>
        public bool Key;

        public int LimitLevel(int level) { return Math.Max(FirstLevel, Math.Min(LastLevel, level)); }

        public Dictionary<string, object> ToJson()
        {
            return JsonWriter.Obj("name", Name, "title", Title, "about", About, "type", Type, "subtype", Subtype, "image", Image,
                "most", Most, "first_level", FirstLevel, "last_level", LastLevel, "stacks", Stacks, "storable", Storable, "key", Key);
        }
    }
}
