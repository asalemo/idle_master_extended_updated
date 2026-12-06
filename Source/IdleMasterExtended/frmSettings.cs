using System;
using System.Drawing;
using System.Windows.Forms;
using IdleMasterExtended.Properties;
using System.Threading;
using System.Text.RegularExpressions;
using System.Diagnostics;

namespace IdleMasterExtended
{
    public partial class frmSettings : Form
    {
        public frmSettings()
        {
            InitializeComponent();
        }

        private void btnCancel_Click(object sender, EventArgs e)
        {
            Close();
        }

        private void btnOK_Click(object sender, EventArgs e)
        {
            if (radIdleDefault.Checked)
            {
                Settings.Default.sort = "default";
            }
            if (radIdleLeastDrops.Checked)
            {
                Settings.Default.sort = "leastcards";
            }
            if (radIdleMostDrops.Checked)
            {
                Settings.Default.sort = "mostcards";
            }

            var selectedLanguage = cboLanguage.SelectedItem as string;
            if (selectedLanguage != null && Settings.Default.language != selectedLanguage)
            {
                Settings.Default.language = selectedLanguage;
                Logger.Report(localization.strings.please_restart);
            }

            Settings.Default.OneThenMany = Settings.Default.OnlyOneGameIdle 
                = Settings.Default.fastMode = Settings.Default.IdlingModeWhitelist = false;
            
            if (radFastMode.Checked)
            {
                Settings.Default.fastMode = true;
            }
            else if (radWhitelistMode.Checked)
            {
                Settings.Default.IdlingModeWhitelist = true;
            }
            else if (radOneThenMany.Checked)
            {
                Settings.Default.OneThenMany = true;
            }
            else
            {
                Settings.Default.OnlyOneGameIdle = !radManyThenOne.Checked;
            }

            Settings.Default.RotationMinutes = (int)rotationMinutes.Value;
            Settings.Default.minToTray = chkMinToTray.Checked;
            Settings.Default.ignoreclient = chkIgnoreClientStatus.Checked;
            Settings.Default.showUsername = chkShowUsername.Checked;
            Settings.Default.NoSleep = chkPreventSleep.Checked;
            Settings.Default.ShutdownWindowsOnDone = chkShutdown.Checked;
            Settings.Default.IdleOnlyPlayed = chkIdleOnlyPlayed.Checked;

            Settings.Default.Save();

            Close();
        }

        private void frmSettings_Load(object sender, EventArgs e)
        {
            RightToLeft = InterfaceLanguage.IsRightToLeft ? RightToLeft.Yes : RightToLeft.No;
            rotationMinutes.Value = Settings.Default.EffectiveRotationMinutes;
            lblRotationDelay.Text = localization.strings.ResourceManager.GetString("rotation_delay_minutes");
            rotationMinutes.AccessibleName = lblRotationDelay.Text;
            cboLanguage.Items.Insert(0, string.Empty);
            cboLanguage.Format += (control, item) => item.Value = InterfaceLanguage.DisplayName((string)item.ListItem);
            cboLanguage.SelectedIndex = Math.Max(0, cboLanguage.Items.IndexOf(Settings.Default.language));
            cboLanguage.DropDownWidth = 240;

            switch (Settings.Default.sort)
            {
                case "leastcards":
                    radIdleLeastDrops.Checked = true;
                    break;
                case "mostcards":
                    radIdleMostDrops.Checked = true;
                    break;
                default:
                    break;
            }

            // Load translation
            this.Text = localization.strings.idle_master_settings;
            grpGeneral.Text = localization.strings.general;
            grpIdlingQuantity.Text = localization.strings.idling_behavior;
            grpPriority.Text = localization.strings.idling_order;
            btnOK.Text = localization.strings.accept;
            btnCancel.Text = localization.strings.cancel;
            ttHints.SetToolTip(btnAdvanced, localization.strings.advanced_auth);
            chkMinToTray.Text = localization.strings.minimize_to_tray;
            ttHints.SetToolTip(chkMinToTray, localization.strings.minimize_to_tray);
            chkIgnoreClientStatus.Text = localization.strings.ignore_client_status;
            ttHints.SetToolTip(chkIgnoreClientStatus, localization.strings.ignore_client_status);
            chkShowUsername.Text = localization.strings.show_username;
            ttHints.SetToolTip(chkShowUsername, localization.strings.show_username);
            radOneGameOnly.Text = localization.strings.idle_individual;
            ttHints.SetToolTip(radOneGameOnly, localization.strings.idle_individual);
            radManyThenOne.Text = localization.strings.idle_simultaneous;
            ttHints.SetToolTip(radManyThenOne, localization.strings.idle_simultaneous);
            radOneThenMany.Text = localization.strings.idle_onethenmany;
            ttHints.SetToolTip(radOneThenMany, localization.strings.idle_onethenmany);
            radIdleDefault.Text = localization.strings.order_default;
            ttHints.SetToolTip(radIdleDefault, localization.strings.order_default);
            radIdleMostDrops.Text = localization.strings.order_most;
            ttHints.SetToolTip(radIdleMostDrops, localization.strings.order_most);
            radIdleLeastDrops.Text = localization.strings.order_least;
            ttHints.SetToolTip(radIdleLeastDrops, localization.strings.order_least);
            lblLanguage.Text = localization.strings.interface_language;
            var resources = localization.strings.ResourceManager;
            chkIdleOnlyPlayed.Text = resources.GetString("only_played");
            chkShutdown.Text = resources.GetString("shutdown_after");
            chkPreventSleep.Text = resources.GetString("prevent_sleep");
            radWhitelistMode.Text = resources.GetString("whitelist_mode");
            radFastMode.Text = resources.GetString("fast_mode");

            if (Settings.Default.fastMode)
            {
                radFastMode.Checked = true;
            }
            else if (Settings.Default.IdlingModeWhitelist)
            {
                radWhitelistMode.Checked = true;
            }
            else if (Settings.Default.OneThenMany)
            {
                radOneThenMany.Checked = true;
            }
            else
            {
                radOneGameOnly.Checked = Settings.Default.OnlyOneGameIdle;
                radManyThenOne.Checked = !Settings.Default.OnlyOneGameIdle;
            }

            if (Settings.Default.minToTray)
            {
                chkMinToTray.Checked = true;
            }

            if (Settings.Default.ignoreclient)
            {
                chkIgnoreClientStatus.Checked = true;
            }

            if (Settings.Default.showUsername)
            {
                chkShowUsername.Checked = true;
            }

            if (Settings.Default.NoSleep)
            {
                chkPreventSleep.Checked = true;
            }

            if (Settings.Default.ShutdownWindowsOnDone)
            {
                chkShutdown.Checked = true;
            }

            if (Settings.Default.IdleOnlyPlayed)
            {
                chkIdleOnlyPlayed.Checked = true;
            }

            runtimeCustomThemeSettings();
        }


