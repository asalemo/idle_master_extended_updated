using System;
using System.Diagnostics;
using System.Globalization;
using System.Net;
using System.Text.RegularExpressions;
using System.Threading.Tasks;
using HtmlDocument = HtmlAgilityPack.HtmlDocument;
using System.Windows.Forms;

namespace IdleMasterExtended
{
    static class Program
    {
        private static bool consoleDiagnostics;

        // Only call with fixed event names and non-sensitive values.
        internal static void Trace(string message)
        {
            if (!consoleDiagnostics) return;
            try
            {
                Console.WriteLine($"{DateTime.Now:HH:mm:ss} {message}");
                Console.Out.Flush();
            }
            catch (System.IO.IOException) { consoleDiagnostics = false; }
        }

        /// <summary>
        /// The main entry point for the application.
        /// </summary>
        [STAThread]
        static int Main(string[] args)
        {
            consoleDiagnostics = Array.IndexOf(args, "--diagnostics-console") >= 0;
            if (Array.IndexOf(args, "--help") >= 0)
            {
                Console.WriteLine("IdleMasterExtended.exe [--diagnostics-console] | --check-steam [AppID] | --check-queue-filter [AppID] | --check-card-overview [AppID]");
                return 0;
            }
            IdleMaster.WindowsErrorReporting.DisableErrorWindows();
            System.Net.WebRequest.DefaultCachePolicy = new System.Net.Cache.RequestCachePolicy(
                System.Net.Cache.RequestCacheLevel.NoCacheNoStore);

            if (args.Length > 0 && (args[0] == "--check-steam" || args[0] == "--check-queue-filter" || args[0] == "--check-card-overview"))
                return CheckSteamAsync(args).GetAwaiter().GetResult();

            Trace("application started");
            Application.ThreadException += (o, a) => Logger.Exception(a.Exception);
            Application.SetUnhandledExceptionMode(UnhandledExceptionMode.CatchException);
            Application.EnableVisualStyles();
            Application.SetCompatibleTextRenderingDefault(false);

            try { Application.Run(new frmMain()); }
            catch (Exception ex)
            {
                Logger.Exception(ex, "Desktop application stopped.");
                Trace("application failed");
            }
            finally { Trace("application stopped"); }
            return 0;
        }

