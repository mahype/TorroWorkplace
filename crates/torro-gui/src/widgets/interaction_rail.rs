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
    Anchor, FlyoutScroll, LINE, RailEvent, RailGroup, RailItem, RailMode, RailToggle, anchored_if, badged, blank, kbd,
    kbd_on_accent, rail_flyout_in, tip,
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
fn fixed_height(class: SizeClass, head: f32) -> f32 {
    head + LINE + size::rail_button() + column_width(class)
}

/// Which of `groups` (in order) the rail shows in a window `height` high: everything that fits in
/// what the fixed parts leave ([`fixed_height`]), each button [`size::rail_button()`] high and a
/// line between two sections that show. What does not fit goes, lowest priority first (4, then 3,
/// then 2, then 1) and within one priority from the bottom up (concept section 4). `true` = shown.
pub fn fit<M>(groups: &[RailGroup<'_, M>], height: f32, class: SizeClass, mode: RailMode, head: f32) -> Vec<bool> {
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
/// order within a section kept), what [`fit`] leaves out moved to the top of `more`, and `more`,
/// marked as the foot. "More" always stands, even empty, so the rail never jumps.
///
/// A left-out button of one item gives "More" that item, ending in "…" where it opens a choice, as
/// its button does (designer review of #899, K5); one of several items (Save, Mute with Unsubscribe)
/// gives one row with its name and "▸" (N1) that sends `on_event(RailEvent::Open(at))` for the group
/// itself, which follows "More" [`RailGroup::parked`] – not drawn, its card opens at "More". The rows
/// from left-out buttons count in [`RailGroup::overflow`], the buttons in [`RailGroup::hidden`].
pub fn arrange<'a, M: Clone>(
    groups: Vec<RailGroup<'a, M>>,
    more: RailGroup<'a, M>,
    height: f32,
    class: SizeClass,
    mode: RailMode,
    head: f32,
    on_event: fn(RailEvent) -> M,
) -> Vec<RailGroup<'a, M>> {
    let mut groups: Vec<RailGroup<'a, M>> =
        groups.into_iter().filter(|group| group.section != RailSection::More && !group.items.is_empty()).collect();
    groups.sort_by_key(|group| group.section);
    let shown = fit(&groups, height, class, mode, head);
    let mut kept = Vec::new();
    let mut parked: Vec<RailGroup<'a, M>> = Vec::new();
    let mut left = Vec::new();
    let mut hidden = 0;
    for (group, on) in groups.into_iter().zip(shown) {
        if on {
            kept.push(group);
            continue;
        }
        hidden += 1;
        if group.items.len() > 1 {
            parked.push(group);
            // Its row comes once its index is known, below.
            left.push(None);
        } else {
            left.extend(group.items.into_iter().map(|item| Some(as_choice(item))));
        }
    }
    let more_at = kept.len();
    let mut next = more_at + 1;
    let mut rows = parked.iter();
    let mut items: Vec<RailItem<'a, M>> = left
        .into_iter()
        .filter_map(|row| match row {
            Some(item) => Some(item),
            None => rows.next().map(|group| {
                let at = next;
                next += 1;
                // Off while nothing in it goes: no card of grey rows (PR review of #899).
                let goes = group.items.iter().any(|item| item.on_press.is_some());
                let open = goes.then(|| on_event(RailEvent::Open(at)));
                RailItem::new(group.icon, group.label.clone(), "", open).opens_menu()
            }),
        })
        .collect();
    let overflow = items.len();
    items.extend(more.items);
    let anchor = more.anchor.clone();
    kept.push(RailGroup {
        items,
        section: RailSection::More,
        foot: true,
        overflow,
        hidden,
        icon: Icon::Ellipsis,
        ..more
    });
    // The parked groups follow "More": their cards open at its button, at the window's foot.
    kept.extend(parked.into_iter().map(|group| RailGroup {
        parked: true,
        foot: true,
        anchor: anchor.clone(),
        ..group
    }));
    kept
}

