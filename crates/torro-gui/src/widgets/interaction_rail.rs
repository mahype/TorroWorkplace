//! The interaction rail of the suite (issue #899, approved draft v3 in
//! `docs/prototypes/interaktionsleiste/`): a fixed, always dark column at the right edge of a
//! window that holds everything one can do with what is on screen – the app's tools, the chosen
//! object's actions, what other apps do with it, "More" and, always at the bottom right on Torro
//! red, the AI assistant.
//!
//! An app hands its groups ([`RailGroup`], each one button) to [`arrange`], which keeps what the
//! window's height holds and moves the rest into "More" by priority, then draws the result with
//! [`interaction_rail`] and opens a group beside its button with [`flyout`]. The head, "More" and
//! the AI come from here, so they look and sit alike in every app (concept section 5).
//!
//! ```ignore
//! let groups = interaction_rail::arrange(groups, more, self.size.height, class, mode, head);
//! let rail = widgets::interaction_rail(Rail { groups: groups.clone(), mode, class, active, … });
//! let layer = self.rail_open.and_then(|i| groups.get(i).cloned())
//!     .map(|group| interaction_rail::flyout(group, &anchor, Message::Rail(RailEvent::Close), class, mode));
//! ```

use iced::widget::text::Wrapping;
use iced::widget::{button, container, mouse_area, row, rule, stack, svg, tooltip};
use iced::{Alignment, Background, Color, Element, Length::Fill, Padding, Size, Theme};
use torro_core::i18n::tr;

use super::{
    Anchor, LINE, RailEvent, RailGroup, RailMode, RailToggle, anchored_if, badged, blank, kbd, kbd_on_accent,
    rail_flyout_in, tip,
};
use crate::icon::{self, Icon, icon};
use crate::layout::SizeClass;
use crate::theme::{self, Palette, mix, palette, size, space};
use crate::{shell, style, themed, typo};

/// Where a [`RailGroup`] stands in the interaction rail, top to bottom (concept section 3, E5).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum RailSection {
    /// The app's tools, whatever is chosen (at most 2): "New" with the app's create icon first.
    App,
    /// What one does with the chosen object (at most 6), or with the view while nothing is chosen.
    #[default]
    Context,
    /// What other apps do with the object (at most 4): cross-references marked with their app.
    Elsewhere,
    /// "More" at the foot, which [`arrange`] adds itself.
    More,
}

/// The app a cross-reference leads to (issue #899, E12): its colour mark on the button and its name
/// in the tooltip. The colours are the suite's default list colours, so "Event from it" in Mail
/// carries the calendar's green as "New event" does in the calendar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppMark {
    Mail,
    Calendar,
    Tasks,
    Contacts,
    Notes,
}

impl AppMark {
    /// The app's colour in `p`: mail blue, calendar green, contacts orange, notes pink, tasks violet.
    pub fn colour(self, p: &Palette) -> Color {
        let at = match self {
            AppMark::Mail => 0,
            AppMark::Calendar => 1,
            AppMark::Contacts => 2,
            AppMark::Notes => 3,
            AppMark::Tasks => 4,
        };
        p.calendar[at]
    }

    /// The app's name, translated, as the tooltip names it ("Event from it… · Calendar").
    pub fn name(self) -> String {
        match self {
            AppMark::Mail => tr("Mail").to_owned(),
            AppMark::Calendar => tr("Calendar").to_owned(),
            AppMark::Tasks => tr("Tasks").to_owned(),
            AppMark::Contacts => tr("Contacts").to_owned(),
            AppMark::Notes => tr("Notes").to_owned(),
        }
    }
}

/// From how wide a window the rail starts expanded while the person has not chosen (E7).
pub const OPEN_FROM: f32 = 1680.0;

/// The narrowest the reading column keeps beside an expanded rail (E7, E9): below it the expanded
/// rail lies over the content instead.
pub const READER_MIN: f32 = 360.0;

/// How the rail starts in `class` for a window `width` wide (E7): collapsed below the wide window –
/// there it has no head to expand it –, else the person's `chosen` mode, without one expanded from
/// [`OPEN_FROM`] on.
pub fn start_mode(class: SizeClass, width: f32, chosen: Option<RailMode>) -> RailMode {
    match (class, chosen) {
        (SizeClass::Wide, Some(mode)) => mode,
        (SizeClass::Wide, None) if width >= OPEN_FROM => RailMode::Expanded,
        _ => RailMode::Collapsed,
    }
}

