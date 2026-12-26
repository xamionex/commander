using System.Collections.Generic;

namespace Commander
{
    /// <summary>A sanctuary, shrine or checkpoint to travel to.</summary>
    public sealed class Place
    {
        /// <summary>The number of the place in the game.</summary>
        public int Id;
        /// <summary>Name of the region it is in.</summary>
        public string Title;
        /// <summary>What it is, like "Shrine".</summary>
        public string Kind;
        /// <summary>The player was already there.</summary>
        public bool Known;

        public Dictionary<string, object> ToJson() { return JsonWriter.Obj("id", Id, "title", Title, "kind", Kind, "known", Known); }
    }
}
