// Q9 component licenses and GPLv3 additional permission: see LICENSE and licenses/Q9-component-terms.txt.
using System;
using System.IO;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Controls.Primitives;
using System.Windows.Threading;
using System.Windows.Input;
using System.Windows.Markup;
using System.Windows.Media;
using System.Windows.Media.Imaging;
using System.Windows.Interop;
using System.Windows.Shell;
using System.Threading;
using System.Reflection;
using System.Runtime.InteropServices;
using Microsoft.Win32;
using Forms = System.Windows.Forms;

[assembly:AssemblyTitle("Q9")]
[assembly:AssemblyCompany("QBiX Team")]
[assembly:AssemblyProduct("Q9")]
[assembly:AssemblyVersion("0.13.1.0")]
[assembly:DefaultDllImportSearchPaths(DllImportSearchPath.AssemblyDirectory | DllImportSearchPath.System32)]

namespace Q9
{
    sealed partial class Shell : IDisposable
    {
        [DllImport("dwmapi.dll")]
        static extern int DwmSetWindowAttribute(IntPtr h, int attr, ref int value, int size);
        readonly Options o;
        readonly Window window;
        readonly Overlay pop = new Overlay();
        Assistant agent;
        readonly Forms.NotifyIcon tray = new Forms.NotifyIcon();
        readonly DispatcherTimer saveTimer =
            new DispatcherTimer { Interval = TimeSpan.FromMilliseconds(350) };
        readonly DispatcherTimer demoTimer = new DispatcherTimer();
        TrayPanel quick;
        Cut pauseCut, lightCut;
        static FontFamily Font(string preset)
        {
            string face = preset == "rus" ? "Q9 Slavonic"
                        : preset == "pixel" ? "Press Start 2P"
                        : "Unbounded";
            return new FontFamily(new Uri(AppDomain.CurrentDomain.BaseDirectory),
                                  "./fonts/#" + face + ", Segoe UI");
        }
        bool quitting, changed, render;
        string original, applied;
        DateTime until, confirm;
        Answer preview;
        T Item<T>(string name)
            where T : class { return (T)window.FindName(name); }
        Button B(string name) { return Item<Button>(name); }
        TextBlock Text(string name) { return Item<TextBlock>(name); }
        TextBox demo
        {
            get {
                return Item<TextBox>("Demo");
            }
        }
        static Stream Resource(string name)
        {
            return Assembly.GetExecutingAssembly().GetManifestResourceStream(name);
        }
        public Shell(Options options, bool previewOnly)
        {
            o = options;
            render = previewOnly;
            using (var x = Resource("Window.xaml")) window = (Window)XamlReader.Load(x);
            window.FontFamily = Font(o.Typeface);
            using (var x = new StreamReader(Resource("Q9.path")))
            {
                var path = x.ReadToEnd();
                Item<System.Windows.Shapes.Path>("Logo").Data = Geometry.Parse(path);
                Item<System.Windows.Shapes.Path>("LetterQ").Data =
                    Geometry.Parse(path.Substring(0, path.IndexOf('Z') + 1));
            }

            Text("Brand").FontFamily = Font("brand");
            Text("Brand").FontWeight = FontWeights.SemiBold;
            WindowChrome.SetWindowChrome(window, new WindowChrome { CaptionHeight = 38,
                                                                    ResizeBorderThickness = new Thickness(6),
                                                                    GlassFrameThickness = new Thickness(0),
                                                                    UseAeroCaptionButtons = false,
                                                                    CornerRadius = new CornerRadius(0) });
            WindowChrome.SetIsHitTestVisibleInChrome(Item<StackPanel>("FrameButtons"), true);
            B("Minimize").Content = Geometry.Parse("M1 6.5 H11");
            B("Minimize").Click += delegate
            {
                window.WindowState = WindowState.Minimized;
            };
            B("Zoom").Click += delegate
            {
                window.WindowState =
                    window.WindowState == WindowState.Maximized ? WindowState.Normal : WindowState.Maximized;
            };
            B("Close").Content = Geometry.Parse("M1 1 L11 11 M11 1 L1 11");
            B("Close").Click += delegate
            {
                Hide();
            };
            UpdateFrame();
            window.SourceInitialized += delegate
            {
                Theme();
            };
            window.Closing += delegate(object sender, System.ComponentModel.CancelEventArgs e)
            {
                if (!quitting)
                {
                    e.Cancel = true;
                    Hide();
                }
            };
            window.StateChanged += delegate
            {
                UpdateFrame();
            };
            window.IsVisibleChanged += delegate
            {
                if (!window.IsVisible)
                    Flush();
            };
            saveTimer.Tick += delegate
            {
                Flush();
            };
            B("Run").Click += delegate
            {
                Pause();
            };
            B("HideApp").Click += delegate
            {
                Hide();
            };
            B("ExitApp").Click += delegate
            {
                Quit();
            };
            string[] titles = { "Ввод", "Словарь", "Защита", "Настройки" };
            string[] icons = { "M2 5 H22 V19 H2 Z M6 10 H7 M11 10 H12 M16 10 H17 M7 14 H17",
                               "M3 4 Q8 2 12 5 Q16 2 21 4 V20 Q16 18 12 21 Q8 18 3 20 Z M12 5 V21",
                               "M12 2 L21 6 V11 Q21 18 12 22 Q3 18 3 11 V6 Z M8 12 L11 15 16 9",
                               "M3 7 H6 M11 7 H21 M3 17 H13 M18 17 H21 M6 7 A2.5 2.5 0 1 1 11 7 A2.5 2.5 0 " +
                                   "1 1 6 7 M13 17 A2.5 2.5 0 1 1 18 17 A2.5 2.5 0 1 1 13 17" };
            for (int i = 0; i < titles.Length; i++)
            {
                int page = i;
                var panel = new StackPanel { Orientation = Orientation.Horizontal };
                var icon = new System.Windows.Shapes.Path { Data = Geometry.Parse(icons[i]),
                                                            Stretch = Stretch.Uniform,
                                                            StrokeThickness = 1.6,
                                                            Width = 18,
                                                            Height = 18,
                                                            VerticalAlignment = VerticalAlignment.Center,
                                                            StrokeLineJoin = PenLineJoin.Round };
                icon.SetResourceReference(System.Windows.Shapes.Shape.StrokeProperty, "Ink");
                panel.Children.Add(icon);
                panel.Children.Add(new TextBlock { Text = titles[i], VerticalAlignment = VerticalAlignment.Center, Margin = new Thickness(12, 0, 0, 0) });
                var btn = new Button { Content = panel, HorizontalContentAlignment = HorizontalAlignment.Left,
                                       Margin = new Thickness(0, 0, 0, 5) };
                AutomationPropertiesName(btn, titles[i]);
                btn.Click += delegate
                {
                    Page(page);
                };
                Item<StackPanel>("Menu").Children.Add(btn);
                Cut.Attach(btn);
            }
            foreach (string name in new[] { "Fix", "Auto", "Commas", "Complete", "Underline", "Guard", "Threats",
                                            "Startup" })
            {
                var field = typeof(Options).GetField(name);
                var check = Item<CheckBox>(name);
                check.IsChecked = field == null ? Options.Startup : (bool)field.GetValue(o);
                check.Click += delegate
                {
                    if (field == null)
                    {
                        try
                        {
                            Options.Startup = check.IsChecked == true;
                        }
                        catch (Exception)
                        {
                            check.IsChecked = Options.Startup;
                            MessageBox.Show("Не удалось изменить автозапуск.", "Q9");
                        }
                    }
                    else
                        field.SetValue(o, check.IsChecked == true);
                    Changed();
                    Refresh();
                };
            }
            foreach (string name in new[] { "Words", "Exclude" })
            {
                var field = typeof(Options).GetField(name);
                var box = Item<TextBox>(name);
                box.Text = (string)field.GetValue(o);
                box.TextChanged += delegate
                {
                    field.SetValue(o, box.Text);
                    Changed();
                };
            }
            foreach (string name in new[] { "Theme", "Delay", "Threshold", "Typeface" })
            {
                foreach (Button choice in Item<UniformGrid>(name).Children)
                {
                    choice.Margin = new Thickness(0, 0, 4, 0);
                    var cut = Cut.Attach(choice);
                    if (choice.Tag.ToString() == "light")
                        lightCut = cut;
                    if (name == "Typeface")
                    {
                        string tag = choice.Tag.ToString();
                        choice.FontFamily = Font(tag);
                        choice.FontWeight = tag == "geo" ? FontWeights.SemiBold : FontWeights.Normal;
                        choice.FontSize = tag == "geo" ? 13 : tag == "rus" ? 17 : 10;
                    }

                    choice.Click += delegate
                    {
                        var field = typeof(Options).GetField(name);
                        field.SetValue(o, Convert.ChangeType(choice.Tag, field.FieldType));
                        Theme();
                        Changed();
                    };
                }
            }
            pauseCut = Cut.Attach(B("Run"));
            Cut.Attach(B("ExitApp"));
            Cut.Attach(B("HideApp"));
            Text("Count").Text = String.Format(new System.Globalization.CultureInfo("ru-RU"),
                                               "Словарь Q9   ·   {0:N0} словоформ", Engine.Count);
            demo.TextChanged += delegate
            {
                DemoChange();
            };
            demo.PreviewKeyDown += DemoKey;
            demoTimer.Tick += delegate
            {
                Preview();
            };
            demo.SelectionChanged += delegate
            {
                if (demo.CaretIndex != demo.Text.Length || demo.SelectionLength != 0)
                    ResetDemo();
            };
            Item<Border>("Sample").SizeChanged += delegate(object sender, SizeChangedEventArgs e)
            {
                double w = e.NewSize.Width, h = e.NewSize.Height;
                ((Border)sender).Clip = new PathGeometry(new[] { new PathFigure(
                    new Point(0, 0),
                    new PathSegment[] { new PolyLineSegment(new[] { new Point(w, 0), new Point(w, h - 16),
                                                                    new Point(w - 16, h), new Point(0, h) },
                                                            true) },
                    true) });
            };
            Theme();
            Page(0);
            if (!render)
            {
                tray.Icon =
                    System.Drawing.Icon.ExtractAssociatedIcon(Assembly.GetExecutingAssembly().Location);
                quick = new TrayPanel(window, Show, Pause, Quit);
                quick.Theme();
                tray.MouseClick += delegate(object sender, Forms.MouseEventArgs e)
                {
                    if (e.Button == Forms.MouseButtons.Right)
                        quick.Show();
                    else if (e.Button == Forms.MouseButtons.Left)
                        Show();
                };
                agent = new Assistant(o, Pause, Quit, pop);
                tray.Visible = true;
                SystemEvents.UserPreferenceChanged += WindowsChanged;
            }
            Refresh();
        }
        static void AutomationPropertiesName(UIElement element, string name)
        {
            System.Windows.Automation.AutomationProperties.SetName(element, name);
        }
        void UpdateFrame()
        {
            bool max = window.WindowState == WindowState.Maximized;
            B("Zoom").Content =
                Geometry.Parse(max ? "M1.5 3.5 H8.5 V10.5 H1.5 Z M3.5 3.5 V1.5 H10.5 V8.5 H8.5"
                                   : "M1.5 1.5 H10.5 V10.5 H1.5 Z");
            var tip = max ? "Восстановить" : "Развернуть";
            B("Zoom").ToolTip = tip;
            AutomationPropertiesName(B("Zoom"), tip);
            Item<Border>("Frame").Margin =
                max ? SystemParameters.WindowResizeBorderThickness : new Thickness(0);
        }
        void WindowsChanged(object sender, UserPreferenceChangedEventArgs e)
        {
            window.Dispatcher.BeginInvoke(new Action(Theme));
        }
        void Page(int selected)
        {
            var pages = Item<Grid>("Pages");
            for (int i = 0; i < pages.Children.Count; i++)
            {
                pages.Children[i].Visibility = i == selected ? Visibility.Visible : Visibility.Collapsed;
                var b = (Button)Item<StackPanel>("Menu").Children[i];
                if (i == selected)
                    b.SetResourceReference(Control.BackgroundProperty, "Raised");
                else
                    b.ClearValue(Control.BackgroundProperty);
            }
            Text("TitleText").Text =
                new[] { "Помощь при вводе", "Личный словарь", "Защита", "Настройки" }[selected];
            Item<ScrollViewer>("Scroll").ScrollToTop();
        }
        void Theme()
        {
            bool dark =
                o.Theme == "dark" ||
                o.Theme == "system" &&
                    (int)Registry.GetValue(
                        @"HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize",
                        "AppsUseLightTheme", 1) == 0;
            string[] colors =
                dark ? new[] { "111111", "191919", "252525", "f4f4f4", "b5b5b5", "333333", "787878" }
                     : new[] { "f6f6f6", "ededed", "e2e2e2", "161616", "505050", "d2d2d2", "898989" };
            int i = 0;
            foreach (string name in new[] { "Paper", "Surface", "Raised", "Ink", "Muted", "Edge", "Off" })
                window.Resources[name] =
                    new SolidColorBrush((Color)ColorConverter.ConvertFromString("#" + colors[i++]));
            var h = new WindowInteropHelper(window).Handle;
            int mode = dark ? 1 : 0;
            if (h != IntPtr.Zero && DwmSetWindowAttribute(h, 20, ref mode, 4) != 0)
                DwmSetWindowAttribute(h, 19, ref mode, 4);
            if (h != IntPtr.Zero)
            {
                Glass.Set(h, 34, dark ? 0x333333 : 0xd2d2d2);
                Glass.Set(h, 35, dark ? 0x191919 : 0xededed);
            }
            var font = Font(o.Typeface);
            bool pixel = o.Typeface == "pixel", rus = o.Typeface == "rus";
            window.Resources["Family"] = window.FontFamily = font;
            window.Resources["StrongWeight"] = rus || pixel ? FontWeights.Normal : FontWeights.SemiBold;
            TextOptions.SetTextFormattingMode(window, pixel ? TextFormattingMode.Display : TextFormattingMode.Ideal);
            TextOptions.SetTextRenderingMode(window, TextRenderingMode.Auto);
            window.Resources["VersionSize"] = pixel ? 8d : rus ? 12d : 10d;
            // Small labels, descriptions, controls, section heads, hint, sample input.
            double[] sizes = pixel ? new double[] { 9, 10, 10, 11, 14, 15 }
                           : rus ? new double[] { 14, 15, 16, 17, 20, 21 }
                                 : new double[] { 11, 12, 13, 13, 18, 20 };
            int index = 0;
            foreach (int role in new[] { 12, 13, 14, 15, 21, 23 })
                window.Resources["Size" + role] = sizes[index++];
            var title = Text("TitleText");
            title.FontFamily = Font(o.Typeface);
            title.FontSize = pixel ? 16 : rus ? 29 : 25;
            title.FontWeight = rus || pixel ? FontWeights.Normal : FontWeights.SemiBold;
            pop.Theme(window);
            if (quick != null)
                quick.Theme();
            foreach (string name in new[] { "Theme", "Delay", "Threshold", "Typeface" })
            {
                foreach (Button choice in Item<UniformGrid>(name).Children)
                {
                    bool on = choice.Tag.ToString() == typeof(Options).GetField(name).GetValue(o).ToString();
                    choice.SetResourceReference(Control.BackgroundProperty, on ? "Ink" : "Surface");
                    choice.SetResourceReference(Control.ForegroundProperty, on ? "Paper" : "Ink");
                }
            }
        }
        void Changed()
        {
            if (agent != null)
                agent.Clear();
            changed = true;
            saveTimer.Stop();
            saveTimer.Start();
            ResetDemo();
        }
        void Flush()
        {
            saveTimer.Stop();
            if (!changed || render)
                return;
            try
            {
                o.Save();
                changed = false;
            }
            catch (Exception)
            {
                Text("Status").Text = "Не удалось сохранить настройки";
            }
        }
        void Pause()
        {
            o.Active = !o.Active;
            Changed();
            Refresh();
        }
        void Refresh()
        {
            Item<CheckBox>("Auto").IsEnabled = o.Fix;
            Item<CheckBox>("Commas").IsEnabled = o.Fix;
            Item<CheckBox>("Underline").IsEnabled = o.Fix;
            Item<CheckBox>("Threats").IsEnabled = o.Guard;
            var run = new StackPanel { Orientation = Orientation.Horizontal };
            var glyph = new System.Windows.Shapes.Path {
                Data = Geometry.Parse(o.Active ? "M1 1 H3 V12 H1 Z M7 1 H9 V12 H7 Z" : "M1 0 L11 6 1 12 Z"),
                VerticalAlignment = VerticalAlignment.Center, Margin = new Thickness(0,0,9,0)
            };
            glyph.SetResourceReference(System.Windows.Shapes.Shape.FillProperty, "Paper");
            run.Children.Add(glyph);
            string caption = o.Active ? "Пауза" : "Включить";
            run.Children.Add(new TextBlock { Text=caption, VerticalAlignment = VerticalAlignment.Center });
            B("Run").Content=run;
            AutomationPropertiesName(B("Run"),caption);
            Text("Status").Text = o.Active ? "Q9 работает   ·   Локально"
                                           : "Пауза   ·   Ctrl + Alt + Пробел";
            tray.Text = o.Active ? "Q9 · Работает" : "Q9 · На паузе";
            if (quick != null)
                quick.Active(o.Active);
        }
        void ResetDemo()
        {
            demoTimer.Stop();
            preview = null;
            original = applied = null;
            confirm = DateTime.MinValue;
            Text("Feedback").Text =
                o.Active ? "Tab принимает подсказку. Backspace отменяет замену." : "Помощник на паузе.";
        }
        void DemoChange()
        {
            Text("Hint").Visibility = demo.Text.Length == 0 ? Visibility.Visible : Visibility.Collapsed;
            ResetDemo();
            if (!o.Active || demo.Text.Length == 0)
                return;
            demoTimer.Interval = TimeSpan.FromMilliseconds(
                " .,!?;:".Contains(demo.Text.Substring(demo.Text.Length - 1)) ? 10 : o.Delay);
            demoTimer.Start();
        }
        void Preview()
        {
            demoTimer.Stop();
            if (demo.CaretIndex != demo.Text.Length || demo.SelectionLength > 0)
                return;
            var a = Engine.Analyze(demo.Text, o, true);
            if (a.Automatic)
                Apply(a);
            else if (a.To != null)
            {
                preview = a;
                Text("Feedback").Text = a.To + "   ·   Tab, чтобы принять";
            }
        }
        void Apply(Answer a)
        {
            var old = demo.Text;
            demo.Text = old.Substring(0, old.Length - a.From.Length) + a.To;
            demo.CaretIndex = demo.Text.Length;
            demoTimer.Stop();
            original = old;
            applied = demo.Text;
            until = DateTime.UtcNow.AddMilliseconds(1500);
            Text("Feedback").Text =
                a.From.TrimEnd() + "   →   " + a.To.TrimEnd() + "     ·     Backspace для отмены";
        }
        void DemoKey(object sender, KeyEventArgs e)
        {
            if (Keyboard.Modifiers != ModifierKeys.None)
                return;
            if (e.Key == Key.Tab && preview != null)
            {
                Apply(preview);
                e.Handled = true;
            }
            if (e.Key == Key.Escape && preview != null)
            {
                ResetDemo();
                e.Handled = true;
            }
            if (e.Key == Key.Back && demo.Text == applied && DateTime.UtcNow < until)
            {
                demo.Text = original;
                demo.CaretIndex = demo.Text.Length;
                ResetDemo();
                e.Handled = true;
            }
            if (e.Key == Key.Enter)
            {
                e.Handled = true;
                int risk = o.Active && o.Guard ? Engine.Risk(demo.Text, o) : 0;
                if (risk != 0 && DateTime.UtcNow > confirm)
                {
                    confirm = DateTime.UtcNow.AddSeconds(3);
                    Text("Feedback").Text = Engine.Warning(risk) + "   ·   Enter ещё раз для подтверждения";
                }
                else if (!e.IsRepeat)
                    demo.Clear();
            }
        }
        public void Show()
        {
            window.Show();
            if (window.WindowState == WindowState.Minimized)
                window.WindowState = WindowState.Normal;
            window.Activate();
        }
        void Hide()
        {
            demo.Clear();
            window.Hide();
        }
        public void Quit()
        {
            quitting = true;
            Flush();
            tray.Visible = false;
            Application.Current.Shutdown();
        }
        public void Dispose()
        {
            SystemEvents.UserPreferenceChanged -= WindowsChanged;
            if (agent != null)
                agent.Dispose();
            tray.Dispose();
            Flush();
        }
#if TEST_INPUT
        public async void Surfaces(string folder)
        {
            try
            {
                quick = new TrayPanel(window, Show, Pause, Quit);
                quick.Active(true);
                window.Topmost = true;
                Show();
                window.Hide();
                Show();
                await System.Threading.Tasks.Task.Delay(380);
                var h = new WindowInteropHelper(window).Handle;
                double dpi = Glass.GetDpiForWindow(h) / 96.0;
                foreach (string preset in new[] {"geo","rus","pixel"})
                foreach (string theme in new[] { "light", "dark" })
                {
                    o.Typeface = preset;
                    o.Theme = theme;
                    Theme();
                    var a = window.PointToScreen(new Point(593, 399));
                    pop.Sample(window.PointToScreen(new Point(265, 196)), dpi);
                    quick.Show(new System.Drawing.Point((int)a.X, (int)a.Y));
                    await System.Threading.Tasks.Task.Delay(680);
                    if (!quick.Visible || !pop.Visible)
                        throw new Exception("Surface lost focus");
                    if (!window.IsVisible || window.WindowState!=WindowState.Normal)
                        throw new Exception("Test window is not visible");
                    var pos = window.PointToScreen(new Point(240, 170));
                    using (var picture = new System.Drawing.Bitmap(
                               (int)(470 * dpi),
                               (int)(240 * dpi))) using (var graphics =
                                                             System.Drawing.Graphics.FromImage(picture))
                    {
                        graphics.CopyFromScreen((int)pos.X, (int)pos.Y, 0, 0, picture.Size);
                        picture.Save(Path.Combine(folder, theme + "-" + preset + "-glass.png"),
                                     System.Drawing.Imaging.ImageFormat.Png);
                    }
                    quick.InvokePause();
                    if (o.Active || quick.Visible)
                        throw new Exception("Tray pause failed");
                    Pause();
                    pop.Hide();
                    await System.Threading.Tasks.Task.Delay(160);
                }
            }
            finally
            {
                Quit();
            }
        }
        // Capture the real sample field for the public README animation.
        void CaptureTypingFrame(string folder, int number)
        {
            var root = (Grid)window.Content;
            root.Background = window.Background;
            CheckLayout(root, 900, 690);
            var b = new RenderTargetBitmap(900, 690, 96, 96, PixelFormats.Pbgra32);
            b.Render(root);
            var enc = new PngBitmapEncoder();
            enc.Frames.Add(BitmapFrame.Create(b));
            using (var f = File.Create(Path.Combine(folder, "typing-" + number.ToString("D2") + ".png")))
                enc.Save(f);
        }

