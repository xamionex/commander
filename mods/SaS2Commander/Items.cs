using System;
using System.Collections;
using System.Collections.Generic;
using System.Linq;
using System.Reflection;
using System.Text.RegularExpressions;
using HarmonyLib;
using LootHero.loot;
using ProjectMage;

namespace Commander
{
    /// <summary>The items of Salt and Sacrifice, the bag of a player and the storage.</summary>
    internal static class Items
    {
        private const int Weapon = 1, Ranged = 2, Consumable = 3, Material = 4, Key = 5, Charm = 6, Magic = 7, Gesture = 8;
        /// <summary>Weapons of this subtype are the attacks of runic arts and can't be held.</summary>
        private const int BoundWeapon = 12;
        private const int FirstArtifact = 3, LastArtifact = 5;
        /// <summary>Flags of consumables: tools like the grappling hook.</summary>
        private const int Tool = 25;
        private const int MostOfOne = 99, MostOfStack = 999, MostStored = 9999, LastGearLevel = 10, LastArtifactTier = 40;
        /// <summary>The game uses these for empty hands and bare skin.</summary>
        private static readonly HashSet<string> NotRealItems = new HashSet<string> { "unarmed", "smallclothes_armor", "smallclothes_boots" };
        /// <summary>An artifact has a seed instead of a level. The game divides it by this to get the tier.</summary>
        private const int SeedsPerTier = 2000;

        private delegate int AddCall(Player player, int loot, int count, int upgrade, bool dontList);
        private delegate int MostCall(PlayerEquipment equipment, PlayerItem item);
        private delegate void ShowCall(Player player, int loot, int count);

        private static readonly AddCall Add = AccessTools.MethodDelegate<AddCall>(AccessTools.Method(typeof(Player), "AddItem", new[] { typeof(int), typeof(int), typeof(int), typeof(bool) }));
        private static readonly MostCall MostCarried = AccessTools.MethodDelegate<MostCall>(AccessTools.Method(typeof(PlayerEquipment), "GetConsumableMax"));
        private static readonly ShowCall ShowPickup = AccessTools.MethodDelegate<ShowCall>(AccessTools.Method(typeof(Player), "VisualAddItem"));
        /// <summary>The lines about new items that the game shows on the screen.</summary>
        private static readonly FieldInfo PickupLines = AccessTools.Field(typeof(PlayerPickups), "pickupLootIdx");
        private static readonly Func<int, int> BaseLevel = AccessTools.MethodDelegate<Func<int, int>>(AccessTools.Method(typeof(LootCatalog), "GetBaseUpgrade"));
        private static readonly Random Random = new Random();

        /// <summary>True while Commander gives something, so keys don't reach other players online.</summary>
        public static bool Giving;

        public static int Language { get { return Game1.language; } }

        public static IEnumerable<ItemKind> All()
        {
            for (int i = 0; i < LootCatalog.lootDef.Count; i++)
            {
                var loot = LootCatalog.lootDef[i];
                if (string.IsNullOrEmpty(loot.name) || loot.type == Magic || loot.type == Weapon && loot.subType == BoundWeapon) continue;
                if (NotRealItems.Contains(loot.name) || LootCatalog.IsSilver(i) || loot.name.StartsWith("gear_up")) continue;
                bool refills = Refills(loot);
                bool tool = IsTool(loot);
                bool once = loot.type == Key || loot.type == Gesture || tool;
                bool stacks = loot.type == Consumable || loot.type == Material;
                yield return new ItemKind
                {
                    Name = loot.name,
                    Title = loot.title[Game1.language],
                    About = Plain(loot.description[Game1.language]),
                    Type = loot.type,
                    Subtype = loot.subType,
                    Image = loot.img,
                    Most = once ? 1 : refills ? loot.lootField[1].iData + LastLevel(loot) * loot.lootField[5].iData : stacks ? MostOfStack : MostOfOne,
                    FirstLevel = loot.type <= Ranged ? BaseLevel(i) : 0,
                    LastLevel = LastLevel(loot),
                    Stacks = stacks,
                    Storable = !once && !refills,
                    Key = loot.type == Key || tool
                };
            }
        }

        /// <summary>Texts of the game have marks for colors like [W]Hera[w]. Buttons like [x] have no big letter before them and stay.</summary>
        public static string Plain(string text) { return Regex.Replace(text, @"\[([A-Z])\](.*?)\[(?i:\1)\]", "$2", RegexOptions.Singleline); }

        private static int LastLevel(LootDef loot)
        {
            if (loot.type <= Ranged) return LastGearLevel;
            if (Refills(loot) && loot.lootField[3].bData) return loot.lootField[4].iData;
            return IsArtifact(loot) ? LastArtifactTier : 0;
        }

        /// <summary>Flasks and other things that fill up again when resting. Their level says how many fit.</summary>
        private static bool Refills(LootDef loot) { return loot.type == Consumable && loot.lootField[0].bData; }

        private static bool IsTool(LootDef loot) { return loot.type == Consumable && loot.HasFlag(Tool); }

        private static bool IsArtifact(LootDef loot) { return loot.type == Charm && loot.subType >= FirstArtifact && loot.subType <= LastArtifact; }

        /// <summary>What the game keeps for a level. Every artifact gets its own seed, so two of the same tier differ like found ones.</summary>
        private static int Upgrade(LootDef loot, int level) { return IsArtifact(loot) ? level * SeedsPerTier + Random.Next(1, SeedsPerTier) : level; }

        public static int Count(Person person, ItemKind kind) { return Count(person, LootCatalog.GetLootIdxOrNegative(kind.Name), false) + Count(person, LootCatalog.GetLootIdxOrNegative(kind.Name), true); }

