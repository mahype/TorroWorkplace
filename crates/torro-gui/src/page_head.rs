//! The header of a window as [`crate::shell::shell`] takes it ([`Head`]), and the one of a page in a medium or narrow
//! window that makes room for the page's name ([`PageHead`], issue #1054): the control centre and the settings inside
//! the apps share it, so both follow the same rule.
//!
//! The rule (the designer's rounds 1 and 2 of #1063): a page's name gives way last and never breaks inside a word. In
//! this order the header frees room: the section's menu shows its icon alone, the step between goes, the menu goes, the
//! top row leaves the app's title out, and the page's buttons move to a second row under the title, at its right end.
//! Only then the name breaks on two lines, between words; where it still is not whole, the settings button follows the
//! page's buttons down.
//!
//! What a header holds depends on the row it lies in – its zoom, the app's title, the settings button –, which only the
//! shell knows. So a [`PageHead`] is laid out by the shell, not by its caller: the zoom is then always the window's.

use iced::widget::{Column, Container, Row, Space, row};
use iced::{Alignment, Element};

use crate::icon::{self, Icon};
use crate::layout::SizeClass;
use crate::shell::{self, HeadPlace};
use crate::theme::{self, size, space};
use crate::typo;
use crate::widgets::{self, Anchor, Tone};

/// The header of a [`crate::shell::Shell`]: a row of controls as before (`From` a widget), or one the shell lays out
/// for its row ([`PageHead`]).
pub struct Head<'a, M>(Kind<'a, M>);

enum Kind<'a, M> {
    Row(Element<'a, M>),
    Page(Box<PageHead<'a, M>>),
    Untitled(Element<'a, M>),
}

/// A header laid out for its row.
pub(crate) struct Laid<'a, M> {
    /// The row beside the panel button.
    pub(crate) row: Element<'a, M>,
    /// The page's buttons where they moved under the title.
    pub(crate) below: Vec<Element<'a, M>>,
    /// Whether the top row names the app.
    pub(crate) titled: bool,
    /// The settings button stands behind `below` too, not at the end of the top row.
    pub(crate) settings_below: bool,
}

impl<'a, M: Clone + 'a> Head<'a, M> {
    /// `row` in a top row that leaves the app's title out: for a header whose own title needs that room.
    pub fn untitled(row: impl Into<Element<'a, M>>) -> Self {
        Head(Kind::Untitled(row.into()))
    }

    pub(crate) fn lay(self, place: &HeadPlace) -> Laid<'a, M> {
        match self.0 {
            Kind::Row(row) => Laid { row, below: Vec::new(), titled: true, settings_below: false },
            Kind::Untitled(row) => Laid { row, below: Vec::new(), titled: false, settings_below: false },
            Kind::Page(page) => page.lay(place),
        }
    }
}

impl<'a, M> From<Element<'a, M>> for Head<'a, M> {
    fn from(row: Element<'a, M>) -> Self {
        Head(Kind::Row(row))
    }
}

impl<'a, M: 'a> From<Row<'a, M>> for Head<'a, M> {
    fn from(row: Row<'a, M>) -> Self {
        Head(Kind::Row(row.into()))
    }
}

impl<'a, M: 'a> From<Column<'a, M>> for Head<'a, M> {
    fn from(column: Column<'a, M>) -> Self {
        Head(Kind::Row(column.into()))
    }
}

impl<'a, M: 'a> From<Container<'a, M>> for Head<'a, M> {
    fn from(container: Container<'a, M>) -> Self {
        Head(Kind::Row(container.into()))
    }
}

impl<'a, M: 'a> From<Space> for Head<'a, M> {
    fn from(space: Space) -> Self {
        Head(Kind::Row(space.into()))
    }
}

impl<'a, M> From<PageHead<'a, M>> for Head<'a, M> {
    fn from(page: PageHead<'a, M>) -> Self {
        Head(Kind::Page(Box::new(page)))
    }
}

