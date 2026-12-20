// Q9 component licenses and GPLv3 additional permission: see LICENSE and licenses/Q9-component-terms.txt.
using System;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Input;
using System.Windows.Interop;
using System.Windows.Media;
using System.Runtime.InteropServices;
using Microsoft.Win32;
using Forms = System.Windows.Forms;

namespace Q9
{
    static class Glass
    {
        [DllImport("dwmapi.dll")]
        static extern int DwmSetWindowAttribute(IntPtr h, int attr, ref int value, int size);
        [StructLayout(LayoutKind.Sequential)]
        struct Margins
        {
            public int Left, Right, Top, Bottom;
        }
        [DllImport("dwmapi.dll")]
        static extern int DwmExtendFrameIntoClientArea(IntPtr h, ref Margins margins);
        [DllImport("user32.dll")]
        internal static extern uint GetDpiForWindow(IntPtr h);
        public static bool Native
        {
            get {
                return Environment.OSVersion.Version.Build >= 22621;
            }
        }
        public static void Set(IntPtr handle, int id, int value)
        {
            DwmSetWindowAttribute(handle, id, ref value, 4);
        }
        public static void Paint(Window popup, Border panel, Window parent)
        {
            var paper = ((SolidColorBrush)parent.Resources["Paper"]).Color;
            var ink = ((SolidColorBrush)parent.Resources["Ink"]).Color;
            var handle = new WindowInteropHelper(popup).Handle;
            bool acrylic = false;
            if (Native && handle != IntPtr.Zero)
            {
                bool allow =
                    !SystemParameters.HighContrast && !SystemParameters.IsRemoteSession &&
                    (int)Registry.GetValue(
                        @"HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize",
                        "EnableTransparency", 1) != 0;
                Set(handle, 20, paper.R < 128 ? 1 : 0);
                Set(handle, 33, 2);
                Set(handle, 34, -2);
                int type = allow ? 3 : 1;
                int edge = allow ? -1 : 0;
                var margin = new Margins { Left = edge, Top = edge, Right = edge, Bottom = edge };
                var source = HwndSource.FromHwnd(handle);
                acrylic = DwmExtendFrameIntoClientArea(handle, ref margin) == 0 &&
                          DwmSetWindowAttribute(handle, 38, ref type, 4) == 0 && allow;
                source.CompositionTarget.BackgroundColor = acrylic ? Colors.Transparent : paper;
            }
            Color top = ((SolidColorBrush)parent.Resources["Surface"]).Color;
            top.A = acrylic ? (byte)178 : (byte)255;
            paper.A = acrylic ? (byte)155 : (byte)255;
            panel.Background = new LinearGradientBrush(top, paper, 70);
            panel.BorderBrush = new SolidColorBrush(Color.FromArgb(54, ink.R, ink.G, ink.B));
            popup.UseLayoutRounding = popup.SnapsToDevicePixels = true;
            TextOptions.SetTextFormattingMode(popup, TextOptions.GetTextFormattingMode(parent));
            TextOptions.SetTextRenderingMode(popup, TextOptions.GetTextRenderingMode(parent));
            TextOptions.SetTextHintingMode(popup, TextOptions.GetTextHintingMode(parent));
            System.Windows.Documents.Typography.SetNumeralStyle(popup, FontNumeralStyle.Lining);
            popup.FontFamily = parent.FontFamily;
            popup.Foreground = (Brush)parent.Resources["Ink"];
        }
    }

