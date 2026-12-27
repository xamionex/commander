using System;
using System.Collections.Generic;
using System.Linq;
using HarmonyLib;
using LootEdit;
using LootEdit.loot;
using ProjectTower;
using ProjectTower.settings;

namespace Commander
{
    /// <summary>The items of Salt and Sanctuary and the bag of a player.</summary>
    internal static class Items
    {
        private const int Armor = LootCatalog.CATEGORY_ARMOR, Ring = LootCatalog.CATEGORY_RING, Consumable = LootCatalog.CATEGORY_CONSUMABLE;
        private const int Key = LootCatalog.CATEGORY_KEYS, Material = LootCatalog.CATEGORY_MATERIALS;
        /// <summary>Subtypes: brands are rings, and the ammunition of bows, crossbows and flintlocks are consumables.</summary>
        private const int Brand = 2, FirstAmmo = 1, LastAmmo = 3;
        private const int MostOfOne = 99, MostAmmo = 999, LastLevel = 7;
        /// <summary>The game uses these for empty hands and bare skin.</summary>
        private static readonly HashSet<string> NotRealItems = new HashSet<string> { "shield_1h", "smallclothes_armor", "smallclothes_boots" };

        private delegate int AddCall(PlayerInv inventory, InvLoot loot, bool autoSelect, int count);

        private delegate bool IsWornCall(CharEquipment equipment, int slot);

        private static readonly IsWornCall IsWorn = AccessTools.MethodDelegate<IsWornCall>(AccessTools.Method(typeof(CharEquipment), "IsEquippedLoot"));
        private static readonly AddCall Add = AccessTools.MethodDelegate<AddCall>(AccessTools.Method(typeof(PlayerInv), "Add", new[] { typeof(InvLoot), typeof(bool), typeof(int) }));

        /// <summary>True while Commander gives something, so the game doesn't unlock achievements for it.</summary>
        public static bool Giving;

        public static int Language { get { return Game1.language; } }

        public static IEnumerable<ItemKind> All()
        {
            foreach (var loot in LootCatalog.category.SelectMany(c => c.loot))
            {
                if (loot == null || string.IsNullOrEmpty(loot.name) || NotRealItems.Contains(loot.name)) continue;
                bool once = loot.category == Key || loot.category == Ring && loot.type == Brand;
                yield return new ItemKind
                {
                    Name = loot.name,
                    Title = loot.title[Game1.language],
                    About = loot.desc[Game1.language],
                    Type = loot.category,
                    Subtype = loot.type,
                    Image = loot.img,
                    Most = once ? 1 : MostInBag(loot),
                    LastLevel = loot.category <= Armor ? LastLevel : 0,
                    Stacks = loot.category == Consumable || loot.category == Material,
                    Key = once
                };
            }
        }

        /// <summary>The same limits as in the shops of the game.</summary>
        private static int MostInBag(LootDef loot) { return loot.category == Consumable && loot.type >= FirstAmmo && loot.type <= LastAmmo ? MostAmmo : MostOfOne; }

        public static int Count(Person person, ItemKind kind)
        {
            return person.Player.playerInv.inventory.Where(i => i != null && i.category == kind.Type && i.name == kind.Name).Sum(i => Math.Max(0, i.count));
        }

        public static Given Give(Person person, ItemKind kind, int count, int level, bool store, bool show)
        {
            var player = person.Player;
            var loot = new InvLoot();
            loot.InitFromName(kind.Name);
            loot.upgrade = level;
            var given = new Given();
            int slot = -1;
            Giving = true;
            try
            {
                if (kind.Stacks)
                {
                    int room = Math.Max(0, kind.Most - Count(person, kind));
                    if (count > room) given.Why = "you can't carry more than " + kind.Most;
                    int part = Math.Min(count, room);
                    if (part > 0) slot = Add(player.playerInv, loot, true, part);
                    if (slot >= 0) given.Bag = part;
                }
                else
                {
                    for (; given.Bag < count; given.Bag++)
                    {
                        int added = Add(player.playerInv, loot, true, 1);
                        if (added < 0) break;
                        slot = added;
                    }
                }
            }
            finally
            {
                Giving = false;
            }
            if (given.Bag > 0 && kind.Type == Key && person.Id == Api.MainPlayer) Online.KeepKey(kind.Name);
            if (given.Bag < count && given.Why == null) given.Why = "your bag is full";
            if (given.Bag > 0 && show) ShowPickup(player, slot, loot, given.Bag);
            return given;
        }