/// The header of a page in a medium ("‹ [☁ Accounts ▾] › Built-in › a page") or narrow window ("‹ [a page ▾]").
pub struct PageHead<'a, M> {
    /// The arrow before the path: its tooltip and where it leads; `None` on a main page, which leads nowhere back.
    pub back: Option<(&'static str, M)>,
    /// Where the section's menu hangs.
    pub anchor: Anchor,
    /// What opens the section's menu.
    pub menu: M,
    /// The section's icon and name, for a medium window.
    pub section: (Icon, String),
    /// The step between the section and the page (the tab the page belongs to), and where it leads.
    pub parent: Option<(String, M)>,
    /// The page's name.
    pub name: String,
    /// The page's buttons, left to right.
    pub actions: Vec<Element<'a, M>>,
    /// How wide they are together, without the gaps between them.
    pub actions_width: f32,
    /// How wide the content below is: the window beside its sidebar or rail.
    pub content: f32,
}

/// What a [`PageHead`] shows in the room it has ([`plan`]).
#[derive(Debug, Clone, PartialEq)]
struct Plan {
    /// The top row names the app.
    titled: bool,
    /// The section's menu before the page, medium only: whole, or its icon alone.
    menu: Option<MenuForm>,
    /// The step between them stays.
    parent: bool,
    /// The buttons stand in a second row under the title.
    below: bool,
    /// The settings button stands there too.
    settings_below: bool,
    /// The page's name.
    lines: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum MenuForm {
    Whole,
    Icon,
}

/// The words of a path a [`plan`] measures.
struct Words<'w> {
    /// The arrow stands before them.
    arrow: bool,
    section: &'w str,
    parent: Option<&'w str>,
    name: &'w str,
}

/// How wide a step of a path is: its words and the room of [`widgets::path_step`] at their sides.
fn step_width(words: &str, level: typo::Level) -> f32 {
    (typo::text_width(words, level) + 2.0 * space::xs()).ceil()
}

/// Whether `lines` of `name` show all of it.
fn whole(lines: &[String], name: &str) -> bool {
    lines.join(" ") == name
}

/// What of the path fits: `room` is the header's inner room with the app's title in the top row (its first argument)
/// and with the settings button at the row's end (its second), `buttons` how many buttons the page has and how wide they are, `two` whether the row holds two lines.
fn plan(
    class: SizeClass,
    room: impl Fn(bool, bool) -> f32,
    words: &Words<'_>,
    buttons: (usize, f32),
    two: bool,
) -> Plan {
    let (count, width) = buttons;
    // The bar: the arrow, the path and, before buttons beside it, what pushes them right; a gap between each two.
    let arrow = if words.arrow { size::control_sm() + space::s() } else { 0.0 };
    let free = |titled: bool, below: bool, settings: bool| {
        let beside = if below || count == 0 { 0.0 } else { (count + 1) as f32 * space::s() + width };
        (room(titled, settings) - arrow - beside).max(0.0)
    };
    // The name where nothing else is left to give: beside the settings button, or without it where only that makes the
    // name whole. `frame` is what stands around it.
    let last = |level: typo::Level, frame: f32, below: bool| {
        let lines =
            |settings| widgets::head_name(words.name, level, (free(false, below, settings) - frame).max(0.0), two);
        let beside = lines(true);
        if whole(&beside, words.name) {
            return (beside, false);
        }
        let alone = lines(false);
        if whole(&alone, words.name) { (alone, true) } else { (beside, false) }
    };
    if class != SizeClass::Medium {
        // Narrow: the page alone in the menu button, never with the app's title.
        let frame = widgets::path_menu_frame(false);
        let needed = (frame + typo::text_width(words.name, typo::body())).ceil();
        let below = count > 0 && needed > free(false, false, true);
        let (lines, settings_below) = last(typo::body(), frame, below);
        return Plan { titled: false, menu: None, parent: false, below, settings_below, lines };
    }
    let level = typo::body_strong();
    let name = step_width(words.name, level);
    let chevron = icon::SIZE_SM + 2.0 * space::xs();
    let menu_width = |menu: Option<MenuForm>| match menu {
        Some(MenuForm::Whole) => widgets::path_menu_width(true, words.section) + chevron,
        Some(MenuForm::Icon) => widgets::path_menu_icon_width() + chevron,
        None => 0.0,
    };
    let parent_width = words.parent.map_or(0.0, |parent| step_width(parent, typo::body()) + chevron);
    let one_line = |titled, menu, parent, below| {
        let lines = vec![words.name.to_string()];
        Plan { titled, menu, parent, below, settings_below: false, lines }
    };
    let has_parent = words.parent.is_some();
    let steps = [
        one_line(true, Some(MenuForm::Whole), has_parent, false),
        one_line(true, Some(MenuForm::Icon), has_parent, false),
        one_line(true, Some(MenuForm::Icon), false, false),
        one_line(true, None, false, false),
        one_line(false, None, false, false),
        one_line(false, None, false, count > 0),
    ];
    let fits = |plan: &Plan| {
        let parent = if plan.parent { parent_width } else { 0.0 };
        menu_width(plan.menu) + parent + name <= free(plan.titled, plan.below, true)
    };
    steps.into_iter().find(fits).unwrap_or_else(|| {
        let below = count > 0;
        let (lines, settings_below) = last(level, 2.0 * space::xs(), below);
        Plan { titled: false, menu: None, parent: false, below, settings_below, lines }
    })
}

