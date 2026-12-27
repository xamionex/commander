using System.Collections.Generic;

namespace Commander
{
    /// <summary>One effect that a character can have for a while.</summary>
    public sealed class EffectKind
    {
        /// <summary>The number of the effect in the game.</summary>
        public readonly int Id;
        public readonly string Title, About;
        public bool Bad;
        /// <summary>Takes health all the time.</summary>
        public bool Hurts;
        /// <summary>The games only use one of these at a time.</summary>
        public bool OnWeapon;
        /// <summary>Ends by something that happens and not by time.</summary>
        public bool Endless;
        /// <summary>The longest time in seconds while playing online. Friends don't notice when some effects end early, so those are short.</summary>
        public int MostOnline = int.MaxValue;

        public EffectKind(int id, string title, string about)
        {
            Id = id;
            Title = title;
            About = about;
        }

        public Dictionary<string, object> ToJson() { return JsonWriter.Obj("id", Id, "title", Title, "about", About, "bad", Bad, "endless", Endless); }
    }
}