/// The width of the rail's column in `class`, without its line: [`shell::rail()`] (60) wide and
/// medium, [`size::rail_compact()`] (48) narrow, in mini and in the strip (E4).
pub fn column_width(class: SizeClass) -> f32 {
    match class {
        SizeClass::Wide | SizeClass::Medium => shell::rail(),
        SizeClass::Narrow | SizeClass::Mini | SizeClass::Strip => size::rail_compact(),
    }
}

/// How wide the rail stands in `class` and `mode`, with its line: what the content beside it loses.
/// Expanded it is [`size::rail_wide()`] (248), collapsed [`column_width`].
pub fn width(class: SizeClass, mode: RailMode) -> f32 {
    let column = match mode {
        RailMode::Collapsed => column_width(class),
        RailMode::Expanded => size::rail_wide(),
    };
    column + LINE
}

/// The room the rail's fixed parts take in a window: the head (where it has one) and its line, the
/// line above "More", "More" itself and the AI square at the bottom (concept section 4).
fn fixed_height(class: SizeClass, head: bool) -> f32 {
    let head = if head { size::rail_button() + LINE } else { 0.0 };
    head + LINE + size::rail_button() + column_width(class)
}

/// Which of `groups` (in order) the rail shows in a window `height` high: everything that fits in
/// what the fixed parts leave ([`fixed_height`]), each button [`size::rail_button()`] high and a
/// line between two sections that show. What does not fit goes, lowest priority first (4, then 3,
/// then 2, then 1) and within one priority from the bottom up (concept section 4). `true` = shown.
pub fn fit<M>(groups: &[RailGroup<'_, M>], height: f32, class: SizeClass, mode: RailMode, head: bool) -> Vec<bool> {
    let room = height - fixed_height(class, head);
    // Expanded, every section that shows has its title over it (review of #899).
    let title = match mode {
        RailMode::Collapsed => 0.0,
        RailMode::Expanded => section_title_height(),
    };
    let mut shown = vec![true; groups.len()];
    let need = |shown: &[bool]| -> f32 {
        let buttons = shown.iter().filter(|on| **on).count() as f32;
        let mut sections: Vec<RailSection> =
            groups.iter().zip(shown).filter(|(_, on)| **on).map(|(group, _)| group.section).collect();
        sections.dedup();
        buttons * size::rail_button() + sections.len().saturating_sub(1) as f32 * LINE + sections.len() as f32 * title
    };
    while need(&shown) > room {
        // The lowest priority still shown, the last of them.
        let drop = (0..groups.len()).filter(|at| shown[*at]).max_by_key(|at| (groups[*at].priority, *at));
        match drop {
            Some(at) => shown[at] = false,
            None => break,
        }
    }
    shown
}

/// The groups the rail draws in a window `height` high: `groups` sorted into their sections (the
/// order within a section kept), what [`fit`] leaves out moved to the top of `more` – each left-out
/// button with all its items, counted in [`RailGroup::overflow`] and [`RailGroup::hidden`] –, and
/// `more` last, marked as the foot. "More" always stands, even empty, so the rail never jumps.
pub fn arrange<'a, M: Clone>(
    groups: Vec<RailGroup<'a, M>>,
    more: RailGroup<'a, M>,
    height: f32,
    class: SizeClass,
    mode: RailMode,
    head: bool,
) -> Vec<RailGroup<'a, M>> {
    let mut groups: Vec<RailGroup<'a, M>> =
        groups.into_iter().filter(|group| group.section != RailSection::More && !group.items.is_empty()).collect();
    groups.sort_by_key(|group| group.section);
    let shown = fit(&groups, height, class, mode, head);
    let mut kept = Vec::new();
    let mut left = Vec::new();
    let mut hidden = 0;
    for (group, on) in groups.into_iter().zip(shown) {
        if on {
            kept.push(group);
        } else {
            hidden += 1;
            left.extend(group.items);
        }
    }
    let overflow = left.len();
    left.extend(more.items);
    kept.push(RailGroup {
        items: left,
        section: RailSection::More,
        foot: true,
        overflow,
        hidden,
        icon: Icon::Ellipsis,
        ..more
    });
    kept
}

