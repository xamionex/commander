global using Common;
global using ProjectMage.character;
global using ProjectMage.player;
using System;
using System.Collections.Generic;
using System.IO;
using System.Text;
using System.Threading;
using HarmonyLib;
using Menumancer.hud;
using ProjectMage;
using ProjectMage.config;
using ProjectMage.gamestate;
using ProjectMage.gamestate.arenastate;
using ProjectMage.gamestate.outro;
using ProjectMage.gamestate.outro.credits;
using ProjectMage.storage;

namespace Commander
{
    /// <summary>What Commander needs to know about a running Salt and Sacrifice.</summary>
    internal static class Api
    {
        public const string Game = "sas2";

        private static readonly Func<ProjectMage.player.menu.PlayerMenu, bool> MenuOpen = AccessTools.MethodDelegate<Func<ProjectMage.player.menu.PlayerMenu, bool>>(AccessTools.Method(typeof(ProjectMage.player.menu.PlayerMenu), "IsModalActive"));

        /// <summary>True once the lists of items and monsters are there.</summary>
        public static bool Ready { get { return ProjectMage.loader.Loader.isLoadComplete; } }

        /// <summary>The player whose world this is. Only means something while a save is loaded.</summary>
        public static int MainPlayer { get { return GameSessionMgr.gameSession == null ? 0 : Math.Max(0, GameSessionMgr.gameSession.mainPlayerIdx); } }

        /// <summary>True from the moment a save is loaded until the player is back in the menu.</summary>
        public static bool SaveLoaded { get { return GameState.state == GameState.STATE_PLAYING && CharacterOf(MainPlayer) != null; } }

        /// <summary>Why nothing can be changed right now, or null.</summary>
        public static string NotReady()
        {
            if (!Ready || GameState.state == GameState.STATE_INTRO_LOADING) return "The game is still loading";
            if (!SaveLoaded) return "Load a save first";
            if (IntroManager.active) return "Not during the intro";
            if (OutroManager.active || Credits.active) return "Not during the ending";
            // The scene at the table, when the player comes to the arena for the first time.
            if (ArenaStateMgr.active) return "Not during this scene";
            // The game's own question for this leaves out the way into and out of a hunt.
            return GameSessionMgr.gameSession.worldWarpFrame > 0f ? "Wait until the area is loaded" : Online.Blocked;
        }

        public static bool InMenu(Person person) { return MenuOpen(person.Player.menu); }

        /// <summary>The character of a player on this PC that has a save, or null.</summary>
        public static Character CharacterOf(int id)
        {
            if (PlayerMgr.player == null || CharMgr.character == null || id < 0 || id >= PlayerMgr.player.Length) return null;
            var player = PlayerMgr.player[id];
            if (player == null || !player.active || !player.isLocal || player.playerSaveList.activeDataIdx < 0) return null;
            if (player.charIdx < 0 || player.charIdx >= CharMgr.character.Length) return null;
            var character = CharMgr.character[player.charIdx];
            return character != null && character.exists ? character : null;
        }

        /// <summary>Everyone who plays on this PC, the owner of the world first.</summary>
        public static List<Person> People()
        {
            var people = new List<Person>();
            foreach (int id in new[] { MainPlayer, 1 - MainPlayer })
            {
                var character = CharacterOf(id);
                if (character != null) people.Add(new Person(id, PlayerMgr.player[id].name, PlayerMgr.player[id], character));
            }
            return people;
        }

        public static string SaveFile(Player player)
        {
            int slot = player.playerSaveList.activeDataIdx;
            return slot < 0 ? null : Path.Combine(StorageJob.GetSaveDir(), "dat" + slot + ".slv");
        }

        /// <summary>Seconds that this character was played.</summary>
        public static double PlayTime(Player player) { return player.stats.timePlayed; }

        /// <summary>Wait until the game has written its save. False when it takes too long. It only starts the next one in its own update, so nothing has to stop it.</summary>
        public static bool HoldSaving() { return SpinWait.SpinUntil(() => !StorageJobMgr.busy, 1000); }
        public static void AllowSaving() { }

        public static bool IsKey(string name) { return Enum.IsDefined(typeof(Keys), name); }
        public static bool KeyDown(string name) { return Game1.Instance.IsActive && Keyboard.GetState().IsKeyDown((Keys)Enum.Parse(typeof(Keys), name)); }

        /// <summary>The keys of the first player, as set in the options.</summary>
        public static InputMapping[] Controls { get { return PlayerMgr.player[0].inputProfile.inputMapping; } }
        /// <summary>The game still uses the name from Salt and Sanctuary for this one.</summary>
        public static string ControlName(string name) { return name == "switch_loadout" ? "ranged" : name; }

        public static void DrawLines(string[] lines)
        {
            var viewport = Game1.Instance.GraphicsDevice.Viewport;
            float scale = viewport.Height / 1080f;
            SpriteTools.BeginAlpha();
            for (int i = 0; i < lines.Length; i++)
                Text.DrawText(new StringBuilder(lines[i]), new Vector2(viewport.Width / 2f, (120f + i * 44f) * scale), Color.White, 0.7f * scale, 1);
            SpriteTools.End();
        }
    }

    [HarmonyPatch]
    internal static class Hooks
    {
        [HarmonyPostfix, HarmonyPatch(typeof(GameState), "Update")]
        private static void Frame() { Plugin.Guard(h => h.Frame()); }

        [HarmonyPostfix, HarmonyPatch(typeof(GameState), "Draw")]
        private static void Draw() { Plugin.Guard(h => h.Draw()); }
    }
}
