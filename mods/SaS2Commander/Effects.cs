using System;
using HarmonyLib;
using ProjectMage;
using ProjectMage.character.buffs;
using ProjectMage.gamestate;
using ProjectMage.map.smash;

namespace Commander
{
    /// <summary>The effects of Salt and Sacrifice.</summary>
    internal static class Effects
    {
        /// <summary>Share of the full health that a harmful effect takes every second.</summary>
        private const float HealthPerSecond = 0.01f;
        /// <summary>Some effects, like poison and frost, only start after several hits. This is more than anyone can resist.</summary>
        private const float FullDose = 1000f;

        private static readonly Func<SmashMgr, Rand, int> SomeObject = AccessTools.MethodDelegate<Func<SmashMgr, Rand, int>>(AccessTools.Method(typeof(SmashMgr), "GetImg"));
        private static readonly Rand Rand = new Rand();

        /// <summary>
        /// Left out: effects that only monsters or invaders use, bleeding, which only does something when it starts, and small versions of others.
        /// Healing and invincibility are in DevTools.
        /// </summary>
        public static readonly EffectKind[] Kinds =
        {
            OnWeapon(CharBuffs.BUFF_TAR_FIRE, "Fire weapon", "Your hits set enemies on fire."),
            OnWeapon(CharBuffs.BUFF_TAR_COLD, "Cold weapon", "Your hits chill enemies."),
            OnWeapon(CharBuffs.BUFF_TAR_POISON, "Poison weapon", "Your hits poison enemies."),
            OnWeapon(CharBuffs.BUFF_TAR_LIGHT, "Lightning weapon", "Your hits shock enemies."),
            OnWeapon(CharBuffs.BUFF_TAR_DARK, "Dark weapon", "Your hits curse enemies."),
            new EffectKind(CharBuffs.BUFF_AMPED_WEAPON, "Stronger weapon", "Your weapon does half more damage. With a time it ends when you switch weapons."),
            new EffectKind(CharBuffs.BUFF_BLESS, "Blessing", "A quarter more damage and 25 more defense."),
            new EffectKind(CharBuffs.BUFF_VAMPIRE, "Vampirism", "Your hits heal you for 5% of their damage."),
            new EffectKind(CharBuffs.BUFF_STAMINA, "Endurance", "Stamina comes back faster."),
            new EffectKind(CharBuffs.BUFF_INVISIBLE, "Invisibility", "Hides your body. Monsters still find you. Online it lasts a minute at most.") { MostOnline = 60 },
            new EffectKind(CharBuffs.BUFF_CHAMELEON, "Disguise", "You look like an object of this area until you attack or get hit.") { Endless = true },
            Harmful(CharBuffs.DEBUFF_BURNING, "Burning", "Takes 1% of your health every second."),
            Harmful(CharBuffs.DEBUFF_POISONED, "Poisoned", "Takes 1% of your health every second."),
            Harmful(CharBuffs.DEBUFF_SHOCKED, "Shocked", "Takes 1% of your health every second."),
            Harmful(CharBuffs.DEBUFF_FUNGUSED, "Fungus", "Takes 1% of your health every second."),
            Harmful(CharBuffs.DEBUFF_CURSED, "Cursed", "Takes 1% of your health every second."),
            new EffectKind(CharBuffs.DEBUFF_FROZEN, "Frozen", "You move at half speed.") { Bad = true },
            new EffectKind(CharBuffs.DEBUFF_CONFUSED, "Confused", "Left and right are swapped, and so are jump and roll.") { Bad = true }
        };

        private static EffectKind OnWeapon(int id, string title, string about) { return new EffectKind(id, title, about + " With a time it ends when you switch weapons.") { OnWeapon = true }; }
        private static EffectKind Harmful(int id, string title, string about) { return new EffectKind(id, title, about) { Bad = true, Hurts = true }; }

        /// <summary>Start an effect, also when it is already there.</summary>
        public static void Set(Character c, EffectKind kind, float seconds)
        {
            // The game adds to an effect that is already there.
            Clear(c, kind.Id);
            int image = -1;
            if (kind.Id == CharBuffs.BUFF_CHAMELEON) c.buffs.chameleonImg = image = SomeObject(GameSessionMgr.gameSession.mapMgr.smashMgr, Rand);
            // Harmful effects spread their power over the whole time as damage.
            float power = kind.Hurts ? c.stats.GetMaxHP() * HealthPerSecond * seconds : kind.Bad ? 0f : 1f;
            float dose = c.buffs.buff[kind.Id].threshhold ? FullDose : 0f;
            c.buffs.SetBuff(kind.Id, power, seconds, dose);
            NetworkEvents.OnSetBuff(c.ID, kind.Id, power, seconds, dose, image, 0f);
        }

        public static void Clear(Character c, int id)
        {
            if (id == CharBuffs.BUFF_CHAMELEON)
            {
                // An attack ends it like this. It takes a second to fade away, and the other players notice it too.
                c.buffs.CharAttack();
                return;
            }
            bool tell = IsBad(id) && c.buffs.buff[id].duration > 0f;
            c.buffs.buff[id].duration = 0f;
            c.buffs.buff[id].build = 0f;
            if (tell) TellOthers(c);
        }

        /// <summary>The game can only tell the other players that all bad effects are over, so the ones that are left have to start there again.</summary>
        private static void TellOthers(Character c)
        {
            NetworkEvents.OnBuffCleanse(c.ID);
            for (int id = 0; id < CharBuffs.TOTAL_BUFFS; id++)
            {
                var left = c.buffs.buff[id];
                if (IsBad(id) && left.duration > 0f) NetworkEvents.OnSetBuff(c.ID, id, left.power, left.duration, left.build, -1, left.maxDuration);
            }
        }

        /// <summary>The ones that Cleanse ends.</summary>
        private static bool IsBad(int id) { return id >= CharBuffs.DEBUFF_POISONED && id <= CharBuffs.DEBUFF_ELECTRIFIED || id >= CharBuffs.DEBUFF_CONFUSED && id <= CharBuffs.DEBUFF_CENSER; }

        /// <summary>End all bad effects like the items of the game do. This also tells the other players.</summary>
        public static void ClearBad(Character c) { c.buffs.Cleanse(); }

        public static float SecondsLeft(Character c, EffectKind kind)
        {
            var effect = c.buffs.buff[kind.Id];
            // Only fading away.
            if (kind.Id == CharBuffs.BUFF_CHAMELEON && effect.duration <= 1f) return 0f;
            return effect.threshhold && effect.build < effect.buildThresh ? 0f : effect.duration;
        }
    }
}
