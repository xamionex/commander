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
        private readonly EffectKeeper _keeper;
        private string _sent;

        public EffectGiver(GameHost host, EffectKeeper keeper)
        {
            _host = host;
            _keeper = keeper;
        }

        /// <summary>The most seconds that this effect can have right now.</summary>
        public static int Longest(EffectKind kind) { return Online.Active ? Math.Min(MostSeconds, kind.MostOnline) : MostSeconds; }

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
                var keep = _keeper.How(person, kind);
                // The seconds of a kept effect mean nothing, and it can be away for a moment.
                float seconds = keep == "" ? Effects.SecondsLeft(person.Character, kind) : 0f;
                if (seconds > 0f || keep != "") active.Add(JsonWriter.Obj("id", kind.Id, "seconds", Math.Ceiling(seconds), "keep", keep));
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
            var keep = request.Text("keep");
            if (keep != "" && keep != KeptBy.UntilDeath && keep != KeptBy.Persistent) throw new Refusal("This version of the mod can't keep an effect like this");
            int seconds = keep == "" ? request.Whole("seconds", 1, Longest(kind)) : Longest(kind);
            if (kind.OnWeapon) End(person, Effects.Kinds.Where(k => k.OnWeapon).ToArray());
            Effects.Set(person.Character, kind, seconds);
            _keeper.Started(person, kind, keep, GameHost.Now + seconds);
            if (keep != "") return kind.Title + (keep == KeptBy.Persistent ? " stays until you clear it" : " stays until you die");
            return kind.Title + (kind.Endless ? " is on" : " for " + (seconds == 1 ? "one second" : seconds + " seconds"));
        }

        /// <summary>Ends one effect, only the bad ones, or all of them.</summary>
        public string Clear(Person person, Request request)
        {
            if (request.Has("effect"))
            {
                var kind = Find(request);
                End(person, kind);
                return kind.Title + " is over";
            }
            bool onlyBad = request.Flag("bad");
            Effects.ClearBad(person.Character);
            End(person, Effects.Kinds.Where(k => k.Bad || !onlyBad).ToArray());
            return onlyBad ? "Cleared the bad effects" : "Cleared all effects";
        }

        private void End(Person person, params EffectKind[] kinds)
        {
            _keeper.Ended(person, kinds);
            foreach (var kind in kinds) Effects.Clear(person.Character, kind.Id);
        }

        private static EffectKind Find(Request request)
        {
            int id = request.Whole("effect", 0, 1000);
            return Effects.Kinds.FirstOrDefault(k => k.Id == id) ?? throw new Refusal("This game doesn't have this effect");
        }
    }
}
