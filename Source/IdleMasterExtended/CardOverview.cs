using System;
using System.Collections.Generic;
using System.Drawing;
using System.Globalization;
using System.IO;
using System.Linq;
using System.Net.Http;
using System.Threading;
using System.Threading.Tasks;
using System.Windows.Forms;

namespace IdleMasterExtended
{
    internal sealed class CardOverviewRow
    {
        internal readonly int AppId, Count;
        internal readonly string Name, Reason;

        internal CardOverviewRow(Badge badge, string reason)
        {
            AppId = badge.AppId;
            Count = badge.RemainingCard;
            Name = badge.ToString();
            Reason = reason;
        }

        private static string T(string key) => localization.strings.ResourceManager.GetString(key);

        internal static string Describe(bool isPrivate, bool excluded, bool active, Statistics.GameProgress progress)
        {
            if (isPrivate) return T("cards_overview_private");
            if (excluded) return T("cards_overview_excluded");
            if (progress?.HelperFailed == true) return T("cards_overview_helper");
            if (progress?.LatestReadFailed == true) return T("cards_overview_read");
            if (progress?.RotationMinutes.HasValue == true)
                return string.Format(CultureInfo.CurrentCulture, T("cards_overview_unchanged"), progress.RotationMinutes.Value);
            if (active) return T("cards_overview_active");
            return T(progress?.Name != null ? "cards_overview_waiting" : "cards_overview_untried");
        }
    }

    internal sealed class CardOverviewForm : Form
    {
        private static readonly HttpClient Images = new HttpClient(new HttpClientHandler
        {
            UseCookies = false,
            AllowAutoRedirect = false
        })
        {
            Timeout = TimeSpan.FromSeconds(8),
            MaxResponseContentBufferSize = 512 * 1024
        };

        private readonly Func<CardOverviewRow[]> readRows;
        private readonly DataGridView list = new DataGridView
        {
            Dock = DockStyle.Fill, ReadOnly = true, VirtualMode = true, MultiSelect = false,
            AllowUserToAddRows = false, AllowUserToDeleteRows = false, AllowUserToResizeRows = false,
            RowHeadersVisible = false, SelectionMode = DataGridViewSelectionMode.FullRowSelect,
            AutoGenerateColumns = false, BackgroundColor = SystemColors.Window
        };
        private readonly Label summary = new Label { AutoSize = true, Padding = new Padding(6) };
        private readonly System.Windows.Forms.Timer timer = new System.Windows.Forms.Timer { Interval = 1000 };
        private readonly CancellationTokenSource closing = new CancellationTokenSource();
        private readonly Dictionary<int, Image> thumbnails = new Dictionary<int, Image>();
        private readonly Image placeholder = new Bitmap(1, 1);
        private CardOverviewRow[] rows = Array.Empty<CardOverviewRow>();
        private int pendingImages;

        private static string T(string key) => localization.strings.ResourceManager.GetString(key);

        internal CardOverviewForm(Func<CardOverviewRow[]> readRows)
        {
            this.readRows = readRows;
            Text = T("cards_overview_title");
            Width = 900;
            Height = 560;
            MinimumSize = new Size(640, 320);
            StartPosition = FormStartPosition.CenterParent;
            RightToLeft = InterfaceLanguage.IsRightToLeft ? RightToLeft.Yes : RightToLeft.No;
            AutoScaleMode = AutoScaleMode.Dpi;

            list.Columns.Add(new DataGridViewImageColumn
            {
                Width = 110, ImageLayout = DataGridViewImageCellLayout.Zoom,
                SortMode = DataGridViewColumnSortMode.NotSortable, DefaultCellStyle = { NullValue = placeholder }
            });
            list.Columns.Add(new DataGridViewTextBoxColumn
            {
                HeaderText = T("name"), AutoSizeMode = DataGridViewAutoSizeColumnMode.Fill,
                FillWeight = 42, MinimumWidth = 160, SortMode = DataGridViewColumnSortMode.NotSortable
            });
            list.Columns.Add(new DataGridViewTextBoxColumn
            {
                HeaderText = T("cards_overview_title"), Width = 132,
                SortMode = DataGridViewColumnSortMode.NotSortable
            });
            list.Columns.Add(new DataGridViewTextBoxColumn
            {
                HeaderText = T("cards_overview_reason"), AutoSizeMode = DataGridViewAutoSizeColumnMode.Fill,
                FillWeight = 58, MinimumWidth = 200, SortMode = DataGridViewColumnSortMode.NotSortable
            });
            list.RowTemplate.Height = 45;
            list.CellValueNeeded += (s, e) =>
            {
                if (e.RowIndex < 0 || e.RowIndex >= rows.Length) return;
                var row = rows[e.RowIndex];
                switch (e.ColumnIndex)
                {
                    case 0:
                        e.Value = thumbnails.TryGetValue(row.AppId, out var image) ? image ?? placeholder : placeholder;
                        break;
                    case 1: e.Value = row.Name; break;
                    case 2: e.Value = row.Count; break;
                    case 3: e.Value = row.Reason; break;
                }
            };
            var layout = new TableLayoutPanel { Dock = DockStyle.Fill, ColumnCount = 1, RowCount = 2 };
            layout.RowStyles.Add(new RowStyle(SizeType.AutoSize));
            layout.RowStyles.Add(new RowStyle(SizeType.Percent, 100));
            layout.Controls.Add(summary, 0, 0);
            layout.Controls.Add(list, 0, 1);
            Controls.Add(layout);

            Shown += (s, e) => { RefreshRows(); timer.Start(); };
            timer.Tick += (s, e) => RefreshRows();
            list.Scroll += (s, e) => LoadVisibleImages();
            list.Resize += (s, e) => LoadVisibleImages();
        }

