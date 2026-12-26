using System.Linq;
using ProjectMage;

namespace Commander
{
    /// <summary>What the game says about playing online.</summary>
    internal static class Online
    {
        private static NetworkMgr Network { get { return NetworkMgr.Instance; } }

        /// <summary>Somebody on another PC is in this world, or we are in theirs.</summary>
        public static bool Active { get { return Network.IsInLobby() && Network.RemotePlayers.Count > 0; } }
        public static bool IsHost { get { return Network.IsHost(); } }

        /// <summary>Why nothing at all can be changed right now, or null. The game matches strangers through its factions, so nothing changes while one of them is here.</summary>
        public static string Blocked
        {
            get
            {
                if (ColosseumMgr.IsActive) return "Not in the Colosseum";
                if (!Active) return null;
                // Invalid means that the host didn't tell us yet who this is.
                var others = Network.RemotePlayers.Values.Select(p => p.faction).Where(f => f != PlayerFactions.Invalid);
                var strangers = others.Concat(new[] { IsHost ? PlayerFactions.None : Network.ActingFaction }).Where(f => f != PlayerFactions.None).ToList();
                if (strangers.Count == 0) return null;
                return strangers.All(f => f == PlayerFactions.Dawnlight) ? "Not with a Dawnlight Cooperator" : "Not during invasions";
            }
        }

        /// <summary>This game has nothing that keeps strangers out.</summary>
        public static void SetUsed(bool used) { }
    }
}
