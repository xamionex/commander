using System;
using System.Reflection;
using HarmonyLib;

namespace Commander
{
    /// <summary>The effects of Salt and Sanctuary.</summary>
    internal static class Effects
    {
        /// <summary>Share of the full health that a harmful effect takes every second.</summary>
        private const float HealthPerSecond = 0.01f;
        /// <summary>Poison only starts after several doses. This is more than anyone can resist.</summary>
        private const float FullDose = 1000f;

        private static readonly Action<CharBuffs, bool> Cleanse = AccessTools.MethodDelegate<Action<CharBuffs, bool>>(AccessTools.Method(typeof(CharBuffs), "Cleanse"));

        // The effects are private structs in an array, and the calls of the game have fixed times for some of them.
        private static readonly FieldInfo All = AccessTools.Field(typeof(CharBuffs), "charbuffs");
        private static readonly Type One = AccessTools.Inner(typeof(CharBuffs), "CharBuff");
        private static readonly FieldInfo Left = AccessTools.Field(One, "totalVal"), PerSecond = AccessTools.Field(One, "dps"), Dose = AccessTools.Field(One, "buildup");

        /// <summary>
        /// Left out: frost on the weapon does nothing in this game, the torch belongs to an item, and being upside down can drop the player out of the map.
        /// Healing and invincibility are in DevTools.
        /// </summary>
        public static readonly EffectKind[] Kinds =
        {
            OnWeapon(CharBuffs.CHAR_BUFF_FLAME, "Fire weapon", "Adds fire damage to your weapon."),
            OnWeapon(CharBuffs.CHAR_BUFF_LIT, "Lightning weapon", "Adds lightning damage to your weapon."),
            OnWeapon(CharBuffs.CHAR_BUFF_POISON, "Poison weapon", "Adds poison damage to your weapon."),
            OnWeapon(CharBuffs.CHAR_BUFF_HOLY, "Holy weapon", "Adds holy damage to your weapon."),
            OnWeapon(CharBuffs.CHAR_BUFF_DARK, "Arcane weapon", "Adds arcane damage to your weapon."),
            new EffectKind(CharBuffs.CHAR_BUFF_PROTECT, "Divine protection", "Doubles your defense, like Water of Blessing."),
            new EffectKind(CharBuffs.CHAR_BUFF_PHYS_DEF, "Divine Armor", "More defense against physical attacks."),
            new EffectKind(CharBuffs.CHAR_BUFF_MAG_DEF, "Ethereal Intervention", "More defense against magical attacks."),
            new EffectKind(CharBuffs.CHAR_BUFF_MAG_ATK, "Sky Crystal", "Your magic does a quarter more damage."),
            new EffectKind(CharBuffs.CHAR_BUFF_ALL, "Goldenwine", "More defense, and enemies leave more gold."),
            new EffectKind(CharBuffs.CHAR_BUFF_WILL, "Divine Will", "Stamina comes back faster, like with a warhorn."),
            new EffectKind(CharBuffs.CHAR_BUFF_FOCUS, "Clarity", "Your hits give back focus."),
            new EffectKind(CharBuffs.CHAR_BUFF_LIGHT, "Light", "You shine and light up dark places."),
            new EffectKind(CharBuffs.CHAR_BUFF_VISION, "Undersight", "You see things that are hidden."),
            Harmful(CharBuffs.CHAR_DEBUFF_FIRE, "Burning", "Takes 1% of your health every second and leaves wounds."),
            Harmful(CharBuffs.CHAR_DEBUFF_LIGHTNING, "Shocked", "Takes 1% of your health every second, and stamina too."),
            Harmful(CharBuffs.CHAR_DEBUFF_POISON, "Poisoned", "Takes 1% of your health every second."),
            new EffectKind(CharBuffs.CHAR_DEBUFF_BLOODIED, "Defiled", "Your armor does nothing, like after a Flask of Defilement.") { Bad = true }
        };

        private static EffectKind OnWeapon(int id, string title, string about) { return new EffectKind(id, title, about) { OnWeapon = true }; }
        private static EffectKind Harmful(int id, string title, string about) { return new EffectKind(id, title, about) { Bad = true, Hurts = true }; }

        /// <summary>Start an effect, also when it is already there.</summary>
        public static void Set(Character c, EffectKind kind, float seconds)
        {
            // Harmful effects count down their damage, all others their seconds. For weapons the second value is the strength.
            float perSecond = kind.Hurts ? c.stats.GetMaxHP() * HealthPerSecond : kind.OnWeapon ? CharBuffs.ITEM_BUFF_AMT : 0f;
            Write(c, kind.Id, kind.Hurts ? perSecond * seconds : seconds, perSecond, kind.Hurts ? FullDose : 0f);
        }

        public static void Clear(Character c, int id) { Write(c, id, 0f, 0f, 0f); }

        /// <summary>End all bad effects like the items of the game do. False keeps the player upside down when they are.</summary>
        public static void ClearBad(Character c) { Cleanse(c.buffs, false); }

        public static float SecondsLeft(Character c, EffectKind kind)
        {
            var effect = ((Array)All.GetValue(c.buffs)).GetValue(kind.Id);
            float left = (float)Left.GetValue(effect);
            if (!kind.Hurts || left <= 0f) return left;
            // Before the dose is high enough, poison does nothing yet.
            if (kind.Id == CharBuffs.CHAR_DEBUFF_POISON && (float)Dose.GetValue(effect) <= PoisonResistance(c.stats)) return 0f;
            float perSecond = (float)PerSecond.GetValue(effect);
            return perSecond > 0f ? left / perSecond : 0f;
        }

        private static readonly Func<CharStats, float> PoisonResistance = AccessTools.MethodDelegate<Func<CharStats, float>>(AccessTools.Method(typeof(CharStats), "GetPoisonBuildupDefense"));

        private static void Write(Character c, int id, float left, float perSecond, float dose)
        {
            var effects = (Array)All.GetValue(c.buffs);
            var effect = effects.GetValue(id);
            Left.SetValue(effect, left);
            PerSecond.SetValue(effect, perSecond);
            Dose.SetValue(effect, dose);
            effects.SetValue(effect, id);
        }
    }
}