        private void RefreshRows()
        {
            var next = readRows();
            bool changed = rows.Length != next.Length || rows.Where((row, i) =>
                row.AppId != next[i].AppId || row.Name != next[i].Name ||
                row.Count != next[i].Count || row.Reason != next[i].Reason).Any();
            if (changed)
            {
                rows = next;
                if (list.RowCount != rows.Length) list.RowCount = rows.Length;
                list.Invalidate();
            }
            summary.Text = rows.Length == 0 ? T("cards_overview_empty")
                : string.Format(CultureInfo.CurrentCulture, T("cards_overview_games"), rows.Length);
            LoadVisibleImages();
        }

        private void LoadVisibleImages()
        {
            if (!IsHandleCreated || IsDisposed || closing.IsCancellationRequested || pendingImages >= 3) return;
            int first = list.FirstDisplayedScrollingRowIndex;
            if (first < 0) return;
            int end = Math.Min(rows.Length, first + list.DisplayedRowCount(true));
            for (int i = first; i < end && pendingImages < 3; i++)
            {
                int id = rows[i].AppId;
                if (!thumbnails.ContainsKey(id)) _ = LoadImageAsync(id, closing.Token);
            }
        }

        private async Task LoadImageAsync(int id, CancellationToken token)
        {
            thumbnails.Add(id, null);
            pendingImages++;
            Image image = await FetchThumbnailAsync(id, token);
            pendingImages--;
            if (token.IsCancellationRequested || IsDisposed)
            {
                image?.Dispose();
                return;
            }
            thumbnails[id] = image;
            if (image != null) list.InvalidateColumn(0);
        }

        internal static async Task<Image> FetchThumbnailAsync(int id, CancellationToken token)
        {
            try
            {
                var app = id.ToString(CultureInfo.InvariantCulture);
                var url = "https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/" + app + "/capsule_184x69.jpg";
                using (var response = await Images.GetAsync(url, token).ConfigureAwait(false))
                {
                    if (!response.IsSuccessStatusCode || response.Content.Headers.ContentType?.MediaType != "image/jpeg") return null;
                    var bytes = await response.Content.ReadAsByteArrayAsync().ConfigureAwait(false);
                    using (var input = new MemoryStream(bytes, writable: false))
                    using (var image = Image.FromStream(input, useEmbeddedColorManagement: false, validateImageData: true))
                        return new Bitmap(image, 92, 35);
                }
            }
            catch (Exception ex) when (ex is HttpRequestException || ex is OperationCanceledException ||
                ex is ArgumentException || ex is IOException)
            {
                return null;
            }
        }

        protected override void Dispose(bool disposing)
        {
            if (disposing && !IsDisposed)
            {
                timer.Stop();
                timer.Dispose();
                closing.Cancel();
                foreach (var image in thumbnails.Values) image?.Dispose();
                closing.Dispose();
                placeholder.Dispose();
            }
            base.Dispose(disposing);
        }
    }
}
