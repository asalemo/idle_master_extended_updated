using System;
using System.Collections.Generic;

namespace IdleMasterExtended
{
    public class Statistics
    {
        internal sealed class GameProgress
        {
            internal string Name;
            internal int? FirstCount, LastCount;
            internal DateTime? LastRead;
            internal int FailedReads;
            internal bool LatestReadFailed, HelperFailed;
            internal int? RotationMinutes;
            internal bool DroppedWhileActive;
            internal TimeSpan? ActiveSince;
            internal TimeSpan ActiveTime;

            internal TimeSpan TimeAt(TimeSpan now) => ActiveTime +
                (ActiveSince.HasValue ? now - ActiveSince.Value : TimeSpan.Zero);
        }

        private readonly Dictionary<int, GameProgress> games = new Dictionary<int, GameProgress>();

        internal IEnumerable<KeyValuePair<int, GameProgress>> Games => games;

        private GameProgress ForGame(int id)
        {
            if (!games.TryGetValue(id, out var game))
                games.Add(id, game = new GameProgress());
            return game;
        }

        internal GameProgress ProgressFor(int id) => games.TryGetValue(id, out var game) ? game : null;

        internal void HelperFailed(int id) => ForGame(id).HelperFailed = true;

        internal void MarkRotation(int id, TimeSpan unchanged) => ForGame(id).RotationMinutes = (int)unchanged.TotalMinutes;

        internal bool HasActiveDrop(int id) => games.TryGetValue(id, out var game) && game.DroppedWhileActive;

        internal void StartGame(int id, string name, TimeSpan now)
        {
            var game = ForGame(id);
            game.Name = name;
            game.HelperFailed = false;
            game.RotationMinutes = null;
            if (!game.ActiveSince.HasValue) game.ActiveSince = now;
        }

        internal void StopGame(int id, TimeSpan now)
        {
            if (!games.TryGetValue(id, out var game) || !game.ActiveSince.HasValue) return;
            game.ActiveTime = game.TimeAt(now);
            game.ActiveSince = null;
        }

        internal void FailedRead(int id)
        {
            Failed();
            var game = ForGame(id);
            game.FailedReads++;
            game.LatestReadFailed = true;
        }
        private readonly HashSet<int> completed = new HashSet<int>();
        private uint minutes, drops;
        internal int Failures { get; private set; }
        internal int Completed => completed.Count;
        public uint getSessionMinutesIdled() => minutes;
        public uint getSessionCardIdled() => drops;
        public void increaseMinutesIdled() => minutes++;
        internal void Failed() => Failures++;

        internal DateTime? LastRead(int id)
        {
            return games.TryGetValue(id, out var game) ? game.LastRead : null;
        }

        internal void Observe(int id, int count)
        {
            if (count < 0) return;
            var game = ForGame(id);
            if (game.LastCount.HasValue && game.LastCount.Value > count)
            {
                drops += (uint)(game.LastCount.Value - count);
                if (game.ActiveSince.HasValue) game.DroppedWhileActive = true;
                if (count == 0) completed.Add(id);
            }
            if (!game.FirstCount.HasValue) game.FirstCount = count;
            game.LastCount = count;
            game.LatestReadFailed = false;
            game.LastRead = DateTime.Now;
        }
    }
}
