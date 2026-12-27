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
        /// <summary>Names of the files that it is drawn from. The app makes a picture out of them.</summary>
        public string Def, Texture;

        public Dictionary<string, object> ToJson() { return JsonWriter.Obj("name", Name, "title", Title, "boss", Boss, "def", Def ?? "", "texture", Texture ?? ""); }
    }
}
