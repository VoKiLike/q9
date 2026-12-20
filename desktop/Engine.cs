// Q9 component licenses and GPLv3 additional permission: see LICENSE and licenses/Q9-component-terms.txt.
using System;
using System.IO;
using System.Text;
using System.Linq;
using System.Runtime.InteropServices;
using System.Text.RegularExpressions;
using System.Web.Script.Serialization;
using Microsoft.Win32;

namespace Q9
{
    public sealed class Options
    {
        public bool Active = true, Fix = true, Complete = true, Auto = true, Guard = true, Threats = false,
                    Underline = true, Commas = true;
        public int Delay = 160, Threshold = 9700;
        public string Theme = "system", Typeface = "geo", Words = "",
                      Exclude = "KeePass.exe\nKeePassXC.exe\n1Password.exe\nBitwarden.exe";
        public static string Folder = Path.Combine(
            Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData), "QBiX", "Q9");
        static string FileName
        {
            get {
                return Path.Combine(Folder, "settings.json");
            }
        }
        public static Options Load()
        {
            if (!File.Exists(FileName))
                return new Options();
            var o = new JavaScriptSerializer().Deserialize<Options>(File.ReadAllText(FileName));
            if (o == null)
                throw new InvalidDataException();
            o.Delay = Math.Min(500, Math.Max(60, o.Delay));
            if (o.Threshold == 9900) o.Threshold = 9993; // migrate the previous cautious preset
            o.Threshold = Math.Min(9999, Math.Max(9000, o.Threshold));
            if (o.Typeface != "rus" && o.Typeface != "pixel")
                o.Typeface = "geo";
            if (o.Theme != "dark" && o.Theme != "light")
                o.Theme = "system";
            o.Words = o.Words ?? "";
            o.Exclude = o.Exclude ?? "";
            return o;
        }
        public void Save()
        {
            Directory.CreateDirectory(Folder);
            var temp = FileName + ".tmp";
            File.WriteAllText(temp, new JavaScriptSerializer().Serialize(this));
            if (File.Exists(FileName))
                File.Replace(temp, FileName, null);
            else
                File.Move(temp, FileName);
        }
        const string Run = @"Software\Microsoft\Windows\CurrentVersion\Run";
        public static bool Startup
        {
            get {
                using (var key = Registry.CurrentUser.OpenSubKey(Run)) return key != null
                    && key.GetValue("QBiX Q9") != null;
            }
            set {
                using (var key = Registry.CurrentUser.CreateSubKey(Run))
                {
                    if (value)
                        key.SetValue("QBiX Q9",
                                     "\"" + System.Reflection.Assembly.GetExecutingAssembly().Location +
                                         "\" --tray");
                    else
                        key.DeleteValue("QBiX Q9", false);
                }
            }
        }
        public bool Has(string list, string word)
        {
            return list.Split(new[] { '\n', '\r', ',', ';' }, StringSplitOptions.RemoveEmptyEntries)
                .Any(w => String.Equals(w.Trim(), word, StringComparison.OrdinalIgnoreCase));
        }
    }

    sealed class Answer
    {
        public string From, To;
        public bool Automatic, Correction;
        public int Danger;
    }

    static class Engine
    {
        [DllImport("q9_native.dll", CallingConvention = CallingConvention.Cdecl, CharSet = CharSet.Unicode,
                   ExactSpelling = true)]
        static extern int q9_init(string dir, int n);
        [DllImport("q9_native.dll", CallingConvention = CallingConvention.Cdecl, CharSet = CharSet.Unicode,
                   ExactSpelling = true)]
        static extern int q9_predict(string text, int n, int word, int flags, StringBuilder output, int cap);
        [DllImport("q9_native.dll", CallingConvention = CallingConvention.Cdecl, CharSet = CharSet.Unicode,
                   ExactSpelling = true)]
        static extern int q9_guard(string text, int n);
        public static int Count;
        public static void Load()
        {
            string data = Path.Combine(AppDomain.CurrentDomain.BaseDirectory, "data");
            Count = q9_init(data, data.Length);
            if (Count <= 0)
                throw new InvalidDataException("Проверьте файлы words.bin и model.bin в папке data.");
        }
        public static string Warning(int reason)
        {
            return new[] { "", "Возможный код", "Возможный пароль", "Похоже на номер карты",
                           "Возможная угроза" }[reason];
        }
        static readonly Regex Tail =
            new Regex(@"([а-яёА-ЯЁ]{3,25})([ \u00a0.,!?;:…]?)\z", RegexOptions.CultureInvariant);
        public static int Risk(string text, Options o)
        {
            int danger = q9_guard(text, text.Length);
            return danger == 4 && !o.Threats ? 0 : danger;
        }
        public static Answer Analyze(string text, Options o, bool boundaryKey)
        {
            var r = new Answer();
            if (!o.Active)
                return r;
            if (o.Guard)
            {
                r.Danger = Risk(text, o);
                if (r.Danger != 0)
                    return r;
            }
            var comma = o.Fix && o.Commas ? Commas.Suggest(text, o) : null;
            if (comma != null)
            {
                // A fast burst can finish both a misplaced comma and a misspelled
                // word before the worker runs. Make one reversible edit.
                if (comma.Automatic && boundaryKey)
                {
                    var fix = Word(text, o, true);
                    if (fix.Automatic && comma.To.EndsWith(fix.From, StringComparison.Ordinal))
                    {
                        string combined = comma.To.Substring(0, comma.To.Length - fix.From.Length) + fix.To;
                        if (combined.Length <= 26) comma.To = combined;
                    }
                }
                return comma;
            }
            return Word(text, o, boundaryKey);
        }
        static Answer Word(string text, Options o, bool boundaryKey)
        {
            var r = new Answer();
            var m = Tail.Match(text);
            if (!m.Success)
                return r;
            string word = m.Groups[1].Value, sep = m.Groups[2].Value;
            if (o.Has(o.Words, word))
                return r;
            bool boundary = sep.Length != 0;
            if (boundary && !boundaryKey)
                return r;
            int flags = (o.Fix ? 1 : 0) | (o.Complete && !boundary ? 2 : 0) | (boundary ? 4 : 0);
            if ((flags & 3) == 0)
                return r;
            string ctx = text.Substring(0, text.Length - sep.Length);
            var to = new StringBuilder(64);
            int score = q9_predict(ctx, ctx.Length, word.Length, flags, to, to.Capacity);
            if (score == 0 || (boundary && score < 0))
                return r;
            r.From = word + sep;
            r.To = to.ToString() + sep;
            r.Correction = score > 0;
            r.Automatic = boundary && o.Auto && score >= o.Threshold;
            return r;
        }
    }
}