/// The rail of [`interaction_rail`]: its groups as [`arrange`] returned them, how it is drawn and
/// what its head, its groups and the AI send.
pub struct Rail<'a, M> {
    pub groups: Vec<RailGroup<'a, M>>,
    pub mode: RailMode,
    pub class: SizeClass,
    /// The group whose card, menu or dialog is open: it stands `selected`.
    pub active: Option<usize>,
    /// What the pointer and a click on a button with a card send ([`RailEvent`], index into `groups`).
    pub on_event: fn(RailEvent) -> M,
    /// The head: the toggle `panel-right` with the key `]` (wide only, concept section 3).
    pub toggle: RailToggle<M>,
    /// What the AI button sends: the chat with the app's context. `None` shows it off.
    pub ai: Option<M>,
    /// The AI's panel is open: the button shows ✕ on a darker red (E10).
    pub ai_open: bool,
    /// The titles of the expanded rail's first two sections: the app's name ("Mail") and what the
    /// context is about ("This mail", "Inbox"). The third is always "In other apps".
    pub titles: [String; 2],
}

/// The interaction rail (issue #899): a column over the window's whole height at its right edge,
/// a `line` on its left, drawn in the dark theme of the colour scheme also in a light window (decision
/// 1 of the concept), on the dark `bg`.
///
/// - **Collapsed** ([`column_width`] wide): the head ([`size::rail_button()`] high, `panel-right`)
///   and its line, the sections App · Context · In other apps with a line from edge to edge between
///   them, free room, a line, "More" and the AI square ([`column_width`] high and wide, its sparkles
///   20 in the middle: as far from the bottom as from the side, E2). Each group is one button over the
///   rail's whole width, [`size::rail_button()`] high, square, its icon 18 in the middle; hover and an
///   open card colour the whole surface (E1). A group of one item says its words in a tooltip at its
///   left (word, target app, key) and sends its item; a group of more opens its card when the pointer
///   rests on it ([`RailEvent::Enter`]), a click sends its [`RailGroup::first_press`]. "More" shows
///   "+n" while the height leaves groups out.
/// - **Expanded** ([`size::rail_wide()`]): the same rows with their words and key at the left,
///   the icons in the collapsed rail's column at the right, so they keep their place (concept
///   section 0), a title over each section; the AI row says "AI assistant" with `I`.
pub fn interaction_rail<'a, M: Clone + 'a>(rail: Rail<'a, M>) -> Element<'a, M> {
    let Rail { groups, mode, class, active, on_event, toggle, ai, ai_open, titles } = rail;
    let expanded = mode == RailMode::Expanded;
    let column = column_width(class);
    let line = || rule::horizontal(LINE).style(style::rule);
    let mut top = iced::widget::column![].width(Fill);
    if toggle.has_head() {
        top = top.push(head(toggle, mode, column)).push(line());
    }
    let mut foot: Option<Element<'a, M>> = None;
    let mut section: Option<RailSection> = None;
    for (at, group) in groups.into_iter().enumerate() {
        if group.section == RailSection::More {
            foot = Some(button_of(group, at, active == Some(at), expanded, column, on_event));
            continue;
        }
        if section != Some(group.section) {
            if section.is_some() {
                top = top.push(line());
            }
            section = Some(group.section);
            if expanded {
                let words = match group.section {
                    RailSection::App => titles[0].clone(),
                    RailSection::Context => titles[1].clone(),
                    RailSection::Elsewhere | RailSection::More => tr("In other apps").to_owned(),
                };
                top = top.push(section_title(words));
            }
        }
        top = top.push(button_of(group, at, active == Some(at), expanded, column, on_event));
    }
    let mut body = iced::widget::column![top, blank().height(Fill)].width(Fill).height(Fill);
    body = body.push(line());
    if let Some(foot) = foot {
        body = body.push(foot);
    }
    body = body.push(ai_button(ai, ai_open, expanded, column));
    let width = width(class, mode);
    let rail = row![rule::vertical(LINE).style(style::rule), container(body).width(Fill).height(Fill)]
        .width(width)
        .height(Fill);
    let rail = container(rail).width(width).height(Fill).style(|t: &Theme| container::Style {
        background: Some(Background::Color(palette(t).bg)),
        ..container::Style::default()
    });
    themed::in_paper(rail, true)
}

/// The open card of `group` beside its button ([`super::rail_flyout`] for the interaction rail): the
/// card ends [`space::xs()`] left of the rail's line, its first row level with the button, the
/// button covered by an area as large as itself, so a click there still does what it does.
pub fn flyout<'a, M: Clone + 'a>(
    group: RailGroup<'a, M>,
    anchor: &Anchor,
    on_close: M,
    class: SizeClass,
    mode: RailMode,
) -> Element<'a, M> {
    let cover = Size::new(width(class, mode) - LINE, size::rail_button());
    rail_flyout_in(group, anchor, on_close, cover, LINE + space::xs())
}

