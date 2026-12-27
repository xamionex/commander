using System;
using System.Collections.Generic;

namespace Commander
{
    /// <summary>A reason not to do something, in words for the player.</summary>
    public sealed class Refusal : Exception
    {
        public Refusal(string reason) : base(reason) { }
    }

    /// <summary>One message from the app. Numbers are always limited, so nothing odd reaches the game.</summary>
    public sealed class Request
    {
        private readonly Dictionary<string, object> _fields;

        public Request(Dictionary<string, object> fields) { _fields = fields; }

        public bool Has(string key) { return MiniJson.Field(_fields, key) != null; }
        public string Text(string key) { return MiniJson.Str(MiniJson.Field(_fields, key)); }
        public bool Flag(string key) { return MiniJson.Bool(MiniJson.Field(_fields, key)); }

        public int Whole(string key, int least, int most)
        {
            double value = Number(key, least, most);
            return (int)Math.Floor(value);
        }

        /// <summary>The smallest one when it is missing. Anything else that is no number is refused, because a guess could change the wrong thing.</summary>
        public double Number(string key, double least, double most)
        {
            if (!Has(key)) return least;
            if (!(MiniJson.Field(_fields, key) is double value) || double.IsNaN(value)) throw new Refusal("\"" + key + "\" is not a number");
            return Math.Max(least, Math.Min(most, value));
        }

        public IEnumerable<Request> List(string key)
        {
            foreach (var entry in MiniJson.AsArray(MiniJson.Field(_fields, key)) ?? new List<object>())
                if (entry is Dictionary<string, object> fields)
                    yield return new Request(fields);
        }
    }
}
