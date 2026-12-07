using System;
using System.Net;
using System.Collections.Generic;
using System.Net.Http;
using System.Web.Script.Serialization;
using System.Text;
using System.Threading.Tasks;
using HtmlAgilityPack;
using IdleMasterExtended.Properties;

namespace IdleMasterExtended
{
    internal enum SessionStatus { Connected, Expired, Unavailable }

    public class CookieClient : WebClient
    {
        internal CookieContainer Cookie = new CookieContainer();

        private bool sessionExpired;

        /// <summary>
        /// Instantiates a new <c>CookieClient</c> object.
        /// </summary>
        public CookieClient() : this(ManualSession.Current) { }

        internal CookieClient(ManualSession session)
        {
            Cookie = GenerateCookies(session);
            Encoding = Encoding.UTF8;
        }

        /// <summary>
        /// Method <c>GetHttpAsync</c> will asynchronosly use a HTTP GET request (via <c>WebClient</c>) to the provided parameter <c>url</c>
        /// </summary>
        /// <param name="url">URL to send a GET request to</param>
        /// <param name="count">Number of retries to send a GET request</param>
        /// <returns>The HTML content of the HTTP GET response</returns>
        public static async Task<string> GetHttpAsync(string url, int count = 3)
        {
            var session = SteamBrowserSession.Active;
            if (session != null)
            {
                string page = await session.ReadAsync(url);
                return page == "EXPIRED" ? string.Empty : page;
            }
            // Use the same badge language as the private browser session.
            url += url.Contains("?") ? "&l=english" : "?l=english";
            for (int attempt = 0; attempt <= count; attempt++)
            {
                using (var client = new CookieClient())
                {
                    try
                    {
                        string content = await client.DownloadStringTaskAsync(url);
                        if (!string.IsNullOrWhiteSpace(content)) return content;
                    }
                    catch (WebException ex)
                    {
                        if (attempt == count) Logger.Exception(ex, "Steam Community request failed.");
                    }
                }
                if (attempt < count) await Task.Delay(TimeSpan.FromSeconds(1 << Math.Min(attempt, 4)));
            }
            return string.Empty;
        }

        private const string PrivateListApi = "https://api.steampowered.com/IAccountPrivateAppsService/GetPrivateAppList/v1/";

        internal static HashSet<int> ParsePrivateList(string json)
        {
            var serializer = new JavaScriptSerializer();
            var root = serializer.DeserializeObject(json) as Dictionary<string, object>;
            if (root == null || !root.TryGetValue("response", out var envelope) || !(envelope is Dictionary<string, object> response) ||
                !response.TryGetValue("private_apps", out var apps) || !(apps is Dictionary<string, object> list)) return null;
            var ids = new HashSet<int>();
            if (!list.TryGetValue("appids", out var value)) return ids;
            if (!(value is object[] values)) return null;
            foreach (var id in values)
            {
                if (!(id is int number) || number <= 0) return null;
                ids.Add(number);
            }
            return ids;
        }

        internal static string GetCommunityWebToken(string steamId, string login)
        {
            if (string.IsNullOrEmpty(steamId) || string.IsNullOrEmpty(login)) return null;
            // The chat token lacks permission to read account privacy. Use the Community web session token.
            var parts = WebUtility.UrlDecode(login).Split(new[] { "||" }, StringSplitOptions.None);
            return parts.Length == 2 && parts[0] == steamId &&
                System.Text.RegularExpressions.Regex.IsMatch(parts[1], @"\A[A-Za-z0-9_-]+\.[A-Za-z0-9_-]+\.[A-Za-z0-9_-]+\z")
                ? parts[1] : null;
        }

        private static async Task<ManualSession> GetCommunitySessionAsync()
        {
            var browser = SteamBrowserSession.Active;
            return browser == null ? ManualSession.Current : await browser.GetCommunitySessionAsync();
        }

        internal static HashSet<int> ParseOwnedGames(string json)
        {
            var serializer = new JavaScriptSerializer { MaxJsonLength = 16 * 1024 * 1024 };
            var root = serializer.DeserializeObject(json) as Dictionary<string, object>;
            if (root == null || !root.TryGetValue("response", out var envelope) ||
                !(envelope is Dictionary<string, object> response) ||
                !response.TryGetValue("game_count", out var count) || !(count is int expected) || expected < 0)
                return null;

            var ids = new HashSet<int>();
            if (!response.TryGetValue("games", out var games)) return expected == 0 ? ids : null;
            if (!(games is object[] entries)) return null;
            foreach (var entry in entries)
            {
                if (!(entry is Dictionary<string, object> game) || !game.TryGetValue("appid", out var value) ||
                    !(value is int id) || id <= 0 || !ids.Add(id))
                    return null;
            }
            return ids.Count == expected ? ids : null;
        }

        internal static async Task<HashSet<int>> GetOwnedGamesAsync()
        {
            try
            {
                var session = await GetCommunitySessionAsync();
                if (session == null) return null;
                var token = GetCommunityWebToken(session.SteamId, session.Login);
                if (token == null) return null;
                using (var handler = new HttpClientHandler { UseCookies = false, AllowAutoRedirect = false })
                using (var client = new HttpClient(handler) { Timeout = TimeSpan.FromSeconds(15), MaxResponseContentBufferSize = 16 * 1024 * 1024 })
                {
                    var url = "https://api.steampowered.com/IPlayerService/GetOwnedGames/v1/?steamid=" + session.SteamId +
                        "&include_played_free_games=true&access_token=" + Uri.EscapeDataString(token);
                    return ParseOwnedGames(await client.GetStringAsync(url));
                }
            }
            // Only report a generic error. Request URLs can contain the Steam token.
            catch (Exception) { return null; }
        }

