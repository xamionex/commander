using System.Collections.Generic;
using System.Linq;
using HarmonyLib;
using MonsterEdit.monsters;
using ProjectTower;
using ProjectTower.map;

namespace Commander
{
    /// <summary>The monsters of Salt and Sanctuary.</summary>
    internal static class Monsters
    {
        /// <summary>Types of the game. Chests, switches, traps and more are characters too, but no enemies. A chest that bites is one.</summary>
        private const int Human = MonsterDef.TYPE_NPC, Monster = MonsterDef.TYPE_MONSTER, Mimic = MonsterDef.TYPE_MIMIC;
        /// <summary>The axe of The Coveted, which lies around until a ghost takes it. The game doesn't have it as a monster, but it can be killed like one.</summary>
        private const string Axe = "ruinaxe";
        /// <summary>The Coveted. They look for each other everywhere, and when the ghost or the knight dies, all of them do.</summary>
        private static readonly HashSet<string> Coveted = new HashSet<string> { Axe, "ruinghost", "ruinknight" };
        /// <summary>The game has up to three parts of the map around the player loaded, so characters that are further apart than this never meet.</summary>
        private const float Together = 11000f;
        /// <summary>SaSTogether shows the characters of friends with this flag.</summary>
        private const string Friend = "#sastogether-proxy";

        /// <summary>The game only marks the ones that it placed in an arena, so the names are here.</summary>
        private static readonly HashSet<string> Bosses = new HashSet<string>
        {
            "dread", "cutqueen", "bull", "alchemist", "fauxjester", "dragon", "inquisitor", "hippogriff", "gasbag", "pirate", "torturetree", "mummy", "clay",
            "lakewitch", "monster", "monsterwitch", "broken", "butterfly", "cloak", "ruinghost", "ruinknight", "squiddragon", "deadking", "deadknight",
            "deadjudge", "nameless", "leviathan"
        };

        private delegate int AddCall(string monster, Vector2 loc, int face, int keyIdx, int team);
        private delegate void InitCall(Character c, string monster, Vector2 loc, int face, int playerIdx, int team);

        private static readonly AddCall Add = AccessTools.MethodDelegate<AddCall>(
            AccessTools.Method(typeof(CharMgr), "AddCharacter", new[] { typeof(string), typeof(Vector2), typeof(int), typeof(int), typeof(int) }));
        private static readonly InitCall Init = AccessTools.MethodDelegate<InitCall>(
            AccessTools.Method(typeof(Character), "Init", new[] { typeof(string), typeof(Vector2), typeof(int), typeof(int), typeof(int) }));

        /// <summary>Never in the world, only there to be measured.</summary>
        private static readonly Character Model = new Character(-1);

        public static IEnumerable<MonsterKind> Kinds()
        {
            return MonsterCatalog.catalog.Where(m => m != null && !string.IsNullOrEmpty(m.name) && IsMonster(m))
                .Select(m => new MonsterKind { Name = m.name, Title = Title(m), Boss = Bosses.Contains(m.name), Def = m.def, Texture = m.texture });
        }

        private static bool IsMonster(MonsterDef monster) { return monster.type == Monster || monster.type == Mimic; }

        private static string Title(MonsterDef monster)
        {
            var title = monster.title == null ? null : monster.title[Game1.language];
            return string.IsNullOrEmpty(title) ? monster.name : title;
        }

        /// <summary>How far the body of a big monster reaches out in front of it. Nobody can stand inside of it.</summary>
        public static float Reach(string name)
        {
            if (!MonsterCatalog.catalog.First(m => m != null && m.name == name).giant) return 0f;
            Init(Model, name, default(Vector2), 1, -1, Character.TEAM_BAD_GUYS);
            Model.rects.Update();
            return Model.rects.rect.Take(Model.rects.total).Select(r => (float)r.Right).DefaultIfEmpty().Max();
        }

        /// <summary>Why this monster can't be added here, or null. An added part of The Coveted would end the fight of the story.</summary>
        public static string WhyNot(string name, Character player)
        {
            if (!Coveted.Contains(name)) return null;
            bool IsReal(bool exists, bool boss, int monster) { return exists && boss && monster > -1 && Coveted.Contains(MonsterCatalog.catalog[monster].name); }
            // Everyone who is not loaded waits in the reserve.
            bool mixedUp = CharMgr.character.Any(c => IsReal(c.exists, c.boss, c.monsterIdx))
                || MapMgr.reserveEntities.reserveChar.Any(c => IsReal(c.exists, c.boss, c.monsterIdx) && (c.loc - player.loc).Length() < Together);
            return mixedUp ? "Not this close to the real one, because they would get mixed up" : null;
        }

        /// <summary>Add a monster that looks at the player. False when there is no room for another character.</summary>
        public static bool Spawn(string name, Vector2 loc, Character player) { return Add(name, loc, player.loc.X > loc.X ? 1 : 0, -1, Character.TEAM_BAD_GUYS) >= 0; }

        public static bool IsEnemy(Character c)
        {
            if (c.playerIdx > -1 || c.team != Character.TEAM_BAD_GUYS || c.npcIdx > -1 || c.sanctuaryIdx > -1 || c.flag == Friend) return false;
            if (c.monsterIdx < 0 || c.monsterIdx >= MonsterCatalog.catalog.Length) return false;
            var monster = MonsterCatalog.catalog[c.monsterIdx];
            return monster.type == Human || monster.name == Axe || IsMonster(monster);
        }

        /// <summary>Only the ones of the map. Added bosses are normal monsters.</summary>
        public static bool IsStoryBoss(Character c) { return c.boss; }

        /// <summary>The game notices empty health on its next frame and does the rest.</summary>
        public static void Kill(Character c, Character killer)
        {
            c.lastHitBy = killer.ID;
            c.hp = 0f;
        }
    }
}