        void CaptureTyping(string folder)
        {
            o.Theme = "dark";
            o.Typeface = "geo";
            Theme();
            Page(0);
            var input = new[] { "", "П", "Пр", "Пре", "Прев", "Преве", "Превет", "Превет " };
            int number = 0;
            foreach (var value in input)
            {
                demo.Text = value;
                demo.CaretIndex = demo.Text.Length;
                CaptureTypingFrame(folder, number++);
            }
            Preview();
            if (demo.Text != "Привет ")
                throw new Exception("README correction failed");
            CaptureTypingFrame(folder, number++);
            demo.Text = "прив";
            demo.CaretIndex = demo.Text.Length;
            Preview();
            if (preview == null || preview.To != "привет")
                throw new Exception("README completion failed");
            CaptureTypingFrame(folder, number++);
            Apply(preview);
            CaptureTypingFrame(folder, number++);
            demo.Clear();
            demoTimer.Stop();
        }

        public void Capture(string folder)
        {
            demo.Text = "Превет ";
            demo.CaretIndex = demo.Text.Length;
            Preview();
            if (demo.Text != "Привет ")
                throw new Exception("Demo correction failed");
            demo.Text = "прив";
            demo.CaretIndex = 4;
            Preview();
            if (preview == null || preview.To != "привет")
                throw new Exception("Demo completion failed");
            demo.Clear();
            o.Words = "Превет";
            if (Engine.Analyze("превет ", o, true).To != null)
                throw new Exception("Custom dictionary failed");
            o.Words = "";
            o.Auto = false;
            var a = Engine.Analyze("пирвет ", o, true);
            if (a.Automatic || a.To != "привет ")
                throw new Exception("Tab-only failed");
            if (Engine.Analyze("хотел но ", o, true).Automatic ||
                Engine.Analyze("слово ,текст", o, true).To != ", текст")
                throw new Exception("Manual punctuation failed");
            o.Auto = true;
            o.Commas = false;
            if (Engine.Analyze("хотел но ", o, true).To != null ||
                Engine.Analyze("слово ,текст ", o, true).To != null)
                throw new Exception("Punctuation switch failed");
            o.Commas = true;
            o.Words = "хотел";
            if (Engine.Analyze("хотел но ", o, true).To != null)
                throw new Exception("Punctuation dictionary failed");
            o.Words = "";
            var phrase = Engine.Analyze("хотел, но к сожалению ", o, true);
            if (phrase.Automatic || phrase.To != ", но, к сожалению, ")
                throw new Exception("Parenthesis failed");
            o.Save();
            if (!Options.Load().Auto)
                throw new Exception("Settings failed");
            CaptureTyping(folder);
            foreach (var theme in new[] { "dark", "light" })
            {
                o.Theme = theme;
                Theme();
                for (int i = 0; i < 14; i++)
                {
                    o.Typeface = i < 6 ? "geo" : i < 10 ? "rus" : "pixel";
                    Theme();
                    pauseCut.Hover(i == 4);
                    lightCut.Hover(i == 5);
                    Page(i == 5 ? 3 : i >= 6 ? (i-6)%4 : i==4 ? 0 : i);
                    window.Width = 870;
                    window.Height = 656;
                    var root = (Grid)window.Content;
                    root.Background = window.Background;
                    CheckLayout(root, 830, 540);
                    CheckLayout(root, 900, 690);
                    var b = new RenderTargetBitmap(900, 690, 96, 96, PixelFormats.Pbgra32);
                    b.Render(root);
                    var enc = new PngBitmapEncoder();
                    enc.Frames.Add(BitmapFrame.Create(b));
                    using (var f = File.Create(Path.Combine(folder, theme + i + ".png"))) enc.Save(f);
                }
            }
        }
#endif
    }

