// Q9 component licenses and GPLv3 additional permission: see LICENSE and licenses/Q9-component-terms.txt.
using System;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Interop;
using System.Windows.Media;
using System.Runtime.InteropServices;
using Forms = System.Windows.Forms;

namespace Q9
{
    sealed class Overlay
    {
        [DllImport("user32.dll", EntryPoint = "SetWindowLongW")]
        static extern int SetStyle(IntPtr h, int field, int value);
        [DllImport("user32.dll", EntryPoint = "GetWindowLongW")]
        static extern int Style(IntPtr h, int field);
        [DllImport("user32.dll")]
        static extern bool SetWindowPos(IntPtr h, IntPtr order, int x, int y, int w, int height, uint flags);
        [DllImport("user32.dll")]
        static extern uint GetDpiForWindow(IntPtr h);
        static Window Make(UIElement content, bool glass = false)
        {
            var w = new Window { Topmost = true,
                                 ShowActivated = false,
                                 ShowInTaskbar = false,
                                 WindowStyle = WindowStyle.None,
                                 AllowsTransparency = !glass || !Glass.Native,
                                 Background = Brushes.Transparent,
                                 ResizeMode = ResizeMode.NoResize,
                                 Width = 1,
                                 Height = 1,
                                 Focusable = false,
                                 IsHitTestVisible = false,
                                 Content = content };
            w.SourceInitialized += delegate
            {
                var h = new WindowInteropHelper(w).Handle;
                SetStyle(h, -20, Style(h, -20) | 0x08000000 | 0x80 | 0x20);
            };
            return w;
        }
        readonly TextBlock label =
            new TextBlock { FontSize = 13, VerticalAlignment = VerticalAlignment.Center,
                            TextTrimming = TextTrimming.CharacterEllipsis };
        readonly TextBlock key =
            new TextBlock { FontSize = 11, VerticalAlignment = VerticalAlignment.Center };
        readonly Border badge =
            new Border { CornerRadius = new CornerRadius(4), Padding = new Thickness(5, 1, 5, 1),
                         Margin = new Thickness(10, 0, 0, 0), VerticalAlignment = VerticalAlignment.Center };
        Window owner;
        readonly Border box,
            stroke = new Border { Background = new SolidColorBrush(Color.FromRgb(232, 122, 60)) };
        readonly Window bubble, line;
        public Overlay()
        {
            var content = new DockPanel();
            badge.Child = key;
            DockPanel.SetDock(badge, Dock.Right);
            content.Children.Add(badge);
            content.Children.Add(label);
            box = new Border { CornerRadius = new CornerRadius(8), Padding = new Thickness(10, 5, 8, 5),
                               Child = content, BorderThickness = new Thickness(1) };
            bubble = Make(box, true);
            bubble.SourceInitialized += delegate
            {
                Glass.Paint(bubble, box, owner);
            };
            line = Make(stroke);
        }
        public void Theme(Window parent)
        {
            owner = parent;
            Glass.Paint(bubble, box, parent);
            label.Foreground = key.Foreground = (Brush)parent.Resources["Ink"];
            badge.Background = (Brush)parent.Resources["Raised"];
            label.FontFamily = key.FontFamily = parent.FontFamily;
            label.FontSize = (double)parent.Resources["Size14"];
            key.FontSize = (double)parent.Resources["Size12"];
        }
        public bool Visible
        {
            get {
                return bubble.IsVisible || line.IsVisible;
            }
        }
        public void Hide()
        {
            bubble.Hide();
            line.Hide();
        }
        static void Place(Window w, int x, int y, int width, int height)
        {
            if (!w.IsVisible)
                w.Show();
            SetWindowPos(new WindowInteropHelper(w).Handle, (IntPtr)(-1), x, y, width, height, 0x10);
        }
        public void Show(Field f, string text, int mark)
        {
            if (!f.Current())
                return;
            var r = f.Word;
            bool exact = !r.IsEmpty && r.Width > 0 && r.Height > 0 && r.Width < 1500 && r.Height < 140;
            if (!exact)
            {
                r = f.Bounds;
                if (r.IsEmpty || r.Width <= 0 || r.Height > 400)
                {
                    var pos = Forms.Cursor.Position;
                    r = new Rect(pos.X, pos.Y, 1, 16);
                }
            }
            var area =
                Forms.Screen.FromPoint(new System.Drawing.Point((int)r.Left, (int)r.Bottom)).WorkingArea;
            double scale = Math.Max(1, GetDpiForWindow(f.Window) / 96.0);
            PlaceBubble(text, r, area, scale);
            if (exact && mark > 0)
                Place(line, (int)r.Left, (int)r.Bottom, Math.Max(1, (int)r.Width),
                      (int)Math.Ceiling(2 * scale));
            else
                line.Hide();
        }
#if TEST_INPUT
        public void Sample(Point pt, double scale)
        {
            PlaceBubble("здравствуйте   ·   Tab", new Rect(pt, new Size(1, 1)),
                        Forms.Screen.FromPoint(new System.Drawing.Point((int)pt.X, (int)pt.Y)).WorkingArea,
                        scale);
        }
#endif
        void PlaceBubble(string text, Rect r, System.Drawing.Rectangle area, double scale)
        {
            var parts = text.Split(new[] { "   ·   " }, 2, StringSplitOptions.None);
            label.Text = parts[0];
            key.Text = parts.Length == 2 ? parts[1] : "";
            badge.Visibility = key.Text.Length > 0 ? Visibility.Visible : Visibility.Collapsed;
            box.Measure(new Size(450, 90));
            int width = (int)Math.Ceiling((box.DesiredSize.Width + 4) * scale);
            int height = (int)Math.Ceiling((box.DesiredSize.Height + 2) * scale);
            int x = Math.Max(area.Left + 4, Math.Min((int)r.Left, area.Right - width - 4)),
                y = (int)r.Bottom + 7;
            if (y + height > area.Bottom)
                y = Math.Max(area.Top, (int)r.Top - height - 7);
            Place(bubble, x, y, width, height);
        }
    }
}
