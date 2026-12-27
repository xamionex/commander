using System.Collections.Generic;
using System.Linq;

namespace Commander
{
    /// <summary>Adds monsters next to a player and kills the enemies around one.</summary>
    internal sealed class MonsterKeeper
    {
        private const int MostAtOnce = 10;
        /// <summary>A bit more than what fits on the screen.</summary>
        private const float Near = 1500f;

        private readonly GameHost _host;
        private string _sent;

        public MonsterKeeper(GameHost host) { _host = host; }

        /// <summary>Send the list to the app when it is new or changed. The app has nothing yet when <paramref name="fresh"/> is set.</summary>
        public void Send(bool fresh)
        {
            var message = JsonWriter.Obj("type", "monsters", "monsters", Monsters.Kinds().Select(k => k.ToJson()).ToArray(), "most", MostAtOnce);
            var text = JsonWriter.Write(message);
            if (!fresh && text == _sent) return;
            _sent = text;
            _host.Link.Send(message);
        }

        public string Spawn(Person person, Request request)
        {
            var name = request.Text("name");
            var kind = Monsters.Kinds().FirstOrDefault(k => k.Name == name) ?? throw new Refusal("This game doesn't have this monster");
            var player = person.Character;
            var reason = Monsters.WhyNot(name, player);
            if (reason != null) throw new Refusal(reason);
            int count = request.Whole("count", 1, MostAtOnce);
            var spots = FreeGround.Find(player.loc.X, player.loc.Y, player.face == 1, count, Monsters.Reach(name),
                (x, y) => CharCols.TestCol(new Vector2(x, y), false, 0f), (x, y) => CharCols.GetGround(new Vector2(x, y)), (x, y) => CharCols.GetLayer(new Vector2(x, y)));
            int added = spots.TakeWhile(s => Monsters.Spawn(name, new Vector2(s.X, s.Y), player)).Count();
            if (added == 0) throw new Refusal("There are too many characters around already");
            return "Added " + (added == 1 ? kind.Title : added + "x " + kind.Title) + (added < count ? ". There is no room for more" : "");
        }

        /// <summary>The kills count for the player, with everything that enemies leave behind.</summary>
        public string Kill(Person person, Request request)
        {
            var player = person.Character;
            var near = CharMgr.character.Where(c => c.exists && c.hp > 0f && Monsters.IsEnemy(c) && (c.loc - player.loc).Length() < Near).ToList();
            // The death of these is a part of the story, and it can unlock achievements.
            var story = near.Where(Monsters.IsStoryBoss).ToList();
            var targets = near.Except(story).ToList();
            foreach (var target in targets) Monsters.Kill(target, player);
            var kept = story.Count == 0 ? "" : "Bosses of the story have to be fought";
            if (targets.Count == 0) throw new Refusal(kept == "" ? "There are no enemies near you" : kept);
            return "Killed " + (targets.Count == 1 ? "one enemy" : targets.Count + " enemies") + (kept == "" ? "" : ". " + kept);
        }
    }
}
