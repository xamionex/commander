using System;
using System.IO;
using BepInEx;
using BepInEx.NET.Common;
using HarmonyLib;

namespace Commander
{
    [BepInPlugin(PluginInfo.PluginGuid, PluginInfo.PluginName, PluginInfo.PluginVersion)]
    public sealed class Plugin : BasePlugin
    {
        private static Plugin _instance;
        private static bool _failed;

        public override void Load()
        {
            _instance = this;
            new GameHost(Path.Combine(Paths.ConfigPath, "Commander"), text => Log.LogInfo(text));
            HarmonyInstance.PatchAll(typeof(Plugin).Assembly);
            Log.LogInfo(PluginInfo.PluginName + " v" + PluginInfo.PluginVersion + " loaded.");
        }

        /// <summary>Run our code from a game hook. A bug in the mod switches the mod off and leaves the game running.</summary>
        internal static void Guard(Action<GameHost> action)
        {
            if (_failed || GameHost.Instance == null) return;
            try
            {
                action(GameHost.Instance);
            }
            catch (Exception e)
            {
                _failed = true;
                _instance.Log.LogError("Commander is off until the game restarts: " + e);
                GameHost.Instance.Stop("Commander had a problem and is off until you restart the game");
            }
        }
    }
}