        private static async Task<int> CheckSteamAsync(string[] args)
        {
            bool checkOverview = args[0] == "--check-card-overview";
            int appId = 0;
            if (args.Length > 2 || (args.Length == 2 &&
                (!int.TryParse(args[1], NumberStyles.None, CultureInfo.InvariantCulture, out appId) || appId <= 0)))
            {
                Console.WriteLine($"Usage: {args[0]} [AppID]");
                return 2;
            }

            try
            {
                var steamProcesses = Process.GetProcessesByName("steam");
                Console.WriteLine(steamProcesses.Length > 0 ? "Steam client: running." : "Steam client: not running.");
                foreach (var steam in steamProcesses) steam.Dispose();
                var saved = ManualSession.Restore();
                if (saved == null)
                {
                    Console.WriteLine("Steam session: no remembered session.");
                    return 3;
                }
                var connection = await CookieClient.CheckManualSessionAsync(saved);
                Console.WriteLine($"Steam session: {connection}");
                if (connection == SessionStatus.Expired)
                    Console.WriteLine("Sign in again and select Remember this Steam session on this PC.");
                if (connection != SessionStatus.Connected) return 3;
                ManualSession.Current = saved;

                HttpStatusCode? status = null;
                var privateGames = await CookieClient.GetPrivateGamesAsync(code => status = code);
                if (privateGames == null)
                {
                    Console.WriteLine(status.HasValue ? $"Privacy verification failed: HTTP {(int)status.Value}" :
                        "Privacy verification unavailable.");
                    return 4;
                }
                Console.WriteLine($"Privacy verified: {privateGames.Count} private games.");
                QueueFilter filter = null;
                if (args[0] == "--check-queue-filter")
                {
                    try { filter = await QueueFilter.LoadAsync(); }
                    catch (Exception)
                    {
                        Console.WriteLine("Queue filter unavailable: Steam ownership or installation state could not be verified.");
                        return 7;
                    }
                }
                if (appId == 0) appId = await FindSampleAppAsync(
                    candidate => !privateGames.Contains(candidate.AppId) && (filter == null || filter.Matches(candidate)),
                    scanAllPages: filter != null || checkOverview);
                if (appId == 0)
                {
                    Console.WriteLine(checkOverview ? "No game with remaining cards found." :
                        filter == null ? "No eligible game on the first badge page. You can specify an AppID." :
                        "No eligible game matched the queue filter.");
                    return 5;
                }
                bool isPrivate = privateGames.Contains(appId);
                if (isPrivate && !checkOverview)
                {
                    Console.WriteLine($"AppID {appId}: skipped (private).");
                    return 0;
                }

                var badge = new Badge { AppId = appId };
                if (!(await badge.CanCardDrops()).HasValue)
                {
                    if (checkOverview && isPrivate)
                        Console.WriteLine(CardOverviewRow.Describe(true, false, false, null));
                    Console.WriteLine($"AppID {appId}: badge read failed.");
                    return 5;
                }
                Console.WriteLine($"AppID {appId}: {badge.RemainingCard} cards remaining.");
                if (checkOverview && badge.RemainingCard > 0)
                {
                    var row = new CardOverviewRow(badge, CardOverviewRow.Describe(isPrivate, false, false, null));
                    Console.WriteLine($"Card overview: {row.Reason}");
                    using (var thumbnail = await CardOverviewForm.FetchThumbnailAsync(row.AppId, System.Threading.CancellationToken.None))
                        Console.WriteLine(thumbnail == null ? "Steam image unavailable." :
                            $"Steam thumbnail decoded: {thumbnail.Width} × {thumbnail.Height}.");
                }
                else if (checkOverview)
                    Console.WriteLine("Card overview: excluded (no cards remaining).");
                if (filter != null)
                    Console.WriteLine(filter.Matches(badge) ? "Queue filter: included (owned, not installed, cards remaining)." :
                        "Queue filter: excluded.");
                return 0;
            }
            catch (Exception)
            {
                Console.WriteLine("Steam check failed.");
                return 6;
            }
            finally { ManualSession.Current = null; }
        }

        private static async Task<int> FindSampleAppAsync(Func<Badge, bool> matches, bool scanAllPages)
        {
            int pages = 1;
            for (int page = 1; page <= pages; page++)
            {
                string html = await CookieClient.GetHttpAsync($"{SteamProfile.ProfileUrl}/badges/?p={page}", count: 0);
                var document = new HtmlDocument();
                document.LoadHtml(html);
                if (page == 1 && scanAllPages) pages = frmMain.ExtractTotalBadgePages(document);
                var rows = document.DocumentNode.SelectNodes("//div[@class='badge_row is_link']");
                if (rows == null)
                {
                    if (document.DocumentNode.SelectSingleNode("//div[@class='badges_sheet']") == null)
                        throw new System.IO.InvalidDataException("Unrecognized Steam badge page.");
                    continue;
                }
                foreach (var row in rows)
                {
                    string cards = Badge.ReadRemainingCards(row);
                    if (cards == null || cards == "0") continue;
                    var link = row.SelectSingleNode(".//a[@class='badge_row_overlay']");
                    string href = link?.GetAttributeValue("href", "") ?? "";
                    if (href.Contains("border=1")) continue;
                    var match = Regex.Match(href, @"/gamecards/(\d+)/");
                    if (int.TryParse(match.Groups[1].Value, out var id) && id > 0 &&
                        matches(new Badge { AppId = id, RemainingCard = int.Parse(cards, CultureInfo.InvariantCulture) }))
                        return id;
                }
            }
            return 0;
        }
    }
}
