using System;
using System.Collections;
using System.Collections.Generic;
using System.Linq;
using System.Reflection;
using HarmonyLib;

namespace Commander
{
    /// <summary>What SaSTogether says about playing online. It keeps its classes to itself, so everything is looked up by name.</summary>
    internal static class Online
    {
        private static readonly Func<bool> InSession, Host;
        private static readonly IDictionary Peers;
        private static readonly FieldInfo PeerInvades, WeInvade;
        private static readonly MethodInfo SetCheatState;
        /// <summary>SaSTogether gives every new key to all friends, except for the ones in here.</summary>
        private static readonly HashSet<string> KnownKeys;
        private static readonly bool SharesKeys;
        /// <summary>SaSTogether is there, but it can't say whether somebody else is.</summary>
        private static readonly bool Unknown;
        private static bool _used;

        /// <summary>Runs when the game asks for the first time, so every mod is loaded by then.</summary>
        static Online()
        {
            var session = AccessTools.AllTypes().FirstOrDefault(t => t.FullName == "SaSTogether.Session.SessionManager");
            if (session == null) return;
            Type Get(string name) { return session.Assembly.GetType("SaSTogether." + name); }
            Func<bool> Ask(string name)
            {
                var getter = AccessTools.PropertyGetter(session, name);
                return getter == null ? null : AccessTools.MethodDelegate<Func<bool>>(getter);
            }
            InSession = Ask("InSession");
            Host = Ask("IsHost");
            Peers = AccessTools.Field(session, "Peers")?.GetValue(null) as IDictionary;
            PeerInvades = Get("Session.Peer")?.GetField("IsInvader", AccessTools.all);
            WeInvade = Get("World.Invasion")?.GetField("IsInvading", AccessTools.all);
            SetCheatState = Get("Api.MatchmakingGuard")?.GetMethod("SetCheatState", AccessTools.all);
            var keys = Get("World.KeysAndDoors");
            SharesKeys = keys != null;
            KnownKeys = keys?.GetField("Known", AccessTools.all)?.GetValue(null) as HashSet<string>;
            Unknown = InSession == null;
            if (Unknown || !Works) GameHost.Instance.Log("Commander doesn't know this version of SaSTogether, so it does nothing " + (Unknown ? "at all" : "online"));
        }

        private static bool Works { get { return Host != null && Peers != null && PeerInvades != null && WeInvade != null && (KnownKeys != null || !SharesKeys); } }

        /// <summary>Somebody on another PC is in this world, or we are in theirs.</summary>
        public static bool Active { get { return InSession != null && InSession(); } }
        public static bool IsHost { get { return Host != null && Host(); } }

        /// <summary>Why nothing at all can be changed right now, or null.</summary>
        public static string Blocked
        {
            get
            {
                if (!Unknown && !Active) return null;
                if (Unknown || !Works) return "Commander doesn't know this version of SaSTogether";
                bool invasion = (bool)WeInvade.GetValue(null) || Peers.Values.Cast<object>().Any(p => (bool)PeerInvades.GetValue(p));
                return invasion ? "Not during invasions" : null;
            }
        }

        /// <summary>The main player has a key from Commander, which is not for the friends. SaSTogether only looks every half second, so this comes early enough.</summary>
        public static void KeepKey(string name) { KnownKeys?.Add(name); }

        /// <summary>The main player doesn't have this key anymore. When they find it later, it is a new one for the friends too.</summary>
        public static void ForgetKey(string name) { KnownKeys?.Remove(name); }

        /// <summary>Nobody is matched with strangers after using Commander. Friends can still join.</summary>
        public static void SetUsed(bool used)
        {
            if (used == _used) return;
            _used = used;
            SetCheatState?.Invoke(null, new object[] { "Commander", used, "Commander was used" });
        }
    }
}
