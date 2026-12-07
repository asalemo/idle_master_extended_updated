using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Threading.Tasks;

namespace IdleMasterExtended
{
    internal sealed class QueueFilter
    {
        private readonly HashSet<int> owned;
        private readonly HashSet<int> installed;

        internal QueueFilter(HashSet<int> owned, IEnumerable<int> installed)
        {
            this.owned = owned;
            this.installed = new HashSet<int>(installed);
        }

        internal bool Matches(Badge badge) =>
            badge.RemainingCard > 0 && owned.Contains(badge.AppId) && !installed.Contains(badge.AppId);

        internal static async Task<QueueFilter> LoadAsync()
        {
            var unavailable = new HashSet<int>();
            var installed = await Task.Run(() => InstalledGames.Scan(requireComplete: true, unavailable: unavailable));
            var owned = await CookieClient.GetOwnedGamesAsync();
            if (owned == null) throw new InvalidDataException("Steam did not confirm game ownership.");
            return new QueueFilter(owned, installed.Select(game => game.AppId).Concat(unavailable));
        }
    }
}
