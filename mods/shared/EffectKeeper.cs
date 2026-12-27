using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;

namespace Commander
{
    /// <summary>
    /// Brings effects back that should last until death or for good. The games end them for many reasons, like resting or another weapon, and never save them.
    /// This also works while the app is closed.
    /// </summary>
    internal sealed class EffectKeeper
    {
        /// <summary>Starting an effect can play a sound, so a running one only starts again shortly before its end.</summary>
        private const float RenewSeconds = 10;
        private const double CheckSeconds = 0.5;

        /// <summary>A player who is in the world now.</summary>
        private sealed class Present
        {
            public KeptBy Kept;
            /// <summary>When the effects end that were given for some time.</summary>
            public readonly Dictionary<int, double> Timed = new Dictionary<int, double>();
        }

        private readonly GameHost _host;
        private readonly string _file;
        private readonly KeptEffects _all = new KeptEffects();
        private readonly Dictionary<int, Present> _present = new Dictionary<int, Present>();
        private bool _blocked;
        private double _nextCheck;
        private string _written;

        public EffectKeeper(GameHost host, string file)
        {
            _host = host;
            _file = file;
        }

        public void Load()
        {
            try
            {
                if (!File.Exists(_file)) return;
                _all.Read(File.ReadAllText(_file));
                _written = _all.Write();
            }
            catch (Exception e) when (e is IOException || e is UnauthorizedAccessException || e is FormatException || e is Refusal)
            {
                _host.Log("Could not read the persistent effects: " + e.Message);
            }
        }

        private void Save()
        {
            var text = _all.Write();
            if (text == _written) return;
            try
            {
                File.WriteAllText(_file, text);
                _written = text;
            }
            catch (Exception e) when (e is IOException || e is UnauthorizedAccessException)
            {
                _host.Log("Could not save the persistent effects: " + e.Message);
            }
        }

        /// <summary>Called on every frame, so no death is missed.</summary>
        public void Update(double now)
        {
            var people = Api.SaveLoaded ? Api.People() : new List<Person>();
            foreach (int id in _present.Keys.Where(id => people.All(p => p.Id != id)).ToList())
            {
                _present[id].Kept.EndUntilDeath();
                _present.Remove(id);
            }
            foreach (var person in people)
            {
                var present = Get(person);
                if (person.WhyDead == null) continue;
                present.Kept.EndUntilDeath();
                present.Timed.Clear();
            }
            bool blocked = people.Count > 0 && Online.Blocked != null;
            if (blocked && !_blocked)
                foreach (var person in people) Suspend(person, now);
            _blocked = blocked;
            if (people.Count == 0 || now < _nextCheck || Api.NotReady() != null) return;
            _nextCheck = now + CheckSeconds;
            foreach (var person in people.Where(p => p.WhyDead == null)) Renew(person);
        }

        private Present Get(Person person)
        {
            var save = Path.GetFileName(Api.SaveFile(person.Player));
            if (_present.TryGetValue(person.Id, out var present) && present.Kept.Save == save && present.Kept.Name == person.Name) return present;
            present?.Kept.EndUntilDeath();
            _present[person.Id] = present = new Present { Kept = _all.Enter(save, person.Name, Api.PlayTime(person.Player)) };
            Save();
            return present;
        }

        /// <summary>Nothing from Commander helps against strangers. The kept effects come back afterwards.</summary>
        private void Suspend(Person person, double now)
        {
            var present = Get(person);
            foreach (int id in present.Kept.All.Concat(present.Timed.Where(t => t.Value > now).Select(t => t.Key)).Distinct()) Effects.Clear(person.Character, id);
            present.Timed.Clear();
        }

        private void Renew(Person person)
        {
            var kept = Get(person).Kept;
            foreach (var kind in Effects.Kinds.Where(k => kept.How(k.Id) != ""))
            {
                try
                {
                    if (Effects.SecondsLeft(person.Character, kind) >= RenewSeconds) continue;
                    // An item of the game gave the weapon something else, so wait until that is over.
                    if (kind.OnWeapon && Effects.Kinds.Any(k => k.OnWeapon && k != kind && Effects.SecondsLeft(person.Character, k) > 0f)) continue;
                    Effects.Set(person.Character, kind, EffectGiver.Longest(kind));
                    Online.SetUsed(true);
                }
                catch (Exception e)
                {
                    kept.End(kind.Id);
                    Save();
                    _host.Log(kind.Title + " can't be kept, so it ends: " + e);
                }
            }
        }

        public string How(Person person, EffectKind kind) { return Get(person).Kept.How(kind.Id); }

        /// <summary>The player got this effect. Empty for how when it is only for some time.</summary>
        public void Started(Person person, EffectKind kind, string how, double until)
        {
            var present = Get(person);
            present.Timed.Remove(kind.Id);
            if (how != "") present.Kept.Keep(kind.Id, how);
            else
            {
                present.Kept.End(kind.Id);
                present.Timed[kind.Id] = until;
            }
            Save();
        }

        public void Ended(Person person, IEnumerable<EffectKind> kinds)
        {
            var present = Get(person);
            foreach (var kind in kinds)
            {
                present.Kept.End(kind.Id);
                present.Timed.Remove(kind.Id);
            }
            Save();
        }
    }
}
