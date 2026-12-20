// Q9 component licenses and GPLv3 additional permission: see LICENSE and licenses/Q9-component-terms.txt.
#if TEST_INPUT
using System;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Media;

namespace Q9
{
    sealed partial class Shell
    {
        static void CheckText(DependencyObject node)
        {
            var element = node as UIElement;
            if (element != null && element.Visibility != Visibility.Visible)
                return;
            var text = node as TextBlock;
            if (text != null && text.Text.Length > 0 && text.TextWrapping == TextWrapping.NoWrap)
            {
                var face = new Typeface(text.FontFamily, text.FontStyle, text.FontWeight, text.FontStretch);
                var sample = new FormattedText(text.Text, System.Globalization.CultureInfo.CurrentCulture,
                                               text.FlowDirection, face, text.FontSize, Brushes.Black,
                                               VisualTreeHelper.GetDpi(text).PixelsPerDip);
                if (sample.Width > text.ActualWidth + 1 || sample.Height > text.ActualHeight + 1)
                    throw new Exception("Text clipped: " + text.Text + " " + sample.Width + "x" + sample.Height +
                                        " in " + text.ActualWidth + "x" + text.ActualHeight);
            }
            for (int i = 0; i < VisualTreeHelper.GetChildrenCount(node); ++i)
                CheckText(VisualTreeHelper.GetChild(node, i));
        }
        void CheckLayout(Grid root, int width, int height)
        {
            root.Width = width;
            root.Height = height;
            root.Measure(new Size(width, height));
            root.Arrange(new Rect(0, 0, width, height));
            root.UpdateLayout();
            CheckText(root);
            if (width == 900 && Item<ScrollViewer>("Scroll").ScrollableHeight > 0)
                throw new Exception("Unexpected overflow: " + Text("TitleText").Text + " " + o.Typeface);
            if (Text("TitleText").ActualWidth + B("Run").ActualWidth + 10 > ((Grid)B("Run").Parent).ActualWidth)
                throw new Exception("Page title overlaps pause button");
            foreach (Button button in Item<StackPanel>("Menu").Children)
            {
                var panel = (StackPanel)button.Content;
                foreach (FrameworkElement part in panel.Children)
                {
                    double center = part.TranslatePoint(new Point(0, part.ActualHeight / 2), button).Y;
                    if (Math.Abs(center - button.ActualHeight / 2) > 1)
                        throw new Exception("Menu alignment: " + o.Typeface);
                }
            }
        }
    }
}
#endif