/// The title over a section of the expanded rail: `caption` in `text_3`, as the sidebar's,
/// [`section_title_height`] high.
fn section_title<'a, M: 'a>(words: String) -> Element<'a, M> {
    let title = typo::text(typo::caption(), words).style(theme::text_3).wrapping(Wrapping::None);
    container(title).padding(section_title_padding()).width(Fill).height(section_title_height()).into()
}

/// The room around a section's title: [`space::s()`] above, [`space::xs()`] below, at the left the
/// rows' [`space::m()`].
fn section_title_padding() -> Padding {
    Padding::new(space::s()).left(space::m()).bottom(space::xs())
}

/// How high a section's title stands in the expanded rail, which [`fit`] counts.
fn section_title_height() -> f32 {
    let padding = section_title_padding();
    padding.top + typo::line_height(typo::caption()) + padding.bottom
}

/// The head: the toggle `panel-right` over the whole width, "Expand actions" / "Collapse actions"
/// with `]` in its tooltip, expanded as words at the left; off with its reason as the tooltip.
fn head<'a, M: Clone + 'a>(toggle: RailToggle<M>, mode: RailMode, column: f32) -> Element<'a, M> {
    let word = match mode {
        RailMode::Collapsed => tr("Expand actions").to_owned(),
        RailMode::Expanded => tr("Collapse actions").to_owned(),
    };
    let (press, why) = match toggle {
        RailToggle::On(message) => (Some(message), None),
        RailToggle::Off(why) => (None, Some(tr(why).to_owned())),
        RailToggle::Hidden => (None, None),
    };
    let key = if press.is_some() { "]" } else { "" };
    let face = face(Icon::PanelRight, None, None, 0, column);
    match mode {
        RailMode::Expanded => surface(labelled(word, key, face), press, false),
        RailMode::Collapsed => {
            let hint: Element<'a, M> = match why {
                Some(why) => typo::text(typo::caption(), why).style(theme::text_2).into(),
                None => hint(word, key),
            };
            tip(surface(face, press, false), hint, tooltip::Position::Left)
        }
    }
}

/// One group's button ([`interaction_rail`]): `at` its index for [`RailEvent`], `open` while its
/// card or menu is.
fn button_of<'a, M: Clone + 'a>(
    group: RailGroup<'a, M>,
    at: usize,
    open: bool,
    expanded: bool,
    column: f32,
    on_event: fn(RailEvent) -> M,
) -> Element<'a, M> {
    let is_more = group.section == RailSection::More;
    let (press, single) = click(&group, at, on_event);
    // A single item speaks with its own words and key; a group with its title and the key of the
    // item its click does; "More" with no key, as its click only opens its card.
    let (word, key) = match group.items.first() {
        Some(item) if single => (item.label.to_string(), if press.is_some() { item.key } else { "" }),
        Some(item) if !is_more && item.on_press.is_some() && !item.danger && !group.card => {
            (group.label.to_string(), item.key)
        }
        _ => (group.label.to_string(), ""),
    };
    let hidden = if is_more { group.hidden } else { 0 };
    let face = face(group.icon, group.tint, group.app, hidden, column);
    let content = if expanded { labelled(word.clone(), key, face) } else { face };
    let off = press.is_none();
    let button = surface(content, press, open);
    let button: Element<'a, M> = if single || group.card {
        if expanded || (group.card && open) {
            button
        } else {
            let name = match group.app {
                Some(app) => format!("{word} · {}", app.name()),
                None => word,
            };
            tip(button, hint(name, key), tooltip::Position::Left)
        }
    } else if off {
        // Nothing to open (an empty "More", a group of items that are all off): no card under the
        // pointer, but its name in a tooltip (PR review of #899).
        if expanded { button } else { tip(button, hint(word, ""), tooltip::Position::Left) }
    } else {
        mouse_area(button).on_enter(on_event(RailEvent::Enter(at))).on_exit(on_event(RailEvent::Leave(at))).into()
    };
    // A single item's dialog hangs at its button: the button registers the item's anchor.
    let anchor = group
        .anchor
        .clone()
        .or_else(|| if single { group.items.first().and_then(|item| item.anchor.clone()) } else { None });
    anchored_if(anchor.as_ref(), button)
}