    static class Program
    {
        [STAThread]
        public static void Main(string[] args)
        {
            try
            {
                var app = new Application { ShutdownMode = ShutdownMode.OnExplicitShutdown };
#if TEST_INPUT
                Options.Folder = Path.Combine(AppDomain.CurrentDomain.BaseDirectory, "testing");
                if (args.Length == 2 && args[0] == "--surfaces")
                {
                    Engine.Load();
                    using (var shell = new Shell(new Options(), true))
                    {
                        app.Dispatcher.BeginInvoke(new Action(delegate { shell.Surfaces(args[1]); }));
                        app.Run();
                    }
                    return;
                }
                if (args.Length == 2 && args[0] == "--capture")
                {
                    Engine.Load();
                    using (var shell = new Shell(new Options(), true)) shell.Capture(args[1]);
                    return;
                }
                const string key = @"Local\QBiX.Q9.Tests";
#else
                const string key = @"Local\QBiX.Q9.Desktop";
#endif
                bool first;
                using (var appLock = new Mutex(false, key + ".InUse")) using (
                    var signal = new EventWaitHandle(false, EventResetMode.AutoReset, key, out first))
                {
                    if (!first)
                    {
                        signal.Set();
                        return;
                    }
                    Engine.Load();
                    Options settings;
                    try
                    {
                        settings = Options.Load();
                    }
                    catch
                    {
                        settings = new Options { Active = false };
                        MessageBox.Show("Не удалось прочитать настройки. Q9 запущен на паузе.", "Q9");
                    }
                    using (var shell = new Shell(settings, false))
                    {
                        var wait = ThreadPool.RegisterWaitForSingleObject(signal, delegate {
                            app.Dispatcher.BeginInvoke(new Action(shell.Show));
                        }, null, -1, false);
                        if (Array.IndexOf(args, "--tray") < 0)
                            shell.Show();
                        app.SessionEnding += delegate
                        {
                            shell.Quit();
                        };
                        app.Run();
                        wait.Unregister(null);
                    }
                }
            }
            catch (Exception e)
            {
#if TEST_INPUT
                File.WriteAllText(Path.Combine(AppDomain.CurrentDomain.BaseDirectory, "test-error.txt"),
                                  e.ToString());
#else
                MessageBox.Show("Не удалось запустить Q9.\n" + e.Message, "Q9", MessageBoxButton.OK,
                                MessageBoxImage.Error);
#endif
                Environment.ExitCode = 1;
            }
        }
    }
}
