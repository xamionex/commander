global using Microsoft.Xna.Framework;
global using Microsoft.Xna.Framework.Input;
global using ProjectTower.character;
global using ProjectTower.player;
using System;
using System.Collections.Generic;
using System.IO;
using System.Text;
using System.Threading;
using HarmonyLib;
using MapEdit;
using ProjectTower;
using ProjectTower.config;
using ProjectTower.game;
using ProjectTower.gamestate;
using ProjectTower.hud;
using ProjectTower.storage;
using ProjectTower.texturesheet;
using MonsterCatalog = MonsterEdit.monsters.MonsterCatalog;

namespace Commander
{
    /// <summary>What Commander needs to know about a running Salt and Sanctuary.</summary>
    internal static class Api
    {
        public const string Game = "sas1";

        private static readonly Func<string> SaveFolder = AccessTools.MethodDelegate<Func<string>>(AccessTools.Method(typeof(StorageJob), "GetSaveDir"));

        /// <summary>True once the lists of items and monsters are there.</summary>
        public static bool Ready { get { return Loader.loaded && MonsterCatalog.catalog != null; } }

        /// <summary>The player whose world this is. Only means something while a save is loaded.</summary>
        public static int MainPlayer { get { return Math.Max(0, GameStateManager.mainPlayerIdx); } }

        /// <summary>True from the moment a save is loaded until the player is back in the menu.</summary>
        public static bool SaveLoaded
        {
            get { return GameStateManager.gameState == GameStateManager.GAME_STATE_PLAYING && GameStateManager.quitGameFrame <= 0f && CharacterOf(MainPlayer) != null; }
        }

        /// <summary>Why nothing can be changed right now, or null.</summary>
        public static string NotReady()
        {
            if (!Loader.loaded || GameStateManager.gameState == GameStateManager.GAME_STATE_LOADING) return "The game is still loading";
            if (GameStateManager.gameState == GameStateManager.GAME_STATE_CREDITS) return "Not during the credits";
            if (!SaveLoaded) return "Load a save first";
            // It counts from the last fall until the credits, and the player is still in the world.
            if (GameStateManager.endGameMusicFrame > 0f) return "Not during the ending";
            if (GameStateManager.wordsFrame > 0f) return "Wait until the story text is over";
            return PlayerMgr.player[MainPlayer].fastTravelFrame > 0f ? "Wait until you have arrived" : Online.Blocked;
        }

        public static bool InMenu(Person person) { return person.Player.playerInv.active || person.Player.dialog.active; }

        /// <summary>The character of a player on this PC that has a save, or null.</summary>
        public static Character CharacterOf(int id)
        {
            if (PlayerMgr.player == null || CharMgr.character == null || id < 0 || id >= PlayerMgr.player.Length) return null;
            if (id != GameStateManager.mainPlayerIdx && id != GameStateManager.coopPlayerIdx) return null;
            var player = PlayerMgr.player[id];
            if (player == null || player.dataIdx < 0 || player.charIdx < 0 || player.charIdx >= CharMgr.character.Length) return null;
            var character = CharMgr.character[player.charIdx];
            return character != null && character.exists ? character : null;
        }

        /// <summary>Everyone who plays on this PC, the owner of the world first.</summary>
        public static List<Person> People()
        {
            var people = new List<Person>();
            foreach (int id in new[] { GameStateManager.mainPlayerIdx, GameStateManager.coopPlayerIdx })
            {
                var character = CharacterOf(id);
                if (character != null) people.Add(new Person(id, PlayerMgr.player[id].name, PlayerMgr.player[id], character));
            }
            return people;
        }

        public static string SaveFile(Player player) { return player.dataIdx < 0 ? null : Path.Combine(SaveFolder(), "dat" + player.dataIdx + ".slv"); }

        /// <summary>Seconds that this character was played, up to the last save.</summary>
        public static double PlayTime(Player player) { return player.elapsedTimeTicks / (double)TimeSpan.TicksPerSecond; }

        /// <summary>Keep the game from writing a save for a moment, with its own lock. False when it takes too long.</summary>
        public static bool HoldSaving() { return Monitor.TryEnter(StorageJobMgr.jobSemaphore, 1000); }
        public static void AllowSaving() { Monitor.Exit(StorageJobMgr.jobSemaphore); }

        public static bool IsKey(string name) { return Enum.IsDefined(typeof(Keys), name); }
        public static bool KeyDown(string name) { return GameStateManager.activeFocus && Keyboard.GetState().IsKeyDown((Keys)Enum.Parse(typeof(Keys), name)); }

        /// <summary>The keys of the main player, as set in the options.</summary>
        public static InputMapping[] Controls { get { return InputMgr.inputProfile[0].inputMapping; } }
        public static string ControlName(string name) { return name; }

        public static void DrawLines(string[] lines)
        {
            float scale = ScrollManager.totalScreenSize.Y / 1080f;
            SpriteTools.BeginAlpha();
            for (int i = 0; i < lines.Length; i++)
                Text.DrawText(new StringBuilder(lines[i]), new Vector2(ScrollManager.totalScreenSize.X / 2f, (120f + i * 44f) * scale), Color.White, 0.7f * scale, 1);
            SpriteTools.End();
        }
    }

    [HarmonyPatch]
    internal static class Hooks
    {
        [HarmonyPostfix, HarmonyPatch(typeof(GameUpdate), "Update")]
        private static void Frame() { Plugin.Guard(h => h.Frame()); }

        [HarmonyPostfix, HarmonyPatch(typeof(GameDraw), "Draw")]
        private static void Draw() { Plugin.Guard(h => h.Draw()); }
    }
}
