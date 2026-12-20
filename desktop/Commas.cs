// Q9 component licenses and GPLv3 additional permission: see LICENSE and licenses/Q9-component-terms.txt.
using System;
using System.Text.RegularExpressions;

namespace Q9
{
    // Only propose edits at a verified caret. Never search an entire document.
    static class Commas
    {
        const RegexOptions Options = RegexOptions.CultureInvariant;
        const string Head = @"(?:^|[\s«(—])(?<prev>[А-ЯЁа-яё]{1,32})";
        const string End = @"(?: [А-ЯЁа-яё]{1,15})?[ .!?;:…]?\z";
        static readonly Regex Spacing = new Regex(Head +
            @"(?<suffix> {0,3}, {0,3}(?<next>[А-ЯЁа-яё]{1,20})" + End + @")", Options);
        static readonly Regex Trailing = new Regex(Head + @"(?<suffix> {1,3}, {0,3})\z", Options);
        static readonly Regex Contrast = new Regex(Head +
            @"(?<suffix> (?<join>а|но) (?<next>[А-ЯЁа-яё]{0,18})" + End + @")", Options);
        static readonly Regex Parenthetic = new Regex(Head +
            @"(?<suffix>,? (?<join>но|а),? (?<phrase>к сожалению|к счастью|без сомнения),? )\z", Options);
        static readonly Regex Labels = new Regex(
            @"^(?:букв[аыуеой]{1,2}|литер[аыуеой]{1,2}|класс[аеуы]?|групп[аыуеой]{1,2}|пункт[аеуы]?|тип[аеуы]?|вариант[аеуы]?|категори[яию]|граф[аеыу]|сектор[аеуы]?|план[аеуы]?|витамин[аеуы]?|сторон[аыеу]|маршрут[аеуы]?|звук[аеуы]?|символ[аеуы]?|оценк[аиуе]|ответ[аеуы]?|союз[аеуы]?|частиц[аыеу]|слов[оаеу]|предлог[аеуы]?|междометие|латинск[аяуюое]+|русск[аяуюое]+|точк[аиуе]|раздел[аеуы]?|номер[аеуы]?|без|от|до|про|на|под|из|за)$", Options);

        static double Score(string word, string join)
        {
            var w = CommaWeights.W;
            bool special = word == "ну" || word == "так" || word == "от" || word == "буква" ||
                           word == "буквы" || word == "класс" || word == "пункт" || word == "без";
            return w[0] + w[1] + (Char.IsUpper(join[0]) ? w[2] : 0) +
                   (join == "но" ? w[3] : 0) + (special ? w[4] : 0) +
                   (word.Length >= 3 ? w[5] : 0) + (word.Length >= 5 ? w[6] : 0);
        }

        public static Answer Suggest(string text, Options o)
        {
            if (text.Length < 4 || text.Length > 512) return null;
            var m = Trailing.Match(text);
            string to;
            if (m.Success)
                to = text.EndsWith(" ", StringComparison.Ordinal) ? ", " : ",";
            else if ((m = Spacing.Match(text)).Success)
            {
                var next = m.Groups["next"];
                to = ", " + text.Substring(next.Index);
            }
            else
            {
                bool phrase = (m = Parenthetic.Match(text)).Success;
                if (!phrase && !(m = Contrast.Match(text)).Success) return null;
                string prev = m.Groups["prev"].Value.ToLowerInvariant();
                string join = m.Groups["join"].Value;
                if (Score(prev, join) <= 2 || (prev.Length == 1 && prev != "я") ||
                    (join == "а" && (Labels.IsMatch(prev) || prev == "ну" || prev == "так")) ||
                    (join == "но" && (prev == "никаких" || prev == "без" || prev == "одно" ||
                        prev == "одним" || prev == "своё" || prev == "свое" || prev == "есть" ||
                        prev == "союз" || prev == "слово")) ||
                    prev == "но" || prev == "или" || prev == "что")
                    return null;
                // With an introductory phrase the second pair of commas depends on
                // its meaning. Show this option for Tab confirmation only.
                to = phrase ? ", " + join + ", " + m.Groups["phrase"].Value + ", "
                            : "," + m.Groups["suffix"].Value;
                if (phrase) return Make(m, to, o, false);
            }
            return Make(m, to, o, true);
        }

        static Answer Make(Match m, string to, Options o, bool automatic)
        {
            string from = m.Groups["suffix"].Value;
            if (to == from || from.Length > 26 || to.Length > 26 ||
                o.Has(o.Words, m.Groups["prev"].Value) || o.Has(o.Words, m.Groups["join"].Value) ||
                o.Has(o.Words, m.Groups["next"].Value)) return null;
            return new Answer { From = from, To = to, Correction = true, Automatic = automatic && o.Auto };
        }
    }
}
