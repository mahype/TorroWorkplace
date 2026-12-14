//! The type scale: every piece of text in the apps uses one of these levels.
//!
//! The levels come from the active design as drawn in the active font ([`crate::design`]: the design's
//! sizes, meant for Inter, times the font's size adjustment, and the nearest weight the font has); the
//! standard gives the values of the design skill (`.claude/skills/torro-design`, section 3). A level
//! fixes size, absolute line height and font cut together, so text lines up on the same grid everywhere and apps never write
//! `.size(…)` by hand. The base size is 14 in the standard (issue #291; 13 before); a larger interface comes
//! from Iced's `scale_factor` (the zoom), never from other sizes. Hierarchy comes from the
//! level *and* the colour (`text` → `text_2` → `text_3`); colour stays the caller's choice and
//! always comes from the theme.
//!
//! ```ignore
//! use torro_gui::{theme, typo};
//! typo::text(typo::headline(), tr("Review API concept"));
//! typo::text(typo::meta(), tr("Sunday")).style(theme::text_3);
//! typo::text(typo::meta().tabular(), "09:30"); // digits that change: clocks, axes, counters
//! typo::text(typo::micro(), "14:00").style(theme::text_2); // time axis, times in events
//! ```
//!
//! Widgets that take text settings themselves (`text_input`, `text_editor`) get them from the
//! level's fields: `let body = typo::body(); input.size(body.size).line_height(body.line_height).font(body.font)`.
//!
//! The levels are functions of the active design, not constants: never keep one in a `const` or
//! `static`; derive a level in a function (`fn day_number() -> Level { typo::body_strong().tabular() }`).

use iced::widget::text::{IntoFragment, LineHeight, Text};
use iced::{Font, Pixels};
use torro_core::design;

/// One level of the type scale. Use the functions ([`body`], [`title`] …), never build one.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Level {
    /// Font size in logical pixels.
    pub size: Pixels,
    /// Line height, always absolute (Iced's default is 1.3 × size, which falls off the 4-px grid).
    pub line_height: LineHeight,
    /// The font cut: family and weight (400, 500 or 600 in the standard).
    pub font: Font,
}

impl Level {
    /// The same level with tabular figures (the font's `numbers` family, "Inter Tabular" in the
    /// standard), for digits that change: clocks, time axes, counters, dates in columns. Keeps size
    /// and line height.
    ///
    /// The standard ships only Regular and Medium as tabular cuts, so a SemiBold level ([`title`],
    /// [`headline`], [`display`]) becomes tabular Medium (500): the nearest lighter weight the
    /// figures font has.
    pub fn tabular(self) -> Self {
        Self { font: crate::design::tabular_font(self.font.weight), ..self }
    }
}

/// The level `pick` chooses from the active design's type scale, as drawn in the active font
/// (`torro_core::design::Selection::level`).
fn level(pick: fn(&design::TypeScale) -> design::Level) -> Level {
    crate::design::with(|t| {
        let level = pick(&t.drawn);
        Level {
            size: Pixels(level.size),
            line_height: LineHeight::Absolute(Pixels(level.line)),
            font: t.font(level.font, level.weight),
        }
    })
}

/// 11/14, Regular, always tabular: the calendar's time axis, times inside events, weekday
/// letters in the week strip. The only level below 12; never for running text.
pub fn micro() -> Level {
    level(|t| t.micro)
}
/// 12/16, Medium: group titles (sentence case, colour `text_3`), buttons, chips, badges.
pub fn caption() -> Level {
    level(|t| t.caption)
}
/// 13/18 in the standard design, Regular: metadata, counters, due dates.
pub fn meta() -> Level {
    level(|t| t.meta)
}
/// 14/22, Regular: the default – lists, sidebar, inputs, running text. Also the apps' default
/// text size.
pub fn body() -> Level {
    level(|t| t.body)
}
/// 14/22, Medium: header titles, row titles, event titles.
pub fn body_strong() -> Level {
    level(|t| t.body_strong)
}
/// 16/26, Regular: reading text – the whole of a mail in the inbox's reader (task E8.2). One step
/// above [`body`] with more line height, because it is read for longer than a list; never for
/// rows, labels or inputs, which stay [`body`]. A design pack keeps it at least as large as `body`.
pub fn read() -> Level {
    level(|t| t.read)
}
/// 22/28, SemiBold: card and dialog titles (the font's heading family).
pub fn title() -> Level {
    level(|t| t.title)
}
/// 28/36, SemiBold: detail titles ("Review API concept"), view titles without a header bar (the
/// font's heading family).
pub fn headline() -> Level {
    level(|t| t.headline)
}
/// 28/32, SemiBold: the big number in a mini tile (the time, the count of open tasks).
pub fn display() -> Level {
    level(|t| t.display)
}