        internal static async Task<HashSet<int>> GetPrivateGamesAsync(Action<HttpStatusCode> reportStatus = null)
        {
            try
            {
                var session = await GetCommunitySessionAsync();
                if (session == null) return null;
                var token = GetCommunityWebToken(session.SteamId, session.Login);
                if (token == null) return null;
                using (var handler = new HttpClientHandler { UseCookies = false, AllowAutoRedirect = false })
                using (var client = new HttpClient(handler) { Timeout = TimeSpan.FromSeconds(15) })
                {
                    using (var response = await client.GetAsync(PrivateListApi + "?access_token=" + Uri.EscapeDataString(token)))
                    {
                        reportStatus?.Invoke(response.StatusCode);
                        return response.IsSuccessStatusCode ? ParsePrivateList(await response.Content.ReadAsStringAsync()) : null;
                    }
                }
            }
            // Authentication errors may contain the request URL. Only report a localized status.
            catch (Exception) { return null; }
        }

        internal static async Task<SessionStatus> CheckSessionAsync()
        {
            var session = SteamBrowserSession.Active;
            if (session != null)
            {
                var result = await session.ReadAsync(session.ProfileUrl);
                if (result == "EXPIRED") return SessionStatus.Expired;
                return result == "CONNECTED" ? SessionStatus.Connected : SessionStatus.Unavailable;
            }
            return await CheckManualSessionAsync(ManualSession.Current);
        }

        internal static bool IsCommunityTokenExpired(string token, DateTimeOffset now)
        {
            if (string.IsNullOrEmpty(token)) return false;
            try
            {
                var parts = token.Split('.');
                if (parts.Length != 3) return false;
                string payload = parts[1].Replace('-', '+').Replace('_', '/');
                payload = payload.PadRight(payload.Length + (4 - payload.Length % 4) % 4, '=');
                var json = Encoding.UTF8.GetString(Convert.FromBase64String(payload));
                var claims = new JavaScriptSerializer().DeserializeObject(json) as Dictionary<string, object>;
                if (claims == null || !claims.TryGetValue("exp", out var exp)) return false;
                // The claim is only used to reject an expired token. Steam still validates the session.
                if (exp is int seconds) return seconds <= now.ToUnixTimeSeconds();
                return exp is long longSeconds && longSeconds <= now.ToUnixTimeSeconds();
            }
            catch (Exception ex) when (ex is FormatException || ex is ArgumentException || ex is InvalidOperationException)
            {
                return false;
            }
        }

        internal static SessionStatus ReadCommunitySessionStatus(string json, string expectedAccount)
        {
            var auth = new JavaScriptSerializer().DeserializeObject(json) as Dictionary<string, object>;
            if (auth == null || !auth.TryGetValue("logged_in", out var flag) || !(flag is bool loggedIn))
                return SessionStatus.Unavailable;
            if (!loggedIn) return SessionStatus.Expired;
            return auth.TryGetValue("steamid", out var id) &&
                Convert.ToString(id, System.Globalization.CultureInfo.InvariantCulture) == expectedAccount
                ? SessionStatus.Connected : SessionStatus.Unavailable;
        }

        internal static async Task<SessionStatus> CheckManualSessionAsync(ManualSession candidate)
        {
            if (candidate == null || candidate.SteamId.Length != 17 || string.IsNullOrEmpty(candidate.SessionId)) return SessionStatus.Expired;
            if (IsCommunityTokenExpired(GetCommunityWebToken(candidate.SteamId, candidate.Login), DateTimeOffset.UtcNow))
                return SessionStatus.Expired;
            using (var client = new CookieClient(candidate))
            {
                try
                {
                    var page = await client.DownloadStringTaskAsync(candidate.Url);
                    if (client.sessionExpired) return SessionStatus.Expired;
                    var document = new HtmlDocument();
                    document.LoadHtml(page);
                    var marker = document.DocumentNode.SelectSingleNode("//span[@class='notification_count']");
                    if (marker != null) return SessionStatus.Connected;
                    var auth = await client.DownloadStringTaskAsync("https://steamcommunity.com/chat/clientjstoken");
                    if (client.sessionExpired) return SessionStatus.Expired;
                    return ReadCommunitySessionStatus(auth, candidate.SteamId);
                }
                catch (Exception ex) when (ex is WebException || ex is ArgumentException || ex is InvalidOperationException)
                {
                    Logger.Exception(ex, "Steam Community session check unavailable.");
                    return SessionStatus.Unavailable;
                }
            }
        }

        protected override WebRequest GetWebRequest(Uri address)
        {
            var request = base.GetWebRequest(address);
            
            if (request is HttpWebRequest)
                (request as HttpWebRequest).CookieContainer = Cookie;
            
            return request;
        }

        protected override WebResponse GetWebResponse(WebRequest request, System.IAsyncResult result)
        {
            var response = (HttpWebResponse)base.GetWebResponse(request, result);
            var cookie = response.Cookies["steamLoginSecure"];
            sessionExpired = response.ResponseUri.Host == "steamcommunity.com" &&
                (response.ResponseUri.AbsolutePath.StartsWith("/login/", StringComparison.OrdinalIgnoreCase) ||
                 (cookie != null && (cookie.Expired || cookie.Value == "deleted")));
            return response;
        }

        private static CookieContainer GenerateCookies(ManualSession session)
        {
            var cookies = new CookieContainer();
            if (session == null) return cookies;
            var target = new Uri("https://steamcommunity.com");
            cookies.Add(target, new Cookie("sessionid", session.SessionId));
            cookies.Add(target, new Cookie("steamLoginSecure", session.Login));
            if (!string.IsNullOrEmpty(session.Parental))
                cookies.Add(target, new Cookie("steamparental", session.Parental));
            return cookies;
        }
    }
}