/// What a click on the button of `group` (at `at`) sends, and whether the button stands for a single
/// item – a tooltip and its item's words instead of a card under the pointer. "More" opens its card,
/// off while it holds nothing; a group sends its [`RailGroup::first_press`], else opens its card. A
/// single item that cannot be taken back (Delete of a draft, only "Unsubscribe…") is no click of
/// its own and opens its card too (PR review of #899).
fn click<M: Clone>(group: &RailGroup<'_, M>, at: usize, on_event: fn(RailEvent) -> M) -> (Option<M>, bool) {
    let open = || on_event(RailEvent::Open(at));
    if group.section == RailSection::More {
        return ((!group.items.is_empty()).then(open), false);
    }
    // Nothing in the group goes (New email before the folders are in, Save as contact while it
    // saves): the button is off, no card with grey rows (PR review of #899).
    if group.items.iter().all(|item| item.on_press.is_none()) {
        return (None, group.items.len() == 1 && !group.card);
    }
    let first = group.first_press();
    let single = group.items.len() == 1 && !group.card && first.is_some();
    (first.or_else(|| Some(open())), single)
}

/// The words of a tooltip: `word`, then the key as [`kbd`].
fn hint<'a, M: 'a>(word: String, key: &'static str) -> Element<'a, M> {
    let mut content = row![typo::text(typo::caption(), word).style(theme::text_2).wrapping(Wrapping::None)]
        .spacing(space::s())
        .align_y(Alignment::Center);
    if !key.is_empty() {
        content = content.push(kbd(key));
    }
    content.into()
}

/// The icon of a button in the rail's column: 18 in `text_2` (a `tint` in its colour), with the
/// app's dot on its corner for a cross-reference and "+n" at the column's top right for "More".
fn face<'a, M: 'a>(which: Icon, tint: Option<Color>, app: Option<AppMark>, more: usize, column: f32) -> Element<'a, M> {
    let mark: Element<'a, M> = icon(which, icon::SIZE_RAIL)
        .style(move |t: &Theme, status| {
            let p = palette(t);
            let colour = match (tint, status) {
                (Some(tint), _) => tint,
                (None, svg::Status::Hovered) => p.text,
                (None, svg::Status::Idle) => p.text_2,
            };
            svg::Style { color: Some(colour) }
        })
        .into();
    let mark = match app {
        // The dot takes the dark theme's colour, as the rail draws in it.
        Some(app) => badged(mark, app.colour(&theme::palette(&theme::theme()))),
        None => mark,
    };
    let centred = container(mark).center_x(column).center_y(size::rail_button());
    if more == 0 {
        return centred.into();
    }
    let count = typo::text(typo::micro().tabular(), format!("+{more}")).style(theme::text_2);
    let count =
        container(count).width(column).padding(Padding::new(space::xs()).right(space::xs())).align_right(column);
    stack![centred, count].width(column).height(size::rail_button()).into()
}

/// An expanded row: `word` and `key` at the left, `face` in the collapsed rail's column at the right.
fn labelled<'a, M: 'a>(word: String, key: &'static str, face: Element<'a, M>) -> Element<'a, M> {
    let mut content = row![
        typo::text(typo::body(), word)
            .wrapping(Wrapping::None)
            .width(Fill)
            .style(|t: &Theme| { iced::widget::text::Style { color: Some(palette(t).text) } })
    ]
    .align_y(Alignment::Center)
    .width(Fill);
    if !key.is_empty() {
        content = content.push(kbd(key));
    }
    row![container(content).padding(Padding::ZERO.left(space::m()).right(space::s())).width(Fill), face]
        .align_y(Alignment::Center)
        .height(size::rail_button())
        .into()
}