/// 48/56, SemiBold: the title of a reminder over the whole screen (task ER1.5), two lines at most;
/// nowhere else (the font's heading family).
pub fn hero() -> Level {
    level(|t| t.hero)
}
/// 28/32, Medium, tabular: the countdown of a reminder over the whole screen ("Starts in 4:32"),
/// and the clock beside it (the font's numbers family).
pub fn countdown() -> Level {
    level(|t| t.countdown)
}

/// The eight levels of the Linear scale, smallest first: everything but [`read`], which came with
/// the inbox's reader (task E8.2), and the two levels of a reminder over the whole screen. Kept at
/// eight, the Linear scale; the tests check [`read`], [`hero`] and [`countdown`] on their own.
pub fn all() -> [Level; 8] {
    [micro(), caption(), meta(), body(), body_strong(), title(), headline(), display()]
}

/// A `text` widget in `level`: size, line height and font are set; colour, wrapping and
/// alignment stay with the caller (`.style(theme::text_2)` …).
///
/// Use it for every visible text instead of `iced::widget::text(…).size(…)`. `content` is
/// anything `text` takes: `&str`, `String`, the result of `tr(…)`/`trf(…)`.
pub fn text<'a>(level: Level, content: impl IntoFragment<'a>) -> Text<'a> {
    iced::widget::text(content).size(level.size).line_height(level.line_height).font(level.font)
}

/// What [`ellipsize`] puts where it cut.
pub const ELLIPSIS: &str = "…";

/// `text` cut to fit `max_width` in `level`, with "…" where it was cut; empty when not even the
/// first letter fits.
///
/// Iced cannot measure text in a canvas, nor cut it with an ellipsis, so this estimates Inter's
/// letter widths a little generously: a cut comes a letter early rather than running over (the
/// views clip as well).
pub fn ellipsize(text: &str, level: Level, max_width: f32) -> String {
    let size = level.size.0;
    if text_width(text, level) <= max_width {
        return text.to_string();
    }
    let room = max_width - text_width(ELLIPSIS, level);
    let mut kept = String::new();
    let mut width = 0.0;
    for c in text.chars() {
        width += char_em(c) * size;
        if width > room {
            break;
        }
        kept.push(c);
    }
    let kept = kept.trim_end();
    if kept.is_empty() { String::new() } else { format!("{kept}{ELLIPSIS}") }
}

/// `text` on at most two lines of `max_width` in `level` (issue #1054, the designer's round 1 of #1063: a page's name
/// a header cannot give one line): whole on one where it fits; else broken after the last word that fits on the
/// first – inside a word that alone is too long –, the rest on the second, cut with "…" ([`ellipsize`]) where that
/// is still too long. Where not even one character fits, one line cut to nothing but the ellipsis.
pub fn two_lines(text: &str, level: Level, max_width: f32) -> Vec<String> {
    if text_width(text, level) <= max_width {
        return vec![text.to_string()];
    }
    let words: Vec<&str> = text.split(' ').collect();
    let mut taken = 0;
    while taken < words.len() && text_width(&words[..=taken].join(" "), level) <= max_width {
        taken += 1;
    }
    let (first, rest) = match taken {
        0 => {
            // A word longer than the line breaks inside itself.
            let mut first = String::new();
            for c in text.chars() {
                let longer = format!("{first}{c}");
                if text_width(&longer, level) > max_width {
                    break;
                }
                first = longer;
            }
            let rest = text[first.len()..].trim_start().to_string();
            (first, rest)
        }
        _ => (words[..taken].join(" "), words[taken..].join(" ")),
    };
    if first.is_empty() {
        return vec![ellipsize(text, level, max_width)];
    }
    vec![first, ellipsize(&rest, level, max_width)]
}

/// The estimated width of `text` in `level` (see [`ellipsize`]).
pub fn text_width(text: &str, level: Level) -> f32 {
    text.chars().map(char_em).sum::<f32>() * level.size.0
}

/// Estimated advance of `c` in Inter, in em, rounded up a little (Medium is wider than Regular).
fn char_em(c: char) -> f32 {
    match c {
        ' ' => 0.28,
        'i' | 'j' | 'l' | 'I' | '.' | ',' | ':' | ';' | '\'' | '!' | '|' => 0.30,
        'f' | 't' | 'r' | '(' | ')' | '-' | '/' => 0.40,
        'm' | 'w' => 0.88,
        'M' | 'W' => 0.95,
        '0'..='9' => 0.64,
        c if c.len_utf8() >= 3 => 1.0,
        c if c.is_uppercase() => 0.72,
        c if c.is_lowercase() => 0.58,
        _ => 0.75,
    }
}