        /// <summary>A number that changes whenever something in the bag does.</summary>
        public static int BagHash(Person person)
        {
            var inventory = person.Player.playerInv.inventory;
            int hash = 17;
            unchecked
            {
                for (int slot = 0; slot < inventory.Length; slot++)
                {
                    var item = inventory[slot];
                    if (item != null) hash = ((((hash * 31 + slot) * 31 + item.category) * 31 + item.catalogIdx) * 31 + item.count) * 31 + item.upgrade * 2 + (InUse(person.Character, slot, item) ? 1 : 0);
                }
            }
            return hash;
        }

        public static IEnumerable<BagItem> Bag(Person person)
        {
            var inventory = person.Player.playerInv.inventory;
            for (int slot = 0; slot < inventory.Length; slot++)
            {
                var item = inventory[slot];
                if (item == null || item.catalogIdx < 0) continue;
                yield return new BagItem
                {
                    Slot = slot,
                    Name = item.name,
                    Count = item.count,
                    Level = item.upgrade,
                    Most = Stacks(item) ? MostInBag(LootCatalog.category[item.category].loot[item.catalogIdx]) : 1,
                    Worn = InUse(person.Character, slot, item)
                };
            }
        }

        private static bool Stacks(InvLoot item) { return item.category == Consumable || item.category == Material; }

        /// <summary>
        /// True for everything that the character wears, has loaded or needs in a moment. The game remembers its place in the bag, and an empty one crashes it.
        /// Things in the quick slots can be used up, so the game can handle it when they are gone.
        /// </summary>
        private static bool InUse(Character c, int slot, InvLoot item)
        {
            // The shield or the ammo that was put away for the torch comes back later.
            if (c.update.offhandTorchCatalogIdx == slot) return true;
            var equipment = c.equipment;
            if (!Stacks(item)) return IsWorn(equipment, slot);
            return equipment.usePickerConsumableInvIdx == slot || equipment.loadout.Cast<CharEquipment.EquippedLoot>().Any(held => held.catalogIdx > -1 && held.invIdx == slot);
        }

        /// <summary>An amount of 0 removes the item.</summary>
        public static void Change(Person person, BagItem item, int count, int level)
        {
            var bag = person.Player.playerInv;
            var loot = bag.inventory[item.Slot];
            if (count == 0 && Stacks(loot))
            {
                // This also clears the quick slot. Flasks of a creed stay with 0, like after drinking the last one.
                loot.count = 1;
                bag.RemoveConsumable(item.Slot, person.Character, false);
                return;
            }
            if (count == 0)
            {
                if (loot.category == Key && person.Id == Api.MainPlayer) Online.ForgetKey(loot.name);
                bag.inventory[item.Slot] = null;
                bag.UpdateRunes(null);
                return;
            }
            loot.count = count;
            loot.upgrade = level;
            // The name has the level in it.
            loot.title = null;
        }

        /// <summary>Called once after items were given, taken or changed.</summary>
        public static void Refresh(Person person) { person.Player.playerInv.RefreshEquipped(); }

        private static void ShowPickup(Player player, int slot, InvLoot loot, int count)
        {
            if (player.pickup == null)
            {
                player.pickup = new List<Player.PlayerPickup>();
                player.pickupFrame = 3f;
            }
            player.AddPickup(slot, loot.category, loot.catalogIdx, count);
        }
    }

    [HarmonyPatch(typeof(Achievements), "AwardAchievement", typeof(int), typeof(Player))]
    internal static class NoAchievementForGivenItems
    {
        private static bool Prefix() { return !Items.Giving; }
    }
}