impl<'a, M: Clone + 'a> PageHead<'a, M> {
    fn plan(&self, place: &HeadPlace) -> Plan {
        let words = Words {
            arrow: self.back.is_some(),
            section: &self.section.1,
            parent: self.parent.as_ref().map(|(name, _)| name.as_str()),
            name: &self.name,
        };
        let room = |titled, settings| place.room(self.content, titled, settings);
        plan(place.class, room, &words, (self.actions.len(), self.actions_width), widgets::two_lines_fit(place.zoom))
    }

    fn lay(self, place: &HeadPlace) -> Laid<'a, M> {
        let plan = self.plan(place);
        let PageHead { back, anchor, menu, section: (icon, section), parent, name, actions, .. } = self;
        let cut = !whole(&plan.lines, &name);
        let title: Element<'a, M> = if place.class == SizeClass::Medium {
            let mut path = row![].spacing(space::xs()).align_y(Alignment::Center);
            path = match plan.menu {
                Some(MenuForm::Whole) => {
                    let label = widgets::path_menu_label(&section);
                    path.push(widgets::path_menu_button(&anchor, Some(icon), label, menu)).push(chevron())
                }
                // Never a stump of the name: the icon and ▾, the name in the tooltip.
                Some(MenuForm::Icon) => {
                    let button = widgets::path_menu_button(&anchor, Some(icon), "", menu);
                    path.push(widgets::with_tooltip(button, section)).push(chevron())
                }
                None => path,
            };
            if let Some((step, up)) = parent.filter(|_| plan.parent) {
                path = path.push(widgets::path_step(step, Some(up))).push(chevron());
            }
            let words = widgets::head_lines(plan.lines, typo::body_strong(), theme::text);
            let words = iced::widget::container(words).padding([0.0, space::xs()]);
            path.push(if cut { widgets::with_tooltip(words, name) } else { words.into() }).into()
        } else {
            let words = widgets::head_lines(plan.lines, typo::body(), theme::text);
            let button = widgets::menu_button_with(&anchor, None, Some(words), menu, Tone::Text);
            if cut { widgets::with_tooltip(button, name) } else { button }
        };
        let arrow = back.map(|(label, back)| widgets::icon_button(Icon::ChevronLeft, label, Some(back)));
        let (beside, below) = if plan.below { (Vec::new(), actions) } else { (actions, Vec::new()) };
        let row: Element<'a, M> = match beside.is_empty() {
            // Nothing to push right, so no gap for it.
            true => row(arrow).push(title).spacing(space::s()).align_y(Alignment::Center).into(),
            false => shell::header_bar(arrow, title, beside),
        };
        Laid { row, below, titled: plan.titled, settings_below: plan.settings_below }
    }
}

