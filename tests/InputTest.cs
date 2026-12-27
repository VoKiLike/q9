// Q9 component licenses and GPLv3 additional permission: see LICENSE and licenses/Q9-component-terms.txt.
using System;
using System.IO;
using System.Diagnostics;
using System.Windows.Forms;
using System.Threading.Tasks;
using System.Runtime.InteropServices;
using System.Drawing;

class Probe : Form
{
    [StructLayout(LayoutKind.Explicit, Size = 40)]
    struct Input
    {
        [FieldOffset(0)]
        public int type;
        [FieldOffset(8)]
        public ushort vk;
        [FieldOffset(10)]
        public ushort scan;
        [FieldOffset(12)]
        public int flags;
        [FieldOffset(24)]
        public IntPtr tag;
    }
    [DllImport("user32.dll")]
    static extern uint SendInput(uint count, Input[] input, int size);
    [DllImport("user32.dll")]
    static extern IntPtr GetForegroundWindow();
    [DllImport("user32.dll")]
    static extern bool SetForegroundWindow(IntPtr wnd);
    [DllImport("user32.dll")]
    static extern IntPtr GetFocus();
    [DllImport("user32.dll")]
    static extern bool ShowWindow(IntPtr h, int cmd);
    [DllImport("user32.dll")]
    static extern uint GetWindowThreadProcessId(IntPtr hwnd, IntPtr pid);
    [DllImport("kernel32.dll")]
    static extern uint GetCurrentThreadId();
    [DllImport("user32.dll")]
    static extern bool AttachThreadInput(uint from, uint to, bool enable);
    IntPtr destination;
    void ActivateTestForm()
    {
        uint activeId = GetWindowThreadProcessId(GetForegroundWindow(), IntPtr.Zero),
             thisId = GetCurrentThreadId();
        if (activeId == 0 || thisId == activeId || !AttachThreadInput(thisId, activeId, true))
            return;
        try
        {
            SetForegroundWindow(destination);
            if (destination == Handle)
            {
                Activate();
                text.Focus();
            }
        }
        finally
        {
            AttachThreadInput(thisId, activeId, false);
        }
    }
    readonly TextBox text = new TextBox { Dock = DockStyle.Top, Multiline = true, Height = 84,
                                          AcceptsTab = true, AcceptsReturn = true };
    readonly TextBox secret = new TextBox { Dock = DockStyle.Bottom, UseSystemPasswordChar = true };
    readonly RichTextBox rich = new RichTextBox { Dock = DockStyle.Fill, AcceptsTab = true };
    TextBoxBase active;
    Process app;
    int errors;
    static string folder = AppDomain.CurrentDomain.BaseDirectory;
    void Send(string value, int vk = 0)
    {
        if (GetForegroundWindow() != destination || destination == Handle && GetFocus() != active.Handle)
            throw new Exception("Test aborted: focus changed. " + GetForegroundWindow() + " vs " +
                                destination);
        var a = new Input[2 * (vk == 0 ? value.Length : 1)];
        for (int i = 0; i < a.Length; i++)
        {
            a[i] = new Input { type = 1, tag = (IntPtr)0x395451, vk = (ushort)vk,
                               scan = (ushort)(vk == 0 ? value[i / 2] : 0),
                               flags = (vk == 0 ? 4 : 0) + 2 * (i % 2) };
        }
        if (SendInput((uint)a.Length, a, 40) != a.Length)
            throw new Exception("SendInput blocked");
    }
    void Expect(string name, string expected)
    {
        bool pass = active.Text == expected;
        if (!pass)
            errors++;
        Console.WriteLine(name + " " + (pass ? "PASS" : "FAIL (length " + active.Text.Length + ")"));
    }
    delegate bool EachWindow(IntPtr wnd,IntPtr data);
    [DllImport("user32.dll")] static extern bool EnumWindows(EachWindow cb,IntPtr data);
    [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr wnd);
    [DllImport("user32.dll",EntryPoint="GetWindowThreadProcessId")] static extern uint WindowPid(IntPtr wnd,out int pid);
    [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr wnd, out Rectangle bounds);
    void AssertOverlay(bool underline){
        bool bubble=false,line=false;
        EnumWindows(delegate(IntPtr h,IntPtr _) {
            int id;WindowPid(h,out id);
            Rectangle r;
            if(id==app.Id && IsWindowVisible(h) && GetWindowRect(h,out r)){
                int w=r.Width-r.X, height=r.Height-r.Y;
                if(w>30 && height>15)bubble=true;
                if(w>15 && height>=1 && height<=5)line=true;
            }
            return true;
        },IntPtr.Zero);
        bool pass=bubble && (!underline||line);
        Console.WriteLine("Overlay "+(pass?"PASS":"FAIL")+" bubble="+bubble+" underline="+line);
        if(!pass)errors++;
    }
    void SelectBox(TextBoxBase box)
    {
        active = box;
        box.Clear();
        box.Focus();
    }
    async void Run(object sender, EventArgs args)
    {
        Process browser = null;
        try
        {
            destination = Handle;
            int pid = Process.GetCurrentProcess().Id;
            if (Environment.GetEnvironmentVariable("Q9_BROWSER_TEST") == "1")
            {
                var url = new Uri(Path.GetFullPath("tests/browser.html")).AbsoluteUri;
                var profile = Path.Combine(Path.GetTempPath(), "Q9-smoke-local-test");
                browser = Process.Start(new ProcessStartInfo(
                    @"C:\Program Files\Google\Chrome\Application\chrome.exe",
                    "--no-first-run --no-default-browser-check --disable-background-networking " +
                    "--disable-sync --disable-extensions --user-data-dir=\"" +
                        profile + "\" --app=\"" + url +
                        "\"") { UseShellExecute = false, WindowStyle = ProcessWindowStyle.Hidden });
                for (int i = 0; i < 32; i++)
                {
                    await Task.Delay(300);
                    browser.Refresh();
                    if (browser.HasExited)
                        throw new Exception("Test browser changed process");
                    if (browser.MainWindowHandle != IntPtr.Zero &&
                        browser.MainWindowTitle.StartsWith("Q9 test"))
                        break;
                }
                destination = browser.MainWindowHandle;
                if (destination == IntPtr.Zero)
                    throw new Exception("Test browser not open");
                pid = browser.Id;
            }
            var psi = new ProcessStartInfo(Path.Combine(folder, "Q9.exe"),
                                           "--tray") { UseShellExecute = false,
                                                       WindowStyle = ProcessWindowStyle.Hidden };
            psi.EnvironmentVariables["Q9_TEST_PID"] = pid.ToString();
            app = Process.Start(psi);
            await Task.Delay(1300);
            if (app.HasExited)
                throw new Exception("Agent exited");
            if (browser != null)
            {
                TopMost = false;
                await Task.Delay(900);
                browser.Refresh();
                destination = browser.MainWindowHandle;
                ShowWindow(destination, 9);
                SetForegroundWindow(destination);
                ActivateTestForm();
                await Task.Delay(450);
                if (GetForegroundWindow() != destination)
                {
                    ActivateTestForm();
                    await Task.Delay(300);
                }
                for (int i = 0; i < 4; i++)
                {
                    browser.Refresh();
                    destination = browser.MainWindowHandle;
                    if (!browser.MainWindowTitle.StartsWith("Q9 test " + i + " "))
                        throw new Exception("Browser field not focused: " + i + " | " +
                                            browser.MainWindowTitle.Substring(
                                                0, Math.Min(16, browser.MainWindowTitle.Length)));
                    Send("превет");
                    await Task.Delay(290);
                    Send("", 32);
                    await Task.Delay(440);
                    browser.Refresh();
                    bool ok = browser.MainWindowTitle[10 + i] == 'Y';
                    Console.WriteLine("Chrome field " + i + " " + (ok ? "PASS" : "FAIL"));
                    if (!ok)
                        errors++;
                    Send("слово ,текст ");
                    await Task.Delay(580);
                    browser.Refresh();
                    bool comma = browser.MainWindowTitle[10 + i] == 'C';
                    Console.WriteLine("Chrome comma " + i + " " + (comma ? "PASS" : "FAIL"));
                    if (!comma) errors++;
                    Send("ghbdtn ");
                    await Task.Delay(550);
                    browser.Refresh();
                    bool layout = browser.MainWindowTitle[10 + i] == 'L';
                    Console.WriteLine("Chrome layout " + i + " " + (layout ? "PASS" : "FAIL"));
                    if (!layout) errors++;
                    if (i < 3)
                    {
                        Send("", 119);
                        await Task.Delay(400);
                    }
                }
                return;
            }
            Activate();
            SetForegroundWindow(Handle);
            SelectBox(text);
            await Task.Delay(180);
            if (GetForegroundWindow() != Handle)
            {
                Console.WriteLine("No foreground. Requesting focus via Form.Activate");
                WindowState = FormWindowState.Normal;
                BringToFront();
                Activate();
                text.Focus();
                ActivateTestForm();
                await Task.Delay(260);
            }
            for(int attempt=0;attempt<12 && GetForegroundWindow()!=Handle;attempt++){
                ActivateTestForm();
                await Task.Delay(200);
            }
            var initialLanguage=InputLanguage.CurrentInputLanguage;
            foreach (InputLanguage lang in InputLanguage.InstalledInputLanguages)
                if (lang.Culture.Name=="en-US") InputLanguage.CurrentInputLanguage=lang;
            var layoutBefore=InputLanguage.CurrentInputLanguage;
            Send("Ghbdtn ");
            await Task.Delay(500);
            Expect("layout EN to RU","Привет ");
            Console.WriteLine("Input language " + layoutBefore.Culture.Name + " -> " + InputLanguage.CurrentInputLanguage.Culture.Name);
            if(layoutBefore.Culture.Name=="en-US" && InputLanguage.CurrentInputLanguage.Culture.Name!="ru-RU") errors++;
            Send("",8);
            await Task.Delay(350);
            Expect("layout undo","Ghbdtn ");
            Console.WriteLine("After undo " + InputLanguage.CurrentInputLanguage.Culture.Name);
            if(InputLanguage.CurrentInputLanguage.Culture.Name!=layoutBefore.Culture.Name) errors++;
            InputLanguage.CurrentInputLanguage=initialLanguage;
            SelectBox(text);
            Send("ghbdtn");
            await Task.Delay(300);
            Send("",160);
            await Task.Delay(90);
            Send("",160);
            await Task.Delay(460);
            Expect("manual Shift","привет");
            SelectBox(text);
            Send("прив");
            await Task.Delay(850);
            AssertOverlay(false);
            Send("", 9);
            await Task.Delay(250);
            Expect("Tab", "привет");
            Send("", 8);
            await Task.Delay(250);
            Expect("undo Tab", "прив");
            SelectBox(text);
            Send("Превет");
            await Task.Delay(350);
            AssertOverlay(true);
            var clock=Stopwatch.StartNew();
            EventHandler measure=delegate{if(text.Text=="Привет ")clock.Stop();};
            text.TextChanged+=measure;
            Send("", 32);
            await Task.Delay(240);
            text.TextChanged-=measure;
            Console.WriteLine("Space to correction: "+clock.ElapsedMilliseconds+" ms");
            Expect("auto", "Привет ");
            Send("", 8);
            await Task.Delay(250);
            Expect("undo fix", "Превет ");
            SelectBox(text);
            Send("пирвет,");
            await Task.Delay(280);
            Expect("punctuation", "привет,");
            foreach (var pair in new[] {
                new[] { "руддщ ", "hello " },
                new[] { "rfr ltkf ", "как дела " },
                new[] { "Lf xnj ", "Да что " },
                new[] { "Lf xnj ns&", "Да что ты?" },
                new[] { "Lf xnj ns?", "Да что ты?" },
                new[] { "z yt pyf. ", "я не знаю " },
                new[] { "yes it is ", "yes it is " },
                new[] { "ghbdtn!","привет!" },
                new[] { "GitHub ","GitHub " },
                new[] { "https://ghbdtn ","https://ghbdtn " },
                new[] { "слово , другое", "слово, другое" },
                new[] { "слово ,другое", "слово, другое" },
                new[] { "пишу ,превет ", "пишу, привет " },
                new[] { "первое , ", "первое, " },
                new[] { "слово,слово", "слово, слово" },
                new[] { "Хотел но ", "Хотел, но " },
                new[] { "Ты а я ", "Ты, а я " },
                new[] { "Нужна нота ", "Нужна нота " },
                new[] { "Ну а ", "Ну а " },
                new[] { "Цена 3,14 ", "Цена 3,14 " },
                new[] { "пишу ,тут же ", "пишу, тут же " },
                new[] { "я ,ты ", "я, ты " },
                new[] { "Да но ", "Да, но " },
                new[] { "У меня есть одно но ", "У меня есть одно но " },
                new[] { "Я, но ты ", "Я, но ты " },
                new[] { "А потом ", "А потом " },
                new[] { "Это окно ", "Это окно " },
                new[] { "Дома ананас ", "Дома ананас " },
                new[] { "Буква а ", "Буква а " }
            })
            {
                SelectBox(text);
                Send(pair[0]);
                await Task.Delay(350);
                Expect(pair[0],pair[1]);
                if (pair[0] != pair[1])
                {
                    Send("",8);
                    await Task.Delay(200);
                    Expect("undo comma",pair[0]);
                }
            }
            SelectBox(text);
            Send("код 1234");
            await Task.Delay(300);
            Send("", 13);
            await Task.Delay(130);
            Expect("guard", "код 1234");
            Send("", 13);
            await Task.Delay(180);
            Expect("confirm", "код 1234\r\n");
            SelectBox(secret);
            Send("превет ");
            await Task.Delay(320);
            Expect("password", "превет ");
            Send("ghbdtn ");
            await Task.Delay(350);
            Expect("password layout","превет ghbdtn ");
            SelectBox(text);
            EventHandler change = delegate
            {
                if (text.Text.EndsWith(" "))
                    SelectBox(secret);
            };
            text.TextChanged += change;
            Send("превет ");
            await Task.Delay(250);
            text.TextChanged -= change;
            if (active != secret)
                throw new Exception("Test field not changed");
            Expect("focus change", "");
            SelectBox(rich);
            Send("приветт ");
            await Task.Delay(380);
            Expect("RichEdit", "привет ");
            Console.WriteLine("Agent working set MiB: " + app.WorkingSet64 / 1048576);
        }
        catch (Exception e)
        {
            Console.WriteLine(e.Message);
            errors++;
        }
        finally
        {
            if (browser != null && !browser.HasExited)
                browser.CloseMainWindow();
            if (app != null && !app.HasExited)
            {
                app.Kill();
                app.WaitForExit();
            }
            Environment.ExitCode = errors;
            Close();
        }
    }
    [STAThread]
    static void Main()
    {
        Application.EnableVisualStyles();
        var p = new Probe { Width = 460,
                            Height = 240,
                            StartPosition = FormStartPosition.CenterScreen,
                            Text = "Q9 · Проверка ввода",
                            TopMost = true,
                            Font = new Font("Segoe UI", 14) };
        p.Controls.Add(p.rich);
        p.Controls.Add(p.text);
        p.Controls.Add(p.secret);
        p.Shown += p.Run;
        Application.Run(p);
    }
}
