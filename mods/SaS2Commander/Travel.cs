using System;
using System.Collections.Generic;
using Bestiary.monsters;
using Chronicler.dialog;
using Chronicler.missions;
using HarmonyLib;
using ProjectMage;
using ProjectMage.gamestate;
using ProjectMage.map;
using ProjectMage.sfx;
using ProjectMage.storage;

namespace Commander
{
    /// <summary>The checkpoints of the current area in Salt and Sacrifice, and jumps inside it.</summary>
    internal static class Travel
    {
        /// <summary>Checkpoints are characters. The travel menu of the game looks for this type and flag.</summary>
        private const int MapThing = 3, TravelPoint = 6;
        private const float ArriveSeconds = 2f;

        private delegate bool HasFlagCall(string flag, bool localOnly);
        private delegate void PlaySoundCall(int bank, string sound, Vector2 loc, bool onGamePad, int gamePadIdx);

        private static readonly HasFlagCall HasFlag = AccessTools.MethodDelegate<HasFlagCall>(AccessTools.Method(typeof(PlayerMgr), "HasFlag"));
        private static readonly Action<GameSession, int> StartTravel = AccessTools.MethodDelegate<Action<GameSession, int>>(AccessTools.Method(typeof(GameSession), "StartTravelTransition"));
        private static readonly Action<CharAnim, string, bool, bool> SetAnim = AccessTools.MethodDelegate<Action<CharAnim, string, bool, bool>>(
            AccessTools.Method(typeof(CharAnim), "SetAnim", new[] { typeof(string), typeof(bool), typeof(bool) }));

        private static readonly PlaySoundCall PlaySound = AccessTools.MethodDelegate<PlaySoundCall>(
            AccessTools.Method(typeof(Sound), "PlaySnd", new[] { typeof(int), typeof(string), typeof(Vector2), typeof(bool), typeof(int) }));

        private static MapMgr Map { get { return GameSessionMgr.gameSession.mapMgr; } }

        public static string Area { get { return GameSessionMgr.gameSession.currentArea.ToString(); } }
        public static string AreaTitle { get { return Items.Plain(MissionAreas.GetAreaName(GameSessionMgr.gameSession.currentArea)); } }

        public static IEnumerable<Place> Places()
        {
            foreach (var c in CharMgr.character)
            {
                if (!c.exists || c.monsterIdx < 0 || c.flag == null) continue;
                var thing = MonsterCatalog.monsterDef[c.monsterIdx];
                if (thing.type != MapThing || !thing.flags.Contains(TravelPoint)) continue;
                yield return new Place { Id = c.ID, Title = NameOf(c.loc), Kind = "Checkpoint", Known = HasFlag(c.flag, false) };
            }
        }

        /// <summary>The name of the region at a place, as the travel menu of the game shows it.</summary>
        public static string NameOf(Vector2 loc) { return Items.Plain(DialogMgr.GetLocStr(Map.regions.GetRegionLocStringIdx(Map.regions.GetRegion(loc)))); }

        /// <summary>The travel menu of the game saves at this moment too.</summary>
        public static void Go(int id)
        {
            StartTravel(GameSessionMgr.gameSession, id);
            StorageJobMgr.SaveAllLocal();
        }

        /// <summary>The same as the game does when somebody arrives at a checkpoint, without making the spot the new checkpoint.</summary>
        public static void Jump(Vector2 loc)
        {
            foreach (var person in Api.People())
            {
                var c = person.Character;
                c.loc = loc;
                c.traj = default(Vector2);
                c.warp.SetWarpIn(ArriveSeconds, loc, 0f, 0, true);
                SetAnim(c.anim, "warpin", true, true);
                // Falls are measured from the last ground that a character stood on.
                c.update.lastGroundedLoc = loc;
                c.update.lastGroundedY = loc.Y;
                person.Player.camMgr.scroll = loc;
            }
            ScrollManager.scroll = loc;
            PlaySound(Sound.sfxIdx, "pwarpin", loc, false, -1);
        }

        /// <summary>Why this character can't leave right now, or null.</summary>
        public static string WhyStay(Character c)
        {
            if (Map.arenas.active > -1) return "Not during a boss fight";
            if (c.grabAnchor > -1 || c.grabSatellite > -1 || c.grabbedByExe > -1) return "Not while something holds you";
            return c.state == Character.STATE_GROUNDED || c.state == Character.STATE_AIRBORNE ? null : "Stand on the ground first";
        }

        public static bool StandsSafely(Character c) { return c.state == Character.STATE_GROUNDED && c.grabAnchor < 0 && c.grabSatellite < 0; }

        public static bool InMap(Vector2 loc) { return loc.X > 0f && loc.Y > 0f && loc.X < Map.map.xUnits * 64f && loc.Y < Map.map.yUnits * 48f; }
    }
}