    sealed class TrayPanel
    {
        [DllImport("user32.dll")]
        static extern bool SetForegroundWindow(IntPtr handle);
        [DllImport("user32.dll")]
        static extern bool SetWindowPos(IntPtr h, IntPtr order, int x, int y, int width, int height,
                                        uint flags);
        const int PanelWidth = 158, PanelHeight = 94;
        readonly Window win = new Window { ShowInTaskbar = false,
                                           WindowStyle = WindowStyle.None,
                                           Background = Brushes.Transparent,
                                           AllowsTransparency = !Glass.Native,
                                           Topmost = true,
                                           ResizeMode = ResizeMode.NoResize,
                                           Width = PanelWidth,
                                           Height = PanelHeight,
                                           UseLayoutRounding = true,
                                           Title = "Q9" };
        readonly StackPanel menu = new StackPanel();
        readonly Border frame = new Border { BorderThickness = new Thickness(1),
                                             CornerRadius = new CornerRadius(8), Padding = new Thickness(4) };
        readonly TextBlock toggle;
        readonly Window parent;
        public TrayPanel(Window parent, Action open, Action pause, Action exit)
        {
            this.parent = parent;
            frame.Child = menu;
            win.Content = frame;
            win.SourceInitialized += delegate
            {
                Theme();
            };
            win.Deactivated += delegate
            {
                win.Dispatcher.BeginInvoke(new Action(delegate {
                    if (!win.IsActive)
                        win.Hide();
                }));
            };
            win.PreviewKeyDown += (s, e) =>
            {
                if (e.Key == Key.Escape)
                {
                    win.Hide();
                    e.Handled = true;
                }
                if (e.Key == Key.Up || e.Key == Key.Down)
                {
                    int i = menu.Children.IndexOf(Keyboard.FocusedElement as UIElement);
                    menu.Children[(i + (e.Key == Key.Up ? 2 : 1)) % 3].Focus();
                    e.Handled = true;
                }
            };
            KeyboardNavigation.SetTabNavigation(menu, KeyboardNavigationMode.Cycle);
            Add("Открыть Q9", "M2 3 H16 V15 H2 Z M2 7 H16 M7 7 V15", "", open);
            toggle = Add("Пауза", "M6 4 V14 M12 4 V14", "Ctrl Alt Space", pause);
            Add("Выйти", "M8 3 H2 V15 H8 M7 9 H17 M13 5 L17 9 13 13", "Ctrl Alt Q", exit);
        }
        TextBlock Add(string title, string icon, string key, Action action)
        {
            var row = new DockPanel();
            var glyph = new System.Windows.Shapes.Path { Data = Geometry.Parse(icon),
                                                         StrokeThickness = 1.6,
                                                         LayoutTransform = new ScaleTransform(.8,.8),
                                                         StrokeLineJoin = PenLineJoin.Round,
                                                         VerticalAlignment = VerticalAlignment.Center,
                                                         Width = 18,
                                                         Height = 18,
                                                         Margin = new Thickness(1, 0, 8, 0) };
            glyph.SetResourceReference(System.Windows.Shapes.Shape.StrokeProperty, "Ink");
            row.Children.Add(glyph);

            var label =
                new TextBlock { Text = title, VerticalAlignment = VerticalAlignment.Center };
            row.Children.Add(label);
            var face = new Border { Child = row, Padding = new Thickness(7, 0, 6, 0),
                                    CornerRadius = new CornerRadius(5), Background = Brushes.Transparent };
            var button = new Button { Content = face, Height = 28, Cursor = Cursors.Hand,
                                      Template = new ControlTemplate(typeof(Button)) {
                                          VisualTree = new FrameworkElementFactory(typeof(ContentPresenter))
                                      } };
            button.SetResourceReference(Control.ForegroundProperty, "Ink");
            if (key.Length > 0) {
                button.ToolTip = new ToolTip { Content = key };
                System.Windows.Automation.AutomationProperties.SetAcceleratorKey(button,key);
            }
            System.Windows.Automation.AutomationProperties.SetName(button, title);
            Action highlight = delegate
            {
                face.Background = button.IsMouseOver || button.IsKeyboardFocused
                                      ? (Brush)parent.Resources["Raised"]
                                      : Brushes.Transparent;
            };
            button.MouseEnter += delegate
            {
                highlight();
            };
            button.MouseLeave += delegate
            {
                highlight();
            };
            button.IsKeyboardFocusedChanged += delegate
            {
                highlight();
            };
            button.Click += delegate
            {
                win.Hide();
                action();
            };
            menu.Children.Add(button);
            return label;
        }
        public void Active(bool active)
        {
            toggle.Text = active ? "Пауза" : "Продолжить";
            System.Windows.Automation.AutomationProperties.SetName(menu.Children[1], toggle.Text);
            var row = (DockPanel)toggle.Parent;
            ((System.Windows.Shapes.Path)row.Children[0]).Data =
                Geometry.Parse(active ? "M6 4 V14 M12 4 V14" : "M5 3 L15 9 5 15 Z");
        }
        public void Theme()
        {
            foreach (var key in new[] { "Ink", "Muted", "Raised" })
                win.Resources[key] = parent.Resources[key];
            Glass.Paint(win, frame, parent);
            foreach(Button button in menu.Children)
            {
                button.FontFamily=parent.FontFamily;
                button.FontSize=(double)parent.Resources["Size13"];
                var tip=button.ToolTip as ToolTip;
                if(tip!=null)
                {
                    TextOptions.SetTextFormattingMode(tip, TextOptions.GetTextFormattingMode(parent));
                    TextOptions.SetTextRenderingMode(tip, TextOptions.GetTextRenderingMode(parent));
                    tip.FontFamily=button.FontFamily;
                    tip.FontSize=button.FontSize;
                    tip.Background=(Brush)parent.Resources["Raised"];
                    tip.Foreground=(Brush)parent.Resources["Ink"];
                }
            }
        }
#if TEST_INPUT
        public void InvokePause()
        {
            var button = (Button)menu.Children[1];
            button.RaiseEvent(new RoutedEventArgs(Button.ClickEvent, button));
        }
        public bool Visible
        {
            get {
                return win.IsVisible;
            }
        }
#endif
        public void Show(System.Drawing.Point? anchor = null)
        {
            if (win.IsVisible)
                win.Hide();
            var pt = anchor ?? Forms.Cursor.Position;
            var area = Forms.Screen.FromPoint(pt).WorkingArea;
            var h = new WindowInteropHelper(win).EnsureHandle();
            SetWindowPos(h, (IntPtr)(-1), pt.X, pt.Y, 0, 0, 0x11);
            double dpi = Glass.GetDpiForWindow(h) / 96.0;
            int w = (int)Math.Ceiling(PanelWidth * dpi), height = (int)Math.Ceiling(PanelHeight * dpi);
            int x = Math.Max(area.Left + 5, Math.Min(pt.X - w / 2, area.Right - w - 5));
            int y = pt.Y - height - 8;
            if (y < area.Top)
                y = pt.Y + 8;
            y = Math.Max(area.Top + 5, Math.Min(y, area.Bottom - height - 5));
            win.Show();
            SetWindowPos(h, (IntPtr)(-1), x, y, w, height, 0);
            SetForegroundWindow(h);
            win.Activate();
            if (anchor != null)
                menu.Children[0].Focus();
        }
    }
}
