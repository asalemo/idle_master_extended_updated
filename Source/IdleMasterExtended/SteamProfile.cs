using System;
using System.Net;
using System.IO;
using System.Security.Cryptography;
using System.Web.Script.Serialization;
using System.Text;
using System.Xml;
using System.Threading.Tasks;
using IdleMasterExtended.Properties;

namespace IdleMasterExtended
{
    internal sealed class ManualSession
    {
        internal static ManualSession Current { get; set; }
        internal readonly string SessionId, Login, Parental, SteamId;
        internal string Url => "https://steamcommunity.com/profiles/" + SteamId;

        private static string SavedPath => Path.Combine(
            Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData),
            "IdleMasterExtended", "steam-session.bin");

        internal static ManualSession Restore()
        {
            if (!File.Exists(SavedPath)) return null;
            var bytes = ProtectedData.Unprotect(File.ReadAllBytes(SavedPath), null, DataProtectionScope.CurrentUser);
            var values = new JavaScriptSerializer().Deserialize<string[]>(Encoding.UTF8.GetString(bytes));
            if (values?.Length != 3) throw new InvalidDataException();
            return new ManualSession(values[0], values[1], values[2]);
        }

        internal void Save()
        {
            var json = new JavaScriptSerializer().Serialize(new[] { SessionId, Login, Parental });
            var bytes = ProtectedData.Protect(Encoding.UTF8.GetBytes(json), null, DataProtectionScope.CurrentUser);
            var path = SavedPath;
            Directory.CreateDirectory(Path.GetDirectoryName(path));
            var temporary = path + "." + Guid.NewGuid().ToString("N") + ".tmp";
            try
            {
                File.WriteAllBytes(temporary, bytes);
                if (File.Exists(path)) File.Replace(temporary, path, null);
                else File.Move(temporary, path);
            }
            finally { File.Delete(temporary); }
        }

        internal static void ForgetSaved() { if (File.Exists(SavedPath)) File.Delete(SavedPath); }

        internal ManualSession(string sessionId, string login, string parental)
        {
            SessionId = sessionId;
            Login = login;
            Parental = parental;
            SteamId = System.Text.RegularExpressions.Regex.Match(WebUtility.UrlDecode(login),
                @"\A[0-9]{17}(?=\||\z)").Value;
        }
    }

    internal class SteamProfile
    {
        internal static string GetSteamId() => SteamBrowserSession.Active?.SteamId ?? ManualSession.Current?.SteamId;
        internal static string ProfileUrl => SteamBrowserSession.Active?.ProfileUrl ?? ManualSession.Current?.Url;
        internal static bool HasSession => SteamBrowserSession.Active != null || ManualSession.Current != null;

        internal static async Task<string> GetSignedAsAsync()
        {
            var steamUrl = ProfileUrl;
            var userName = "User " + GetSteamId();
            try
            {
                string xmlRaw;
                using (var client = new WebClient { Encoding = Encoding.UTF8 })
                    xmlRaw = await client.DownloadStringTaskAsync(steamUrl + "/?xml=1");
                var xml = new XmlDocument();
                xml.LoadXml(xmlRaw);
                var nameNode = xml.SelectSingleNode("//steamID");
                if (nameNode != null)
                    userName = WebUtility.HtmlDecode(nameNode.InnerText);
            }
            catch (Exception ex)
            {
                Logger.Exception(ex, "Could not read Steam profile name.");
            }
            return localization.strings.signed_in_as + " " + userName;
        }
    }
}
