using System;
using System.Collections.Generic;
using System.Linq;

namespace Commander
{
    /// <summary>Gives effects to a player, takes them away and tells the app how long they last.</summary>
    internal sealed class EffectGiver
    {
        private const int MostSeconds = 3600;

        private readonly GameHost _host;
        private string _sent;

        public EffectGiver(GameHost host) { _host = host; }

        /// <summary>The app has nothing yet, so send the active effects again.</summary>
        public void Forget() { _sent = null; }

        /// <summary>The effects that this game has. They never change.</summary>
        public void SendKinds()
        {
            _host.Link.Send(JsonWriter.Obj("type", "effects", "effects", Effects.Kinds.Select(k => k.ToJson()).ToArray(), "most_seconds", MostSeconds));
        }

        /// <summary>Tell the app which effects the player has now, when that changed.</summary>
        public void SendActive(Person person)
        {
            var active = new List<Dictionary<string, object>>();
            foreach (var kind in Effects.Kinds)
            {
                float seconds = Effects.SecondsLeft(person.Character, kind);
                if (seconds > 0f) active.Add(JsonWriter.Obj("id", kind.Id, "seconds", Math.Ceiling(seconds)));
            }
            var message = JsonWriter.Obj("type", "active", "player", person.Id, "effects", active);
            var text = JsonWriter.Write(message);
            if (text == _sent) return;
            _sent = text;
            _host.Link.Send(message);
        }

        public string Give(Person person, Request request)
        {
            var kind = Find(request);
            int seconds = request.Whole("seconds", 1, Online.Active ? Math.Min(MostSeconds, kind.MostOnline) : MostSeconds);
            if (kind.OnWeapon)
                foreach (var other in Effects.Kinds.Where(k => k.OnWeapon)) Effects.Clear(person.Character, other.Id);
            Effects.Set(person.Character, kind, seconds);
            return kind.Title + (kind.Endless ? " is on" : " for " + (seconds == 1 ? "one second" : seconds + " seconds"));
        }

        /// <summary>Ends one effect, only the bad ones, or all of them.</summary>
        public string Clear(Person person, Request request)
        {
            if (request.Has("effect"))
            {
                var kind = Find(request);
                Effects.Clear(person.Character, kind.Id);
                return kind.Title + " is over";
            }
            bool onlyBad = request.Flag("bad");
            Effects.ClearBad(person.Character);
            if (!onlyBad)
                foreach (var kind in Effects.Kinds) Effects.Clear(person.Character, kind.Id);
            return onlyBad ? "Cleared the bad effects" : "Cleared all effects";
        }

        private static EffectKind Find(Request request)
        {
            int id = request.Whole("effect", 0, 1000);
            return Effects.Kinds.FirstOrDefault(k => k.Id == id) ?? throw new Refusal("This game doesn't have this effect");
        }
    }
}
