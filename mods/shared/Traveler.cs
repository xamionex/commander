using System.Linq;

namespace Commander
{
    /// <summary>Moves the players of this PC to sanctuaries, checkpoints and spots that they saved in the app.</summary>
    internal sealed class Traveler
    {
        private readonly GameHost _host;
        private string _sent;

        public Traveler(GameHost host) { _host = host; }

        /// <summary>The app has nothing yet, so send the places again.</summary>
        public void Forget() { _sent = null; }

        /// <summary>Send the places to the app when something about them changed. They are different in every area.</summary>
        public void Send()
        {
            var message = JsonWriter.Obj("type", "places", "area", Travel.Area, "places", Travel.Places().Select(p => p.ToJson()).ToArray());
            var text = JsonWriter.Write(message);
            if (text == _sent) return;
            _sent = text;
            _host.Link.Send(message);
        }

        /// <summary>Why nobody can travel or jump right now, or null. Everyone on this PC goes together, because they share the screen or at least the world.</summary>
        public static string WhyNot()
        {
            if (Online.Active) return "You can't travel while you play online";
            return Api.People().Select(p => p.WhyDead ?? (Api.InMenu(p) ? "Close the menu in the game first" : Travel.WhyStay(p.Character))).FirstOrDefault(reason => reason != null);
        }

        /// <summary>Travel like the game does it. The place is also where the player wakes up after dying from then on.</summary>
        public string Go(Person person, Request request)
        {
            int id = request.Whole("place", 0, int.MaxValue);
            var place = Travel.Places().FirstOrDefault(p => p.Id == id) ?? throw new Refusal("This place is not here");
            Travel.Go(place.Id);
            return "Traveling to " + place.Title;
        }

        /// <summary>Tell the app where the player stands, so it can keep the spot.</summary>
        public string Where(Person person, Request request)
        {
            var character = person.Character;
            // Only ground that is always there, so nobody falls to death later.
            if (!Travel.StandsSafely(character)) throw new Refusal("Stand still on solid ground first");
            var title = Travel.NameOf(character.loc);
            _host.Link.Send(JsonWriter.Obj("type", "spot", "area", Travel.Area, "area_title", Travel.AreaTitle, "title", title, "x", character.loc.X, "y", character.loc.Y));
            return "Saved this spot";
        }

        /// <summary>Jump to a spot. Where the player wakes up after dying stays the same.</summary>
        public string Jump(Person person, Request request)
        {
            if (request.Text("area") != Travel.Area) throw new Refusal("This spot is in another area");
            var spot = new Vector2((float)request.Number("x", 0, 1e6), (float)request.Number("y", 0, 1e6));
            if (!Travel.InMap(spot)) throw new Refusal("This spot is outside of the map");
            Travel.Jump(spot);
            return "Jumped to the spot";
        }
    }
}