/// An item of a left-out button as a row of "More": ending in "…" where it opens a choice, as on its
/// button, instead of the submenu's "▸" (designer review of #899, K5: "Mute…" in both places).
fn as_choice<M>(item: RailItem<'_, M>) -> RailItem<'_, M> {
    if !item.opens_menu {
        return item;
    }
    let label = item.label.to_string();
    let label = if label.ends_with('…') { label } else { format!("{label}…") };
    RailItem { label: label.into(), opens_menu: false, ..item }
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
    /// The head: the toggle `panel-right-open`/`-close` with the key `]` (wide only, concept section 3).
    pub toggle: RailToggle<M>,
    /// How high the head stands with its line: as high as the window's top row
    /// (`shell::top_row_height`), so both lines run level (designer review of #899, K2).
    pub head: f32,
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
    let Rail { groups, mode, class, active, on_event, toggle, head: head_height, ai, ai_open, titles } = rail;
    let expanded = mode == RailMode::Expanded;
    let column = column_width(class);
    let line = || rule::horizontal(LINE).style(style::rule);
    let mut top = iced::widget::column![].width(Fill);
    if toggle.has_head() {
        top = top.push(head(toggle, mode, column, (head_height - LINE).max(0.0))).push(line());
    }
    let mut foot: Option<Element<'a, M>> = None;
    let mut section: Option<RailSection> = None;
    for (at, group) in groups.into_iter().enumerate() {
        // A parked group is drawn only as its card, from its row in "More".
        if group.parked {
            continue;
        }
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
///
/// In a window too low for it the card rolls, at most `scroll.max_height` high, with "More – scroll"
/// at its foot while rows wait below ([`FlyoutScroll`], designer review of #899, N1).
pub fn flyout<'a, M: Clone + 'a>(
    group: RailGroup<'a, M>,
    anchor: &Anchor,
    on_close: M,
    class: SizeClass,
    mode: RailMode,
    scroll: FlyoutScroll<M>,
) -> Element<'a, M> {
    let cover = Size::new(width(class, mode) - LINE, size::rail_button());
    rail_flyout_in(group, anchor, on_close, cover, LINE + space::xs(), Some(scroll))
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
fn head<'a, M: Clone + 'a>(toggle: RailToggle<M>, mode: RailMode, column: f32, height: f32) -> Element<'a, M> {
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
    // Its own icon, not the `panel-right` of the right column beside it (designer review, K3).
    let which = match mode {
        RailMode::Collapsed => Icon::PanelRightOpen,
        RailMode::Expanded => Icon::PanelRightClose,
    };
    let face = face(which, None, None, 0, column, height, press.is_some());
    match mode {
        RailMode::Expanded => surface(labelled(word, key, false, face, height), press, false, height),
        RailMode::Collapsed => {
            let hint: Element<'a, M> = match why {
                Some(why) => typo::text(typo::caption(), why).style(theme::text_2).into(),
                None => hint(word, key),
            };
            tip(surface(face, press, false, height), hint, tooltip::Position::Left)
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
    let (word, key) = words(&group, single, press.is_some());
    let hidden = if is_more { group.hidden } else { 0 };
    let off = press.is_none();
    let face = face(group.icon, group.tint, group.app, hidden, column, size::rail_button(), !off);
    // A group with a card of items ends in "▸" in the expanded rail, as a submenu does (K5).
    let chevron = !single && !group.card && !is_more && !off;
    let content = if expanded { labelled(word.clone(), key, chevron, face, size::rail_button()) } else { face };
    let button = surface(content, press, open, size::rail_button());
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
        // pointer, but its name – and for "More" why it is off – in a tooltip (PR review of #899, K1).
        let name = if is_more { format!("{word} · {}", tr("Nothing more for this view")) } else { word };
        if expanded { button } else { tip(button, hint(name, ""), tooltip::Position::Left) }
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

/// The words and key of the button of `group`: a single item speaks with its own, ending in "…" where
/// a choice or a dialog follows (designer review of #899, K5: Follow up…, Mute…, Task…); a group with
/// its title and the key of the item its click does; "More" with no key, as its click only opens its
/// card. No key while the button is off (`on` false).
fn words<M>(group: &RailGroup<'_, M>, single: bool, on: bool) -> (String, &'static str) {
    let is_more = group.section == RailSection::More;
    match group.items.first() {
        Some(item) if single && item.opens_menu && !item.label.ends_with('…') => {
            (format!("{}…", item.label), if on { item.key } else { "" })
        }
        Some(item) if single => (item.label.to_string(), if on { item.key } else { "" }),
        Some(item) if !is_more && item.on_press.is_some() && !item.danger && !group.card => {
            (group.label.to_string(), item.key)
        }
        _ => (group.label.to_string(), ""),
    }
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
fn face<'a, M: 'a>(
    which: Icon,
    tint: Option<Color>,
    app: Option<AppMark>,
    hidden: usize,
    column: f32,
    height: f32,
    on: bool,
) -> Element<'a, M> {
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
        // Off reads off: faded as any button that is off (designer review, K1).
        .opacity(if on { 1.0 } else { style::DISABLED_ALPHA })
        .into();
    let mark = match app {
        // The dot takes the dark theme's colour, as the rail draws in it.
        Some(app) => badged(mark, app.colour(&theme::palette(&theme::theme()))),
        None => mark,
    };
    let centred = container(mark).center_x(column).center_y(height);
    if hidden == 0 {
        return centred.into();
    }
    stack![centred, hidden_badge(hidden, column)].width(column).height(height).into()
}

/// "+n" at "More" (concept section 9, no. 11; designer review of #899, P1): a neutral badge – a pill
/// lighter than the rail with its number in `text`, never in the accent, as left-out buttons wait for
/// nothing – at the top right of the icon, above its dots, and at least [`badge_inset`] in from the
/// window's edge.
fn hidden_badge<'a, M: 'a>(hidden: usize, column: f32) -> Element<'a, M> {
    let number = typo::text(typo::micro().tabular(), format!("+{hidden}"))
        .wrapping(Wrapping::None)
        .style(|t: &Theme| iced::widget::text::Style { color: Some(palette(t).text) });
    let height = typo::line_height(typo::micro());
    let pill = container(number).padding(Padding::ZERO.horizontal(space::xs())).height(height).center_y(height).style(
        move |t: &Theme| {
            let p = palette(t);
            container::Style {
                background: Some(Background::Color(badge_fill(&p))),
                border: iced::border::rounded(height / 2.0),
                ..container::Style::default()
            }
        },
    );
    container(pill)
        .width(column)
        .align_right(column)
        .padding(Padding::ZERO.top(space::xs()).right(badge_inset()))
        .into()
}

/// The surface of the badge "+n": the rail's `bg` lifted towards `text`, plainly lighter than the
/// rail and neutral.
fn badge_fill(p: &Palette) -> Color {
    mix(p.bg, p.text, 0.2)
}

/// How far the badge "+n" keeps from the window's edge: the line and [`space::m()`] (13 in the
/// standard design), as far as the rail's other content keeps – at the icon's top right in every
/// width of the rail (designer review, P1).
fn badge_inset() -> f32 {
    space::m() + LINE
}

/// An expanded row: `word` and `key` at the left, `face` in the collapsed rail's column at the right.
fn labelled<'a, M: 'a>(
    word: String,
    key: &'static str,
    chevron: bool,
    face: Element<'a, M>,
    height: f32,
) -> Element<'a, M> {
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
    if chevron {
        let mark: Element<'a, M> = icon(Icon::ChevronRight, icon::SIZE_SM)
            .style(|t: &Theme, _| svg::Style { color: Some(palette(t).text_3) })
            .into();
        content = content.push(mark).spacing(space::xs());
    }
    row![container(content).padding(Padding::ZERO.left(space::m()).right(space::s())).width(Fill), face]
        .align_y(Alignment::Center)
        .height(height)
        .into()
}

/// A button over the rail's whole width, [`size::rail_button()`] high, square: no surface at rest,
/// `selected` from edge to edge on hover, pressed and while `open` (E1); off at 40 % without `press`.
fn surface<'a, M: Clone + 'a>(content: Element<'a, M>, press: Option<M>, open: bool, height: f32) -> Element<'a, M> {
    button(content)
        .width(Fill)
        .height(height)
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

    /// The head as high as the window's top row (40, `shell::top_row_height` at zoom 1).
    const HEAD: f32 = 40.0;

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
        let all = arrange(mail(), more(), 900.0, SizeClass::Wide, RailMode::Collapsed, HEAD, Msg::Rail);
        assert_eq!(all.len(), 12, "all 11 and More");
        assert_eq!(all.last().map(|more| more.hidden), Some(0));
        let low = arrange(mail(), more(), 400.0, SizeClass::Wide, RailMode::Collapsed, HEAD, Msg::Rail);
        assert_eq!(names(&low), ["New", "Reply", "Archive", "Follow up", "Mark", "More"]);
        let more_low = low.last().expect("More");
        assert_eq!(more_low.hidden, 6);
        assert_eq!(more_low.overflow, 6);
        assert_eq!(more_low.section, RailSection::More);
        let strip = arrange(mail(), more(), 120.0, SizeClass::Strip, RailMode::Collapsed, 0.0, Msg::Rail);
        assert_eq!(names(&strip), ["More"], "only More and the AI");
        assert_eq!(strip[0].hidden, 11);
    }

    /// The fixed parts and the rule "the lowest priority first, from the bottom up": at 560 high
    /// Mute and Fetch go (p4), in that order from the bottom.
    #[test]
    fn the_lowest_priority_goes_first_from_the_bottom() {
        let shown = fit(&mail(), 560.0, SizeClass::Wide, RailMode::Collapsed, HEAD);
        let hidden: Vec<usize> = (0..shown.len()).filter(|at| !shown[*at]).collect();
        assert_eq!(hidden, [1, 7], "Fetch and Mute");
        assert_eq!(fixed_height(SizeClass::Wide, HEAD), HEAD + LINE + size::rail_button() + shell::rail());
        // Review of #899: expanded, the titles of the three sections count too – at 700 high the
        // eleven buttons fit collapsed, not with their titles.
        let collapsed = fit(&mail(), 700.0, SizeClass::Wide, RailMode::Collapsed, HEAD);
        let expanded = fit(&mail(), 700.0, SizeClass::Wide, RailMode::Expanded, HEAD);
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

    /// Designer review of #899, N1: a left-out button of several items gives "More" one row with "▸"
    /// that opens its own card – the group parked after "More", not drawn –, a left-out single item
    /// that opens a choice ends in "…" there as on its button.
    #[test]
    fn a_left_out_group_is_one_row_of_more() {
        let item = |name: &'static str| RailItem::new(Icon::Download, name, "", Some(Msg::Go)).opens_menu();
        let save = RailGroup::new(Icon::Download, "Save", vec![item("Save as PDF"), item("Save as image")]).priority(4);
        let mute = RailGroup::new(Icon::BellOff, "Mute", vec![item("Mute")]).priority(4);
        let reply = group("Reply", RailSection::Context, 1);
        let more = RailGroup::new(Icon::Ellipsis, "More", vec![RailItem::new(Icon::Copy, "Copy", "", Some(Msg::Go))]);
        let height = fixed_height(SizeClass::Wide, HEAD) + size::rail_button();
        let groups =
            arrange(vec![reply, save, mute], more, height, SizeClass::Wide, RailMode::Collapsed, HEAD, Msg::Rail);
        assert_eq!(names(&groups), ["Reply", "More", "Save"], "Save parked after More");
        assert!(groups[2].parked && !groups[1].parked);
        let more = &groups[1];
        assert_eq!((more.hidden, more.overflow), (2, 2));
        let rows: Vec<String> = more.items.iter().map(|item| item.label.to_string()).collect();
        assert_eq!(rows, ["Save", "Mute…", "Copy"]);
        assert!(more.items[0].opens_menu && !more.items[1].opens_menu);
        assert_eq!(more.items[0].on_press, Some(Msg::Rail(RailEvent::Open(2))), "opens the parked card");
    }

    /// Designer review of #899, K5: a single item that opens a choice ends in "…", one that acts at once
    /// and one already ending in "…" keep their words; "More" shows no key.
    #[test]
    fn a_button_that_opens_a_choice_ends_in_an_ellipsis() {
        let follow = RailItem::new(Icon::CalendarClock, "Follow up", "S", Some(Msg::Go)).opens_menu();
        let follow = RailGroup::new(Icon::CalendarClock, "Follow up", vec![follow]);
        assert_eq!(words(&follow, true, true), ("Follow up…".to_owned(), "S"));
        let task =
            RailGroup::new(Icon::ListTodo, "Task…", vec![RailItem::new(Icon::ListTodo, "Task…", "T", Some(Msg::Go))]);
        assert_eq!(words(&task, true, true), ("Task…".to_owned(), "T"));
        assert_eq!(words(&group("Fetch", RailSection::App, 4), true, false), ("Fetch".to_owned(), ""));
        let more = RailGroup::new(Icon::Ellipsis, "More", vec![RailItem::new(Icon::Copy, "Copy", "C", Some(Msg::Go))])
            .in_section(RailSection::More);
        assert_eq!(words(&more, false, true), ("More".to_owned(), ""));
    }

    /// Designer review of #899, P1: "+n" keeps at least 13 from the window's edge in every class and
    /// stands on a neutral surface plainly lighter than the rail, not in the accent.
    #[test]
    fn the_hidden_count_is_a_neutral_badge_clear_of_the_edge() {
        // In from the edge as far as the rail's other content, its right end right of the icon's
        // centre – at the icon's top right in both widths – and above the dots in the icon's middle.
        assert_eq!(badge_inset(), 13.0);
        for class in [SizeClass::Wide, SizeClass::Narrow] {
            let column = column_width(class);
            assert!(column - badge_inset() > column / 2.0, "{class:?}: at the icon's right");
        }
        let bottom = space::xs() + typo::line_height(typo::micro());
        assert!(bottom < size::rail_button() / 2.0, "the pill ends above the dots");
        let theme = theme::theme();
        let p = palette(&theme);
        assert_ne!(badge_fill(&p), p.accent);
        assert!(badge_fill(&p).r > p.bg.r + 0.1, "lighter than the rail");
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
        let groups = arrange(vec![draft], more, 900.0, SizeClass::Wide, RailMode::Collapsed, HEAD, Msg::Rail);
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
            let groups = arrange(groups, more.clone(), 400.0, SizeClass::Wide, mode, HEAD, Msg::Rail);
            let _: Element<'_, Msg> = interaction_rail(Rail {
                groups: groups.clone(),
                mode,
                class: SizeClass::Wide,
                active: Some(0),
                on_event: |_| Msg::Go,
                toggle: RailToggle::On(Msg::Go),
                head: HEAD,
                ai: Some(Msg::Go),
                ai_open: mode == RailMode::Expanded,
                titles: ["Mail".to_owned(), "This mail".to_owned()],
            });
            let anchor = Anchor::new();
            for group in groups {
                let scroll = FlyoutScroll { max_height: 400.0, more_below: None, on_scroll: |_| Msg::Go };
                let _: Element<'_, Msg> = flyout(group, &anchor, Msg::Go, SizeClass::Wide, mode, scroll);
            }
        }
    }
}
