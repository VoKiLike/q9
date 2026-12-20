// Q9 component licenses and GPLv3 additional permission: see LICENSE and licenses/Q9-component-terms.txt.
using System;
using System.Runtime.InteropServices;
using System.Threading;
using System.Threading.Tasks;
using System.Windows;
using System.Windows.Threading;
using System.Diagnostics;

namespace Q9
{
    // Hook state belongs to the dispatcher. UIA and inference run off-thread.
    // Every key, click, focus switch or options change invalidates pending work.
    sealed class Assistant : IDisposable
    {
        delegate IntPtr Proc(int code, IntPtr msg, IntPtr data);
        [DllImport("user32.dll", SetLastError = true)]
        static extern IntPtr SetWindowsHookExW(int id, Proc proc, IntPtr module, int thread);
        [DllImport("user32.dll")]
        static extern bool UnhookWindowsHookEx(IntPtr hook);
        [DllImport("user32.dll")]
        static extern IntPtr CallNextHookEx(IntPtr h, int code, IntPtr msg, IntPtr data);
        [DllImport("kernel32.dll")]
        static extern IntPtr GetModuleHandleW(IntPtr name);
        readonly Proc keyboard, mouse;
        readonly IntPtr hKey, hMouse;
        readonly Options o;
        readonly Action toggle, quit;
        readonly Dispatcher dispatcher = Dispatcher.CurrentDispatcher;
        readonly DispatcherTimer watch = new DispatcherTimer { Interval = TimeSpan.FromMilliseconds(100) };
        readonly Stopwatch time = Stopwatch.StartNew();
        readonly Overlay pop;
        readonly SemaphoreSlim worker = new SemaphoreSlim(1);
        Field current;
        Answer offer, undo;
        int version, warning;
        long expires, held;
        bool enterDown, disposed;
        CancellationTokenSource pending;
        public Assistant(Options options, Action pause, Action exit, Overlay overlay)
        {
            o = options;
            toggle = pause;
            quit = exit;
            pop = overlay;
            watch.Tick += delegate
            {
                if (current == null || !current.Current() || expires < time.ElapsedMilliseconds)
                    Clear();
                else if (held > 0 && held < time.ElapsedMilliseconds)
                {
                    held = 0;
                    pop.Hide();
                }
            };
            keyboard = OnKey;
            mouse = OnMouse;
            hKey = SetWindowsHookExW(13, keyboard, GetModuleHandleW(IntPtr.Zero), 0);
            hMouse = SetWindowsHookExW(14, mouse, GetModuleHandleW(IntPtr.Zero), 0);
            if (hKey == IntPtr.Zero || hMouse == IntPtr.Zero)
            {
                Dispose();
                throw new InvalidOperationException("Windows не подключила обработчик ввода.");
            }
        }
        public void Clear()
        {
            version++;
            if (pending != null)
            {
                pending.Cancel();
                pending.Dispose();
                pending = null;
            }
            current = null;
            offer = undo = null;
            warning = 0;
            held = 0;
            watch.Stop();
            if (pop.Visible)
                dispatcher.BeginInvoke(new Action(delegate {
                    if (current == null)
                        pop.Hide();
                }));
        }
        public void Dispose()
        {
            disposed = true;
            if (hKey != IntPtr.Zero)
                UnhookWindowsHookEx(hKey);
            if (hMouse != IntPtr.Zero)
                UnhookWindowsHookEx(hMouse);
            Clear();
        }
        IntPtr OnMouse(int code, IntPtr msg, IntPtr data)
        {
            if (code >= 0 && msg.ToInt32() != 0x200 && (current != null || pending != null))
                Clear();
            return CallNextHookEx(IntPtr.Zero, code, msg, data);
        }
        IntPtr OnKey(int code, IntPtr msg, IntPtr data)
        {
            try
            {
                if (code >= 0)
                {
                    int key = Marshal.ReadInt32(data), flags = Marshal.ReadInt32(data, 8);
                    if ((flags & 16) != 0)
                    {
                        if (Marshal.ReadIntPtr(data, 16) != (IntPtr)0x51394B42)
                        {
#if TEST_INPUT
                            if (Marshal.ReadIntPtr(data, 16) == (IntPtr)0x395451 && (flags & 128) == 0)
                            {
                                if (Key(key))
                                    return (IntPtr)1;
                            }
                            else if ((flags & 128) == 0)
                                Clear();
                            else if (key == 13)
                                enterDown = false;
#else
                            if ((flags & 128) == 0)
                                Clear();
#endif
                        }
                    }
                    else if ((flags & 128) != 0)
                    {
                        if (key == 13)
                            enterDown = false;
                    }
                    else if (Key(key))
                        return (IntPtr)1;
                }
            }
            catch (Exception)
            {
                Clear();
            }
            return CallNextHookEx(IntPtr.Zero, code, msg, data);
        }
        bool Key(int key)
        {
            if ((key == 32 || key == 81) && Keys.Down(17) && Keys.Down(18))
            {
                if (!Keys.Down(key))
                    dispatcher.BeginInvoke(key == 32 ? toggle : quit);
                return true;
            }
            if (!o.Active || disposed)
                return false;
            if (!o.Guard && !o.Fix && !o.Complete && current == null)
                return false;
            var wnd = Field.GetForegroundWindow();
            if (wnd == IntPtr.Zero || Field.Own(wnd))
            {
                Clear();
                return false;
            }
#if TEST_INPUT
            int target;
            Field.GetWindowThreadProcessId(wnd, out target);
            if (target.ToString() != Environment.GetEnvironmentVariable("Q9_TEST_PID"))
            {
                Clear();
                return false;
            }
#endif

            if (key == 16 || key == 160 || key == 161)
                return false;
            if (Keys.Modifier() || key == 17 || key == 18 || key >= 162 && key <= 165)
            {
                Clear();
                return false;
            }
            if (current != null && (!current.Current() || expires < time.ElapsedMilliseconds))
                Clear();
            if (!Keys.Down(16))
            {
                if (key == 27 && current != null && pop.Visible)
                {
                    Clear();
                    return true;
                }
                if ((key == 9 && offer != null) || (key == 8 && undo != null))
                {
                    var s = current;
                    var a = key == 9 ? offer : undo;
                    Clear();
                    Queue(s.Window, false, s, a, key == 8);
                    return true;
                }
                if (key == 13 && warning != 0)
                {
                    if (enterDown)
                        return true;
                    enterDown = true;
                    if (held > time.ElapsedMilliseconds)
                    {
                        Clear();
                        return false;
                    }
                    held = time.ElapsedMilliseconds + 3000;
                    expires = held + 27000;
                    string msg = Engine.Warning(warning) + "   ·   Enter ещё раз";
                    dispatcher.BeginInvoke(new Action(delegate {
                        if (current != null && warning != 0)
                            pop.Show(current, msg, 0);
                    }));
                    return true;
                }
            }
            Clear();
            if (key == 8 || key == 32 || key >= 48 && key <= 90 || key >= 96 && key <= 111 ||
                key >= 186 && key <= 226 || key == 231)
            {
                Queue(wnd,
                      key == 32 || key >= 186 && key <= 191 || key == 49 || key == 54 || key == 55 ||
                          key == 231,
                      null, null, false);
            }
            return false;
        }
        void Queue(IntPtr window, bool boundary, Field old, Answer action, bool reverting)
        {
            int id = version;
            pending = new CancellationTokenSource();
            var token = pending.Token;
            var focus = Field.FocusNow(window);
            long start = time.ElapsedMilliseconds;
            dispatcher.BeginInvoke(new Action(async delegate {
                if (token.IsCancellationRequested || focus == IntPtr.Zero)
                    return;
                try
                {
                    int delay = action != null ? 0 : boundary ? 10 : o.Guard ? 18 : o.Delay;
                    await Task.Delay(delay, token);
                    await worker.WaitAsync(token);
                    try
                    {
                        Field s = await Task.Run(() => Field.Read(window, o, 0), token);

                        if (s == null || s.Focus != focus || id != version || !s.Current())
                            return;
                        Answer a = action;
                        if (old != null)
                        {
                            if (!old.Same(s))
                                return;
                        }
                        else
                        {
                            if (!boundary && o.Delay > delay)
                            {
                                if (o.Guard)
                                {
                                    int risk = await Task.Run(() => Engine.Risk(s.Text, o), token);
                                    if (id != version)
                                        return;
                                    if (risk != 0)
                                    {
                                        s.Text = null;
                                        Arm(s, 30000);
                                        warning = risk;
                                        return;
                                    }
                                }
                                await Task.Delay(o.Delay - delay, token);
                            }
                            a = await Task.Run(() => Engine.Analyze(s.Text, o, boundary), token);
                            if (id != version || !s.Current())
                                return;
                            if (a.Danger != 0)
                            {
                                s.Text = null;
                                Arm(s, 30000);
                                warning = a.Danger;
                                return;
                            }

                            if (a.To == null)
                                return;
                        }
                        // Shift may still be down after a punctuation key.
                        for (int attempt = 0; attempt < 12 && a.Automatic && Keys.Down(16); attempt++)
                            await Task.Delay(10, token);
                        // Re-read after inference. Never replay a stale edit into a new field.
                        var check = await Task.Run(() => Field.Read(window, o, a.From.Length), token);

                        if (id != version || !s.Same(check) || !s.Current())
                            return;
                        if (action != null || a.Automatic)
                        {
                            if (time.ElapsedMilliseconds - start > 350)
                                return;
                            if (!Keys.Replace(check, a.From, a.To))
                            {
                                Clear();
                                return;
                            }
                            if (reverting)
                                return;
                            check.Text = check.Text.Substring(0, check.Text.Length - a.From.Length) + a.To;
                            Arm(check, 1500);
                            undo = new Answer { From = a.To, To = a.From };
                            pop.Show(check, a.To.TrimEnd() + "   ·   ↶  Backspace", 0);
                        }
                        else
                        {
                            Arm(check, 6000);
                            offer = a;
                            pop.Show(check, a.To.TrimEnd() + "   ·   Tab",
                                     o.Underline && a.Correction ? a.From.Length : 0);
                        }
                    }
                    finally
                    {
                        worker.Release();
                    }
                }
                catch (OperationCanceledException)
                {
                }
                catch (Exception)
                {
                    if (id == version)
                        Clear();
                }
            }));
        }
        void Arm(Field s, int ms)
        {
            current = s;
            expires = time.ElapsedMilliseconds + ms;
            watch.Start();
        }
    }
}