        private void runtimeCustomThemeSettings()
        {
            // Read settings
            var customTheme = Settings.Default.customTheme;
            var whiteIcons = Settings.Default.whiteIcons;

            // Set checkboxes (Not necessary, as the checkboxes are bound to the global setting)
            //darkThemeCheckBox.Checked = customTheme;
            //whiteIconsCheckBox.Checked = whiteIcons;

            if (customTheme)
            {
                // Custom theme colors (could be user selected, probably)
                Settings.Default.colorBgd = Color.FromArgb(38, 38, 38);
                Settings.Default.colorTxt = Color.FromArgb(196, 196, 196);
            }

            // Define colors
            Color colorBgd = customTheme ? Settings.Default.colorBgd : Settings.Default.colorBgdOriginal;
            Color colorTxt = customTheme ? Settings.Default.colorTxt : Settings.Default.colorTxtOriginal;

            // Define button style
            FlatStyle buttonStyle = customTheme ? FlatStyle.Flat : FlatStyle.Standard;

            // --------------------------
            // -- APPLY THEME SETTINGS --
            // --------------------------

            // Form colors
            this.BackColor = colorBgd;
            this.ForeColor = colorTxt;

            // Group title colors
            grpGeneral.ForeColor = grpIdlingQuantity.ForeColor = grpPriority.ForeColor = colorTxt;

            // Dropdown
            rotationMinutes.BackColor = colorBgd;
            rotationMinutes.ForeColor = colorTxt;
            cboLanguage.BackColor = colorBgd;
            cboLanguage.ForeColor = colorTxt;

            // Buttons
            btnOK.FlatStyle = btnCancel.FlatStyle = btnAdvanced.FlatStyle = buttonStyle;
            btnOK.BackColor = btnCancel.BackColor = btnAdvanced.BackColor = colorBgd;
            btnOK.ForeColor = btnCancel.ForeColor = btnAdvanced.ForeColor = colorTxt;

            // Link labels
            linkLabelAppData.LinkColor = lnkGitHubWiki.LinkColor = customTheme ? Color.GhostWhite : Color.Blue;

            // Update the icon(s)
            runtimeWhiteIconsSettings();
            Settings.Default.Save();
        }

        private void runtimeWhiteIconsSettings()
        {
            btnAdvanced.Image = Settings.Default.whiteIcons ? Resources.imgLock_w : Resources.imgLock;
        }

        private void btnAdvanced_Click(object sender, EventArgs e)
        {
            if (SteamBrowserSession.Active != null)
            {
                Logger.Report(localization.strings.ResourceManager.GetString("sign_out_before_edit"));
                return;
            }
            using (var form = new frmSettingsAdvanced()) form.ShowDialog(this);
        }

        private void darkThemeCheckBox_CheckedChanged(object sender, EventArgs e)
        {
            Settings.Default.customTheme = darkThemeCheckBox.Checked;
            Settings.Default.whiteIcons = darkThemeCheckBox.Checked;
            runtimeCustomThemeSettings();
        }

        private void chkShutdown_CheckedChanged(object sender, EventArgs e)
        {
            if (chkShutdown.Checked)
            {
                if (MessageBox.Show(localization.strings.ResourceManager.GetString("confirm_shutdown"),
                                    localization.strings.ResourceManager.GetString("shutdown_title"), MessageBoxButtons.OKCancel, MessageBoxIcon.Question) == DialogResult.OK)
                {
                    Settings.Default.ShutdownWindowsOnDone = chkShutdown.Checked;
                }
                else
                {
                    chkShutdown.Checked = false;
                }
            }
        }

        private void linkLabelSettings_LinkClicked(object sender, LinkLabelLinkClickedEventArgs e)
        {
            Process.Start("explorer.exe", Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData) + "\\IdleMasterExtended");
        }

        private void lnkGitHubWiki_LinkClicked(object sender, LinkLabelLinkClickedEventArgs e)
        {
            Process.Start("https://github.com/JonasNilson/idle_master_extended/wiki");
        }
    }
}
