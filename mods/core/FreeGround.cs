using System;
using System.Collections.Generic;
using System.Linq;

namespace Commander
{
    /// <summary>
    /// Finds places next to a character where something new can stand.
    /// It walks along the ground, so nothing ends up behind a wall, on the other side of a door or below a cliff.
    /// </summary>
    public static class FreeGround
    {
        private const float Step = 32f, FirstPlace = 220f, BetweenPlaces = 96f, DeepestStep = 100f;
        /// <summary>Monsters only notice somebody who is nearer than 500, so big ones may touch the player a little.</summary>
        private const float Gap = 60f, FarthestFirstPlace = 450f;
        /// <summary>Heights above the ground that have to be free. The lowest one is above any stair.</summary>
        private static readonly float[] Body = { 48f, 96f, 140f };
        private const float Feet = 16f;

        public struct Spot
        {
            public float X, Y;
        }

        /// <summary>
        /// Always gives as many spots as asked. Several can be the same when there is little room.
        /// The spots are in front of the character, or behind when there is no room in front.
        /// </summary>
        /// <param name="reach">How far the body of the new one reaches out. The games push everybody out of the big ones, so they need more distance.</param>
        /// <param name="solid">Whether there is a wall at a point.</param>
        /// <param name="ground">Height of the first ground below a point. Down is positive.</param>
        /// <param name="layer">The inside of a building is another layer than the outside. Nobody can see from one into the other.</param>
        public static List<Spot> Find(float x, float y, bool right, int count, float reach, Func<float, float, bool> solid, Func<float, float, float> ground, Func<float, float, int> layer)
        {
            float wanted = Math.Min(Math.Max(FirstPlace, reach + Gap), FarthestFirstPlace);
            foreach (float first in new[] { wanted, FirstPlace })
                foreach (float step in right ? new[] { Step, -Step } : new[] { -Step, Step })
                {
                    var spots = Walk(x, y, step, first, count, solid, ground, layer);
                    if (spots.Count > 0) return Enumerable.Range(0, count).Select(i => spots[i % spots.Count]).ToList();
                }
            return Enumerable.Repeat(new Spot { X = x, Y = y }, count).ToList();
        }

        private static List<Spot> Walk(float x, float y, float step, float first, int count, Func<float, float, bool> solid, Func<float, float, float> ground, Func<float, float, int> layer)
        {
            var spots = new List<Spot>();
            float walked = 0f, next = first;
            int start = layer(x, y - Feet);
            while (spots.Count < count)
            {
                x += step;
                walked += Step;
                if (Body.Any(height => solid(x, y - height))) break;
                float floor = ground(x, y - Body[0]);
                if (floor - y > DeepestStep || layer(x, floor - Feet) != start) break;
                y = floor;
                if (walked < next) continue;
                spots.Add(new Spot { X = x, Y = y });
                next += BetweenPlaces;
            }
            return spots;
        }
    }
}
