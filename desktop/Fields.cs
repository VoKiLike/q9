// Q9 component licenses and GPLv3 additional permission: see LICENSE and licenses/Q9-component-terms.txt.
using System;
using System.Diagnostics;
using System.Linq;
using System.Windows;
using System.Windows.Automation;
using System.Windows.Automation.Text;
using System.Runtime.InteropServices;
using System.Text;
using System.Threading;

namespace Q9
{
    // All cross-process UIA calls are made on a worker, never in the input hook.
    sealed class Field
    {
        public IntPtr Window, Focus;
        public string Text, Id;
        public Rect Bounds, Word;
        public bool AtEnd;
        public bool Same(Field s)
        {
            return s != null && s.Window == Window && s.Focus == Focus && s.Id == Id && s.Text == Text &&
                   s.AtEnd == AtEnd;
        }
        [StructLayout(LayoutKind.Sequential)]
        struct Gui
        {
            public int size, flags;
            public IntPtr active, focus, capture, menu, move, caret;
            public int left, top, right, bottom;
        }
        [DllImport("user32.dll")]
        public static extern IntPtr GetForegroundWindow();
        [DllImport("user32.dll")]
        public static extern uint GetWindowThreadProcessId(IntPtr h, out int pid);
        [DllImport("user32.dll")]
        static extern bool GetGUIThreadInfo(uint tid, ref Gui gui);
        [DllImport("user32.dll", CharSet = CharSet.Unicode)]
        static extern int GetClassName(IntPtr h, StringBuilder name, int cap);
        [DllImport("user32.dll", EntryPoint = "GetWindowLongW")]
        static extern int Style(IntPtr h, int field);
        [DllImport("user32.dll")]
        static extern bool ClientToScreen(IntPtr wnd, ref PointI point);
        [StructLayout(LayoutKind.Sequential)]
        struct PointI
        {
            public int x, y;
        }
        [DllImport("user32.dll", EntryPoint = "SendMessageTimeoutW")]
        static extern IntPtr Send(IntPtr wnd, int msg, IntPtr w, IntPtr l, int flags, int ms,
                                  out IntPtr result);
        static int Msg(IntPtr wnd, int msg, int w, IntPtr l)
        {
            IntPtr result;
            if (Send(wnd, msg, (IntPtr)w, l, 2, 60, out result) == IntPtr.Zero)
                throw new TimeoutException();
            return unchecked((int)result.ToInt64());
        }
        public static IntPtr FocusNow(IntPtr wnd)
        {
            if (wnd == IntPtr.Zero || GetForegroundWindow() != wnd)
                return IntPtr.Zero;
            int pid;
            var tid = GetWindowThreadProcessId(wnd, out pid);
            var gui = new Gui { size = Marshal.SizeOf(typeof(Gui)) };
            return tid != 0 && GetGUIThreadInfo(tid, ref gui) ? gui.focus : IntPtr.Zero;
        }
        public bool Current() { return Focus != IntPtr.Zero && FocusNow(Window) == Focus; }
        public static readonly int Self = Process.GetCurrentProcess().Id;
        public static bool Own(IntPtr window)
        {
            int pid;
            GetWindowThreadProcessId(window, out pid);
            return pid == Self;
        }
        public static Field Read(IntPtr window, Options o, int mark)
        {
            try
            {
                IntPtr focus = FocusNow(window);
                if (focus == IntPtr.Zero)
                    return null;
                int pid;
                GetWindowThreadProcessId(window, out pid);
                if (pid == Self || pid == 0)
                    return null;
                string exe;
                using (var process = Process.GetProcessById(pid)) exe = process.ProcessName;
                if (o.Has(o.Exclude, exe + ".exe") || o.Has(o.Exclude, exe) ||
                    o.Has("cmd,WindowsTerminal,conhost,powershell,pwsh,mstsc,CredentialUIBroker,LogonUI",
                          exe))
                    return null;
                var cls = new StringBuilder(160);
                GetClassName(focus, cls, cls.Capacity);
                string name = cls.ToString();
                bool edit = name.Equals("Edit", StringComparison.OrdinalIgnoreCase) ||
                            name.StartsWith("WindowsForms10.EDIT.", StringComparison.OrdinalIgnoreCase);
                if (edit && ((Style(focus, -16) & 0x820) != 0 || Msg(focus, 0xD2, 0, IntPtr.Zero) != 0))
                    return null;
                var e = AutomationElement.FocusedElement;

                if (e == null || e.Current.ProcessId != pid ||
                    !Object.Equals(e.GetCurrentPropertyValue(AutomationElement.IsPasswordProperty, true),
                                   false) ||
                    !e.Current.IsEnabled || !e.Current.HasKeyboardFocus)
                    return null;
                var kind = e.Current.ControlType;
                if (kind != ControlType.Edit && kind != ControlType.Document && kind != ControlType.ComboBox)
                    return null;
                var s = new Field { Window = window, Focus = focus,
                                    Id = pid + ":" + string.Join(".", e.GetRuntimeId()),
                                    Bounds = e.Current.BoundingRectangle };
                if (edit)
                {
                    if (!s.ReadEdit(mark))
                        return null;
                }
                else
                {
                    object provider;
                    if (!e.TryGetCurrentPattern(TextPattern.Pattern, out provider))
                        return null;
                    var pattern = (TextPattern)provider;
                    var document = pattern.DocumentRange;
                    var ranges = pattern.GetSelection();
                    if (ranges.Length != 1)
                        return null;
                    var r = ranges[0];
                    if (r.CompareEndpoints(TextPatternRangeEndpoint.Start, r, TextPatternRangeEndpoint.End) !=
                        0)
                        return null;
                    var ro = r.GetAttributeValue(TextPattern.IsReadOnlyAttribute);
                    if (!(ro is bool) || (bool)ro)
                        return null;
                    s.AtEnd = r.CompareEndpoints(TextPatternRangeEndpoint.End, document,
                                                 TextPatternRangeEndpoint.End) == 0;
                    var next = r.Clone();
                    next.MoveEndpointByUnit(TextPatternRangeEndpoint.End, TextUnit.Character, 1);
                    if (next.CompareEndpoints(TextPatternRangeEndpoint.End, document,
                                              TextPatternRangeEndpoint.End) > 0)
                        next.MoveEndpointByRange(TextPatternRangeEndpoint.End, document,
                                                 TextPatternRangeEndpoint.End);
                    if (!String.IsNullOrEmpty(next.GetText(2).Trim('\r', '\n', '\0')))
                        return null;
                    var left = r.Clone();
                    left.MoveEndpointByUnit(TextPatternRangeEndpoint.Start, TextUnit.Character, -256);
                    if (left.CompareEndpoints(TextPatternRangeEndpoint.Start, document,
                                              TextPatternRangeEndpoint.Start) < 0)
                        left.MoveEndpointByRange(TextPatternRangeEndpoint.Start, document,
                                                 TextPatternRangeEndpoint.Start);
                    s.Text = left.GetText(513);
                    if (s.Text != null)
                        s.Text = s.Text.Replace('\u00A0', ' ');
                    if (s.Text == null || s.Text.Length > 512)
                        return null;
                    var last = r.Clone();
                    last.MoveEndpointByUnit(TextPatternRangeEndpoint.Start, TextUnit.Character,
                                            -Math.Max(1, mark));
                    var rects = last.GetBoundingRectangles();
                    if (rects.Length > 0)
                        s.Word = rects[rects.Length - 1];
                }
                if (s.Text.Length == 0 || !s.Current())
                    return null;
                return s;
            }
            catch (Exception)
            {
                return null;
            } // stale focus, unsupported provider, or timed-out application
        }