/// The absolute line height of `level` in logical pixels.
pub fn line_height(level: Level) -> f32 {
    level.line_height.to_absolute(level.size).0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme;
    use iced::font::Weight;

    fn line(level: Level) -> f32 {
        match level.line_height {
            LineHeight::Absolute(px) => px.0,
            LineHeight::Relative(_) => f32::NAN,
        }
    }

    #[test]
    fn levels_match_the_design_skill() {
        let expected = [
            (micro(), 11.0, 14.0, theme::font_tabular()),
            (caption(), 12.0, 16.0, theme::font_medium()),
            (meta(), 13.0, 18.0, theme::font()),
            (body(), 14.0, 22.0, theme::font()),
            (body_strong(), 14.0, 22.0, theme::font_medium()),
            (title(), 22.0, 28.0, theme::font_semibold()),
            (headline(), 28.0, 36.0, theme::font_semibold()),
            (display(), 28.0, 32.0, theme::font_semibold()),
        ];
        assert_eq!(expected.len(), all().len());
        let later = [
            (read(), 16.0, 26.0, theme::font()),
            (hero(), 48.0, 56.0, theme::font_semibold()),
            (countdown(), 28.0, 32.0, theme::font_tabular_medium()),
        ];
        for (level, size, height, font) in expected.into_iter().chain(later) {
            assert_eq!(level.size.0, size);
            assert_eq!(line(level), height, "line height of {size}px level");
            assert_eq!(level.font, font, "font of {size}px level");
        }
    }

    #[test]
    fn line_heights_are_absolute_and_on_the_grid() {
        for level in all().into_iter().chain([read()]) {
            assert!(matches!(level.line_height, LineHeight::Absolute(_)));
            assert_eq!(line(level) % 2.0, 0.0, "line height {} is odd", line(level));
            assert!(line(level) > level.size.0);
        }
    }

    #[test]
    fn only_micro_is_smaller_than_12_and_nothing_is_bold() {
        for level in all().into_iter().chain([read()]) {
            assert!(level.size.0 >= 12.0 || level == micro());
            assert!(matches!(level.font.weight, Weight::Normal | Weight::Medium | Weight::Semibold));
        }
        assert_eq!(micro().font, theme::font_tabular(), "micro is for figures, so it is always tabular");
        assert_eq!(micro().tabular(), micro());
    }

    #[test]
    fn tabular_switches_family_and_keeps_size() {
        assert_eq!(meta().tabular().font, theme::font_tabular());
        assert_eq!(body_strong().tabular().font, theme::font_tabular_medium());
        assert_eq!(display().tabular().font, theme::font_tabular_medium());
        assert_eq!(display().tabular().size, display().size);
        assert_eq!(display().tabular().line_height, display().line_height);
    }

    #[test]
    fn text_builds_in_every_level() {
        for level in all().into_iter().chain([read()]) {
            let _: Text<'_> = text(level, "Today");
        }
    }

    #[test]
    fn ellipsize_cuts_long_text_only() {
        assert_eq!(ellipsize("Standup", caption(), 200.0), "Standup");
        let cut = ellipsize("Quarterly planning with the whole team", caption(), 100.0);
        assert!(cut.ends_with(ELLIPSIS), "{cut}");
        assert!(text_width(&cut, caption()) <= 100.0);
        assert!(!cut.contains(" …"), "no space before the ellipsis");
        assert_eq!(ellipsize("Standup", caption(), 5.0), "");
    }

    /// A name a header cannot give one line breaks after a word, the rest on a second line, cut only there.
    #[test]
    fn two_lines_break_after_a_word_and_cut_only_the_second() {
        let level = body_strong();
        assert_eq!(two_lines("File previews", level, 400.0), vec!["File previews"]);
        let name = "Model Context Protocol server of the whole team for the shared drive";
        let room = 180.0;
        let lines = two_lines(name, level, room);
        assert_eq!(lines.len(), 2, "{lines:?}");
        assert!(name.starts_with(&lines[0]) && !lines[0].ends_with(' '), "after a whole word: {lines:?}");
        assert!(lines.iter().all(|line| text_width(line, level) <= room), "{lines:?}");
        assert!(lines[1].ends_with(ELLIPSIS), "the rest does not fit either: {lines:?}");
        let short = two_lines("Model Context Protocol server", level, room);
        assert!(!short[1].ends_with(ELLIPSIS), "a rest that fits stays whole: {short:?}");
        let word = "Modelcontextprotocolserverofthewholeteam";
        let lines = two_lines(word, level, room);
        assert!(lines.len() == 2 && word.starts_with(&lines[0]), "a long word breaks inside: {lines:?}");
        assert_eq!(two_lines(name, level, 2.0), vec![String::new()], "no room: nothing but no panic");
    }

    #[test]
    fn line_height_is_the_absolute_one() {
        assert_eq!(line_height(body()), 22.0);
        assert_eq!(line_height(read()), 26.0, "reading text has more room between its lines");
        assert_eq!(line_height(display()), 32.0);
    }
}
