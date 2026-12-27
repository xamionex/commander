using System;
using System.Collections.Generic;
using System.Linq;
using Bestiary.monsters;
using HarmonyLib;
using ProjectMage;
using ProjectMage.gamestate;
using ProjectMage.hit;
using ProjectMage.Monsters;

namespace Commander
{
    /// <summary>The monsters of Salt and Sacrifice.</summary>
    internal static class Monsters
    {
        /// <summary>Type of the game. Checkpoints, doors, traps and more are characters too.</summary>
        private const int Monster = 1;
        private const int BossFlag = 34;
        /// <summary>Shirenna. Her pot joins the fight in every arena, which then only ends when the pot is broken too.</summary>
        private static readonly HashSet<string> Healer = new HashSet<string> { "healer", "healempty", "healpot" };
        /// <summary>The boss who waits in the tree. The game uses this as the name of the monster and as its flag.</summary>
        private const string Messiah = "messiah";

        private static readonly Action<CharAnim, string, bool, bool> SetAnim = AccessTools.MethodDelegate<Action<CharAnim, string, bool, bool>>(
            AccessTools.Method(typeof(CharAnim), "SetAnim", new[] { typeof(string), typeof(bool), typeof(bool) }));

        public static IEnumerable<MonsterKind> Kinds()
        {
            return MonsterCatalog.monsterDef.Where(m => m.type == Monster && !string.IsNullOrEmpty(m.name) && !m.gameMonster.dummy && !IsPart(m))
                .Select(m => new MonsterKind { Name = m.name, Title = Title(m), Boss = m.gameMonster.mage || m.flags.Contains(BossFlag), Def = m.def, Texture = m.texture });
        }

        /// <summary>The Four Divines and their masks only move in their own arena. The shades of the Sapblood Heart die without it.</summary>
        private static bool IsPart(MonsterDef monster) { return monster.gameMonster.maskArms || monster.gameMonster.maskIdx >= 0 || monster.gameMonster.treeGhost || Healer.Contains(monster.name); }

        private static string Title(MonsterDef monster)
        {
            var title = monster.title == null ? null : monster.title[Game1.language];
            return string.IsNullOrEmpty(title) ? monster.name : title;
        }

        /// <summary>
        /// How far the body of a big monster reaches out in front of it. Nobody can stand inside of it.
        /// The game only knows the real size after drawing it. Arms and weapons can reach much further than half of the width, but never further than all of it.
        /// </summary>
        public static float Reach(string name)
        {
            var monster = MonsterCatalog.monsterDef.First(m => m.name == name);
            return monster.gameMonster.giant ? monster.shadowWidth : 0f;
        }

        /// <summary>Why this monster can't be added here, or null.</summary>
        public static string WhyNot(string name, Character player)
        {
            // The scene before the last fight takes the first one that it finds.
            return name == Messiah && CharMgr.character.Any(c => c.exists && c.flag == Messiah) ? "Not while the real one is here, because they would get mixed up" : null;
        }

        /// <summary>Add a monster that looks at the player. False when there is no room for another character.</summary>
        public static bool Spawn(string name, Vector2 loc, Character player)
        {
            int id = CharMgr.AddCharacter(loc, player.loc.X > loc.X ? 1 : 0, name);
            if (id < 0) return false;
            var c = CharMgr.character[id];
            PutOnGround(c);
            // The game only tells the other players about monsters that it added itself. This message also has the state and the animation.
            NetworkEvents.OnCharacterSpawn(id, false, 0f);
            return true;
        }

        /// <summary>
        /// The game adds every monster as if it stands on the ground, and one that stands in the air stays stuck there.
        /// Like this it falls the way it does when it runs off a ledge.
        /// </summary>
        private static void PutOnGround(Character c)
        {
            if (c.state != Character.STATE_GROUNDED) return;
            float ground = CharCols.GetGround(c.loc + new Vector2(0f, -32f));
            // Others, like a mimic that waits as a chest, can't fall.
            if (ground - c.loc.Y > 30f && c.anim.animName == "idle")
            {
                c.state = Character.STATE_AIRBORNE;
                SetAnim(c.anim, "fly", false, true);
            }
            else c.loc.Y = ground;
        }

        public static bool IsEnemy(Character c)
        {
            if (c.playerIdx >= 0 || c.npcIdx >= 0 || c.monsterIdx < 0 || c.dyingFrame > 0f) return false;
            var monster = MonsterCatalog.monsterDef[c.monsterIdx];
            // Dummies are there to train.
            return monster.type == Monster && !monster.gameMonster.dummy;
        }

        /// <summary>
        /// Only the ones of the map and of missions, not the added ones.
        /// The game marks some of them as bosses only when their fight starts, so what counts is that they are made as a boss and have a place or a flag of the story.
        /// </summary>
        public static bool IsStoryBoss(Character c)
        {
            var monster = MonsterCatalog.monsterDef[c.monsterIdx];
            if (c.mageIdx >= 0 || monster.gameMonster.maskArms || monster.gameMonster.maskIdx >= 0) return true;
            bool placed = c.mapIdx >= 0 || c.flag != null || GameSessionMgr.gameSession.mapMgr.arenas.GetArenaIdx(c) >= 0;
            return placed && (c.boss || monster.flags.Contains(BossFlag));
        }

        public static void Kill(Character c, Character killer)
        {
            c.lastHitBy = killer.ID;
            c.hp = 0f;
            HitManager.DoDeath(c, killer);
        }
    }
}
