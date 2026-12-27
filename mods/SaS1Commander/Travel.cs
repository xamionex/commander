using System;
using System.Collections.Generic;
using System.Reflection;
using HarmonyLib;
using MapEdit;
using ProjectTower.gamestate;
using ProjectTower.map;
using ProjectTower.map.triggers;
using ProjectTower.player.dialog.levels;
using ProjectTower.sanctuary;

namespace Commander
{
    /// <summary>The sanctuaries and shrines of Salt and Sanctuary, and jumps inside its map.</summary>
    internal static class Travel
    {
        /// <summary>The whole island is one map, so there are no areas like in Salt and Sacrifice.</summary>
        public const string Area = "", AreaTitle = "";

        /// <summary>The game counts this down. It fades out from here on and arrives when 2 are left.</summary>
        private const float Departure = 3f;
        private const float NextTo = 1000f;
        /// <summary>The ending of the game starts for everyone who falls below this height.</summary>
        private const float EndingHeight = 47500f;

        private static readonly Func<TriggerMgr, Vector2, int> ZoneAt = AccessTools.MethodDelegate<Func<TriggerMgr, Vector2, int>>(AccessTools.Method(typeof(TriggerMgr), "GetAreaIdx", new[] { typeof(Vector2) }));
        private static readonly Func<int, int> AreaOfZone = AccessTools.MethodDelegate<Func<int, int>>(AccessTools.Method(typeof(AreaCatalog), "GetAreaIndexFromSpriteFlags"));
        // The travel menu of the game knows the name of every sanctuary.
        private static readonly Type MenuEntry = AccessTools.Inner(typeof(FastTravel), "SanctuaryDestination");
        private static readonly FieldInfo MenuTitle = AccessTools.Field(MenuEntry, "title");

        private static Player Owner { get { return PlayerMgr.player[Api.MainPlayer]; } }

        public static IEnumerable<Place> Places()
        {
            var sanctuaries = MapMgr.sanctuaryMgr.sanctuaries;
            for (int i = 0; i < sanctuaries.Length; i++)
            {
                var sanctuary = sanctuaries[i];
                if (sanctuary == null) continue;
                yield return new Place { Id = i, Title = NameOf(sanctuary, i), Kind = sanctuary.shrine ? "Shrine" : "Sanctuary", Known = Owner.sanctuaryVisitCount[i] > 0 };
            }
        }

        private static string NameOf(Sanctuary sanctuary, int index)
        {
            var name = ZoneName(ZoneAt(MapMgr.map.triggerMgr, sanctuary.loc));
            return name != "" ? name : MenuTitle.GetValue(Activator.CreateInstance(MenuEntry, sanctuary, index)).ToString();
        }

        /// <summary>
        /// The name of the region at a place.
        /// Some parts of the map belong to none. There it is the name of the sanctuary next to it, or the region that the player was in last.
        /// </summary>
        public static string NameOf(Vector2 loc)
        {
            var name = ZoneName(ZoneAt(MapMgr.map.triggerMgr, loc));
            if (name != "") return name;
            var sanctuaries = MapMgr.sanctuaryMgr.sanctuaries;
            int near = Array.FindIndex(sanctuaries, s => s != null && (s.loc - loc).Length() < NextTo);
            return near >= 0 ? NameOf(sanctuaries[near], near) : ZoneName(Owner.zoneEnter);
        }

        private static string ZoneName(int zone) { return zone <= 0 ? "" : AreaCatalog.areaStr[AreaOfZone(zone)].ToString(); }

        /// <summary>The same as the travel menu of the game does, so a hostile creed has to be left out here as well.</summary>
        public static void Go(int id)
        {
            var sanctuary = MapMgr.sanctuaryMgr.sanctuaries[id];
            if (Owner.creedStanding[sanctuary.creed] < 0) throw new Refusal("The creed there is hostile to you");
            foreach (var person in Api.People())
            {
                person.Player.fastTravelDest = sanctuary.loc;
                person.Player.fastTravelFrame = Departure;
                // Without this the game goes back to the main menu.
                person.Player.isFastTravel = true;
            }
        }

        public static void Jump(Vector2 loc)
        {
            foreach (var person in Api.People())
            {
                var c = person.Character;
                c.loc = loc + new Vector2(0f, -10f);
                c.traj = default(Vector2);
                c.state = Character.STATE_AIR;
                // On a lift or boat, the game would put the character back to its height.
                c.platform = -1;
                // Falls are measured from the last ground that a character stood on.
                c.update.lastGroundedLoc = c.loc;
                person.Player.camMgr.scroll = c.loc;
                person.Player.camMgr.curLayer = CharCols.GetLayer(loc + new Vector2(0f, -16f));
            }
            ScrollManager.scroll = loc;
        }

        /// <summary>Why this character can't leave right now, or null.</summary>
        public static string WhyStay(Character c)
        {
            if (c.grabbedBy > -1) return "Not while a monster holds you";
            return MapMgr.map.triggerMgr.GetActiveArenaIdx(c.loc) > -1 ? "Not during a boss fight" : null;
        }

        public static bool StandsSafely(Character c) { return c.state == Character.STATE_GROUND && c.platform < 0 && c.grabbedBy < 0; }

        public static bool InMap(Vector2 loc) { return loc.X > 0f && loc.Y > 0f && loc.X < MapMgr.map.xUnits * 64f && loc.Y < Math.Min(MapMgr.map.yUnits * 32f, EndingHeight); }
    }
}