        // Standard Win32 Edit: read the current line only and require a collapsed
        // selection at its end. Never request the whole document or use clipboard.
        bool ReadEdit(int mark)
        {
            int range = Msg(Focus, 0xB0, 0, IntPtr.Zero);

            if (range == -1 || (range & 65535) != (int)((uint)range >> 16))
                return false;
            int caret = range & 65535, line = Msg(Focus, 0xC9, caret, IntPtr.Zero);
            int start = Msg(Focus, 0xBB, line, IntPtr.Zero), n = caret - start;

            if (start < 0 || n <= 0 || n > 512 || Msg(Focus, 0xC1, caret, IntPtr.Zero) != n)
                return false;
            IntPtr buf = Marshal.AllocHGlobal(1026);
            try
            {
                Marshal.WriteInt16(buf, 512);
                if (Msg(Focus, 0xC4, line, buf) != n)
                    return false;
                Text = Marshal.PtrToStringUni(buf, n);
            }
            finally
            {
                Marshal.FreeHGlobal(buf);
            }
            AtEnd = true;
            int pos = Msg(Focus, 0xD6, Math.Max(start, caret - Math.Max(1, mark)), IntPtr.Zero);
            var pt = new PointI { x = (short)(pos & 65535), y = (short)(pos >> 16) };
            if (pos != -1 && ClientToScreen(Focus, ref pt))
            {
                int pid;
                var gui = new Gui { size = Marshal.SizeOf(typeof(Gui)) };
                if (GetGUIThreadInfo(GetWindowThreadProcessId(Window, out pid), ref gui) &&
                    gui.caret == Focus)
                {
                    var end = new PointI { x = gui.left, y = gui.bottom };
                    if (ClientToScreen(Focus, ref end) && end.x > pt.x && end.y > pt.y)
                        Word = new Rect(pt.x, pt.y, end.x - pt.x, end.y - pt.y);
                }
            }
            return range == Msg(Focus, 0xB0, 0, IntPtr.Zero);
        }
    }

    static class Keys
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
        [DllImport("user32.dll", SetLastError = true)]
        static extern uint SendInput(uint count, Input[] input, int size);
        [DllImport("user32.dll")]
        static extern short GetAsyncKeyState(int key);
        public static bool Down(int key) { return GetAsyncKeyState(key) < 0; }
        public static bool Modifier() { return Down(17) || Down(18) || Down(91) || Down(92); }
        public static bool Replace(Field s, string from, string to)
        {
            if (!s.Text.EndsWith(from, StringComparison.Ordinal) || from.Length > 26 || to.Length > 26)
                return false;
            int common = 0;
            while (common < Math.Min(from.Length, to.Length) && from[common] == to[common])
                common++;
            int back = from.Length - common;
            var inputs = new Input[2 * (back + to.Length - common)];
            for (int i = 0; i < inputs.Length; i++)
            {
                int k = i / 2;
                inputs[i] = new Input { type = 1, tag = (IntPtr)0x51394B42, vk = (ushort)(k < back ? 8 : 0),
                                        scan = (ushort)(k < back ? 0 : to[common + k - back]),
                                        flags = (k < back ? 0 : 4) + (i % 2) * 2 };
            }
            return inputs.Length > 0 && !Modifier() && !Down(16) && s.Current() &&
                   SendInput((uint)inputs.Length, inputs, 40) == inputs.Length;
        }
    }
}
