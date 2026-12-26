using System;
using System.Collections.Generic;
using System.IO;

namespace Commander
{
    /// <summary>The kits that the player made in the app. The ones with a key also work while the app is closed.</summary>
    internal sealed class KitKeeper
    {
        private const double ShowSeconds = 4;

        private sealed class Kit
        {
            /// <summary>The same as what the app sends to give items.</summary>
            public Request Wish;
            /// <summary>The key counts again after it was let go.</summary>
            public bool Held = true;
        }

        private readonly GameHost _host;
        private readonly string _file;
        private readonly List<Kit> _kits = new List<Kit>();

        public KitKeeper(GameHost host, string file)
        {
            _host = host;
            _file = file;
        }

        public void Load()
        {
            _kits.Clear();
            if (!File.Exists(_file)) return;
            try
            {
                var file = MiniJson.AsObject(MiniJson.Parse(File.ReadAllText(_file))) ?? throw new FormatException("it is not a list of kits");
                foreach (var kit in new Request(file).List("kits"))
                    if (Api.IsKey(kit.Text("key"))) _kits.Add(new Kit { Wish = kit });
            }
            catch (Exception e) when (e is IOException || e is UnauthorizedAccessException || e is FormatException)
            {
                _host.Log("Could not read the kits: " + e.Message);
            }
        }

        /// <summary>Every press of a key gives its kit once. Nobody gets anything while no save is loaded or a menu of the game is open.</summary>
        public void Update(Person person)
        {
            foreach (var kit in _kits)
            {
                bool down = Api.KeyDown(kit.Wish.Text("key"));
                bool pressed = down && !kit.Held;
                kit.Held = down;
                if (!pressed || person == null || Api.InMenu(person)) continue;
                if (!_host.Do("give", person.Id, kit.Wish, out string answer)) _host.Show(kit.Wish.Text("name") + ": " + answer, ShowSeconds);
            }
        }
    }
}
