using System;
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
        static void Main(string[] args)
        {
            consoleDiagnostics = Array.IndexOf(args, "--diagnostics-console") >= 0;
            if (Array.IndexOf(args, "--help") >= 0)
            {
                Console.WriteLine("IdleMasterExtended.exe [--diagnostics-console]");
                return;
            }
            Trace("application started");
            IdleMaster.WindowsErrorReporting.DisableErrorWindows();
            System.Net.WebRequest.DefaultCachePolicy = new System.Net.Cache.RequestCachePolicy(
                System.Net.Cache.RequestCacheLevel.NoCacheNoStore);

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
        }
    }
}
