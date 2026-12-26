using System.Collections.Generic;

namespace Commander
{
    /// <summary>One kind of monster that can be added to the world.</summary>
    public sealed class MonsterKind
    {
        /// <summary>The name in the files of the game.</summary>
        public string Name;
        /// <summary>The name in the language of the game.</summary>
        public string Title;
        /// <summary>Made for a place of its own, so it can behave oddly somewhere else.</summary>
        public bool Boss;

        public Dictionary<string, object> ToJson() { return JsonWriter.Obj("name", Name, "title", Title, "boss", Boss); }
    }
}