        private static int Count(Person person, int index, bool stored)
        {
            return person.Player.equipment.invItem.Where(i => i.lootIdx == index && i.stockPiled == stored).Sum(i => Math.Max(0, i.count));
        }

        /// <summary>The game puts what is too much for the bag into storage by itself.</summary>
        public static Given Give(Person person, ItemKind kind, int count, int level, bool store, bool show)
        {
            var equipment = person.Player.equipment;
            int index = LootCatalog.GetLootIdxOrNegative(kind.Name);
            var loot = LootCatalog.lootDef[index];
            int bag = Count(person, index, false), stored = Count(person, index, true);
            var given = new Given();
            if (Refills(loot))
            {
                var owned = equipment.invItem.FirstOrDefault(i => i.lootIdx == index && !i.stockPiled);
                if (owned != null && level > owned.upgrade) owned.upgrade = given.NewLevel = level;
                // The game itself lets a new one have more than fits.
                int most = MostCarried(equipment, owned ?? new PlayerItem(index, 0, level));
                int room = Math.Max(0, most - (owned == null ? 0 : owned.count));
                if (count > room) given.Why = "you can't carry more than " + most;
                count = Math.Min(count, room);
            }
            Giving = true;
            try
            {
                if (store && kind.Storable) Store(equipment, loot, index, count, level);
                else if (kind.Stacks && count > 0)
                {
                    // The game marks the newest line when something goes into storage, so there has to be one for it, even when nobody should see it.
                    var lines = (IList)PickupLines.GetValue(person.Player.pickups);
                    int old = lines.Count;
                    Add(person.Player, index, count, level, false);
                    while (!show && lines.Count > old) lines.RemoveAt(old);
                }
                else
                {
                    // One line for all copies instead of one line for each.
                    for (int i = 0; i < count; i++) Add(person.Player, index, 1, Upgrade(loot, level), true);
                    if (show && count > 0) ShowPickup(person.Player, index, count);
                }
            }
            finally
            {
                Giving = false;
            }
            given.Bag = Count(person, index, false) - bag;
            given.Stored = Count(person, index, true) - stored;
            return given;
        }

        private static void Store(PlayerEquipment equipment, LootDef loot, int index, int count, int level)
        {
            if (loot.type == Consumable || loot.type == Material)
            {
                var stack = equipment.invItem.FirstOrDefault(i => i.lootIdx == index && i.stockPiled);
                if (stack == null) equipment.invItem.Add(new PlayerItem(index, count, level) { stockPiled = true });
                else stack.count += count;
                return;
            }
            for (int i = 0; i < count; i++) equipment.invItem.Add(new PlayerItem(index, 1, Upgrade(loot, level)) { stockPiled = true });
        }

        /// <summary>A number that changes whenever something in the bag or storage does.</summary>
        public static int BagHash(Person person)
        {
            var equipment = person.Player.equipment;
            int hash = 17;
            unchecked
            {
                foreach (var item in equipment.invItem) hash = (((hash * 31 + item.lootIdx) * 31 + item.count) * 31 + item.upgrade) * 31 + (item.stockPiled ? 1 : 0);
                foreach (int slot in equipment.equippedItem) hash = hash * 31 + slot;
            }
            return hash;
        }

        public static IEnumerable<BagItem> Bag(Person person)
        {
            var equipment = person.Player.equipment;
            for (int slot = 0; slot < equipment.invItem.Count; slot++)
            {
                var item = equipment.invItem[slot];
                if (item.lootIdx < 0 || item.lootIdx >= LootCatalog.lootDef.Count) continue;
                var loot = LootCatalog.lootDef[item.lootIdx];
                // The game never deletes a place, it only sets the amount to 0. An empty flask is still there.
                if (item.count <= 0 && (item.stockPiled || !Refills(loot))) continue;
                yield return new BagItem
                {
                    Slot = slot,
                    Name = loot.name,
                    Count = item.count,
                    Level = IsArtifact(loot) ? item.upgrade / SeedsPerTier : item.upgrade,
                    Most = MostInPlace(equipment, item, loot),
                    // Things in the quick slots can be used up, so they can also be removed.
                    Worn = loot.type != Consumable && equipment.equippedItem.Contains(slot),
                    Stored = item.stockPiled
                };
            }
        }

        private static int MostInPlace(PlayerEquipment equipment, PlayerItem item, LootDef loot)
        {
            if (loot.type != Consumable && loot.type != Material || IsTool(loot)) return 1;
            int most = item.stockPiled ? MostStored : loot.type == Consumable ? MostCarried(equipment, item) : loot.lootField[2].iData;
            // Some items have no limit in the bag, which the game writes as 0.
            return Math.Max(item.count, most > 0 ? most : MostOfStack);
        }

        /// <summary>An amount of 0 removes the item. Its place stays in the list, because worn items are remembered by their place.</summary>
        public static void Change(Person person, BagItem item, int count, int level)
        {
            var places = person.Player.equipment.invItem;
            var old = places[item.Slot];
            old.count = count;
            // Making a new one also works out the values of an artifact.
            if (level != item.Level) places[item.Slot] = new PlayerItem(old.lootIdx, count, Upgrade(LootCatalog.lootDef[old.lootIdx], level)) { stockPiled = old.stockPiled };
        }

        /// <summary>Called once after items were given, taken or changed.</summary>
        public static void Refresh(Person person)
        {
            person.Player.equipment.UpdateAbilityItems(true);
            // The game only notices when something else is worn, but not a new level.
            NetworkEvents.OnPlayerEquipmentChange(person.Player);
        }
    }

    [HarmonyPatch(typeof(NetworkEvents), "OnAddPlayerKey")]
    internal static class KeepGivenKeysLocal
    {
        private static bool Prefix() { return !Items.Giving; }
    }
}
