# Commander

Give yourself items in Salt and Sanctuary and Salt and Sacrifice while you play, and more.
It is an app next to the game, and everything in it only works while a save is loaded.

- Items: every item of the game, with the amount and level you want. Choose several to get them all at once.
  The list comes from the running game, so items from mods like Resalinated are in it too. In Salt and Sacrifice they can also go into your storage.
- Bag: see what you carry and have in storage, change the amount or level, or remove things.
- Kits: lists of items that you get with one click, or with a key in the game. The keys also work while the app is closed.
- Monsters: put any monster or boss in front of you, or kill all enemies near you.
  A few of Salt and Sacrifice are missing, like The Four Divines, because they only work in their own arena.
- Effects: give yourself good and bad effects for up to an hour, until you die, or for good, and end them.
  Persistent effects belong to one character. They come back after dying and loading, also while the app is closed. During invasions they are off.
- Travel: go to any sanctuary or shrine in Salt and Sanctuary, or to any checkpoint of the area in Salt and Sacrifice.
  You can also save the spot where you stand and jump back to it later.

The Style button at the top changes how items and monsters look, with five types to pick from and your own sizes.

Health, stamina, money, salt and attributes are not in here, because DevTools for [Salt and Sanctuary](https://github.com/xamionex/SaS1DevTools) and [Salt and Sacrifice](https://github.com/xamionex/SaS2DevTools) has them.

## Installing

1. Install BepInEx for [Salt and Sanctuary](https://www.nexusmods.com/saltandsanctuary/mods/109) or [Salt and Sacrifice](https://www.nexusmods.com/saltandsacrifice/mods/43).
2. Download the `-github` file for Windows, Linux or macOS from the [latest release](https://github.com/xamionex/commander/releases/latest), unpack it anywhere and start it. It finds your games by itself.
   On macOS, Commander only works with Salt and Sanctuary, because Salt and Sacrifice is a different Unity build there.
3. Press Install mod at the top of the app, then start the game.

If the app still says "Start the game first" while you play on Windows, install BepInEx again from the link above. The newest Salt and Sanctuary only loads mods with the one from December 13, 2026 or later.

The mods are inside the app. When you start a newer Commander, it updates the mods in both games by itself.
The version from GitHub can also check for a newer Commander, which makes 1 call to GitHub at every start, and install it by itself. It asks you first.
To change your answers, use the Updates menu at the top of the app. The `-nexus` version never goes online for updates.
After an update it shows what changed, and the Changelog button at the top shows it again.

## Your save

Commander changes your character for real, and the game saves it like everything else.
Before the first change, the mod copies the save of everyone who plays on this PC to a `Commander backups` folder and keeps the newest 10 copies of each slot.
On Windows it is in `Documents\Salt and Sanctuary` or `Documents\Salt and Sacrifice`, next to `savedata`. With Proton, `Documents` is in `steamapps/compatdata/1437400/pfx/drive_c/users/steamuser`. In the Linux version of Salt and Sanctuary it is in `~/.local/share/SaltAndSanctuary`, and on macOS in `~/Library/Application Support/SaltAndSanctuary`.
To go back to a copy, close the game and put it in the place of your save, for example as `dat0.slv`.

Some items can skip parts of the story, like keys. The app marks them.
Bosses that belong to the story can't be killed from the app, only the ones that you added.

Items from Commander don't unlock achievements when you get them, and bosses that you added don't count for the story.
The game can still unlock an achievement later because of what you own, for example when you rest with every refillable item in Salt and Sacrifice.
In Salt and Sanctuary, the achievements for the first and the fifth brand need exactly that many when you find one. A brand from Commander can make you miss them, so remove it before you find a real one.

## Two players

With two players on one PC, choose at the top of the app who gets everything. Traveling and jumping always takes both along.

Online, things only change for your own character:

- Only the host can add and kill monsters.
- Nobody can travel or jump.
- Nothing works during invasions and in the Colosseum. In Salt and Sacrifice that is also true while a Dawnlight Cooperator is there, because the game matches you with strangers for that.
- In Salt and Sanctuary with SaSTogether, using Commander switches random matchmaking off until you go back to the main menu. Friends can still join.
  Keys that you give yourself don't go to your friends, but friends who join you later get every key that you carry.

## Building

App: `cargo build --release`, or `./local_build.sh build` to use the checkouts of sas-parser, sas-ui and xnb-rs next to this folder.

Mods, in `mods/SaS1Commander` or `mods/SaS2Commander`:

1. Put the game and BepInEx dlls in `lib`.
2. Write the path of your game folder in `.gamelocation` to copy the mod there after every build.
3. Run `dotnet build -c Release`.

This also copies the mod to `mods/dist`, which the app has built in, so build the mods before the app and commit that folder.
The app and the mods share the version in `Cargo.toml`. Pushing a tag like `v0.1.0` makes a release on GitHub.
Add the changes of a new version to the top of `CHANGELOG.md`. The popup and the GitHub release use it, and the tests fail without an entry.
Start a line with `GitHub version: ` to leave it out of the `-nexus` version.

Tests: `./local_build.sh test` for the app and `dotnet run --project mods/tests` for the parts of the mods that work without a game.
