// Q9 component licenses and GPLv3 additional permission: see LICENSE and licenses/Q9-component-terms.txt.
using System;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Media;
using System.Windows.Media.Animation;
using System.Windows.Shapes;

namespace Q9
{
    // One geometry drives both the face and its outline. Only the tint layer
    // uses opacity, so the foreground never fades on a selected control.
    sealed class Cut : Animatable
    {
        static readonly DependencyProperty Progress = DependencyProperty.Register(
            "Progress", typeof(double), typeof(Cut), new PropertyMetadata(0d, (d, e) => ((Cut)d).Draw()));
        protected override Freezable CreateInstanceCore() { return new Cut(); }
        Button button;
        Grid face;
        Border tint;
        Path outline;
        readonly ScaleTransform scale = new ScaleTransform();
        public static Cut Attach(Button owner)
        {
            var cut = new Cut { button = owner };
            owner.ApplyTemplate();
            cut.face = (Grid)owner.Template.FindName("Face", owner);
            cut.tint = (Border)owner.Template.FindName("Tint", owner);
            cut.outline = (Path)owner.Template.FindName("Outline", owner);
            cut.face.RenderTransform = cut.scale;
            owner.SizeChanged += delegate
            {
                cut.Draw();
            };
            owner.MouseEnter += delegate
            {
                cut.Update();
            };
            owner.MouseLeave += delegate
            {
                cut.Update();
            };
            owner.IsKeyboardFocusedChanged += delegate
            {
                cut.Update();
            };
            owner.IsEnabledChanged += delegate
            {
                cut.Update();
            };
            owner.PreviewMouseDown += delegate
            {
                cut.Press(true);
            };
            owner.LostMouseCapture += delegate
            {
                cut.Press(false);
            };
            owner.PreviewMouseUp += delegate
            {
                cut.Press(false);
            };
            owner.PreviewKeyDown += (s, e) =>
            {
                if (e.Key == System.Windows.Input.Key.Space)
                    cut.Press(true);
            };
            owner.PreviewKeyUp += delegate
            {
                cut.Press(false);
            };
            owner.LostKeyboardFocus += delegate
            {
                cut.Press(false);
            };
            cut.Draw();
            return cut;
        }
        static void Move(Animatable target, DependencyProperty prop, double value, int ms)
        {
            double from = (double)target.GetValue(prop);
            target.BeginAnimation(prop, null);
            target.SetValue(prop, value);
            if (!SystemParameters.ClientAreaAnimation || value == from)
                return;
            var time = TimeSpan.FromMilliseconds(ms);
            var anim =
                new DoubleAnimationUsingKeyFrames { Duration = time, FillBehavior = FillBehavior.Stop };
            anim.KeyFrames.Add(new LinearDoubleKeyFrame(from, KeyTime.FromTimeSpan(TimeSpan.Zero)));
            anim.KeyFrames.Add(
                new SplineDoubleKeyFrame(value, KeyTime.FromTimeSpan(time), new KeySpline(.22, .61, .36, 1)));
            target.BeginAnimation(prop, anim);
        }
        void Update()
        {
            Move(this, Progress, button.IsEnabled && (button.IsMouseOver || button.IsKeyboardFocused) ? 1 : 0,
                 260);
            Draw();
        }
        void Press(bool pressed)
        {
            Move(scale, ScaleTransform.ScaleXProperty, pressed ? .97 : 1, 140);
            Move(scale, ScaleTransform.ScaleYProperty, pressed ? .97 : 1, 140);
        }
#if TEST_INPUT
        public void Hover(bool on) { SetValue(Progress, on ? 1d : 0d); }
#endif
        void Draw()
        {
            double w = button.ActualWidth, h = button.ActualHeight;
            if (w < 1 || h < 1)
                return;
            double p = (double)GetValue(Progress);
            double size = Math.Min(12, Math.Min(w, h) / 2);
            double a = size * (1 - p), b = size * p;
            var polygon = new StreamGeometry();
            using (var ctx = polygon.Open())
            {
                ctx.BeginFigure(new Point(0, 0), true, true);
                ctx.LineTo(new Point(w - a, 0), true, false);
                ctx.LineTo(new Point(w, a), true, false);
                ctx.LineTo(new Point(w, h), true, false);
                ctx.LineTo(new Point(b, h), true, false);
                ctx.LineTo(new Point(0, h - b), true, false);
            }
            polygon.Freeze();
            face.Clip = polygon;
            outline.Data = polygon;
            outline.Opacity = button.IsKeyboardFocused ? 1 : p * .42;
            tint.Opacity = p * .12;
        }
    }
}
