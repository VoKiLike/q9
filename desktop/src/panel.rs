#![windows_subsystem = "windows"]
mod editor;
use gpui::{prelude::*, *};
use q9_desktop::*;
use std::time::Duration;
use windows::Win32::{Foundation::*, UI::WindowsAndMessaging::*};
const Q: &str = include_str!("../../assets/Q9.path");
const NINE: &str = "M0 0 H26 Q39 0 39 13 V29 Q39 41 27 41 H3 V34 H26 Q32 34 32 28 V25 H11 Q0 25 0 14 Z M7 7 V13 Q7 18 12 18 H32 V13 Q32 7 26 7 Z";
const ICONS: [&str; 5] = [
    "M2 5 H22 V19 H2 Z M6 10 H7 M11 10 H12 M16 10 H17 M7 14 H17",
    "M3 4 Q8 2 12 5 Q16 2 21 4 V20 Q16 18 12 21 Q8 18 3 20 Z M12 5 V21",
    "M12 2 L21 6 V11 Q21 18 12 22 Q3 18 3 11 V6 Z M8 12 L11 15 16 9",
    "M3 7 H6 M11 7 H21 M3 17 H13 M18 17 H21 M6 7 A2.5 2.5 0 1 1 11 7 A2.5 2.5 0 1 1 6 7 M13 17 A2.5 2.5 0 1 1 18 17 A2.5 2.5 0 1 1 13 17",
    "M3 8 H21 L16 3 M21 16 H3 L8 21",
];
fn art(path: &str, view: &str, size: f32, solid: bool) -> Svg {
    let style = if solid {
        r#"fill="black" fill-rule="evenodd""#
    } else {
        r#"fill="none" stroke="black" stroke-width="1.8" stroke-linejoin="round" stroke-linecap="round""#
    };
    svg().data(format!(r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {view}"><path {style} d="{path}"/></svg>"#).as_bytes()).size(px(size)).flex_none()
}
struct Motion {
    at: std::time::Instant,
    origin: f32,
    destination: f32,
}
impl Motion {
    fn progress(&self) -> f32 {
        let t = (self.at.elapsed().as_secs_f32() / 0.26).min(1.0);
        self.origin + (self.destination - self.origin) * (1.0 - (1.0 - t).powi(3))
    }
}
fn row() -> Div {
    div().flex().items_center()
}
fn col() -> Div {
    div().flex().flex_col()
}
#[derive(Copy, Clone)]
struct Palette {
    paper: u32,
    surface: u32,
    line: u32,
    ink: u32,
    muted: u32,
    over: u32,
}
fn palette(dark: bool) -> Palette {
    if dark {
        Palette {
            paper: 0x111111,
            surface: 0x191919,
            line: 0x343434,
            ink: 0xf4f4f4,
            muted: 0xb8b8b8,
            over: 0x252525,
        }
    } else {
        Palette {
            paper: 0xf6f6f6,
            surface: 0xececec,
            line: 0xd1d1d1,
            ink: 0x161616,
            muted: 0x505050,
            over: 0xe2e2e2,
        }
    }
}
struct Panel {
    o: Options,
    page: usize,
    p: Palette,
    start: bool,
    status: usize,
    warning: bool,
    motion: std::collections::HashMap<&'static str, Motion>,
}
#[derive(Clone, Copy)]
enum CommandId {
    Page(usize),
    Pause,
    Hide,
    Exit,
    Fix,
    Auto,
    Commas,
    Complete,
    Underline,
    Guard,
    Threats,
    Startup,
    Theme(&'static str),
    Typeface(&'static str),
    Delay(u64),
    Threshold(i32),
    Update,
    Automatic,
    OnExit,
    Layout(u8),
    Switch,
    DoubleShift,
    Sound,
    Preview,
}
impl Panel {
    fn click(&mut self, a: CommandId, window: &mut Window, cx: &mut Context<Self>) {
        use CommandId::*;
        match a {
            Page(idx) => {
                if idx != self.page {
                    editor::clear();
                    self.motion.clear();
                    self.page = idx;
                }
            }
            Hide => {
                window.remove_window();
                return;
            }
            Exit => {
                post(QUIT);
                window.remove_window();
                return;
            }
            Preview => chime(),
            Startup => {
                self.warning = set_startup(!self.start).is_err();
                self.start = startup()
            }
            Update => {
                if self.status == 3 {
                    post(INSTALL)
                } else if self.status != 1 && self.status != 5 {
                    post(CHECK);
                    self.status = 1
                }
            }
            _ => {
                match Options::change(|o| match a {
                    Pause => o.active = !o.active,
                    Fix => o.fix = !o.fix,
                    Auto => o.auto = !o.auto,
                    Commas => o.commas = !o.commas,
                    Complete => o.complete = !o.complete,
                    Underline => o.underline = !o.underline,
                    Guard => o.guard = !o.guard,
                    Threats => o.threats = !o.threats,
                    Theme(t) => o.theme = t.into(),
                    Typeface(t) => o.typeface = t.into(),
                    Delay(n) => o.delay = n,
                    Threshold(n) => o.threshold = n,
                    Automatic => {
                        o.auto_update = !o.auto_update;
                        if !o.auto_update {
                            o.install_on_exit = false
                        }
                    }
                    Layout(n) => o.layout_mode = n,
                    Switch => o.layout_switch = !o.layout_switch,
                    DoubleShift => o.double_shift = !o.double_shift,
                    Sound => o.layout_sound = !o.layout_sound,
                    OnExit => o.install_on_exit = !o.install_on_exit,
                    _ => {}
                }) {
                    Ok(o) => {
                        self.o = o;
                        self.p = palette(self.o.dark());
                        self.warning = false;
                        if matches!(a, Automatic) && self.o.auto_update {
                            post(CHECK)
                        }
                    }
                    Err(_) => self.warning = true,
                }
            }
        }
        cx.notify()
    }
    fn label(&self, s: impl Into<SharedString>, n: f32) -> Div {
        div()
            .text_size(px(self.o.size(n)))
            .line_height(px((n * 1.35).ceil()))
            .child(s.into())
    }
    fn muted(&self, s: &'static str) -> Div {
        self.label(s, 13.).text_color(rgb(self.p.muted))
    }
    fn title(&self, s: &'static str) -> Div {
        self.label(s, 12.)
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(rgb(self.p.muted))
            .mt(px(15.))
            .mb(px(8.))
    }
    fn button(
        &self,
        text: &'static str,
        a: CommandId,
        selected: bool,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let p = self.p;
        let t = self.motion.get(text).map_or(0., Motion::progress);
        row()
            .id(text)
            .relative()
            .cursor_pointer()
            .flex_none()
            .h(px(44.))
            .justify_center()
            .text_color(rgb(if selected { p.paper } else { p.ink }))
            .bg(rgb(if selected { p.ink } else { p.surface }))
            .hover(move |e| {
                e.bg(rgb(if selected {
                    if p.paper == 0x111111 {
                        0xd7d7d7
                    } else {
                        0x353535
                    }
                } else {
                    p.over
                }))
                .text_color(rgb(if selected { p.paper } else { p.ink }))
            })
            .active(|e| e.opacity(0.78))
            .when(t < 0.99, |r| {
                r.child(
                    art("M0 0H12V12Z", "12 12", 12. * (1. - t), true)
                        .absolute()
                        .top_0()
                        .right_0()
                        .text_color(rgb(p.paper)),
                )
            })
            .when(t > 0.01, |r| {
                r.child(
                    art("M0 0V12H12Z", "12 12", 12. * t, true)
                        .absolute()
                        .bottom_0()
                        .left_0()
                        .text_color(rgb(p.paper)),
                )
            })
            .on_hover(cx.listener(move |v, on: &bool, _, cx| {
                let origin = v.motion.get(text).map_or(0., Motion::progress);
                v.motion.insert(
                    text,
                    Motion {
                        at: std::time::Instant::now(),
                        origin,
                        destination: if *on { 1. } else { 0. },
                    },
                );
                cx.notify()
            }))
            .on_click(cx.listener(move |v, _, w, c| v.click(a, w, c)))
    }
    fn group(&self, choices: [(&'static str, CommandId, bool); 3], cx: &mut Context<Self>) -> Div {
        row()
            .gap(px(5.))
            .w_full()
            .flex_none()
            .children(choices.map(|(s, a, on)| {
                let label = if let CommandId::Typeface(face) = a {
                    let mut o = self.o.clone();
                    o.typeface = face.into();
                    self.label(s, 13.)
                        .font_family(o.font())
                        .text_size(px(o.size(13.)))
                        .font_weight(FontWeight::SEMIBOLD)
                } else {
                    self.label(s, 13.)
                };
                self.button(s, a, on, cx).flex_1().min_w_0().child(label)
            }))
    }
    fn toggle(
        &self,
        text: &'static str,
        help: &'static str,
        a: CommandId,
        on: bool,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let p = self.p;
        let enabled = match a {
            CommandId::Auto | CommandId::Underline | CommandId::Commas => self.o.fix,
            CommandId::DoubleShift | CommandId::Switch | CommandId::Sound => self.o.layout_mode > 0,
            CommandId::Threats => self.o.guard,
            _ => true,
        };
        row()
            .id(text)
            .flex_none()
            .min_h(px(66.))
            .py(px(9.))
            .gap(px(14.))
            .border_b_1()
            .border_color(rgb(p.line))
            .when(enabled, |r| {
                r.cursor_pointer()
                    .hover(|s| s.bg(rgb(p.surface)))
                    .on_click(cx.listener(move |v, _, w, c| v.click(a, w, c)))
            })
            .when(!enabled, |r| r.opacity(0.48))
            .child(
                col()
                    .flex_1()
                    .min_w_0()
                    .gap(px(2.))
                    .child(self.label(text, 14.).font_weight(FontWeight::SEMIBOLD))
                    .child(self.muted(help)),
            )
            .child(
                row()
                    .w(px(42.))
                    .h(px(24.))
                    .rounded_full()
                    .px(px(3.))
                    .bg(rgb(if on { p.ink } else { p.line }))
                    .when(on, |r| r.justify_end())
                    .child(div().size(px(18.)).rounded_full().bg(rgb(p.paper))),
            )
    }
    fn input(&self, cx: &mut Context<Self>) -> Div {
        let p = self.p;
        let o = &self.o;
        col()
            .flex_none()
            .child(
                col()
                    .relative()
                    .flex_none()
                    .bg(rgb(p.surface))
                    .px(px(20.))
                    .py(px(16.))
                    .child(
                        row()
                            .justify_between()
                            .child(
                                self.label("ПРОБНЫЙ ВВОД", 12.)
                                    .text_color(rgb(p.muted))
                                    .font_weight(FontWeight::SEMIBOLD),
                            )
                            .child(
                                art(
                                    "M0 10L10 0H16L6 10ZM10 10L20 0H26L16 10Z",
                                    "26 10",
                                    26.,
                                    true,
                                )
                                .h(px(11.))
                                .text_color(rgb(p.muted))
                                .opacity(0.7),
                            ),
                    )
                    .child(
                        div()
                            .mt(px(14.))
                            .border_b_1()
                            .border_color(rgb(p.line))
                            .pb(px(3.))
                            .child(editor::area(0, o, px_height(o))),
                    )
                    .child(
                        self.muted(if o.active {
                            "Tab принимает подсказку. Backspace отменяет замену."
                        } else {
                            "Помощник на паузе."
                        })
                        .mt(px(7.)),
                    )
                    .child(
                        art("M16 0V16H0Z", "16 16", 16., true)
                            .absolute()
                            .right_0()
                            .bottom_0()
                            .text_color(rgb(p.paper)),
                    ),
            )
            .child(self.title("ПРИ НАБОРЕ"))
            .child(self.toggle(
                "Исправление опечаток",
                "Показывать варианты для русских слов.",
                CommandId::Fix,
                o.fix,
                cx,
            ))
            .child(self.toggle(
                "Автозамена",
                "Исправлять после пробела или знака препинания.",
                CommandId::Auto,
                o.auto,
                cx,
            ))
            .child(self.toggle(
                "Запятые",
                "Пробелы у запятой и запятые перед «а» и «но».",
                CommandId::Commas,
                o.commas,
                cx,
            ))
            .child(self.toggle(
                "Дополнение слов",
                "Предлагать окончание по первым буквам. Принять по Tab.",
                CommandId::Complete,
                o.complete,
                cx,
            ))
            .child(self.toggle(
                "Подчёркивание",
                "Выделять опечатку, если поле сообщает её положение.",
                CommandId::Underline,
                o.underline,
                cx,
            ))
    }
    fn lists(&self, cx: &mut Context<Self>) -> Div {
        let dict = self.page == 1;
        let o = &self.o;
        col().flex_none()
.when(dict,|e|e.child(self.muted("Добавьте имена, термины и сокращения, которые Q9 должен пропускать. Каждое слово с новой строки, регистр не важен.")).child(self.title("МОИ СЛОВА")))
.when(!dict,|e|e.child(self.toggle("Проверка перед отправкой","Попросить повторный Enter при признаках пароля, кода или номера карты.",CommandId::Guard,o.guard,cx))
.child(self.toggle("Предупреждать об угрозах","Дополнительно проверять фразы по списку выражений.",CommandId::Threats,o.threats,cx)).child(self.title("ИСКЛЮЧЁННЫЕ ПРИЛОЖЕНИЯ")).child(self.muted("Укажите имена процессов, по одному на строку. Например, Code.exe.")))
.child(div().bg(rgb(self.p.surface)).my(px(14.)).p(px(16.)).child(editor::area(self.page,o,if dict{264.}else{156.})))
.child(self.muted(if dict{"Список хранится только на этом компьютере. Изменения сохраняются автоматически."}else{"Q9 пропускает поля с признаком пароля. Проверка Enter работает по последнему доступному фрагменту и может пропустить секрет. Кнопку отправки она не блокирует."}))
.when(dict,|e|e.child(self.muted("Словарь Q9   ·   3 395 247 словоформ").mt(px(20.))))
    }
    fn layout_settings(&self, cx: &mut Context<Self>) -> Div {
        use CommandId::*;
        let o = &self.o;
        col()
            .flex_none()
            .child(self.title("АНГЛИЙСКАЯ  /  РУССКАЯ").mb(px(12.)))
            .child(self.group(
                [
                    ("Выкл.", Layout(0), o.layout_mode == 0),
                    ("Подсказки", Layout(1), o.layout_mode == 1),
                    ("Авто", Layout(2), o.layout_mode == 2),
                ],
                cx,
            ))
            .child(
                self.muted("Lf xnj ns?  →  Да что ты?      ·      руддщ  →  hello")
                    .mt(px(18.))
                    .mb(px(6.)),
            )
            .child(
                self.muted(match o.layout_mode {
                    2 => "Пробел запускает автозамену. Backspace отменяет её.",
                    1 => "Tab принимает подсказку. Backspace отменяет замену.",
                    _ => "Чтобы исправлять текст по пробелу, выберите «Авто».",
                })
                .mb(px(16.)),
            )
            .child(self.toggle(
                "Переключать язык ввода",
                "Менять раскладку окна после исправления.",
                Switch,
                o.layout_switch,
                cx,
            ))
            .child(self.toggle(
                "Двойной Shift",
                "Преобразовать последнее слово вручную.",
                DoubleShift,
                o.double_shift,
                cx,
            ))
            .child(self.toggle(
                "Звук исправления",
                "Короткий звон при замене раскладки.",
                Sound,
                o.layout_sound,
                cx,
            ))
            .child(
                self.button("Слушать", Preview, false, cx)
                    .mt(px(18.))
                    .child(self.label("Послушать звук", 13.)),
            )
    }
    fn settings(&self, cx: &mut Context<Self>) -> Div {
        use CommandId::*;
        let o = &self.o;
        let label = match self.status {
            1 => "Проверяем и скачиваем…",
            2 => "Обновлений нет  ·  Проверить снова",
            3 => "Установить обновление",
            4 => "Ошибка проверки  ·  Повторить",
            5 => "Ожидаем подтверждения…",
            _ => "Проверить обновления",
        };
        col()
            .flex_none()
            .child(self.muted("Внешний вид окна и подсказок").mb(px(10.)))
            .child(self.group(
                [
                    ("Как в Windows", Theme("system"), o.theme == "system"),
                    ("Светлая", Theme("light"), o.theme == "light"),
                    ("Тёмная", Theme("dark"), o.theme == "dark"),
                ],
                cx,
            ))
            .child(self.muted("Шрифт интерфейса").my(px(9.)))
            .child(self.group(
                [
                    ("Базированный", Typeface("geo"), o.typeface == "geo"),
                    ("Славянский", Typeface("rus"), o.typeface == "rus"),
                    ("Майнкрафт", Typeface("pixel"), o.typeface == "pixel"),
                ],
                cx,
            ))
            .child(
                self.toggle(
                    "Запускать вместе с Windows",
                    "Открывать Q9 в трее при входе в систему.",
                    Startup,
                    self.start,
                    cx,
                )
                .mt(px(6.)),
            )
            .child(self.title("ПАУЗА ПЕРЕД ПОДСКАЗКОЙ"))
            .child(self.group(
                [80, 160, 320].map(|n| {
                    (
                        match n {
                            80 => "80 мс",
                            160 => "160 мс",
                            _ => "320 мс",
                        },
                        Delay(n),
                        o.delay == n,
                    )
                }),
                cx,
            ))
            .child(self.title("ТОЧНОСТЬ АВТОЗАМЕНЫ"))
            .child(self.group(
                [
                    ("Больше правок", Threshold(9000), o.threshold == 9000),
                    ("Баланс", Threshold(9700), o.threshold == 9700),
                    ("Осторожно", Threshold(9993), o.threshold == 9993),
                ],
                cx,
            ))
            .child(self.title("ОБНОВЛЕНИЯ  /  GITHUB"))
            .child(
                self.button(label, Update, self.status == 3, cx)
                    .child(self.label(label, 13.)),
            )
            .child(self.toggle(
                "Автоматически скачивать обновления",
                "Проверять GitHub при запуске и раз в сутки.",
                Automatic,
                o.auto_update,
                cx,
            ))
            .when(o.auto_update && update::installed(), |el| {
                el.child(self.toggle(
                    "Устанавливать при выходе",
                    "При полном выходе из Q9. Скрытие в трей оставит текущую версию.",
                    OnExit,
                    o.install_on_exit,
                    cx,
                ))
            })
            .child(self.title("УПРАВЛЕНИЕ"))
            .children(
                [
                    ("Ctrl + Alt + Пробел", "Пауза или возобновление"),
                    ("Ctrl + Alt + Q", "Выход из Q9"),
                    ("Esc", "Скрыть подсказку"),
                ]
                .map(|(k, a)| {
                    row()
                        .h(px(23.))
                        .child(self.muted(k).w(px(212.)))
                        .child(self.muted(a))
                }),
            )
            .child(div().h(px(18.)))
    }
    fn frame(&self, cx: &mut Context<Self>) -> Div {
        let p = self.p;
        row()
            .h(px(40.))
            .flex_none()
            .bg(rgb(p.surface))
            .border_b_1()
            .border_color(rgb(p.line))
            .child(
                row()
                    .flex_1()
                    .h_full()
                    .pl(px(18.))
                    .window_control_area(WindowControlArea::Drag)
                    .child(art(Q, "65 61", 20., true).text_color(rgb(p.ink)))
                    .child(
                        self.label("QBiX Team", 12.)
                            .font_weight(FontWeight::BOLD)
                            .ml(px(10.)),
                    )
                    .child(div().mx(px(14.)).h(px(14.)).w(px(1.)).bg(rgb(p.line)))
                    .child(self.label("Помощник ввода", 12.).text_color(rgb(p.muted))),
            )
            .children(
                ["M3 12H21", "M4 4H20V20H4Z", "M3 3L21 21M21 3L3 21"]
                    .into_iter()
                    .enumerate()
                    .map(|(i, d)| {
                        row()
                            .id(("frame", i))
                            .w(px(46.))
                            .h_full()
                            .justify_center()
                            .hover(move |e| {
                                e.bg(rgb(if i == 2 { 0xb73535 } else { p.over }))
                                    .text_color(rgb(if i == 2 { 0xffffff } else { p.ink }))
                            })
                            .child(art(d, "24 24", 13., false).text_color(rgb(p.ink)))
                            .on_click(cx.listener(move |_, _, w, _| match i {
                                0 => w.minimize_window(),
                                1 => w.zoom_window(),
                                _ => w.remove_window(),
                            }))
                    }),
            )
    }
    fn sidebar(&self, cx: &mut Context<Self>) -> Div {
        let p = self.p;
        col()
            .w(px(206.))
            .flex_none()
            .h_full()
            .border_r_1()
            .border_color(rgb(p.line))
            .px(px(16.))
            .pt(px(28.))
            .pb(px(20.))
            .child(
                row()
                    .ml(px(12.))
                    .mb(px(38.))
                    .child(art(Q, "65 61", 43., true).text_color(rgb(p.ink)).h(px(41.)))
                    .child(
                        art(NINE, "39 41", 41., true)
                            .text_color(rgb(p.ink))
                            .w(px(39.))
                            .ml(px(4.)),
                    )
                    .child(
                        self.label(format!("v{VERSION}"), 11.)
                            .ml(px(10.))
                            .mt(px(23.))
                            .text_color(rgb(p.muted)),
                    ),
            )
            .children(
                [
                    (0, "Ввод"),
                    (4, "Раскладка"),
                    (1, "Словарь"),
                    (2, "Защита"),
                    (3, "Настройки"),
                ]
                .into_iter()
                .map(|(i, t)| {
                    self.button(t, CommandId::Page(i), false, cx)
                        .bg(rgb(if i == self.page { p.over } else { p.paper }))
                        .justify_start()
                        .pl(px(10.))
                        .gap(px(10.))
                        .mb(px(5.))
                        .child(art(ICONS[i], "24 24", 20., false).text_color(rgb(p.ink)))
                        .child(self.label(t, 14.))
                }),
            )
            .child(div().flex_1())
            .children(
                [
                    ("Скрыть в трей", CommandId::Hide),
                    ("Выйти из Q9", CommandId::Exit),
                ]
                .map(|(t, a)| {
                    self.button(t, a, false, cx)
                        .bg(rgb(p.paper))
                        .justify_start()
                        .pl(px(10.))
                        .child(
                            self.label(t, 13.)
                                .when(matches!(a, CommandId::Exit), |e| e.text_color(rgb(p.muted))),
                        )
                }),
            )
    }
}
fn px_height(o: &Options) -> f32 {
    if o.typeface == "rus" { 34. } else { 30. }
}
impl Render for Panel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self
            .motion
            .values()
            .any(|m| m.at.elapsed() < Duration::from_millis(260))
        {
            window.request_animation_frame()
        }
        let p = self.p;
        let active = self.o.active;
        let content = match self.page {
            0 => self.input(cx),
            3 => self.settings(cx),
            4 => self.layout_settings(cx),
            _ => self.lists(cx),
        };
        let name = [
            "Помощь при вводе",
            "Личный словарь",
            "Защита",
            "Настройки",
            "Раскладка",
        ][self.page];
        let pause = if active {
            "Пауза"
        } else {
            "Включить"
        };
        col()
            .size_full()
            .overflow_hidden()
            .bg(rgb(p.paper))
            .text_color(rgb(p.ink))
            .font_family(self.o.font())
            .child(self.frame(cx))
            .child(
                row().flex_1().min_h_0().child(self.sidebar(cx)).child(
                    col()
                        .flex_1()
                        .h_full()
                        .min_w_0()
                        .px(px(34.))
                        .pt(px(27.))
                        .child(
                            row()
                                .justify_between()
                                .flex_none()
                                .mb(px(23.))
                                .child(self.label(name, 26.).font_weight(FontWeight::BOLD))
                                .child(
                                    self.button(pause, CommandId::Pause, true, cx)
                                        .w(px(if active { 128. } else { 154. }))
                                        .gap(px(9.))
                                        .child(
                                            art(
                                                if active {
                                                    "M1 1H3V12H1ZM7 1H9V12H7Z"
                                                } else {
                                                    "M1 0L11 6L1 12Z"
                                                },
                                                "11 12",
                                                12.,
                                                true,
                                            )
                                            .text_color(rgb(p.paper)),
                                        )
                                        .child(
                                            self.label(pause, 14.)
                                                .font_weight(FontWeight::SEMIBOLD),
                                        ),
                                ),
                        )
                        .child(
                            col()
                                .id(("content", self.page))
                                .flex_1()
                                .min_h_0()
                                .pr(px(6.))
                                .overflow_y_scroll()
                                .child(content),
                        )
                        .child(
                            row()
                                .justify_between()
                                .flex_none()
                                .h(px(56.))
                                .text_color(rgb(p.muted))
                                .child(self.label(
                                    if self.warning {
                                        "Не удалось сохранить изменения"
                                    } else if !active {
                                        "На паузе"
                                    } else {
                                        "Q9 работает   ·   Локально"
                                    },
                                    11.,
                                ))
                                .child(self.label(
                                    if self.status == 3 {
                                        "Обновление готово  ·  Настройки"
                                    } else {
                                        "Штрих-1   /   QBiX Team"
                                    },
                                    11.,
                                )),
                        ),
                ),
            )
    }
}
fn main() {
    if host().is_none() && !cfg!(feature = "test-input") {
        let _ = std::process::Command::new(root().join("Q9.exe")).spawn();
        return;
    }
    gpui_platform::application().run(|cx| {
        let fonts = [
            "Unbounded-400.ttf",
            "unbounded.ttf",
            "q9slavonic.ttf",
            "pressstart2p.ttf",
        ]
        .into_iter()
        .filter_map(|s| {
            std::fs::read(root().join("fonts").join(s))
                .ok()
                .map(Into::into)
        })
        .collect();
        if cx.text_system().add_fonts(fonts).is_err() {
            alert("Не удалось загрузить шрифты Q9.")
        }
        cx.on_window_closed(|cx, _| cx.quit()).detach();
        let bounds = Bounds::centered(None, size(px(900.), px(690.)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                window_min_size: Some(size(px(830.), px(540.))),
                titlebar: Some(TitlebarOptions {
                    title: Some("Q9 · QBiX Team".into()),
                    appears_transparent: true,
                    ..Default::default()
                }),
                ..Default::default()
            },
            |w, cx| {
                editor::init(editor::hwnd(w));
                cx.new(|cx| {
                    let o = Options::read().unwrap_or_default();
                    let page = if cfg!(feature = "test-input") {
                        std::env::var("Q9_PAGE")
                            .ok()
                            .and_then(|v| v.parse().ok())
                            .unwrap_or(0)
                            .min(4)
                    } else {
                        0
                    };
                    cx.spawn(async move |weak, cx| {
                        loop {
                            cx.background_executor()
                                .timer(Duration::from_millis(450))
                                .await;
                            let Ok(o) = Options::read() else { continue };
                            let p = palette(o.dark());
                            let status = host().map_or(0, |h| unsafe {
                                let mut n = 0;
                                SendMessageTimeoutW(
                                    h,
                                    STATUS_MSG,
                                    WPARAM(0),
                                    LPARAM(0),
                                    SMTO_ABORTIFHUNG,
                                    50,
                                    Some(&mut n),
                                );
                                n
                            });
                            if weak
                                .update(cx, |v: &mut Panel, cx| {
                                    if v.o != o || v.status != status || p.paper != v.p.paper {
                                        v.o = o;
                                        v.status = status;
                                        v.p = p;
                                        cx.notify()
                                    }
                                })
                                .is_err()
                            {
                                break;
                            }
                        }
                    })
                    .detach();
                    Panel {
                        p: palette(o.dark()),
                        o,
                        page,
                        start: startup(),
                        status: 0,
                        warning: false,
                        motion: Default::default(),
                    }
                })
            },
        )
        .detach_and_log_err(cx);
        cx.activate(true);
    });
}