/// A button over the rail's whole width, [`size::rail_button()`] high, square: no surface at rest,
/// `selected` from edge to edge on hover, pressed and while `open` (E1); off at 40 % without `press`.
fn surface<'a, M: Clone + 'a>(content: Element<'a, M>, press: Option<M>, open: bool) -> Element<'a, M> {
    button(content)
        .width(Fill)
        .height(size::rail_button())
        .padding(0)
        .style(move |t: &Theme, status| rail_button(t, status, open))
        .on_press_maybe(press)
        .into()
}

/// The style of a rail button: square, transparent at rest, `selected` on hover, pressed and `open`.
fn rail_button(t: &Theme, status: button::Status, open: bool) -> button::Style {
    let p = palette(t);
    let lit = open || matches!(status, button::Status::Hovered | button::Status::Pressed);
    let text = match status {
        button::Status::Disabled => Color { a: p.text_2.a * style::DISABLED_ALPHA, ..p.text_2 },
        _ if lit => p.text,
        _ => p.text_2,
    };
    button::Style {
        background: lit.then_some(Background::Color(p.selected)),
        text_color: text,
        ..button::Style::default()
    }
}

/// The AI at the bottom right (E2, E3, E10): a square as wide as the rail on Torro red (`accent`),
/// the sparkles 20 in `on_accent` in the middle, so they keep the same room below and at the side;
/// darker on hover (the contrast rises), darker still with ✕ while the panel is `open`. Expanded the
/// surface spans the rail with "AI assistant" and `I`, the sparkles where they stood. Off at 40 %
/// without `press`.
fn ai_button<'a, M: Clone + 'a>(press: Option<M>, open: bool, expanded: bool, column: f32) -> Element<'a, M> {
    let which = if open { Icon::X } else { Icon::Sparkles };
    let on = press.is_some();
    let mark: Element<'a, M> = icon(which, icon::SIZE_AI)
        .style(|t: &Theme, _| svg::Style { color: Some(palette(t).on_accent) })
        .opacity(if on { 1.0 } else { style::DISABLED_ALPHA })
        .into();
    let mark = container(mark).center_x(column).center_y(column);
    let word = if open { tr("Close AI assistant") } else { tr("AI assistant") }.to_owned();
    let content: Element<'a, M> = if expanded {
        let text = typo::text(typo::body_strong(), word.clone())
            .wrapping(Wrapping::None)
            .width(Fill)
            .style(|t: &Theme| iced::widget::text::Style { color: Some(palette(t).on_accent) });
        let words = row![text, kbd_on_accent("I", on)].align_y(Alignment::Center).width(Fill);
        row![container(words).padding(Padding::ZERO.left(space::m()).right(space::s())).width(Fill), mark]
            .align_y(Alignment::Center)
            .into()
    } else {
        mark.into()
    };
    let b = button(content)
        .width(Fill)
        .height(column)
        .padding(0)
        .style(move |t: &Theme, status| ai_style(t, status, open))
        .on_press_maybe(press);
    if expanded {
        return b.into();
    }
    tip(b, hint(word, "I"), tooltip::Position::Left)
}

