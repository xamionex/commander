using System.Collections.Generic;
using System.Linq;

namespace Commander
{
    /// <summary>What really arrived of one kind of item.</summary>
    public struct Given
    {
        /// <summary>Copies that are now in the bag and in storage because of this.</summary>
        public int Bag, Stored;
        /// <summary>The level that the one in the bag has now. 0 when it did not change.</summary>
        public int NewLevel;
        /// <summary>Why it was less than asked, or null.</summary>
        public string Why;

        public int Total { get { return Bag + Stored; } }
    }

    /// <summary>Collects what was given and says it in a short text.</summary>
    public sealed class GiveReport
    {
        private const int MostNames = 4;

        private readonly List<string> _given = new List<string>();
        private readonly List<string> _problems = new List<string>();

        public bool Any { get { return _given.Count > 0; } }

        public void Add(string title, int asked, Given given)
        {
            if (given.Total <= 0 && given.NewLevel > 0)
            {
                _given.Add(title + " is now level " + given.NewLevel);
                return;
            }
            if (given.Total <= 0)
            {
                _problems.Add(title + " (" + (given.Why ?? "the game refused it") + ")");
                return;
            }
            _given.Add(Sentence(title, given));
            if (given.Total < asked) _problems.Add("only " + given.Total + " of " + asked + " " + title + " (" + (given.Why ?? "the game refused more") + ")");
        }

        private static string Sentence(string title, Given given)
        {
            var what = given.Total == 1 ? title : given.Total + "x " + title;
            if (given.Bag == 0) return "Put " + what + " into storage";
            return "Gave " + what + (given.Stored > 0 ? ", " + given.Stored + " of them are in storage" : "") + (given.NewLevel > 0 ? ", now level " + given.NewLevel : "");
        }

        /// <summary>Without the reasons, for the screen of the game.</summary>
        public string Short { get { return _given.Count == 0 ? "Nothing was given" : _given.Count == 1 ? _given[0] : "Gave " + _given.Count + " different items"; } }

        public override string ToString()
        {
            var text = Short;
            if (_problems.Count == 0) return text;
            var more = _problems.Count - MostNames;
            return text + ". " + (_given.Count == 0 ? "" : "Not everything worked: ") + string.Join(", ", _problems.Take(MostNames)) + (more > 0 ? " and " + more + " more" : "");
        }
    }
}