/// The chevron between two steps of a path.
fn chevron<'a, M: 'a>() -> Element<'a, M> {
    widgets::toned(Icon::ChevronRight, icon::SIZE_SM, Tone::Text3)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shell::TopRow;
    use iced::widget::space as blank;
    use iced::{Point, Size};
    use torro_core::AppId;

    #[derive(Debug, Clone, PartialEq)]
    enum Msg {
        Back,
        Menu,
        Add,
        Settings,
        Other,
    }

    const ADD: &str = "Add file type…";

    fn page<'a>(name: &str, content: f32) -> PageHead<'a, Msg> {
        PageHead {
            back: Some(("Back", Msg::Back)),
            anchor: Anchor::new(),
            menu: Msg::Menu,
            section: (Icon::Cloud, "MCP connections".to_string()),
            parent: Some(("Built-in".to_string(), Msg::Other)),
            name: name.to_string(),
            actions: vec![widgets::text_button(None, ADD, crate::style::button::secondary, Some(Msg::Add))],
            actions_width: widgets::text_button_width(false, ADD),
            content,
        }
    }

    fn place(class: SizeClass, zoom: f32) -> HeadPlace {
        HeadPlace { class, zoom, rail: false, settings: true }
    }

    /// A step of the order the header gives way in: larger is later.
    fn step(plan: &Plan) -> u8 {
        match plan {
            Plan { lines, .. } if lines.len() > 1 => 6,
            Plan { below: true, .. } => 5,
            Plan { titled: false, .. } => 4,
            Plan { menu: None, .. } => 3,
            Plan { parent: false, .. } => 2,
            Plan { menu: Some(MenuForm::Icon), .. } => 1,
            _ => 0,
        }
    }

    /// The designer's rounds 1 and 2 of #1063: from wide to tight the header gives way in one order, every step comes
    /// up, and the name is whole at each of them – on two lines only where the buttons moved down before.
    #[test]
    fn a_medium_header_gives_way_in_one_order_and_the_name_last() {
        let words = Words {
            arrow: true,
            section: "MCP connections",
            parent: Some("Built-in"),
            name: "Previews of large files",
        };
        let (mut last, mut seen) = (0, Vec::new());
        for room in (150..900).rev() {
            let room = |titled: bool, _: bool| room as f32 - if titled { 120.0 } else { 0.0 };
            let plan = plan(SizeClass::Medium, room, &words, (1, 110.0), true);
            assert_eq!(plan.lines.join(" "), words.name, "whole: {plan:?}");
            assert!(step(&plan) >= last, "never back: {plan:?} after step {last}");
            last = step(&plan);
            if seen.last() != Some(&last) {
                seen.push(last);
            }
        }
        assert_eq!(seen, [0, 1, 2, 3, 4, 5, 6]);
    }

    /// Narrow: the buttons move under the title as soon as the name has no line beside them, and before it breaks.
    #[test]
    fn a_narrow_header_moves_the_buttons_down_before_the_name_breaks() {
        let plan_at = |name, room: f32, buttons| {
            let words = Words { arrow: true, section: "MCP connections", parent: None, name };
            plan(SizeClass::Narrow, |_, settings| if settings { room - 40.0 } else { room }, &words, buttons, true)
        };
        let roomy = plan_at("File previews", 440.0, (1, 110.0));
        assert_eq!((roomy.below, roomy.lines.len(), roomy.titled), (false, 1, false));
        let tight = plan_at("File previews", 280.0, (1, 110.0));
        assert_eq!((tight.below, tight.lines.len()), (true, 1), "{tight:?}");
        let tighter = plan_at("Previews of large files", 240.0, (1, 110.0));
        assert_eq!((tighter.below, tighter.lines.len()), (true, 2), "{tighter:?}");
        assert!([&roomy, &tight, &tighter].iter().all(|plan| !plan.settings_below), "the settings stay");
        let lone = plan_at("Notifications", 200.0, (0, 0.0));
        assert_eq!((lone.below, lone.settings_below, whole(&lone.lines, "Notifications")), (false, true, true));
        let hopeless = plan_at("Notifications", 120.0, (0, 0.0));
        // Without the arrow (a main page) its room is the name's.
        let words = Words { arrow: false, section: "", parent: None, name: "Notifications" };
        let main = plan(SizeClass::Narrow, |_, settings| if settings { 160.0 } else { 200.0 }, &words, (0, 0.0), true);
        assert!(!main.settings_below && whole(&main.lines, "Notifications"), "{main:?}");
        assert!(!hopeless.settings_below && !whole(&hopeless.lines, "Notifications"), "moving would not help");
    }

    /// The row keeps its points while the window zooms, so the same page has less room at a larger zoom: the plan
    /// follows the zoom of the row it lies in.
    #[test]
    fn the_plan_follows_the_zoom_of_the_row() {
        let name = "Previews of large files";
        let at = |zoom| page(name, 390.0 / zoom).plan(&place(SizeClass::Narrow, zoom));
        assert_eq!(at(1.0).lines.join(" "), name);
        assert_eq!(at(1.25).lines.len(), 1, "from 110 % on the row holds one line");
        assert!(widgets::two_lines_fit(1.0) && !widgets::two_lines_fit(1.1));
    }

    /// Laid out in the shell: the buttons stand under the title, the surface of the last one ends 16 before the edge,
    /// and the page's name is whole in the top row – at 430 and 125 % only because the settings button moved as well.
    #[test]
    fn the_second_row_ends_sixteen_before_the_edge() {
        let _one = crate::shell::tests::one_simulator();
        let name = "Dateivorschauen";
        for (width, zoom) in [(480.0, 1.0), (390.0, 1.0), (430.0, 1.25)] {
            let content: f32 = width / zoom;
            let build = || {
                let top = TopRow::new(zoom, Msg::Other)
                    .title(AppId::WORKPLACE)
                    .sidebar("Show sidebar", Msg::Other)
                    .settings(Msg::Settings);
                let head = page(name, content);
                crate::shell::shell(SizeClass::Narrow, blank(), head, blank().height(iced::Fill), None).top_row(top)
            };
            let plan = page(name, content).plan(&place(SizeClass::Narrow, zoom));
            assert!(plan.below && plan.lines == [name], "{width} at {zoom}: {plan:?}");
            let view: Element<'_, Msg> = build().into();
            let mut ui = iced_test::Simulator::with_size(crate::settings(), Size::new(content, 400.0), view);
            let title = ui.find(name).expect("the name whole on one line").bounds();
            let button = ui.find(ADD).expect("the button's words").bounds();
            let row = crate::shell::top_row_height(zoom);
            assert_eq!(plan.settings_below, zoom > 1.0, "{width} at {zoom}");
            assert!(title.y + title.height <= row, "{title:?} in the top row");
            assert!(button.y >= row, "{button:?} under it");
            // The rightmost point that presses it is the right edge of its surface.
            let presses = |x: f32| {
                let view: Element<'_, Msg> = build().into();
                let mut ui = iced_test::Simulator::with_size(crate::settings(), Size::new(content, 400.0), view);
                ui.point_at(Point::new(x, button.center_y()));
                ui.simulate(iced_test::simulator::click());
                let last = if plan.settings_below { Msg::Settings } else { Msg::Add };
                ui.into_messages().any(|message| message == last)
            };
            let right = content - space::l();
            assert!(presses(right - 0.5) && !presses(right + 0.5), "{width} at {zoom}: 16 to the edge");
        }
    }
}