/// The style of the AI button: `accent` at rest, 12 % darker on hover, 22 % darker pressed and
/// while its panel is `open` (#A50909 for the standard red), square.
fn ai_style(t: &Theme, status: button::Status, open: bool) -> button::Style {
    let p = palette(t);
    let colour = match status {
        _ if open => mix(p.accent, Color::BLACK, 0.22),
        button::Status::Hovered => mix(p.accent, Color::BLACK, 0.12),
        button::Status::Pressed => mix(p.accent, Color::BLACK, 0.22),
        button::Status::Active | button::Status::Disabled => p.accent,
    };
    let text = match status {
        button::Status::Disabled => Color { a: style::DISABLED_ALPHA, ..p.on_accent },
        _ => p.on_accent,
    };
    button::Style { background: Some(Background::Color(colour)), text_color: text, ..button::Style::default() }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::widgets::RailItem;

    #[derive(Debug, Clone, PartialEq)]
    enum Msg {
        Go,
        Rail(RailEvent),
    }

    fn group(name: &'static str, section: RailSection, priority: u8) -> RailGroup<'static, Msg> {
        RailGroup::new(Icon::Reply, name, vec![RailItem::new(Icon::Reply, name, "", Some(Msg::Go))])
            .in_section(section)
            .priority(priority)
    }

    /// The mail with a mail chosen (concept section 3): 2 app tools, 6 context actions, 3
    /// cross-references – 11 buttons.
    fn mail() -> Vec<RailGroup<'static, Msg>> {
        vec![
            group("New", RailSection::App, 1),
            group("Fetch", RailSection::App, 4),
            group("Reply", RailSection::Context, 1),
            group("Archive", RailSection::Context, 1),
            group("Follow up", RailSection::Context, 2),
            group("Mark", RailSection::Context, 2),
            group("Save", RailSection::Context, 3),
            group("Mute", RailSection::Context, 4),
            group("Task", RailSection::Elsewhere, 2),
            group("Event", RailSection::Elsewhere, 2),
            group("Contact", RailSection::Elsewhere, 3),
        ]
    }

    fn names(groups: &[RailGroup<'_, Msg>]) -> Vec<String> {
        groups.iter().map(|group| group.label.to_string()).collect()
    }

    /// Concept section 4, measured on the draft: all 11 from 636 high (wide), 5 at 400, only "More"
    /// and the AI at 120; what goes, goes by priority and from the bottom.
    #[test]
    fn the_height_keeps_the_higher_priorities() {
        let more = || RailGroup::new(Icon::Ellipsis, "More", Vec::new());
        let all = arrange(mail(), more(), 900.0, SizeClass::Wide, RailMode::Collapsed, true);
        assert_eq!(all.len(), 12, "all 11 and More");
        assert_eq!(all.last().map(|more| more.hidden), Some(0));
        let low = arrange(mail(), more(), 400.0, SizeClass::Wide, RailMode::Collapsed, true);
        assert_eq!(names(&low), ["New", "Reply", "Archive", "Follow up", "Mark", "More"]);
        let more_low = low.last().expect("More");
        assert_eq!(more_low.hidden, 6);
        assert_eq!(more_low.overflow, 6);
        assert_eq!(more_low.section, RailSection::More);
        let strip = arrange(mail(), more(), 120.0, SizeClass::Strip, RailMode::Collapsed, false);
        assert_eq!(names(&strip), ["More"], "only More and the AI");
        assert_eq!(strip[0].hidden, 11);
    }

    /// The fixed parts and the rule "the lowest priority first, from the bottom up": at 560 high
    /// Mute and Fetch go (p4), in that order from the bottom.
    #[test]
    fn the_lowest_priority_goes_first_from_the_bottom() {
        let shown = fit(&mail(), 560.0, SizeClass::Wide, RailMode::Collapsed, true);
        let hidden: Vec<usize> = (0..shown.len()).filter(|at| !shown[*at]).collect();
        assert_eq!(hidden, [1, 7], "Fetch and Mute");
        assert_eq!(fixed_height(SizeClass::Wide, true), 2.0 * size::rail_button() + 2.0 * LINE + shell::rail());
        // Review of #899: expanded, the titles of the three sections count too – at 700 high the
        // eleven buttons fit collapsed, not with their titles.
        let collapsed = fit(&mail(), 700.0, SizeClass::Wide, RailMode::Collapsed, true);
        let expanded = fit(&mail(), 700.0, SizeClass::Wide, RailMode::Expanded, true);
        assert!(collapsed.iter().all(|on| *on));
        assert!(expanded.iter().any(|on| !*on), "the titles take room");
    }

    /// E7: collapsed below the wide window whatever was chosen; the choice in the wide one; without
    /// a choice expanded from 1680 on.
    #[test]
    fn the_rail_starts_by_the_window() {
        assert_eq!(start_mode(SizeClass::Medium, 900.0, Some(RailMode::Expanded)), RailMode::Collapsed);
        assert_eq!(start_mode(SizeClass::Wide, 1100.0, Some(RailMode::Expanded)), RailMode::Expanded);
        assert_eq!(start_mode(SizeClass::Wide, 1920.0, Some(RailMode::Collapsed)), RailMode::Collapsed);
        assert_eq!(start_mode(SizeClass::Wide, 1920.0, None), RailMode::Expanded);
        assert_eq!(start_mode(SizeClass::Wide, 1440.0, None), RailMode::Collapsed);
    }

    /// E4: 60 wide and medium, 48 narrow, in mini and the strip; expanded 248; each with its line.
    #[test]
    fn the_rail_is_narrower_in_small_windows() {
        assert_eq!(width(SizeClass::Wide, RailMode::Collapsed), shell::rail() + LINE);
        assert_eq!(width(SizeClass::Medium, RailMode::Collapsed), shell::rail() + LINE);
        for class in [SizeClass::Narrow, SizeClass::Mini, SizeClass::Strip] {
            assert_eq!(width(class, RailMode::Collapsed), size::rail_compact() + LINE);
        }
        assert_eq!(width(SizeClass::Wide, RailMode::Expanded), size::rail_wide() + LINE);
        assert_eq!(size::rail_compact(), 48.0);
        assert_eq!(size::rail_button(), 44.0);
    }

    /// E2: the AI's sparkles keep as much room below as at the side: (rail − 20) / 2.
    #[test]
    fn the_sparkles_sit_as_far_from_the_bottom_as_from_the_side() {
        for class in [SizeClass::Wide, SizeClass::Narrow] {
            let column = column_width(class);
            let side = (column - icon::SIZE_AI) / 2.0;
            assert_eq!(side, if class == SizeClass::Wide { 20.0 } else { 14.0 });
        }
    }

    /// E3: the hover and the open state darken the accent, so white on it gains contrast.
    #[test]
    fn the_ai_darkens_on_hover_and_while_open() {
        let theme = theme::theme();
        let p = palette(&theme);
        let rest = ai_style(&theme, button::Status::Active, false).background;
        let hover = ai_style(&theme, button::Status::Hovered, false).background;
        let open = ai_style(&theme, button::Status::Active, true).background;
        assert_eq!(rest, Some(Background::Color(p.accent)));
        assert_ne!(hover, rest);
        assert_ne!(open, hover);
    }

    /// PR review of #899: a button whose one item cannot be taken back (Delete of a draft) is no dead
    /// button – a click opens its card, as for a group.
    #[test]
    fn a_dangerous_single_item_opens_its_card() {
        let delete = RailItem::new(Icon::Trash2, "Delete", "#", Some(Msg::Go)).danger();
        let draft = RailGroup::new(Icon::Trash2, "Delete", vec![delete]);
        assert!(draft.first_press().is_none());
        let more = RailGroup::new(Icon::Ellipsis, "More", Vec::new());
        let groups = arrange(vec![draft], more, 900.0, SizeClass::Wide, RailMode::Collapsed, true);
        assert_eq!(click(&groups[0], 0, Msg::Rail), (Some(Msg::Rail(RailEvent::Open(0))), false));
        // An empty "More" is off; a single item that goes is a click of its own.
        assert_eq!(click(&groups[1], 1, Msg::Rail), (None, false));
        let fetch = group("Fetch", RailSection::App, 4);
        assert_eq!(click(&fetch, 0, Msg::Rail), (Some(Msg::Go), true));
        // An item that is off (New email before the folders are in): the button is off, no card.
        let new =
            RailGroup::new(Icon::SquarePen, "New email", vec![RailItem::new(Icon::SquarePen, "New email", "", None)]);
        assert_eq!(click(&new, 0, Msg::Rail), (None, true));
    }

    /// Everything draws: collapsed and expanded, with a hidden count and a cross-reference.
    #[test]
    fn the_rail_builds_in_both_modes() {
        let more = RailGroup::new(Icon::Ellipsis, "More", vec![RailItem::new(Icon::Copy, "Copy", "", Some(Msg::Go))]);
        for mode in [RailMode::Collapsed, RailMode::Expanded] {
            let mut groups = mail();
            groups[8] = groups[8].clone().into_app(AppMark::Tasks);
            let groups = arrange(groups, more.clone(), 400.0, SizeClass::Wide, mode, true);
            let _: Element<'_, Msg> = interaction_rail(Rail {
                groups: groups.clone(),
                mode,
                class: SizeClass::Wide,
                active: Some(0),
                on_event: |_| Msg::Go,
                toggle: RailToggle::On(Msg::Go),
                ai: Some(Msg::Go),
                ai_open: mode == RailMode::Expanded,
                titles: ["Mail".to_owned(), "This mail".to_owned()],
            });
            let anchor = Anchor::new();
            for group in groups {
                let _: Element<'_, Msg> = flyout(group, &anchor, Msg::Go, SizeClass::Wide, mode);
            }
        }
    }
}
