//! The calendar window: state, navigation, loading and saving, and the Linear-style frame around
//! the views (sidebar with the small month, header bar, view menu). The views (`views/`) and the
//! editor (`editor.rs`) only render and report clicks as [`Message`]s.
//!
//! The window size picks the layout ([`layout::of`], design skill section 6): mini and strip are
//! glances without any frame (`views::glance`); narrow shows a week as one day under the week
//! strip, the radar under it too, and a month as the agenda; medium and wide show the chosen view. State (view, date,
//! selection, open editor) survives every change of size.
//!
//! An event (a click on it, "New event", a click on an empty slot) opens in the side panel
//! (`torro_gui::panel`, U.4): beside the view in the wide layout, where it takes the place of the
//! properties column ("Up next"), and over the view otherwise; the open event is outlined in the
//! views. The editor has no Save button: it hands out saves as it changes, and while typed text
//! waits to be saved a one-second timer sends `Flush` ([`AUTOSAVE`]). Escape closes an open menu
//! or the drawer first, then the settings while they cover the content area, then whatever is open
//! in the panel, then the panel.
//!
//! In the wide layout the sidebar collapses to a rail of icons (U.2: panel button at its top or
//! `[`, remembered in `ui.json`); the rail leaves out the small month. The medium layout always
//! shows the rail, whose panel button opens the full sidebar as a drawer.
//!
//! The night of the timeline and the radar is the suite's setting (`Settings::night`, task K.27):
//! fetched at start and on every tick like the appearance, so a change elsewhere arrives. A
//! double-click on a moon (or "Nights" in the header while there is no night) opens the floating
//! card "Night" with "From" and "Until" on the quarter hour, "Save" and "No night"; saving sends
//! `Request::SetSetting` with the key `night` (the demo keeps it in the process).
//!
//! The working hours (`Settings::working_hours`, task K.33) come with the night, from the same
//! answer of the core, so a change elsewhere arrives on the next tick; day, week, timeline and radar
//! draw them as a thin line. They are set only behind the gear.
//!
//! Settings (task S.19, `docs/settings.md`): the gear turns the content area into four sections
//! – Calendars ([`torro_settings_ui::collections`], `Role::Calendar`), Reminders, Night and Working
//! hours ([`torro_settings_ui::calendar`]) – and back ([`App::toggle_settings`]). They are shown by the
//! library's [`Host`], which talks to the core through [`App::settings_backend`]; the sidebar
//! stays, and a click there that shows the calendar again closes the settings
//! ([`App::leave_settings`]). `--settings <section>` opens the window with them open. Accounts
//! (Nextcloud and mail) is a section of its own since issue #410 ([`Host::with_accounts`]); the
//! start without an account offers both providers, and a button opens Accounts with the add-account
//! dialog ([`App::add_account`]), never the control centre.

use std::collections::{HashMap, HashSet};
use std::fmt;
use std::sync::Arc;
use std::time::{Duration, Instant};

use chrono::{Datelike, Duration as Days, Local, NaiveDate, NaiveDateTime, NaiveTime};
use iced::theme::Mode;
use iced::widget::space as blank;
use iced::widget::{column, container, responsive, row, stack, svg};
use iced::{Alignment, Color, Element, Rectangle, Size, Subscription, Task, Theme};
use torro_core::AppId;
use torro_core::i18n::{tr, trf};
use torro_core::settings::{Maps, Night, Quarter, WorkingHours};
use torro_core::timing;
use torro_gui::connect::{self, Connect};
use torro_gui::datetime::{format_long_date, month_name, to_local, to_utc, week_start};
use torro_gui::design::{self, Follow};
use torro_gui::icon::{self, Icon};
use torro_gui::layout::{self, SizeClass};
use torro_gui::links;
use torro_gui::panel::{self, PanelMode};
use torro_gui::shell::{self, Cover, SidebarMode, Surface, Switcher, TitleButtons, TopRow};
use torro_gui::source::Source;
use torro_gui::split::{self, Limits, Split, SplitEvent};
use torro_gui::theme::{self, Appearance, palette, size, space};
use torro_gui::ui_state::{self, UiState};
use torro_gui::widgets::{
    self, Align, Anchor, Dropdown, DropdownEvent, Mark, MenuItem, MenuSection, Placement, Trail, collection_color,
};
use torro_gui::zoom::{self, Zoom};
use torro_gui::{style, typo};
use torro_pim::account::account_of;
use torro_pim::demo::DemoSource;
use torro_pim::model::{Geo, SeriesScope};
use torro_pim::{AccountState, Collection, Event, EventTime, PimAccount, PimSource};
use torro_settings_ui::accounts::Group;
use torro_settings_ui::calendar::End;
use torro_settings_ui::{Backend as SettingsBackend, Host, Outcome, Page, Section, calendar, collections};

use crate::editor::{self, Editor};
use crate::views::{self, Item, ViewData, glance, mini_month, short_date, timeline, week_strip};

/// The views.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CalView {
    Day,
    Week,
    Month,
    Agenda,
    Timeline,
    /// The next twelve hours on a clock face (`views::radar`).
    Radar,
}

impl CalView {
    const ALL: [CalView; 6] =
        [CalView::Day, CalView::Week, CalView::Month, CalView::Agenda, CalView::Timeline, CalView::Radar];

    fn label(self) -> &'static str {
        match self {
            CalView::Day => tr("Day"),
            CalView::Week => tr("Week"),
            CalView::Month => tr("Month"),
            CalView::Agenda => tr("Agenda"),
            CalView::Timeline => tr("Timeline"),
            CalView::Radar => tr("Radar"),
        }
    }

    /// The icon in the sidebar and the view menu (`calendar.html`).
    fn icon(self) -> Icon {
        match self {
            CalView::Day => Icon::CalendarDays,
            CalView::Week => Icon::CalendarRange,
            CalView::Month => Icon::Calendar,
            CalView::Agenda => Icon::List,
            CalView::Timeline => Icon::ChartGantt,
            CalView::Radar => Icon::Radar,
        }
    }

    /// The key that switches to the view ([`shortcut`]), shown as a key hint.
    fn key(self) -> &'static str {
        match self {
            CalView::Day => "D",
            CalView::Week => "W",
            CalView::Month => "M",
            CalView::Agenda => "A",
            // T alone goes to today.
            CalView::Timeline => "⇧T",
            CalView::Radar => "R",
        }
    }
}

/// The view the narrow layout shows for the chosen `view`: a week or the timeline as one day (under
/// the week strip), a month as the agenda; seven columns, a film strip of days or a month grid do
/// not fit 360–600 px. Every other layout shows the chosen view.
fn shown_in(view: CalView, class: SizeClass) -> CalView {
    match (class, view) {
        (SizeClass::Narrow, CalView::Week) => CalView::Day,
        (SizeClass::Narrow, CalView::Timeline) => CalView::Day,
        (SizeClass::Narrow, CalView::Month) => CalView::Agenda,
        _ => view,
    }
}

/// Mini and strip: displays without header, sidebar, menus or dialogs.
fn is_glance(class: SizeClass) -> bool {
    matches!(class, SizeClass::Mini | SizeClass::Strip)
}

/// Whether `message` means the content area is to show the calendar again (task S.19): a click
/// in the sidebar (a view, a calendar, the small month, another app) or a shortcut that only
/// makes sense on the calendar's own view, none of which exist while the settings are open.
fn shows_calendar(message: &Message) -> bool {
    matches!(
        message,
        Message::SetView(_)
            | Message::ToggleCollection(_)
            | Message::GoTo(_)
            | Message::MiniMonth(_)
            | Message::NewEvent { .. }
            | Message::NewEventHere
            | Message::OpenEvent(_)
            | Message::ShowDay(_)
            | Message::ComingPage(_)
            | Message::Switcher(_)
            | Message::OpenApp(_)
    )
}

/// The menus that open over the window; at most one at a time.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Menu {
    /// "Week ▾" in the header (every size since issue #543): the views and the calendars.
    View,
}

/// The settings of this window (task S.19): Calendars (which the suite shows, grouped by
/// account, and each shown one's reminder kind), Reminders, Night and Working hours.
/// [`Section::id`] is what `--settings <id>` takes.
const SETTINGS_SECTIONS: [Section; 4] = [
    Section { id: "calendars", icon: Icon::Calendar, label: "Calendars" },
    Section { id: "reminders", icon: Icon::Bell, label: "Reminders" },
    Section { id: "night", icon: Icon::Moon, label: "Night" },
    Section { id: "working-hours", icon: Icon::Clock, label: "Working hours" },
];

/// The providers of accounts this app uses, behind its gear under Accounts (issue #410): the
/// suite's accounts stay one for every app, and these are the ones whose calendars and lists it
/// shows.
const ACCOUNT_PROVIDERS: [Group; 2] = [Group::Nextcloud, Group::Mail];

/// The kinds of account the start without an account offers, one button each (issue #410): the
/// providers under Accounts, Nextcloud first.
const CONNECT_KINDS: [&str; 2] = ["nextcloud", "mail"];

/// What one load of the settings needs: Calendars reads every account
/// ([`collections::wanted`]); the other sections need only the suite-wide settings, already
/// part of it.
fn settings_wanted() -> Vec<torro_ipc::Request> {
    collections::wanted()
}

/// What a section of the settings reported, combined over all of them.
#[derive(Debug, Clone, PartialEq)]
pub enum SettingsMessage {
    Calendars(collections::Message),
    Reminders(calendar::reminders::Message),
    Night(calendar::night::Message),
    WorkingHours(calendar::working_hours::Message),
}

/// The settings in the content area while they are open: the library's [`Host`] with
/// [`SETTINGS_SECTIONS`], and which dropdown of Reminders, Night or Working hours is open (issue
/// #554); everything else the sections show comes straight from [`Host::data`].
struct SettingsPane {
    host: Host,
    sections: SettingsSections,
}

/// The state of the sections that keep one: the open dropdown of each page.
#[derive(Debug, Default)]
struct SettingsSections {
    reminders: calendar::reminders::State,
    night: calendar::night::State,
    working_hours: calendar::working_hours::State,
}

/// [`torro_settings_ui::Backend`] for a window on the core: one request, one answer over the
/// socket, an error answer as its message for people. The host never calls [`torro_ipc::client`]
/// itself, so a visual check with `--demo` cannot reach it (`torro_settings_ui`'s own doc).
struct CoreSettings {
    socket: std::path::PathBuf,
}

impl SettingsBackend for CoreSettings {
    fn call(&self, request: torro_ipc::Request) -> torro_settings_ui::Answer {
        let socket = self.socket.clone();
        Box::pin(async move {
            match torro_ipc::client::call(&socket, &request).await {
                Ok(torro_ipc::Response::Error { message, .. }) => Err(message),
                Ok(answer) => Ok(answer),
                Err(err) => Err(err.to_string()),
            }
        })
    }

    /// The answer as the core gave it, a refusal with its code (issue #410, `Backend::ask`).
    fn ask(&self, request: torro_ipc::Request) -> torro_settings_ui::Answer {
        let socket = self.socket.clone();
        Box::pin(async move { torro_ipc::client::call(&socket, &request).await.map_err(|err| err.to_string()) })
    }
}

/// "Open Tasks" at the foot of the sidebar, while the tasks app is `installed` (issue #408); `None`
/// without it, and the entry is left out.
fn tasks_jump(installed: impl Fn(AppId) -> bool) -> Option<Message> {
    installed(AppId::TASKS).then_some(Message::OpenApp(AppId::TASKS.binary))
}

/// What a section of the settings returned, as the host hands it to the app.
fn settings_update(
    sections: &mut SettingsSections,
    message: SettingsMessage,
    data: &torro_settings_ui::Data,
) -> torro_settings_ui::Action<()> {
    match message {
        SettingsMessage::Calendars(message) => collections::update(message),
        SettingsMessage::Reminders(message) => calendar::reminders::update(&mut sections.reminders, message),
        SettingsMessage::Night(message) => calendar::night::update(&mut sections.night, message, data),
        SettingsMessage::WorkingHours(message) => {
            calendar::working_hours::update(&mut sections.working_hours, message, data)
        }
    }
}

/// The page of the section with this id: Calendars shows [`collections::Role::Calendar`]; an id
/// no section has (there is none today) shows it too, like the host only ever asking for one of
/// [`SETTINGS_SECTIONS`].
fn settings_page<'a>(
    sections: &'a SettingsSections,
    data: &'a torro_settings_ui::Data,
    section: &str,
) -> Page<'a, SettingsMessage> {
    match section {
        "reminders" => {
            wrap(Page::new(calendar::reminders::view(&sections.reminders, data)), SettingsMessage::Reminders)
        }
        "night" => wrap(Page::new(calendar::night::view(&sections.night, data)), SettingsMessage::Night),
        "working-hours" => {
            wrap(Page::new(calendar::working_hours::view(&sections.working_hours, data)), SettingsMessage::WorkingHours)
        }
        _ => wrap(Page::new(collections::page(data, collections::Role::Calendar)), SettingsMessage::Calendars),
    }
}

/// The open dropdown of the section with this id, over the window (issue #554).
fn settings_overlay<'a>(
    sections: &'a SettingsSections,
    data: &'a torro_settings_ui::Data,
    section: &str,
) -> Option<Element<'a, SettingsMessage>> {
    match section {
        "reminders" => {
            calendar::reminders::overlay(&sections.reminders, data).map(|layer| layer.map(SettingsMessage::Reminders))
        }
        "night" => calendar::night::overlay(&sections.night, data).map(|layer| layer.map(SettingsMessage::Night)),
        "working-hours" => calendar::working_hours::overlay(&sections.working_hours, data)
            .map(|layer| layer.map(SettingsMessage::WorkingHours)),
        _ => None,
    }
}

/// What Escape means in the open section before it closes the settings: close its open dropdown.
/// `None` lets the settings close. Only the section that shows counts: a dropdown left open behind
/// another section must not take Escape.
fn settings_escape(pane: &SettingsPane) -> Option<SettingsMessage> {
    let sections = &pane.sections;
    match pane.host.current().id {
        "reminders" => calendar::reminders::escape(&sections.reminders).map(SettingsMessage::Reminders),
        "night" => calendar::night::escape(&sections.night).map(SettingsMessage::Night),
        "working-hours" => calendar::working_hours::escape(&sections.working_hours).map(SettingsMessage::WorkingHours),
        _ => None,
    }
}

/// One section's page with its messages wrapped in [`SettingsMessage`].
fn wrap<'a, M: 'a>(page: Page<'a, M>, into: fn(M) -> SettingsMessage) -> Page<'a, SettingsMessage> {
    page.map(into)
}

/// A state the window can start in (`--demo --open <state>`), so that every state can be
/// photographed from a script without clicking: the four views, the editor, the menus and the
/// forced loading, empty and error states.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Open {
    Day,
    Week,
    Month,
    Agenda,
    Timeline,
    Radar,
    /// The side panel with the first event that is not part of a series.
    Editor,
    /// The side panel with a new event.
    EditorNew,
    /// The side panel with an event of a read-only calendar. The demo has none, so the first event
    /// that is not part of a series opens as if its calendar were read-only.
    EditorReadOnly,
    /// The side panel with an occurrence of a series (task TE.7): the first one of the demo's daily
    /// standup, with the band "Changes apply to".
    EditorSeries,
    /// The timeline with the night's card open under "Nights" in the header.
    Night,
    /// The view menu ("Week ▾"), in the header of every size (issue #543).
    Menu,
    /// The sidebar drawer of the medium and narrow layouts.
    Drawer,
    /// The error state with its "Retry".
    Error,
    /// No events at all.
    Empty,
    /// The loading state, kept for good.
    Loading,
}

impl Open {
    const ALL: [(&'static str, Open); 16] = [
        ("day", Open::Day),
        ("week", Open::Week),
        ("month", Open::Month),
        ("agenda", Open::Agenda),
        ("timeline", Open::Timeline),
        ("radar", Open::Radar),
        ("editor", Open::Editor),
        ("editor-new", Open::EditorNew),
        ("editor-read-only", Open::EditorReadOnly),
        ("editor-series", Open::EditorSeries),
        ("night", Open::Night),
        ("menu", Open::Menu),
        ("drawer", Open::Drawer),
        ("error", Open::Error),
        ("empty", Open::Empty),
        ("loading", Open::Loading),
    ];

    /// The view this state shows, for the view states.
    fn view(self) -> Option<CalView> {
        match self {
            Open::Day => Some(CalView::Day),
            Open::Week => Some(CalView::Week),
            Open::Month => Some(CalView::Month),
            Open::Agenda => Some(CalView::Agenda),
            Open::Timeline | Open::Night => Some(CalView::Timeline),
            Open::Radar => Some(CalView::Radar),
            _ => None,
        }
    }
}

/// The start parameters of the window besides `--demo` (which [`Source`] reads):
///
/// - `--open <state>`: start in this [`Open`] state; needs `--demo`.
/// - `--appearance light|dark|system`: use this appearance in this process instead of the stored
///   one. Nothing is stored.
/// - `--design <id>`, `--font <id>`, `--color-scheme <id>`: draw with this design, font or colour scheme (task L.22, each from its own folder) instead of the standard (task L.3); needs `--demo`.
///   An id that is not a valid pack is refused with the valid ones.
/// - `--now <YYYY-MM-DDTHH:MM>`: a fixed "now" (and demo data around its day), for pictures that
///   can be made again; needs `--demo`.
/// - `--settings <section>`: open the window with its settings in the content area, at this
///   section (task S.19); works without `--demo` too.
/// - `--event=<uid>`: start on the week of this event with it open in the side panel (issue #797), as the core
///   passes it for `apps.open_app` with an `event:` target; works without `--demo` too.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Launch {
    pub open: Option<Open>,
    pub appearance: Option<Appearance>,
    pub now: Option<NaiveDateTime>,
    pub design: Option<String>,
    /// `--font <id>` (task L.22): draw with this font instead of the stored one; needs `--demo`.
    pub font: Option<String>,
    /// `--color-scheme <id>` (task L.22): draw with this colour scheme instead of the stored one;
    /// needs `--demo`.
    pub color_scheme: Option<String>,
    pub settings: Option<String>,
    /// `--event=<uid>` (issue #797): the iCalendar UID of the event to start on. The first load looks for it in the
    /// days the core caches ([`SEEK_BACK_DAYS`], [`SEEK_AHEAD_DAYS`]); found, the week of its next occurrence opens
    /// with it chosen, otherwise the window starts as without it. Taken once.
    pub event: Option<String>,
}

/// The longest uid `--event` takes, as `torrotasks --task`.
const EVENT_MAX: usize = 1000;

/// How far back and ahead of today the first load looks for the event of `--event`: the days the core caches
/// (`pim.rs` of `torroworkplace`), so the core answers from its cache.
const SEEK_BACK_DAYS: i64 = 90;
const SEEK_AHEAD_DAYS: i64 = 365;

/// Why the start parameters were refused; `main` prints it and exits with 64, as `ctl` does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LaunchError {
    /// `--open` and friends without a value.
    MissingValue(&'static str),
    /// A value the flag does not know, with the list of valid ones.
    UnknownValue { flag: &'static str, value: String, valid: String },
    /// `--open` or `--now` without `--demo`: they only make sense on sample data.
    NeedsDemo(&'static str),
    /// `--now` is not a date and time like `2026-10-12T10:30`.
    BadNow(String),
    /// `--event` with an empty uid, one with control characters or longer than [`EVENT_MAX`] bytes.
    BadEvent(String),
}

impl fmt::Display for LaunchError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LaunchError::MissingValue(flag) => write!(f, "{flag} needs a value"),
            LaunchError::UnknownValue { flag, value, valid } => {
                write!(f, "unknown value {value:?} for {flag}; valid values: {valid}")
            }
            LaunchError::NeedsDemo(flag) => write!(f, "{flag} only works together with --demo"),
            LaunchError::BadNow(value) => {
                write!(f, "--now expects YYYY-MM-DDTHH:MM, e.g. 2026-10-12T10:30; got {value:?}")
            }
            LaunchError::BadEvent(value) => write!(f, "--event takes an event's uid, not {value:?}"),
        }
    }
}

impl std::error::Error for LaunchError {}

/// The value of `--flag value` or `--flag=value`; `None` when the flag is not there.
fn flag_value<'a>(args: &'a [String], flag: &'static str) -> Result<Option<&'a str>, LaunchError> {
    let mut words = args.iter();
    while let Some(word) = words.next() {
        if word == flag {
            return words.next().map(|value| Some(value.as_str())).ok_or(LaunchError::MissingValue(flag));
        }
        if let Some(value) = word.strip_prefix(flag).and_then(|rest| rest.strip_prefix('=')) {
            return Ok(Some(value));
        }
    }
    Ok(None)
}

impl Launch {
    /// `--design`, `--font` and `--color-scheme` for `design::start` (task L.22).
    pub fn forced(&self) -> design::Forced {
        design::Forced { design: self.design.clone(), font: self.font.clone(), color_scheme: self.color_scheme.clone() }
    }

    /// Reads the start parameters from `args` (the words after the program name). Words it does
    /// not know are left to others (`--demo`).
    pub fn parse(args: &[String]) -> Result<Launch, LaunchError> {
        let demo = args.iter().any(|arg| arg == "--demo");
        let unknown = |flag, value: &str, valid: Vec<&str>| LaunchError::UnknownValue {
            flag,
            value: value.to_owned(),
            valid: valid.join(", "),
        };
        let open = match flag_value(args, "--open")? {
            None => None,
            Some(_) if !demo => return Err(LaunchError::NeedsDemo("--open")),
            Some(word) => match Open::ALL.iter().find(|(name, _)| *name == word) {
                Some(&(_, open)) => Some(open),
                None => return Err(unknown("--open", word, Open::ALL.iter().map(|(name, _)| *name).collect())),
            },
        };
        let appearance = match flag_value(args, "--appearance")? {
            None => None,
            Some("light") => Some(Appearance::Light),
            Some("dark") => Some(Appearance::Dark),
            Some("system") => Some(Appearance::System),
            Some(other) => return Err(unknown("--appearance", other, vec!["light", "dark", "system"])),
        };
        let now = match flag_value(args, "--now")? {
            None => None,
            Some(_) if !demo => return Err(LaunchError::NeedsDemo("--now")),
            Some(word) => Some(
                NaiveDateTime::parse_from_str(word, "%Y-%m-%dT%H:%M").map_err(|_| LaunchError::BadNow(word.into()))?,
            ),
        };
        // `--design`, `--font` and `--color-scheme` each take the valid ids of their own folder (task L.22).
        let part = |flag: &'static str, part: design::Part| -> Result<Option<String>, LaunchError> {
            match flag_value(args, flag)? {
                None => Ok(None),
                Some(_) if !demo => Err(LaunchError::NeedsDemo(flag)),
                Some(id) if design::is_choice(part, id) => Ok(Some(id.to_owned())),
                Some(id) => {
                    let valid = design::choices(part);
                    Err(unknown(flag, id, valid.iter().map(String::as_str).collect()))
                }
            }
        };
        let design = part("--design", design::Part::Design)?;
        let font = part("--font", design::Part::Font)?;
        let color_scheme = part("--color-scheme", design::Part::ColorScheme)?;
        // The app's own sections, and the suite's, which it shows without the main application
        // (issue #408).
        let sections = [
            &SETTINGS_SECTIONS[..],
            &torro_settings_ui::account_sections(&ACCOUNT_PROVIDERS, false),
            &torro_settings_ui::outside::sections(AppId::CALENDAR),
            &torro_settings_ui::suite_sections(&SETTINGS_SECTIONS),
        ]
        .concat();
        let settings = match flag_value(args, "--settings")? {
            None => None,
            Some(word) if sections.iter().any(|section| section.id == word) => Some(word.to_owned()),
            Some(word) => {
                return Err(unknown("--settings", word, sections.iter().map(|section| section.id).collect()));
            }
        };
        let event = match flag_value(args, "--event")? {
            None => None,
            Some(uid) if uid.is_empty() || uid.len() > EVENT_MAX || uid.chars().any(char::is_control) => {
                return Err(LaunchError::BadEvent(uid.into()));
            }
            Some(uid) => Some(uid.to_owned()),
        };
        Ok(Launch { open, appearance, now, design, font, color_scheme, settings, event })
    }

    /// The data source: demo data around the fixed day with `--now`, else what
    /// [`Source::from_args`] makes of `args`.
    pub fn source(&self, args: &[String]) -> Source {
        match self.now {
            Some(now) => Source::Demo(Arc::new(DemoSource::new(now.date()))),
            None => Source::from_args(args.iter().cloned()),
        }
    }
}

/// The text of the forced error state.
const DEMO_ERROR: &str = "the server did not answer (demo)";

/// Days the agenda shows from its anchor on.
const AGENDA_DAYS: i64 = 30;

/// Days the timeline shows from its anchor on (after the day before it), and its step for ‹ ›.
const TIMELINE_DAYS: i64 = 7;

/// How long typing rests before the editor saves it (as in the task detail).
const AUTOSAVE: Duration = Duration::from_secs(1);

/// The open card "Night": where it floats and the times picked so far.
#[derive(Debug, Clone, Copy, PartialEq)]
struct NightCard {
    /// The moon it came from, on the canvas of the timeline or the radar; `None`: under "Nights"
    /// in the header.
    at: Option<Rectangle>,
    from: Quarter,
    to: Quarter,
}

pub struct App {
    source: Source,
    /// The start parameters; `open` also keeps the forced states (error, empty, loading) alive.
    launch: Launch,
    /// The one-time part of `launch.open` (the editor) has been done.
    opened: bool,
    /// Until the core answered at the start ([`Message::CoreReady`], issue #206): the timer waits too,
    /// so it cannot show an error for a core that is still starting.
    waiting: bool,
    now: NaiveDateTime,
    /// The chosen view. The narrow layout may show another one ([`App::shown`]); this one comes
    /// back when the window is wider again.
    view: CalView,
    /// The date the view is built around.
    anchor: NaiveDate,
    /// How far the radar's dial is turned from the start of the anchor's day, in minutes
    /// (negative: back; `views::radar::start`). Window state like a scroll position: kept while
    /// other views are shown, back to 0 whenever the day changes.
    turn: i64,
    /// The first day of the radar's mini radars (`views::radar::coming_page`): the day after the
    /// anchor at first, it stays while the anchor moves within it, and its ‹ › browse it.
    coming: NaiveDate,
    account: Option<AccountState>,
    /// Every account behind the data, for grouping the calendars in the sidebar (task M1.3).
    accounts: Vec<PimAccount>,
    /// Accounts whose calendars the sidebar has folded away. Window state, nothing is stored.
    folded: HashSet<String>,
    connect: Connect,
    collections: Vec<Collection>,
    hidden: HashSet<String>,
    events: Vec<Event>,
    loading: bool,
    /// Events have been loaded once; until then the body shows the loading state.
    loaded: bool,
    error: Option<String>,
    /// The open menu, if any.
    menu: Option<Menu>,
    /// The sidebar drawer of the medium and narrow layouts is open.
    drawer: bool,
    /// The sidebar the user chose for the wide layout, kept in `ui.json`.
    sidebar: SidebarMode,
    /// Whether the properties column of the wide layout ("Up next" beside the day, the radar's days)
    /// shows (issue #601), kept in `ui.json`.
    right_column: bool,
    /// The widths the person dragged (issue #604), kept in `ui.json` for the whole app.
    widths: Widths,
    /// The first of the month the small month in the sidebar shows. Follows the anchor, but its
    /// own arrows browse it without moving the main view.
    mini_month: NaiveDate,
    /// The window size, for the size class ([`layout::of`]). Kept from the window events rather
    /// than read in `iced::widget::responsive`, so `update` sees a change of layout and can
    /// scroll the time grid back to the morning (the new widget tree loses its scroll position).
    size: Size,
    /// The event open in the side panel.
    editor: Option<Editor>,
    /// Counts the editors opened. Every save carries the count of its editor, so an answer that
    /// arrives after the panel moved on to another event does not reach the new editor.
    edits: u64,
    /// The time grid has been scrolled to the morning once; it only exists after the first load.
    scrolled: bool,
    appearance: Appearance,
    system_mode: Mode,
    /// The suite-wide zoom (Ctrl + Plus / Minus / 0), the factor of the whole window.
    zoom: Zoom,
    /// Follows the design pack the suite settings name (task L.3).
    design: Follow,
    /// The timeline's unfolded nights and scroll position (window state, nothing is stored).
    timeline: timeline::State,
    /// The suite's night, for the timeline and the radar (`Settings::night`).
    night: Night,
    /// A save of the night is on its way; fetched values from before it are not applied.
    night_saving: bool,
    /// The card "Night", while it is open.
    night_card: Option<NightCard>,
    /// Which dropdown of the night's card is open, "From" or "Until" (issue #554).
    night_menus: Dropdown<End>,
    /// The suite's working hours, a line in day, week, timeline and radar
    /// (`Settings::working_hours`).
    working_hours: WorkingHours,
    /// The settings in the content area, while they are open (task S.19).
    settings: Option<SettingsPane>,
    /// What the settings showed when they last closed, for the next time they open (issue #394):
    /// they are there at once with it and update in place.
    settings_memory: torro_settings_ui::Memory,
    /// The suite's maps settings for the editor (task TE.8); `None` until read. The demo has no core
    /// and shows maps on, with its own places and map ([`App::search_places`], [`App::editor_map`]).
    maps: Option<Maps>,
}

/// The key in `ui.json` of the expanded sidebar's width (issue #604).
const SIDE_KEY: &str = "sidebar";
/// The key of the properties column's width.
const PROPS_KEY: &str = "props";
/// The key of the width of the event's panel beside the view.
const PANEL_KEY: &str = "panel";
/// The window's key for the right column shown or hidden (issue #601, [`ui_state::right_column_from`]).
const RIGHT_COLUMN_KEY: &str = "calendar";

/// The widths the person dragged (issue #604), one [`Split`] for each divider, for the whole app.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
struct Widths {
    side: Split,
    props: Split,
    panel: Split,
}

#[derive(Debug, Clone)]
pub enum Message {
    /// The free top row (or the band of a window without it) was pressed: drag the window (see
    /// [`shell::TopRow`], [`shell::titlebar`]).
    DragWindow,
    /// Another start of the calendar asked for this window (issue #279, [`torro_gui::instance`]):
    /// bring it to the front.
    Raise,
    /// The core answered at the start, or did not within `CORE_START_WAIT` (issue #206): the first
    /// load follows either way.
    CoreReady,
    AccountLoaded(Result<Vec<PimAccount>, String>),
    /// An account's title in the sidebar: fold or unfold its calendars.
    ToggleAccount(String),
    Connect(connect::Message),
    Loaded(Result<(Vec<Collection>, Vec<Event>), String>),
    SetView(CalView),
    /// ‹ or ←: one view-length back (the radar: a day).
    Prev,
    /// › or →: one view-length ahead (the radar: a day).
    Next,
    /// "Today", T, the radar's "Back to now": today, and the radar back at now.
    Today,
    /// The radar's dial (wheel, drag, ↑ ↓): turn it this many minutes later (negative: earlier).
    Turn(i64),
    Refresh,
    /// The error state's "Retry": ask for the account again, or reload the events.
    Retry,
    ToggleCollection(String),
    /// The tools at the top of the sidebar: search and "New".
    Switcher(Switcher),
    /// "Open Tasks ↗" at the foot of the sidebar: start or raise the app with this binary through the
    /// core (`Request::OpenApp`).
    OpenApp(&'static str),
    /// Open `Menu`, or close it when it is open.
    ToggleMenu(Menu),
    /// Close the open menu and the drawer (click beside them).
    CloseMenu,
    /// Escape: closes the open menu or drawer, else what is open in the side panel, else the panel.
    Escape,
    /// Open or close the sidebar drawer (medium and narrow layouts).
    ToggleDrawer,
    /// The panel button at the top of the sidebar, or `[`: collapses or expands the sidebar (wide),
    /// opens or closes the drawer (medium, narrow).
    ToggleSidebar,
    /// The switch `panel-right` of the top row (issue #601): shows or hides the properties column and
    /// remembers it.
    ToggleRightColumn,
    /// Whether the properties column shows, remembered in `ui.json`, loaded at start (none: not
    /// chosen yet, shown).
    StoredRightColumn(Option<bool>),
    /// The view state stored in `ui.json`, loaded at start.
    UiState(UiState),
    /// The handle at the edge of the expanded sidebar (issue #604).
    SidebarWidth(SplitEvent),
    /// The divider before the properties column (the day, the radar).
    PropsWidth(SplitEvent),
    /// The divider before the event's panel beside the view.
    PanelWidth(SplitEvent),
    /// The widths stored in `ui.json`, loaded at start.
    StoredWidths(HashMap<String, f32>),
    /// From the small month: show `date` in the current view.
    GoTo(NaiveDate),
    /// The small month's arrows: browse it by this many months.
    MiniMonth(i32),
    /// The ‹ › of the radar's "Coming days": browse its mini radars by this many weeks, the radar
    /// staying on its day.
    ComingPage(i64),
    /// The settings button in the top row (issue #459): the settings take the content area, or
    /// give it back to the calendar (task S.19).
    ToggleSettings,
    /// One of the settings' own messages ([`Host`]).
    SettingsHost(torro_settings_ui::host::Message),
    /// What a widget of the open settings section reported.
    SettingsPage(SettingsMessage),
    /// The core answered `calendar.preview_reminder` (task ER2.3).
    Previewed(Result<(), String>),
    /// The core answered `Request::OpenApp`.
    AppOpened(Result<(), String>),
    /// The window has this size (at start and after every resize).
    Resized(Size),
    /// From a view: create an event on `date`, at `time` (`None`: all-day or no slot).
    NewEvent {
        date: NaiveDate,
        time: Option<NaiveTime>,
    },
    /// From a view: open `App::events[index]`.
    OpenEvent(usize),
    /// From the month view: switch to the day view of `date`.
    ShowDay(NaiveDate),
    Editor(editor::Message),
    /// Keyboard: a new event on the shown day at 09:00.
    NewEventHere,
    /// The answer to a save of the editor with this count ([`App::edits`]): the event as stored and
    /// how many changed occurrences of its series the core reset (task TE.7). Boxed: an event with
    /// its series and people is far larger than every other message.
    Saved(u64, Result<Box<(Event, u32)>, String>),
    Deleted(Result<(), String>),
    /// A link of the editor was handed to the browser (issue #126).
    LinkOpened(Result<(), String>),
    Tick,
    /// The desktop's light/dark preference (once at start, then whenever it changes).
    SystemMode(Mode),
    /// The appearance stored in the suite settings; an error keeps the one we have.
    Appearance(Result<Appearance, String>),
    /// The zoom keys, the stored zoom and its badge.
    Zoom(zoom::Message),
    /// The design pack stored in the suite settings, and its fonts loaded.
    Design(design::Message),
    /// The timeline's scroll position, wheel and nights.
    Timeline(timeline::Change),
    /// A double-click on a moon (`at`: its place on the canvas) or "Nights" in the header without
    /// a night (`at: None`): open the card "Night". `fold`: the night the first click unfolded.
    EditNight {
        fold: Option<NaiveDate>,
        at: Option<Rectangle>,
    },
    /// "From" in the card.
    NightFrom(Quarter),
    /// "Until" in the card.
    NightTo(Quarter),
    /// "Save" in the card: the picked times become the night.
    SaveNight,
    /// "No night" in the card.
    NoNight,
    /// ✕, Escape or a click beside the card.
    CloseNight,
    /// A dropdown of the card, "From" or "Until", opened, closed or was searched (issue #554).
    NightMenus(DropdownEvent<End>),
    /// The night and the working hours stored in the suite settings; an error keeps the ones we
    /// have.
    Night(Result<(Night, WorkingHours), String>),
    /// The core answered a save of the night.
    NightSaved(Result<(), String>),
    /// The maps settings (task TE.8), read when the editor opens and on every tick while it is
    /// open; an error keeps the ones we have.
    Maps(Result<Maps, String>),
    /// The answer to a place search of the editor opened as `edits` (task TE.8), for this text.
    Places(u64, String, Result<Vec<torro_ipc::Place>, editor::PlaceFailure>),
    /// The map of this point for the editor opened as `edits`, drawn dark or not; `None` when it
    /// could not be had (task TE.8).
    Map(u64, Geo, bool, Option<iced::widget::image::Handle>),
}

/// Keyboard shortcuts while nothing lies over the window (the side panel beside the view does
/// not count): N new event, T today, ←/→ back/forward, D/W/M/A/R and Shift + T the views, `[` the
/// sidebar. Keys a text input already used are ignored. The radar adds ↑ ↓ ([`radar_shortcut`]).
fn shortcut(event: iced::Event, status: iced::event::Status, _window: iced::window::Id) -> Option<Message> {
    use iced::keyboard::{Event as Key, Key as Name, key::Named};
    if status == iced::event::Status::Captured {
        return None;
    }
    let iced::Event::Keyboard(Key::KeyPressed { key, modifiers, .. }) = event else { return None };
    if shell::is_sidebar_key(&key, modifiers) {
        return Some(Message::ToggleSidebar);
    }
    if modifiers.control() || modifiers.alt() || modifiers.logo() {
        return None;
    }
    match key.as_ref() {
        Name::Named(Named::ArrowLeft) => Some(Message::Prev),
        Name::Named(Named::ArrowRight) => Some(Message::Next),
        Name::Character(c) => match c {
            "n" => Some(Message::NewEventHere),
            // Iced reports the key without Shift, so Shift + T arrives as "t".
            "t" if modifiers.shift() => Some(Message::SetView(CalView::Timeline)),
            "t" => Some(Message::Today),
            "d" => Some(Message::SetView(CalView::Day)),
            "w" => Some(Message::SetView(CalView::Week)),
            "m" => Some(Message::SetView(CalView::Month)),
            "a" => Some(Message::SetView(CalView::Agenda)),
            "r" => Some(Message::SetView(CalView::Radar)),
            _ => None,
        },
        _ => None,
    }
}

/// The radar's own keys, listened to only while it is shown: ↑ turns the dial an hour earlier,
/// ↓ an hour later (as the wheel: down is later). The other views leave the arrows to scrolling.
fn radar_shortcut(event: iced::Event, status: iced::event::Status, _window: iced::window::Id) -> Option<Message> {
    use iced::keyboard::{Event as Key, Key as Name, key::Named};
    if status == iced::event::Status::Captured {
        return None;
    }
    let iced::Event::Keyboard(Key::KeyPressed { key, modifiers, .. }) = event else { return None };
    if modifiers.control() || modifiers.alt() || modifiers.logo() || modifiers.shift() {
        return None;
    }
    match key.as_ref() {
        Name::Named(Named::ArrowUp) => Some(Message::Turn(-views::radar::HOUR_STEP)),
        Name::Named(Named::ArrowDown) => Some(Message::Turn(views::radar::HOUR_STEP)),
        _ => None,
    }
}

impl App {
    pub fn new(source: Source, launch: Launch) -> (App, Task<Message>) {
        let now = launch.now.unwrap_or_else(|| Local::now().naive_local());
        let open = launch.open;
        let zoom = Zoom::for_source(&source);
        let design = Follow::for_source(&source);
        let mut app = App {
            source,
            now,
            view: open.and_then(Open::view).unwrap_or(CalView::Week),
            anchor: now.date(),
            turn: 0,
            coming: now.date() + Days::days(1),
            account: None,
            accounts: Vec::new(),
            folded: HashSet::new(),
            connect: Connect,
            collections: Vec::new(),
            hidden: HashSet::new(),
            events: Vec::new(),
            loading: true,
            loaded: false,
            error: None,
            menu: match open {
                Some(Open::Menu) => Some(Menu::View),
                _ => None,
            },
            drawer: matches!(open, Some(Open::Drawer)),
            sidebar: SidebarMode::default(),
            right_column: true,
            widths: Widths::default(),
            mini_month: mini_month::shift(now.date(), 0),
            size: torro_gui::window(AppId::CALENDAR).size,
            editor: None,
            edits: 0,
            scrolled: false,
            appearance: Appearance::System,
            system_mode: Mode::None,
            zoom,
            design,
            launch,
            opened: false,
            waiting: true,
            timeline: timeline::State::default(),
            night: Night::DEFAULT,
            night_saving: false,
            night_card: None,
            night_menus: Dropdown::default(),
            working_hours: WorkingHours::DEFAULT,
            settings: None,
            settings_memory: torro_settings_ui::Memory::default(),
            maps: None,
        };
        if app.source.is_demo() {
            app.maps = Some(Maps { enabled: true, ..Maps::default() });
        }
        // The size, and the traffic lights onto the title band's line (U.11).
        let size = Task::batch([
            iced::window::latest().and_then(iced::window::size).map(Message::Resized),
            torro_gui::place_traffic_lights(),
        ]);
        // The demo stores nothing and reads no widths of the user's: its pictures stay the same.
        let widths = if app.source.is_demo() {
            Task::none()
        } else {
            Task::batch([
                ui_state::load_splits_task(AppId::CALENDAR).map(Message::StoredWidths),
                ui_state::load_right_column_task(AppId::CALENDAR, RIGHT_COLUMN_KEY.to_owned())
                    .map(Message::StoredRightColumn),
            ])
        };
        let mut tasks = vec![
            ui_state::load_task(AppId::CALENDAR).map(Message::UiState),
            widths,
            // The first load waits for a core that is still starting (issue #206).
            {
                let source = app.source.clone();
                Task::perform(async move { source.ready().await }, |_| Message::CoreReady)
            },
            app.fetch_appearance(),
            app.fetch_night(),
            app.zoom.fetch().map(Message::Zoom),
            app.design.fetch().map(Message::Design),
            iced::system::theme().map(Message::SystemMode),
            size,
        ];
        // `--settings <section>`: the window opens with the settings in its content area.
        if let Some(section) = app.launch.settings.clone() {
            tasks.push(app.open_settings(Some(&section)));
        }
        (app, Task::batch(tasks))
    }

    pub fn title(&self) -> String {
        trf("Calendar · {heading}", &[("heading", &self.heading())])
    }

    pub fn subscription(&self) -> Subscription<Message> {
        // Faster while waiting for a sign-in in the browser.
        let every = if self.connected() { Duration::from_secs(60) } else { Duration::from_secs(2) };
        let tick = iced::time::every(every).map(|_| Message::Tick);
        let system = torro_gui::theme::system_mode_changes().map(Message::SystemMode);
        let resize = iced::window::resize_events().map(|(_, size)| Message::Resized(size));
        // Zoom keys work everywhere, glance views and open panels included.
        // The design pack polls the core every 2 s itself and wakes the window only for a change.
        let design = self.design.subscription().map(Message::Design);
        // A second start of the calendar brings this window to the front (issue #279), in every size.
        let raise = torro_gui::instance::subscription().map(|()| Message::Raise);
        let mut all = vec![system, resize, self.zoom.subscription().map(Message::Zoom), design, raise];
        if !self.waiting {
            all.push(tick);
        }
        // Mini and strip are displays: no keys, nothing open to close.
        if !is_glance(self.class()) {
            // Over the view the panel is all there is to work with; beside it the view still is.
            // The settings (task S.19) cover the content area the same way: its own widgets take
            // the keys, not the calendar's.
            let over =
                (self.editor.is_some() && panel::mode_for(self.class()) == PanelMode::Over) || self.settings.is_some();
            if !over {
                all.push(iced::event::listen_with(shortcut));
                if self.shown() == CalView::Radar {
                    all.push(iced::event::listen_with(radar_shortcut));
                }
            }
            if self.menu.is_some()
                || self.drawer
                || self.editor.is_some()
                || self.night_card.is_some()
                || self.settings.is_some()
            {
                all.push(widgets::escape().map(|()| Message::Escape));
            }
        }
        // Only while typed text waits to be saved, so an idle panel costs nothing.
        if self.editor.as_ref().is_some_and(Editor::wants_autosave) {
            all.push(iced::time::every(AUTOSAVE).map(|_| Message::Editor(editor::Message::Flush)));
        }
        // A download under Settings › Accounts asks how far it is (issue #410).
        if let Some(pane) = &self.settings {
            all.push(pane.host.subscription().map(Message::SettingsHost));
        }
        // A drag ends wherever the button is released (`split::release`); only while one runs.
        if self.widths.side.dragging {
            all.push(split::release().map(|()| Message::SidebarWidth(SplitEvent::Release)));
        }
        if self.widths.props.dragging {
            all.push(split::release().map(|()| Message::PropsWidth(SplitEvent::Release)));
        }
        if self.widths.panel.dragging {
            all.push(split::release().map(|()| Message::PanelWidth(SplitEvent::Release)));
        }
        Subscription::batch(all)
    }

    /// The Iced theme: the appearance of `--appearance`, else the stored one, with "System"
    /// following the desktop.
    pub fn theme(&self) -> Theme {
        theme::for_appearance(self.launch.appearance.unwrap_or(self.appearance), self.system_mode)
    }

    /// The factor the whole window draws at (`.scale_factor` in `main`): the suite-wide zoom.
    pub fn scale_factor(&self) -> f32 {
        self.zoom.factor()
    }

    /// Asks the core for the stored appearance. Done on every tick, so a change in the control
    /// centre reaches the open window within a minute (two seconds while no account is set up).
    fn fetch_appearance(&self) -> Task<Message> {
        let source = self.source.clone();
        Task::perform(async move { theme::stored_appearance(&source).await }, Message::Appearance)
    }

    /// Asks the core for the stored night and working hours, like [`App::fetch_appearance`]: one
    /// answer holds both. The demo has no core and keeps the ones it has.
    fn fetch_night(&self) -> Task<Message> {
        let Source::Core(client) = &self.source else { return Task::none() };
        let socket = client.socket.clone();
        Task::perform(
            async move {
                match torro_ipc::client::call(&socket, &torro_ipc::Request::Settings).await {
                    Ok(torro_ipc::Response::Settings { settings }) => Ok((settings.night, settings.working_hours)),
                    Ok(other) => Err(format!("unexpected answer: {other:?}")),
                    Err(err) => Err(err.to_string()),
                }
            },
            Message::Night,
        )
    }

    /// Makes `night` the night of this window and sends it to the core (`settings.set_setting`,
    /// key `night`); the demo keeps it in the process.
    fn set_night(&mut self, night: Night) -> Task<Message> {
        self.night = night;
        let Source::Core(client) = &self.source else { return Task::none() };
        self.night_saving = true;
        let socket = client.socket.clone();
        let request = torro_ipc::Request::SetSetting { key: torro_ipc::SettingKey::Night, value: night.to_value() };
        Task::perform(
            async move {
                match torro_ipc::client::call(&socket, &request).await {
                    Ok(torro_ipc::Response::Ok) => Ok(()),
                    Ok(torro_ipc::Response::Error { message, .. }) => Err(message),
                    Ok(other) => Err(format!("unexpected answer: {other:?}")),
                    Err(err) => Err(err.to_string()),
                }
            },
            Message::NightSaved,
        )
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        // The sidebar stays while the settings are open; a click there that would show the
        // calendar again closes them first (task S.19, design skill "Wie es aussieht").
        if self.settings.is_some() && shows_calendar(&message) {
            self.leave_settings();
        }
        match message {
            Message::DragWindow => return torro_gui::drag_window(),
            Message::Raise => return torro_gui::instance::bring_to_front(),
            Message::CoreReady => {
                self.waiting = false;
                return self.fetch_account();
            }
            Message::AccountLoaded(Ok(accounts)) => {
                let was_connected = self.connected();
                // Only accounts that can hold calendars: GitHub alone is "No calendar account yet".
                self.account =
                    Some(torro_pim::account::combined_state_for(&accounts, torro_pim::CollectionKind::Events));
                self.accounts = accounts;
                if self.connected() && !was_connected {
                    return self.load();
                }
            }
            Message::AccountLoaded(Err(err)) => {
                self.loading = false;
                self.error = Some(load_failed(&err));
            }
            Message::Connect(message) => match self.connect.update(message) {
                // The account is connected in this app, behind its gear (issue #410); the polling in
                // `Tick` picks it up.
                connect::Action::Add(kind) => return self.add_account(&kind),
            },
            Message::Loaded(result) => {
                self.loading = false;
                match result {
                    Ok((collections, events)) => {
                        self.collections = collections;
                        self.events = events;
                        self.loaded = true;
                        self.error = None;
                        self.open_launched();
                        if let Some(sought) = self.open_sought_event() {
                            return sought;
                        }
                        if !self.scrolled {
                            self.scrolled = true;
                            return self.scroll_to_morning();
                        }
                    }
                    Err(err) => self.error = Some(load_failed(&err)),
                }
            }
            Message::SetView(view) => {
                if view != self.view {
                    // Another view goes away: a timeline coming up is a new scrollable.
                    self.timeline.forget_viewport();
                }
                self.view = view;
                self.close_menus();
                return self.load().chain(self.scroll_to_morning());
            }
            Message::Prev => return self.go_to(self.step(-1)),
            Message::Next => return self.go_to(self.step(1)),
            Message::Today => return self.go_to(self.now.date()),
            Message::Turn(minutes) => self.turn = views::radar::clamp_offset(self.turn + minutes),
            Message::GoTo(date) => {
                self.close_menus();
                return self.go_to(date);
            }
            Message::MiniMonth(months) => self.mini_month = mini_month::shift(self.mini_month, months),
            Message::ComingPage(weeks) => {
                self.coming += Days::days(views::radar::COMING_DAYS * weeks);
                return self.load();
            }
            Message::Retry => {
                self.error = None;
                if !self.connected() {
                    self.account = None;
                    return self.fetch_account();
                }
                return self.load();
            }
            Message::OpenApp(binary) => {
                self.close_menus();
                let source = self.source.clone();
                return Task::perform(async move { source.open_app(binary).await }, Message::AppOpened);
            }
            // The calendar has no search yet; the button only closes what is open.
            Message::Switcher(Switcher::Search) => self.close_menus(),
            Message::Switcher(Switcher::New) => {
                self.close_menus();
                return self.update(Message::NewEventHere);
            }
            Message::ToggleMenu(menu) => {
                self.menu = if self.menu == Some(menu) { None } else { Some(menu) };
            }
            Message::CloseMenu => self.close_menus(),
            Message::Escape => {
                // Innermost first: a menu, the drawer or the night's card, then the settings
                // (task S.19: none of its sections have a dialog or question of their own, so the
                // host closes them directly), then what is open in the side panel.
                //
                // The settings come before the editor, as in the tasks app: they cover the content
                // area, so an editor behind them is out of sight and keeps what it holds
                // ([`App::toggle_settings`]). Escape must act on what can be seen, not on the
                // hidden editor – a key that does nothing visible is a key that looks broken.
                if self.night_menus.open().is_some() {
                    // The dropdown of the card first; the card stays open.
                    self.night_menus.close();
                } else if self.menu.is_some() || self.drawer || self.night_card.is_some() {
                    self.close_menus();
                } else if let Some(message) = self.settings.as_ref().and_then(settings_escape) {
                    // A dropdown of the open section closes before the settings do (issue #554).
                    return self.update(Message::SettingsPage(message));
                } else if self.settings.is_some() {
                    // Through the host: an open section menu or a page's own menu closes first
                    // (review of #554), else the host answers `Outcome::Close`.
                    return self.update(Message::SettingsHost(torro_settings_ui::host::Message::Back));
                } else if self.editor.is_some() {
                    return self.update(Message::Editor(editor::Message::Escape));
                }
            }
            Message::ToggleDrawer => {
                self.menu = None;
                self.drawer = !self.drawer;
            }
            Message::ToggleSidebar => {
                if !shell::has_sidebar(self.class()) {
                    return self.update(Message::ToggleDrawer);
                }
                self.close_menus();
                self.sidebar = self.sidebar.toggled();
                // The demo stores nothing.
                if !self.source.is_demo() {
                    return ui_state::save_task(AppId::CALENDAR, UiState { sidebar: self.sidebar });
                }
            }
            Message::UiState(state) => self.sidebar = state.sidebar,
            Message::ToggleRightColumn => {
                self.right_column = !self.right_column;
                // The demo stores nothing.
                if !self.source.is_demo() {
                    let key = RIGHT_COLUMN_KEY.to_owned();
                    return ui_state::save_right_column_task(AppId::CALENDAR, key, self.right_column);
                }
            }
            Message::StoredRightColumn(stored) => {
                if let Some(shown) = stored {
                    self.right_column = shown;
                }
            }
            Message::SidebarWidth(event) => {
                let limits = self.sidebar_limits();
                return self.drag(SIDE_KEY, |widths| &mut widths.side, event, limits);
            }
            Message::PropsWidth(event) => {
                let limits = shell::props_limits(self.panes());
                return self.drag(PROPS_KEY, |widths| &mut widths.props, event, limits);
            }
            Message::PanelWidth(event) => {
                let limits = panel::beside_limits(self.panes());
                return self.drag(PANEL_KEY, |widths| &mut widths.panel, event, limits);
            }
            Message::StoredWidths(stored) => {
                self.widths.side.restore(stored.get(SIDE_KEY).copied());
                self.widths.props.restore(stored.get(PROPS_KEY).copied());
                self.widths.panel.restore(stored.get(PANEL_KEY).copied());
            }
            Message::ToggleSettings => return self.toggle_settings(),
            Message::SettingsHost(message) => {
                let Some(pane) = self.settings.as_mut() else { return Task::none() };
                let outcome = pane.host.update(message);
                return self.settings_outcome(outcome);
            }
            Message::SettingsPage(message) => {
                let outcome = {
                    let Some(pane) = self.settings.as_mut() else { return Task::none() };
                    let action = settings_update(&mut pane.sections, message, pane.host.data());
                    pane.host.act(action)
                };
                return self.settings_outcome(outcome);
            }
            // Nothing to show in the window: the other app either comes up or it does not.
            Message::AppOpened(Err(err)) => eprintln!("torrocalendar: cannot open the app: {err}"),
            Message::AppOpened(Ok(())) => {}
            Message::Resized(size) => {
                let before = self.class();
                self.size = size;
                // Another layout may need other days (the narrow day loads its week for the strip,
                // mini and strip load from today on), and it builds a different widget tree, in
                // which Iced drops the time grid's scroll position: load again and open the grid at
                // the morning instead of midnight.
                if self.class() != before && self.loaded {
                    return self.load().chain(self.scroll_to_morning());
                }
            }
            Message::Refresh => {
                // From the menu of a narrow window's "Day ▾" ([`App::view_menu`]).
                self.close_menus();
                let source = self.source.clone();
                let sync =
                    Task::perform(async move { source.sync().await.map_err(|e| e.to_string()) }, |_| Message::Tick);
                return sync.chain(self.load());
            }
            Message::ToggleAccount(id) => {
                if !self.folded.remove(&id) {
                    self.folded.insert(id);
                }
            }
            Message::ToggleCollection(id) => {
                if !self.hidden.remove(&id) {
                    self.hidden.insert(id);
                }
            }
            Message::NewEventHere => {
                let time = Some(NaiveTime::MIN + Days::hours(9));
                return self.update(Message::NewEvent { date: self.anchor, time });
            }
            Message::NewEvent { date, time } => {
                let draft = Editor::new_event(&self.writable_calendars(), date, time);
                // The title is what a new event needs first.
                return Task::batch([self.open_editor(draft), iced::widget::operation::focus(editor::TITLE_ID)]);
            }
            Message::OpenEvent(index) => {
                let Some(event) = self.events.get(index) else { return Task::none() };
                // A second click on the open event keeps what is typed.
                if self.editor.as_ref().and_then(Editor::event).is_some_and(|open| same_event(open, event)) {
                    return Task::none();
                }
                let editor = Editor::edit(event, &self.writable_calendars());
                return self.open_editor(editor);
            }
            Message::ShowDay(date) => {
                self.view = CalView::Day;
                return self.go_to(date);
            }
            Message::Editor(message) => {
                let Some(editor) = self.editor.as_mut() else { return Task::none() };
                let action = editor.update(message);
                let done = self.editor_action(action);
                // Picking a place gives the form coordinates: their map comes now.
                return Task::batch([done, self.editor_map()]);
            }
            Message::Saved(edit, result) => {
                let current = edit == self.edits;
                match result {
                    Ok(saved) => {
                        let (saved, reset) = *saved;
                        // The editor keeps editing on top of the stored version, with its new etag,
                        // and sends what was typed meanwhile.
                        let follow_up = match self.editor.as_mut() {
                            Some(editor) if current && editor.awaits(&saved) => editor.stored(&saved, reset),
                            _ => editor::Action::None,
                        };
                        return Task::batch([self.editor_action(follow_up), self.load()]);
                    }
                    Err(err) => {
                        if let Some(editor) = self.editor.as_mut().filter(|_| current) {
                            editor.save_failed();
                        }
                        self.error = Some(err);
                        // A conflict or a vanished event: the calendar shows what the server has now.
                        return self.load();
                    }
                }
            }
            Message::Deleted(result) => match result {
                Ok(()) => return self.load(),
                Err(err) => self.error = Some(trf("Delete failed: {error}", &[("error", &err)])),
            },
            // Like the other apps: a browser that cannot be started is only logged.
            Message::LinkOpened(Ok(())) => {}
            Message::LinkOpened(Err(err)) => eprintln!("torrocalendar: cannot open the link in a browser: {err}"),
            Message::Previewed(Ok(())) => {}
            Message::Previewed(Err(err)) => eprintln!("torrocalendar: cannot preview the reminder: {err}"),
            Message::Tick => {
                self.now = self.launch.now.unwrap_or_else(|| Local::now().naive_local());
                let appearance =
                    Task::batch([self.fetch_appearance(), self.fetch_night(), self.zoom.fetch().map(Message::Zoom)]);
                // The accounts come with every tick: one may have been added or removed.
                let accounts = self.fetch_account();
                if !self.connected() {
                    return Task::batch([appearance, accounts]);
                }
                if self.editor.is_none() {
                    return Task::batch([appearance, accounts, self.load()]);
                }
                // Maps turned on or off in the control centre reach the open editor.
                return Task::batch([appearance, accounts, self.fetch_maps()]);
            }
            // The editor's map follows the appearance (task TE.8).
            Message::SystemMode(mode) => {
                self.system_mode = mode;
                return self.editor_map();
            }
            Message::Appearance(Ok(appearance)) => {
                self.appearance = appearance;
                return self.editor_map();
            }
            // The core may be starting up; keep the colours we have.
            Message::Appearance(Err(_)) => {}
            // The canvases (week, timeline, radar) keep no cache: the next frame draws with the new
            // design, the task loads its fonts.
            Message::Design(message) => {
                if let Some(task) = self.design.update(message) {
                    return task.map(Message::Design);
                }
            }
            Message::Zoom(message) => {
                let before = self.zoom.factor();
                let task = self.zoom.update(message).map(Message::Zoom);
                if self.zoom.factor() == before {
                    return task;
                }
                // The window keeps its pixels, so its logical size changes with the zoom: at once
                // by arithmetic, then exactly from the window.
                self.size = zoom::rescale(self.size, before, self.zoom.factor());
                let size = iced::window::latest().and_then(iced::window::size).map(Message::Resized);
                return Task::batch([task, size]);
            }
            Message::Timeline(change) => {
                let (first, after) = self.range();
                return self.timeline.update(change, first, after, self.night);
            }
            Message::EditNight { fold, at } => {
                if let Some(evening) = fold {
                    let (first, after) = self.range();
                    let _ =
                        self.timeline.update::<Message>(timeline::Change::FoldNight(evening), first, after, self.night);
                }
                self.close_menus();
                self.night_card = Some(NightCard { at, from: self.night.from, to: self.night.to });
            }
            Message::NightFrom(from) => {
                self.night_menus.close();
                if let Some(card) = self.night_card.as_mut() {
                    card.from = from;
                }
            }
            Message::NightTo(to) => {
                self.night_menus.close();
                if let Some(card) = self.night_card.as_mut() {
                    card.to = to;
                }
            }
            Message::NightMenus(event) => {
                if self.night_menus.update(event) {
                    return iced::widget::operation::focus(widgets::DROPDOWN_SEARCH);
                }
            }
            Message::SaveNight => {
                let Some(card) = self.night_card.take() else { return Task::none() };
                return self.set_night(Night { from: card.from, to: card.to });
            }
            Message::NoNight => {
                let Some(card) = self.night_card.take() else { return Task::none() };
                return self.set_night(Night::none_at(card.from));
            }
            Message::CloseNight => {
                self.night_card = None;
                self.night_menus.close();
            }
            // While this window's own change is on its way, the stored night is the old one. The
            // working hours are only set behind the gear, never on their way from here.
            Message::Night(Ok((night, working))) => {
                self.working_hours = working;
                if !self.night_saving {
                    self.night = night;
                }
            }
            // Stale, or the core is starting up: keep the night we have.
            Message::Night(_) => {}
            Message::NightSaved(result) => {
                self.night_saving = false;
                if let Err(err) = result {
                    self.error = Some(trf("Save failed: {error}", &[("error", &err)]));
                    return self.fetch_night();
                }
            }
            Message::Maps(Ok(maps)) => {
                if let Some(editor) = self.editor.as_mut() {
                    editor.set_maps(maps.clone());
                }
                self.maps = Some(maps);
                return self.editor_map();
            }
            // The core may be starting up: keep the settings we have.
            Message::Maps(Err(_)) => {}
            Message::Places(edit, query, answer) => {
                if let Some(editor) = self.editor.as_mut().filter(|_| edit == self.edits) {
                    editor.places_found(&query, answer);
                }
            }
            Message::Map(edit, geo, dark, picture) => {
                if let Some(editor) = self.editor.as_mut().filter(|_| edit == self.edits) {
                    editor.map_loaded(geo, dark, picture);
                }
            }
        }
        Task::none()
    }

    /// Asks the core for the maps settings (task TE.8), for the editor. The demo keeps its own.
    fn fetch_maps(&self) -> Task<Message> {
        let Source::Core(client) = &self.source else { return Task::none() };
        let socket = client.socket.clone();
        Task::perform(
            async move {
                match torro_ipc::client::call(&socket, &torro_ipc::Request::Settings).await {
                    Ok(torro_ipc::Response::Settings { settings }) => Ok(settings.maps),
                    Ok(other) => Err(format!("unexpected answer: {other:?}")),
                    Err(err) => Err(err.to_string()),
                }
            },
            Message::Maps,
        )
    }

    /// Looks `query` up for the editor open now (the core's `search_places`, task TE.8). An error comes
    /// back by its code (`editor::PlaceFailure::from_code`: `unsupported` means maps are off), never in
    /// the core's English words. The demo suggests its fixed places and sends nothing.
    fn search_places(&self, query: String) -> Task<Message> {
        let edit = self.edits;
        let Source::Core(client) = &self.source else {
            return Task::done(Message::Places(edit, query, Ok(editor::demo_places())));
        };
        let socket = client.socket.clone();
        let request = torro_ipc::Request::SearchPlaces { query: query.clone(), near: None };
        Task::perform(
            async move {
                match torro_ipc::client::call(&socket, &request).await {
                    Ok(torro_ipc::Response::Places { places }) => Ok(places),
                    Ok(torro_ipc::Response::Error { code, .. }) => Err(editor::PlaceFailure::from_code(&code)),
                    Ok(_) => Err(editor::PlaceFailure::Other),
                    Err(_) => Err(editor::PlaceFailure::NoAnswer),
                }
            },
            move |answer| Message::Places(edit, query.clone(), answer),
        )
    }

    /// Fetches the map the editor asks for, if it asks (task TE.8, [`Editor::map_wanted`]): the
    /// core's `map_preview` in the darkness the window is drawn in. A map that cannot be had comes
    /// back as `None`. The demo draws a sketch in the window's colours and sends nothing.
    fn editor_map(&mut self) -> Task<Message> {
        let theme = self.theme();
        let dark = theme.extended_palette().is_dark;
        let Some(geo) = self.editor.as_mut().and_then(|editor| editor.map_wanted(dark)) else { return Task::none() };
        let edit = self.edits;
        let Source::Core(client) = &self.source else {
            return Task::done(Message::Map(edit, geo, dark, Some(editor::demo_map(&theme))));
        };
        let socket = client.socket.clone();
        let request =
            torro_ipc::Request::MapPreview { geo, width: editor::MAP_WIDTH, height: editor::MAP_HEIGHT, dark };
        Task::perform(
            async move {
                match torro_ipc::client::call(&socket, &request).await {
                    Ok(torro_ipc::Response::Image { png }) => {
                        use base64::Engine as _;
                        let bytes = base64::engine::general_purpose::STANDARD.decode(png).ok()?;
                        Some(iced::widget::image::Handle::from_bytes(bytes))
                    }
                    _ => None,
                }
            },
            move |picture| Message::Map(edit, geo, dark, picture),
        )
    }

    /// The window with the zoom badge over it. The shell brings its top row (issue #459); the views
    /// without it (signing in, loading, the glance) keep the band.
    pub fn view(&self) -> Element<'_, Message> {
        let content = self.zoom.view(self.content());
        if self.has_top_row() {
            return widgets::ctrl_guard(content);
        }
        let (surface, cover) = (self.surface(), self.cover());
        let buttons = TitleButtons::none();
        widgets::ctrl_guard(shell::titlebar(content, self.zoom.factor(), surface, cover, buttons, Message::DragWindow))
    }

    /// Whether [`App::content`] is the shell with its top row: not before the account is known, not
    /// while signing in (unless the settings are open), and not as a glance.
    fn has_top_row(&self) -> bool {
        match &self.account {
            None => false,
            Some(AccountState::NotConnected | AccountState::SigningIn { .. }) if self.settings.is_none() => false,
            Some(_) => !is_glance(self.class()),
        }
    }

    /// The window's top row (issue #459): the panel button, the settings, and what lies over the top
    /// of the window.
    fn top_row(&self, class: SizeClass) -> TopRow<Message> {
        let label = shell::sidebar_button_label(class, self.sidebar, self.drawer);
        let top = TopRow::new(self.zoom.factor(), Message::DragWindow)
            .title(AppId::CALENDAR)
            .sidebar(label, Message::ToggleSidebar)
            .sidebar_at_edge(true)
            .settings(Message::ToggleSettings)
            .settings_open(self.settings.is_some())
            .cover(self.cover());
        match self.has_right_column(class) {
            true => top.right_column(self.right_column, Message::ToggleRightColumn),
            false => top,
        }
    }

    /// Whether the current view has a properties column the person can show or hide (issue #601),
    /// and so the switch `panel-right`: the day and the radar in the wide layout, while no event's
    /// panel takes the column's place and the settings are closed.
    fn has_right_column(&self, class: SizeClass) -> bool {
        shell::has_props(class)
            && self.loaded
            && self.settings.is_none()
            && !self.panel_beside(class)
            && matches!(self.shown(), CalView::Day | CalView::Radar)
    }

    /// What lies over the top of the window, which the top row repeats: the editor's panel over
    /// the view, else the drawer. Nothing while signing in or in a glance, which have neither.
    fn cover(&self) -> Cover {
        let class = self.class();
        if !self.connected() || is_glance(class) {
            return Cover::Nothing;
        }
        Cover::panel(class, self.editor.is_some()).or(Cover::drawer(class, self.drawer))
    }

    /// The surface at the top of [`App::content`], which the title band takes: the window background
    /// while signing in and for the glance's loading and error state, else that of the layout.
    fn surface(&self) -> Surface {
        let class = self.class();
        let connected = matches!(self.account, Some(AccountState::Connected { .. }));
        // After the first load the glance stands with an error too ([`App::glance`]).
        let bare_glance = is_glance(class) && !self.loaded;
        if !connected || bare_glance { Surface::Window } else { Surface::of(class) }
    }

    fn content(&self) -> Element<'_, Message> {
        match &self.account {
            None => {
                return match &self.error {
                    Some(err) => widgets::error_state(err.as_str(), Message::Retry),
                    None => widgets::loading(),
                };
            }
            // The settings take the window while they are open, also before the first account
            // (issue #410): that is where it is added.
            Some(account @ (AccountState::NotConnected | AccountState::SigningIn { .. }))
                if self.settings.is_none() =>
            {
                return self.connect.view(account, tr("Calendar"), &CONNECT_KINDS).map(Message::Connect);
            }
            Some(_) => {}
        }
        let class = self.class();
        if is_glance(class) {
            // An open editor stays in the state and comes back with a larger window.
            return self.glance(class);
        }
        self.window(class)
    }

    /// Mini or strip: the error and the loading state of the first load as in every layout, then
    /// the glance at today and the days after it (`views::glance`). A tile has no room for an
    /// error line: after the first load the glance stays, and a larger window shows why (issue
    /// #396).
    fn glance(&self, class: SizeClass) -> Element<'_, Message> {
        if !self.loaded {
            return match &self.error {
                Some(err) => widgets::error_state(err.as_str(), Message::Retry),
                None => widgets::loading(),
            };
        }
        let (start, end) = self.load_range();
        let data = ViewData { items: self.items(), start, end, anchor: self.now.date(), now: self.now, selected: None };
        match class {
            SizeClass::Strip => glance::strip(&data, self.content_size()),
            _ => glance::mini(&data, self.content_size()),
        }
    }

    /// The whole window in the layout for `class`: sidebar, header and the current view in the
    /// shell, the side panel beside or over the view, the drawer and the open menu above it. The
    /// settings (task S.19), while they are open, take the header and the content area instead;
    /// the sidebar and its menus stay.
    fn window(&self, class: SizeClass) -> Element<'_, Message> {
        let (header, body, overlay, props) = match &self.settings {
            Some(pane) => {
                let frame = self.settings_frame(pane, class);
                // The open dropdown of a section, else the host's section menu.
                let dropdown = settings_overlay(&pane.sections, pane.host.data(), pane.host.current().id)
                    .map(|layer| layer.map(Message::SettingsPage));
                (frame.header, frame.body, dropdown.or(frame.overlay), None)
            }
            None => {
                let (views, field) = (Anchor::new(), Anchor::new());
                // The night's card floats beside a moon on the view's canvas, or under "Nights".
                let (night_view, night_button) = (Anchor::new(), Anchor::new());
                // Every header has the "Week ▾" button the menu hangs from (issue #543).
                let menu = self.menu.map(|menu| match menu {
                    Menu::View => {
                        widgets::floating(&views, Placement::Below(Align::End), self.view_menu(), Message::CloseMenu)
                    }
                });
                let night = self.night_card.map(|card| {
                    let (anchor, placement) = match card.at {
                        Some(moon) => (night_view.area(moon), Placement::Beside),
                        None => (night_button.clone(), Placement::Below(Align::End)),
                    };
                    // Its open dropdown over the card, in the same layer (issue #554); the card is
                    // inert meanwhile, or a button under an entry would take the click first.
                    match night_menu(card, &self.night_menus) {
                        Some(menu) => {
                            let card = widgets::inert(night_card(card, &self.night_menus));
                            stack![widgets::floating(&anchor, placement, card, Message::CloseNight), menu].into()
                        }
                        None => widgets::floating(
                            &anchor,
                            placement,
                            night_card(card, &self.night_menus),
                            Message::CloseNight,
                        ),
                    }
                });
                // One layer at a time: the window's menus, the night's card, else the calendar
                // menu inside the panel.
                let layer = menu
                    .or(night)
                    .or_else(|| self.editor.as_ref().and_then(|editor| editor.layer(&field, Message::Editor)));
                let detail = self.editor.as_ref().map(|editor| {
                    editor.panel(&field, Message::Editor).resizable(
                        self.panel_room(),
                        self.panes(),
                        self.widths.panel.dragging,
                        Message::PanelWidth,
                    )
                });
                // Beside the view the panel takes the place of the properties column ("Up next").
                let props = if self.panel_beside(class) { None } else { self.props(class) };
                let placed = panel::place(class, self.body(&night_view), detail, layer);
                (self.header(class, &views, &night_button).into(), placed.body, placed.overlay, props)
            }
        };
        let rail = (shell::sidebar_mode(class, self.sidebar) == Some(SidebarMode::Rail))
            .then(|| self.sidebar(SidebarMode::Rail, class));
        let sidebar = self.sidebar(SidebarMode::Expanded, class);
        shell::shell(class, sidebar, header, body, props)
            .sidebar_width(self.sidebar_room(), self.widths.side.dragging, Message::SidebarWidth)
            .props_width(self.props_room(), self.panes(), self.widths.props.dragging, Message::PropsWidth)
            .rail(rail)
            .drawer(self.drawer, Message::CloseMenu)
            .overlay(overlay)
            .top_row(self.top_row(class))
            .into()
    }

    /// The width of the content beside the sidebar or rail ([`shell::content_width`]), less the
    /// sidebar as wide as it was dragged (issue #604).
    fn content_room(&self) -> f32 {
        let class = self.class();
        let content = shell::content_width(class, self.sidebar, self.size.width);
        match shell::sidebar_mode(class, self.sidebar) {
            Some(SidebarMode::Expanded) => (content + size::sidebar() - self.sidebar_room()).max(0.0),
            _ => content,
        }
    }

    /// The width of the view and the column or panel beside it, inside the content's border: what the
    /// dividers before the properties and the panel measure against.
    fn panes(&self) -> f32 {
        // Flush (inset 0) the panel has only the line beside the sidebar, inset its border on both sides.
        let lines = if layout::inset() <= 0.0 { 1.0 } else { 2.0 };
        (self.content_room() - lines * size::HAIRLINE).max(0.0)
    }

    /// What the edge of the expanded sidebar moves in: the content keeps room for the view and a
    /// column beside it.
    fn sidebar_limits(&self) -> Limits {
        shell::sidebar_limits(self.size.width, 2.0 * split::min_pane() + split::divider_width())
    }

    /// The width of the expanded sidebar now: dragged or `size::sidebar()`.
    fn sidebar_room(&self) -> f32 {
        self.widths.side.width(self.sidebar_limits())
    }

    /// The width of the properties column now (the day, the radar): dragged or `size::props()`.
    fn props_room(&self) -> f32 {
        self.widths.props.width(shell::props_limits(self.panes()))
    }

    /// The width of the event's panel beside the view now: dragged or `size::panel()`.
    fn panel_room(&self) -> f32 {
        self.widths.panel.width(panel::beside_limits(self.panes()))
    }

    /// Applies `event` to the divider `split` of `widths` and saves its width under `key` when it
    /// changed for good (not in the demo, which stores nothing).
    fn drag(
        &mut self,
        key: &str,
        split: fn(&mut Widths) -> &mut Split,
        event: SplitEvent,
        limits: Limits,
    ) -> Task<Message> {
        if split(&mut self.widths).update(event, limits) && !self.source.is_demo() {
            return ui_state::save_split_task(AppId::CALENDAR, key.to_owned(), split(&mut self.widths).chosen);
        }
        Task::none()
    }

    /// The side panel is open and stands beside the view (the wide layout).
    fn panel_beside(&self, class: SizeClass) -> bool {
        self.editor.is_some() && panel::mode_for(class) == PanelMode::Beside
    }

    /// The header bar (`calendar.html`, `.header`):
    ///
    /// - **Wide:** "October 2026 Week 41", "Today", ‹ ›; at the right the views (and calendars) in
    ///   "Week ▾", refresh and "New event". Six views are more than a segmented control holds
    ///   (design skill, section 5, issue #543). The timeline adds "Nights" before the views; without
    ///   a night it opens the card "Night" (anchored at `night_button`) instead.
    /// - **Medium:** the same, the rail beside it has the panel button. The timeline's "Nights" is
    ///   the moon alone.
    /// - **Narrow:** without the note and "Today" (the small month in the drawer and the T key go
    ///   to today), the day as "Wed, 7 Oct", and "New event" reduced to "+". "Day ▾" names the
    ///   view shown ([`App::shown`]). The top row leaves no room for ‹ › and refresh (issue #459):
    ///   the arrow keys, the week strip and the small month in the drawer browse the days, and
    ///   "Refresh" stands in the menu of "Day ▾" ([`App::view_menu`]).
    fn header<'a>(&'a self, class: SizeClass, views: &Anchor, night_button: &Anchor) -> Element<'a, Message> {
        let (title, note) = self.title_parts();
        let prev = widgets::icon_button(Icon::ChevronLeft, tr("Previous"), Some(Message::Prev));
        let next = widgets::icon_button(Icon::ChevronRight, tr("Next"), Some(Message::Next));
        let refresh = widgets::icon_button(Icon::RefreshCw, tr("Refresh"), Some(Message::Refresh));
        let new_event = Message::NewEvent { date: self.anchor, time: Some(NaiveTime::MIN + Days::hours(9)) };
        let select = || widgets::select_button(views, self.shown().label(), Message::ToggleMenu(Menu::View));
        if class == SizeClass::Wide || class == SizeClass::Medium {
            let title_width = title_words(&title, note.as_deref());
            let fits = class != SizeClass::Medium || self.medium_header_fits(title_width);
            // Issue #601: beside the top row's title a roomier level has no room for the long date either;
            // then the day and the radar take the short one, as in narrow windows.
            let title = match (fits, self.shown()) {
                (false, CalView::Day) => short_date(self.anchor),
                (false, CalView::Radar) => short_date(self.radar_start().date()),
                _ => title,
            };
            let today = widgets::text_button(None, tr("Today"), style::button::ghost, Some(Message::Today));
            let title = row![
                shell::header_title(None, title, note),
                row![today, prev, next].spacing(space::xs()).align_y(Alignment::Center)
            ]
            .spacing(space::l())
            .align_y(Alignment::Center);
            // Issue #484: in a roomier spacing level the medium header runs out of room; then "New
            // event" shrinks to "+" first, as in narrow windows.
            let primary = if !fits {
                widgets::compact_button(Icon::Plus, tr("New event"), style::button::primary, Some(new_event))
            } else {
                widgets::text_button(Some(Icon::Plus), tr("New event"), style::button::primary, Some(new_event))
            };
            let mut trailing = Vec::new();
            if self.shown() == CalView::Timeline {
                // Without a night there is nothing to unfold, and no moon to double-click.
                let nights = Some(if self.night.is_none() {
                    Message::EditNight { fold: None, at: None }
                } else {
                    Message::Timeline(timeline::Change::ToggleNights)
                });
                let button = if class == SizeClass::Wide {
                    widgets::text_button(Some(Icon::Moon), tr("Nights"), style::button::ghost, nights)
                } else {
                    widgets::icon_button(Icon::Moon, tr("Nights"), nights)
                };
                trailing.push(widgets::anchored(night_button, button));
            }
            trailing.extend([select(), refresh, primary]);
            shell::header_bar([], title, trailing)
        } else {
            // The short date: the long one ("Monday, 12 October 2026") squeezes the buttons.
            let title = match self.shown() {
                CalView::Day => short_date(self.anchor),
                CalView::Radar => short_date(self.radar_start().date()),
                _ => title,
            };
            let primary = widgets::compact_button(Icon::Plus, tr("New event"), style::button::primary, Some(new_event));
            shell::header_bar([], shell::header_title(None, title, None), [select(), primary])
        }
    }

    /// Whether the medium header holds "New event" with its word (issue #484): the rail, the top row's
    /// lead (panel button and title, [`shell::head_inset`]) and the settings, the title `title_width` wide, "Today", ‹ ›, the view's menu, refresh
    /// and the primary button with the gaps between them – all from the tokens of the level drawn,
    /// so a roomier level shrinks the button sooner.
    fn medium_header_fits(&self, title_width: f32) -> bool {
        let icon = size::control_sm();
        let today = widgets::text_button_width(false, tr("Today"));
        let views = widgets::text_button_width(true, self.shown().label());
        let primary = widgets::text_button_width(true, tr("New event"));
        // The top row's lead beside the rail: the panel button and the app's title (issue #601).
        let lead = shell::head_inset(SizeClass::Medium, self.sidebar, self.zoom.factor());
        let chrome = shell::rail() + lead + icon + 2.0 * space::l();
        // The timeline's "Nights" stands before the views as one more icon button.
        let nights = if self.shown() == CalView::Timeline { icon + space::s() } else { 0.0 };
        let needed = chrome
            + title_width
            + space::l()
            + today
            + 2.0 * icon
            + 2.0 * space::xs()
            + views
            + icon
            + primary
            + nights;
        needed + 4.0 * space::s() <= self.size.width
    }

    /// The sidebar (`calendar.html`, `.sidebar`): search and "New", small month, the views with their
    /// keys, the calendars with their colour, visibility and number of loaded events, and at the
    /// bottom "Open Tasks ↗"; the panel button and "Settings" lie in the top row (issue #459).
    ///
    /// As a drawer (medium, narrow) it leaves out the views: they are in the header's "Week ▾"
    /// menu already. As the rail (`mode`, U.2) it leaves out the small month, which has no icon
    /// form, and keeps the views as icons. What does not fit the window's height scrolls between
    /// the tools and the footer ([`shell::sidebar`], U.12).
    fn sidebar<'a>(&'a self, mode: SidebarMode, class: SizeClass) -> Element<'a, Message> {
        let mut items = Vec::new();
        if mode == SidebarMode::Expanded {
            let shown = match self.shown() {
                CalView::Day | CalView::Week => Some(self.range()),
                // The radar's day, though its window reaches into the days around it.
                CalView::Radar => Some((self.anchor, self.anchor + Days::days(1))),
                _ => None,
            };
            items.push(mini_month::view(self.mini_month, shown, self.now.date()));
        }
        if shell::has_sidebar(class) || mode == SidebarMode::Rail {
            items.push(widgets::sidebar_group_in(mode, tr("Views"), None));
            items.extend(CalView::ALL.map(|view| {
                widgets::sidebar_item_in(
                    mode,
                    view.icon(),
                    view.label(),
                    Trail::Kbd(view.key()),
                    view == self.view,
                    Message::SetView(view),
                )
            }));
        }
        let row = |(calendar, colour, count): (&'a Collection, Color, usize)| {
            widgets::sidebar_item_in(
                mode,
                Mark::Check(colour, !self.hidden.contains(&calendar.id)),
                calendar.name.as_str(),
                Trail::Count(count),
                false,
                Message::ToggleCollection(calendar.id.clone()),
            )
        };
        match shell::account_groups(&self.accounts, self.calendars(), |c| c.0.id.as_str()) {
            // One account: as it always was, a flat list under "Calendars".
            Err(calendars) => {
                if !calendars.is_empty() {
                    items.push(widgets::sidebar_group_in(mode, tr("Calendars"), None));
                    items.extend(calendars.into_iter().map(row));
                }
            }
            Ok(groups) => {
                let shown: Vec<&PimAccount> = groups.iter().filter_map(|group| group.account).collect();
                for group in groups {
                    let Some(account) = group.account else {
                        items.push(widgets::sidebar_group_in(mode, tr("Calendars"), None));
                        items.extend(group.items.into_iter().map(row));
                        continue;
                    };
                    let unfolded = !self.folded.contains(&account.id);
                    let toggle = Some((unfolded, Message::ToggleAccount(account.id.clone())));
                    items.push(widgets::sidebar_group_in(mode, group_title(account, &shown), toggle));
                    // The rail has no title to unfold with, so it shows every calendar.
                    if unfolded || mode == SidebarMode::Rail {
                        items.extend(group.items.into_iter().map(row));
                    }
                }
            }
        }
        let mut footer = Vec::new();
        if let Some(open) = tasks_jump(torro_gui::installed::is_installed) {
            footer.push(widgets::sidebar_item_in(
                mode,
                Icon::SquareCheck,
                tr("Open Tasks"),
                Trail::Icon(Icon::ArrowUpRight),
                false,
                open,
            ));
        }
        // "Settings" sits in the top row's right corner (issue #459); there is no app switcher (#530).
        let head = shell::sidebar_tools(mode, true, Message::Switcher);
        shell::sidebar(head, items, footer)
    }

    /// The menu under "Week ▾", the same in every size: the views with their keys, then the
    /// calendars with a check box that shows and hides them (the menu stays open for that). In a
    /// narrow window, whose header
    /// has no room for the refresh button (issue #459), "Refresh" follows at the end.
    fn view_menu(&self) -> Element<'_, Message> {
        let views = CalView::ALL
            .map(|view| {
                MenuItem::new(view.icon(), view.label(), Message::SetView(view))
                    .trail(Trail::Kbd(view.key()))
                    .current(view == self.shown())
            })
            .to_vec();
        let mut sections = vec![MenuSection::titled(tr("View"), views)];
        let item = |entry| self.calendar_item(entry);
        match shell::account_groups(&self.accounts, self.calendars(), |c| c.0.id.as_str()) {
            Err(calendars) => {
                let calendars: Vec<_> = calendars.into_iter().map(item).collect();
                if !calendars.is_empty() {
                    sections.push(MenuSection::titled(tr("Calendars"), calendars));
                }
            }
            // A menu has no folding: every account is a section named after it.
            Ok(groups) => {
                let shown: Vec<&PimAccount> = groups.iter().filter_map(|group| group.account).collect();
                sections.extend(groups.into_iter().map(|group| {
                    let title = group.account.map_or_else(|| tr("Calendars"), |account| group_title(account, &shown));
                    MenuSection::titled(title, group.items.into_iter().map(item).collect())
                }))
            }
        }
        if self.class() == SizeClass::Narrow {
            sections.push(MenuSection::new(vec![MenuItem::new(Icon::RefreshCw, tr("Refresh"), Message::Refresh)]));
        }
        widgets::menu(sections)
    }

    /// A calendar as a menu entry: check box in its colour, name, number of loaded events.
    fn calendar_item<'a>(&self, (calendar, colour, count): (&'a Collection, Color, usize)) -> MenuItem<'a, Message> {
        MenuItem::new(
            Mark::Check(colour, !self.hidden.contains(&calendar.id)),
            calendar.name.as_str(),
            Message::ToggleCollection(calendar.id.clone()),
        )
        .trail(Trail::Count(count))
    }

    /// The event calendars with their colour and how many of the loaded events they hold.
    fn calendars(&self) -> Vec<(&Collection, Color, usize)> {
        self.collections
            .iter()
            .filter(|c| c.kind.has_events())
            .map(|c| {
                let count = self.events.iter().filter(|e| e.collection == c.id).count();
                (c, collection_color(c.color.as_deref()), count)
            })
            .collect()
    }

    /// The content under the header: the error with "Retry" or the calm loading state before the
    /// first events arrive, then the current view; the timeline and the radar anchor their canvas
    /// at `night` for the night's card. An error after that – a reload, a save – stands as a line
    /// over the view instead of replacing it (issue #396).
    fn body(&self, night: &Anchor) -> Element<'_, Message> {
        if !self.loaded {
            return match &self.error {
                Some(err) => widgets::error_state(err.as_str(), Message::Retry),
                None => widgets::loading(),
            };
        }
        let view = self.current_view(night);
        match &self.error {
            Some(err) => {
                let line = container(torro_settings_ui::parts::notice(err.clone()))
                    .padding(iced::Padding::new(space::s()).left(space::l()));
                column![line, view].into()
            }
            None => view,
        }
    }

    /// The properties column of the wide layout: what is left of the day beside the day view
    /// (`views::week::day_props`), the radar's mini radars of the coming days beside the radar. The
    /// other views fill the width and have none.
    /// Hidden with the switch `panel-right` (issue #601), the view takes the column's room.
    fn props(&self, class: SizeClass) -> Option<Element<'_, Message>> {
        if !shell::has_props(class) || !self.loaded || !self.right_column {
            return None;
        }
        match self.shown() {
            CalView::Day => Some(views::week::day_props(&self.view_data(), self.props_room())),
            CalView::Radar => Some(views::radar::list(&self.view_data(), self.coming, self.night, self.props_room())),
            _ => None,
        }
    }

    /// What the current view gets to draw.
    fn view_data(&self) -> ViewData<'_> {
        let (start, end) = self.range();
        ViewData { items: self.items(), start, end, anchor: self.anchor, now: self.now, selected: self.selected() }
    }

    /// The index in [`App::events`] of the event open in the side panel; `None` for none or a
    /// draft. Found again after every reload, which renumbers the events.
    fn selected(&self) -> Option<usize> {
        let open = self.editor.as_ref()?.event()?;
        self.events.iter().position(|event| same_event(event, open))
    }

    /// Opens `editor` in the side panel. A change still waiting in the editor open before is saved.
    fn open_editor(&mut self, mut editor: Editor) -> Task<Message> {
        let leave = self.close_editor();
        self.edits += 1;
        if let Some(maps) = &self.maps {
            editor.set_maps(maps.clone());
        }
        self.editor = Some(editor);
        Task::batch([leave, self.fetch_maps(), self.editor_map()])
    }

    /// Closes the side panel; a change that still waits to be saved is saved.
    fn close_editor(&mut self) -> Task<Message> {
        match self.editor.take().and_then(|editor| editor.leave()) {
            Some((event, scope)) => self.save(event, scope),
            None => Task::none(),
        }
    }

    /// Carries out what the editor asked for.
    fn editor_action(&mut self, action: editor::Action) -> Task<Message> {
        match action {
            editor::Action::None => Task::none(),
            editor::Action::Close => self.close_editor(),
            // The first field with a problem, after Enter.
            editor::Action::Focus(id) => iced::widget::operation::focus(id),
            editor::Action::Save(event, scope) => self.save(event, scope),
            // Checked again here: only web and mail addresses ever reach the browser.
            editor::Action::OpenLink(url) if links::openable(&url) => {
                Task::perform(async move { webbrowser::open(&url).map_err(|err| err.to_string()) }, Message::LinkOpened)
            }
            editor::Action::OpenLink(_) => Task::none(),
            editor::Action::SearchPlaces(query) => self.search_places(query),
            // Checked again here: only web addresses and `geo:` links reach the system.
            editor::Action::OpenMaps(url) if editor::openable_map(&url) => {
                Task::perform(async move { open_map(&url) }, Message::LinkOpened)
            }
            editor::Action::OpenMaps(_) => Task::none(),
            editor::Action::Copy(text) => iced::clipboard::write(text),
            // Task ER2.3: the core shows the event's reminder now; the demo has no core.
            editor::Action::Preview(href) => {
                let Source::Core(client) = &self.source else { return Task::none() };
                let socket = client.socket.clone();
                Task::perform(
                    async move {
                        let request = torro_ipc::Request::PreviewReminder { href };
                        match torro_ipc::client::call(&socket, &request).await {
                            Ok(torro_ipc::Response::Error { message, .. }) => Err(message),
                            Ok(_) => Ok(()),
                            Err(err) => Err(err.to_string()),
                        }
                    },
                    Message::Previewed,
                )
            }
            editor::Action::Delete(event, scope) => {
                self.editor = None;
                let source = self.source.clone();
                Task::perform(
                    async move { source.delete_event(event, scope).await.map_err(|e| e.to_string()) },
                    Message::Deleted,
                )
            }
        }
    }

    /// Saves `event` with `scope` (the core's `save_event`, task TE.7) for the editor open now. The
    /// core's answer is asked for directly, because it says how many changed occurrences the save
    /// reset (`Response::Event.reset`), which `PimSource::save_event` does not hand on; the demo
    /// resets none. A failure comes back as the sentence the window shows ([`save_failed`]).
    fn save(&self, event: Event, scope: Option<SeriesScope>) -> Task<Message> {
        let edit = self.edits;
        let done = move |result| Message::Saved(edit, result);
        match &self.source {
            Source::Core(client) => {
                let socket = client.socket.clone();
                let request = torro_ipc::Request::SaveEvent { event, scope };
                Task::perform(
                    async move {
                        match torro_ipc::client::call(&socket, &request).await {
                            Ok(torro_ipc::Response::Event { event, reset }) => Ok(Box::new((event, reset))),
                            Ok(torro_ipc::Response::Error { code, message }) => Err(save_failed(&code, &message)),
                            Ok(other) => Err(save_failed("error", &format!("unexpected answer: {other:?}"))),
                            Err(err) => Err(save_failed("offline", &err.to_string())),
                        }
                    },
                    done,
                )
            }
            Source::Demo(_) => {
                let source = self.source.clone();
                Task::perform(
                    async move {
                        match source.save_event(event, scope).await {
                            Ok(event) => Ok(Box::new((event, 0))),
                            Err(torro_pim::ProviderError::Conflict { .. }) => Err(save_failed("conflict", "")),
                            Err(err) => Err(save_failed("error", &err.to_string())),
                        }
                    },
                    done,
                )
            }
        }
    }

    fn current_view(&self, night: &Anchor) -> Element<'_, Message> {
        let data = self.view_data();
        match self.shown() {
            CalView::Day if self.class() == SizeClass::Narrow => {
                column![week_strip::view(&data), views::week::day_under_strip(data, self.working_hours)].into()
            }
            // A day fills the width up to the properties column ("Up next"), like the week: a grid
            // is no reading list, a narrower one only left a gap before the column (issue #543).
            CalView::Day | CalView::Week => views::week::view(data, self.working_hours),
            CalView::Month => views::month::view(data),
            CalView::Agenda => views::agenda::view(data, self.class()),
            CalView::Timeline => views::timeline::view(data, &self.timeline, self.night, self.working_hours, night),
            // Narrow: under the week strip, whose days page the radar like the small month does –
            // unless the tile is so low that the strip would cut into the dial.
            CalView::Radar if self.class() == SizeClass::Narrow => {
                let (order, turn, coming, anchor) = (self.calendar_order(), self.turn, self.coming, night.clone());
                responsive(move |bounds| {
                    let below = views::radar::ListAt::Below;
                    let (night, working) = (self.night, self.working_hours);
                    let radar = views::radar::view(data.clone(), &order, turn, coming, below, night, working, &anchor);
                    if views::radar::strip_fits(bounds) {
                        column![week_strip::view(&data), radar].into()
                    } else {
                        radar
                    }
                })
                .into()
            }
            CalView::Radar => {
                let list = match self.class() {
                    SizeClass::Wide => views::radar::ListAt::Props,
                    _ => views::radar::ListAt::Beside,
                };
                let (order, working) = (self.calendar_order(), self.working_hours);
                views::radar::view(data, &order, self.turn, self.coming, list, self.night, working, night)
            }
        }
    }

    /// The visible event calendars in the order of the sidebar, with their names, colours and the
    /// hosts of their accounts: the radar's rings.
    fn calendar_order(&self) -> Vec<views::radar::Ring> {
        let visible = self.calendars().into_iter().filter(|(calendar, _, _)| !self.hidden.contains(&calendar.id));
        visible
            .map(|(calendar, colour, _)| views::radar::Ring {
                id: calendar.id.clone(),
                name: calendar.name.clone(),
                host: account_of(&calendar.id, &self.accounts, |a| a.id.as_str()).map(|a| a.host().to_string()),
                colour,
            })
            .collect()
    }

    /// Where the radar's window starts: the start of the anchor's day turned by [`App::turn`].
    fn radar_start(&self) -> NaiveDateTime {
        views::radar::start(&self.view_data(), self.turn, self.night)
    }

    /// The loaded events of the shown calendars, with their calendar's colour.
    fn items(&self) -> Vec<Item<'_>> {
        let colors: HashMap<&str, iced::Color> =
            self.collections.iter().map(|c| (c.id.as_str(), collection_color(c.color.as_deref()))).collect();
        self.events
            .iter()
            .enumerate()
            .filter(|(_, e)| !self.hidden.contains(&e.collection))
            .map(|(index, event)| Item {
                index,
                event,
                color: colors.get(event.collection.as_str()).copied().unwrap_or(collection_color(None)),
            })
            .collect()
    }

    /// The layout class of the window.
    fn class(&self) -> SizeClass {
        layout::of(self.size)
    }

    /// The room under the top row or the title band, which the glances fill ([`shell::below_top_row`],
    /// [`shell::below_titlebar`]).
    fn content_size(&self) -> Size {
        if self.has_top_row() {
            shell::below_top_row(self.size, self.zoom.factor())
        } else {
            shell::below_titlebar(self.size, self.zoom.factor())
        }
    }

    /// The view on screen: the chosen one, or what the narrow layout shows for it ([`shown_in`]).
    fn shown(&self) -> CalView {
        shown_in(self.view, self.class())
    }

    /// The days [`App::load`] fetches: those the view shows; for the narrow day its whole week,
    /// for the dots of the week strip; for mini and strip today and the [`AGENDA_DAYS`] after it,
    /// so the glance finds the next event when today is done.
    fn load_range(&self) -> (NaiveDate, NaiveDate) {
        // `--event` looks for its event first, in every day the core caches.
        if self.launch.event.is_some() {
            let today = self.now.date();
            return (today - Days::days(SEEK_BACK_DAYS), today + Days::days(SEEK_AHEAD_DAYS));
        }
        match self.class() {
            SizeClass::Mini | SizeClass::Strip => {
                let today = self.now.date();
                (today, today + Days::days(AGENDA_DAYS))
            }
            SizeClass::Narrow if self.shown() == CalView::Day => {
                let start = week_start(self.anchor);
                (start, start + Days::days(7))
            }
            // The radar's days and the week of its strip.
            SizeClass::Narrow if self.shown() == CalView::Radar => {
                let (first, after) = self.range();
                let start = week_start(self.anchor);
                (first.min(start), after.max(start + Days::days(7)))
            }
            // The last night of the timeline runs into the morning after its last day.
            _ if self.shown() == CalView::Timeline => {
                let (start, end) = self.range();
                (start, end + Days::days(1))
            }
            _ => self.range(),
        }
    }

    /// First and last+1 day the current view shows.
    fn range(&self) -> (NaiveDate, NaiveDate) {
        match self.shown() {
            CalView::Day => (self.anchor, self.anchor + Days::days(1)),
            CalView::Week => {
                let start = week_start(self.anchor);
                (start, start + Days::days(7))
            }
            CalView::Month => {
                let first = self.anchor.with_day(1).unwrap_or(self.anchor);
                let start = week_start(first);
                (start, start + Days::days(42))
            }
            CalView::Agenda => (self.anchor, self.anchor + Days::days(AGENDA_DAYS)),
            CalView::Timeline => (self.anchor - Days::days(1), self.anchor + Days::days(TIMELINE_DAYS)),
            // The day and every window its dial can turn to – from the evening before (twelve hours
            // back from 06:00) to the noon two days on (a day ahead from late tonight, twelve
            // hours long) – and the page of its mini radars, so they are full without loading on
            // their own (a browsed page may lie apart from the anchor: the range spans both). The
            // anchor's own events are always in, so its start does not jump.
            CalView::Radar => {
                let after = self.coming + Days::days(views::radar::COMING_DAYS);
                ((self.anchor - Days::days(1)).min(self.coming), (self.anchor + Days::days(3)).max(after))
            }
        }
    }

    /// The anchor one view-length back (`-1`) or ahead (`1`).
    fn step(&self, direction: i64) -> NaiveDate {
        match self.shown() {
            CalView::Day => self.anchor + Days::days(direction),
            CalView::Week => self.anchor + Days::days(7 * direction),
            CalView::Month => mini_month::shift(self.anchor, direction as i32),
            CalView::Agenda => self.anchor + Days::days(AGENDA_DAYS * direction),
            CalView::Timeline => self.anchor + Days::days(TIMELINE_DAYS * direction),
            CalView::Radar => self.anchor + Days::days(direction),
        }
    }

    fn heading(&self) -> String {
        match self.shown() {
            CalView::Day => format_long_date(self.anchor),
            CalView::Radar => format_long_date(self.radar_start().date()),
            CalView::Week => {
                let start = week_start(self.anchor);
                trf(
                    "Week {week} · {month} {year}",
                    &[
                        ("week", &start.iso_week().week()),
                        ("month", &month_name(start.month())),
                        ("year", &start.year()),
                    ],
                )
            }
            CalView::Month => format!("{} {}", month_name(self.anchor.month()), self.anchor.year()),
            CalView::Agenda => trf("From {date}", &[("date", &format_long_date(self.anchor))]),
            CalView::Timeline => trf(
                "Week {week} · {month} {year}",
                &[
                    ("week", &self.anchor.iso_week().week()),
                    ("month", &month_name(self.anchor.month())),
                    ("year", &self.anchor.year()),
                ],
            ),
        }
    }

    /// The header title and its quiet note: "October 2026" and "Week 41" for the week (the month
    /// of its Thursday, as ISO weeks count) and for the timeline (the anchor's), the long date for
    /// a day, the month otherwise.
    fn title_parts(&self) -> (String, Option<String>) {
        let month_year = |date: NaiveDate| format!("{} {}", month_name(date.month()), date.year());
        match self.shown() {
            CalView::Day => (format_long_date(self.anchor), None),
            CalView::Radar => (format_long_date(self.radar_start().date()), None),
            CalView::Week => {
                let thursday = week_start(self.anchor) + Days::days(3);
                (month_year(thursday), Some(trf("Week {week}", &[("week", &thursday.iso_week().week())])))
            }
            CalView::Month | CalView::Agenda => (month_year(self.anchor), None),
            CalView::Timeline => {
                (month_year(self.anchor), Some(trf("Week {week}", &[("week", &self.anchor.iso_week().week())])))
            }
        }
    }

    /// Moves the view to `date` (the small month follows) and loads it. The radar opens the new
    /// day at its start, its dial unturned; its mini radars keep their page while `date` is on it.
    fn go_to(&mut self, date: NaiveDate) -> Task<Message> {
        self.anchor = date;
        self.turn = 0;
        self.coming = views::radar::coming_page(self.coming, date);
        self.mini_month = mini_month::shift(date, 0);
        self.load().chain(self.scroll_to_morning())
    }

    fn close_menus(&mut self) {
        self.menu = None;
        self.drawer = false;
        self.night_card = None;
        self.night_menus.close();
    }

    // -- The settings in the content area (task S.19) -------------------------------------------

    /// The way the settings take to the core: this window's own socket, or the library's demo
    /// with `--demo`, which never opens one.
    fn settings_backend(&self) -> Arc<dyn SettingsBackend> {
        match &self.source {
            Source::Core(client) => Arc::new(CoreSettings { socket: client.socket.clone() }),
            Source::Demo(_) => Arc::new(torro_settings_ui::demo::Demo::with_pim_sample()),
        }
    }

    /// The gear, or "Settings" in the sidebar: the settings take the content area, or give it
    /// back to the calendar. Nothing open in the panel is lost – it stays until a click in the
    /// sidebar shows it again ([`App::leave_settings`]).
    fn toggle_settings(&mut self) -> Task<Message> {
        self.close_menus();
        if self.settings.is_some() {
            self.settings = None;
            return Task::none();
        }
        self.open_settings(None)
    }

    /// Opens the settings at Accounts with the add-account dialog of `kind` (issue #410): what a
    /// button of the start without an account does.
    fn add_account(&mut self, kind: &str) -> Task<Message> {
        let open = self.open_settings(Some(torro_settings_ui::host::ACCOUNTS.id));
        let Some(provider) = torro_settings_ui::accounts::provider_of(kind) else { return open };
        let Some(pane) = self.settings.as_mut() else { return open };
        let outcome = pane.host.add_account(provider);
        Task::batch([open, self.settings_outcome(outcome)])
    }

    /// The settings in the content area, at `section` when one is named (`--settings <section>`,
    /// an unknown word leaves the first section open) – a fresh [`Host`] and its first load,
    /// which goes over [`App::settings_backend`] and never over this window's own requests.
    fn open_settings(&mut self, section: Option<&str>) -> Task<Message> {
        // Settings open already leave their state in the memory first, for the new host.
        drop(self.settings.take());
        let (host, load) = Host::with_memory(
            self.settings_backend(),
            SETTINGS_SECTIONS.to_vec(),
            settings_wanted(),
            self.settings_memory.clone(),
            // Without the main application the suite\'s pages are this app\'s too (issue #408).
            !torro_gui::installed::main_app(),
        );
        // Its accounts, always, also with the main application (issue #410).
        let mut host = host.with_accounts(AppId::CALENDAR, &ACCOUNT_PROVIDERS, false);
        // What keys and MCP clients may do in the calendar (issue #531).
        host = host.with_outside(AppId::CALENDAR);
        // The section list as wide as it was dragged (issue #604); the demo keeps it fixed.
        if !self.source.is_demo() {
            host = host.with_widths(AppId::CALENDAR);
        }
        if let Some(id) = section {
            host.open(id);
        }
        self.settings = Some(SettingsPane { host, sections: SettingsSections::default() });
        load.map(Message::SettingsHost)
    }

    /// The content area shows the calendar again: the settings step aside. A click in the
    /// sidebar that shows the calendar – a view, a calendar, a day – comes through here.
    fn leave_settings(&mut self) {
        self.settings = None;
    }

    /// What the window loads again after a change behind the gear ([`Outcome::Changed`]): the
    /// appearance, the night and the working hours always, the events only where a tick would load them too – with an
    /// account connected and with nothing open in the editor, which keeps what it holds while the
    /// settings cover it. An editor that is open gets the fresh events when it closes.
    fn settings_loads(&mut self) -> Task<Message> {
        let mut loads = vec![self.fetch_appearance(), self.fetch_night()];
        if self.connected() && self.editor.is_none() {
            loads.push(self.load());
        }
        Task::batch(loads)
    }

    /// What the host asks of the window: the browser and the control centre are the app's;
    /// everything else the host did itself.
    fn settings_outcome(&mut self, outcome: Outcome<()>) -> Task<Message> {
        match outcome {
            Outcome::None => Task::none(),
            Outcome::Work(task) => task.map(Message::SettingsHost),
            // A section changed something: the calendar loads what it shows itself, right now
            // instead of on its next tick – a calendar just hidden must leave the sidebar and the
            // week at once, not up to a minute later.
            //
            // Exactly the loads a tick does, under the same conditions ([`Message::Tick`]): the
            // events wait while the editor holds an event, which it does behind the open settings
            // (task S.19), and while no account is connected there is nothing to load.
            Outcome::Changed => self.settings_loads(),
            Outcome::Close => {
                self.settings = None;
                Task::none()
            }
            Outcome::OpenUrl(url) => {
                Task::perform(async move { webbrowser::open(&url).map_err(|e| e.to_string()) }, Message::LinkOpened)
            }
            // No section of this window asks a question of its own (`Action::Ask`).
            Outcome::Answer(_) => Task::none(),
            Outcome::ControlCentre(section) => {
                connect::open_section(&section);
                Task::none()
            }
            // No section of this window needs what only the app itself can do.
            Outcome::App(()) => Task::none(),
        }
    }

    /// The header bar and the content area of the open settings, as the host draws them.
    fn settings_frame<'a>(&'a self, pane: &'a SettingsPane, class: SizeClass) -> torro_settings_ui::Frame<'a, Message> {
        let page = settings_page(&pane.sections, pane.host.data(), pane.host.current().id);
        let page = page.map(Message::SettingsPage);
        pane.host.view_in(class, self.panes(), page, Message::SettingsHost)
    }

    /// Day and week open at 07:00 instead of midnight; the timeline with now (or the time of now
    /// on the anchor's day) at 30 % of its width.
    fn scroll_to_morning(&mut self) -> Task<Message> {
        match self.shown() {
            CalView::Day | CalView::Week => views::week::scroll_to_morning(),
            CalView::Month | CalView::Agenda | CalView::Radar => Task::none(),
            CalView::Timeline => {
                let (first, after) = self.range();
                self.timeline.show(self.anchor.and_time(self.now.time()), first, after, self.night)
            }
        }
    }

    fn connected(&self) -> bool {
        matches!(self.account, Some(AccountState::Connected { .. }))
    }

    /// All event calendars; the editor offers the writable ones and opens events of the
    /// others read-only.
    fn writable_calendars(&self) -> Vec<Collection> {
        self.collections.iter().filter(|c| c.kind.has_events()).cloned().collect()
    }

    fn fetch_account(&self) -> Task<Message> {
        let source = self.source.clone();
        Task::perform(async move { source.accounts().await.map_err(|e| e.to_string()) }, Message::AccountLoaded)
    }

    /// The event of `--event` (issue #797), once the first events are in: the week of its next occurrence from now
    /// (its last one, when all are past) with it open in the side panel, loaded anew for that week. An event the load
    /// did not bring (gone, out of the core's reach, outside its cached days) leaves the window as it starts, loaded
    /// anew for today. `None` without `--event`, and after its first answer.
    fn open_sought_event(&mut self) -> Option<Task<Message>> {
        let uid = self.launch.event.take()?;
        let Some(index) = next_occurrence(&self.events, &uid, self.now) else { return Some(self.load()) };
        let day = local_start(&self.events[index]).date();
        self.view = CalView::Week;
        let open = self.update(Message::OpenEvent(index));
        Some(Task::batch([open, self.go_to(day)]))
    }

    /// The editor states of `--open`, once the first events are in: an event needs data to open.
    fn open_launched(&mut self) {
        if std::mem::replace(&mut self.opened, true) {
            return;
        }
        let event = match self.launch.open {
            Some(Open::Editor) => self.events.iter().find(|event| !event.recurring).or(self.events.first()),
            Some(Open::EditorReadOnly) => {
                let event = self.events.iter().find(|event| !event.recurring).or(self.events.first());
                // As if its calendar were read-only: the demo has no read-only event calendar.
                let calendars: Vec<Collection> = self
                    .writable_calendars()
                    .into_iter()
                    .map(|calendar| Collection { writable: false, ..calendar })
                    .collect();
                if let Some(editor) = event.map(|event| Editor::edit(event, &calendars)) {
                    let _ = self.open_editor(editor);
                }
                None
            }
            Some(Open::EditorSeries) => self.events.iter().find(|event| event.recurring).or(self.events.first()),
            Some(Open::EditorNew) => {
                let _ = self.update(Message::NewEventHere);
                None
            }
            Some(Open::Night) => {
                let _ = self.update(Message::EditNight { fold: None, at: None });
                None
            }
            _ => None,
        };
        if let Some(editor) = event.map(|event| Editor::edit(event, &self.writable_calendars())) {
            let _ = self.open_editor(editor);
        }
    }

    fn load(&mut self) -> Task<Message> {
        self.loading = true;
        // The forced states: loading never ends, the error comes at once, empty has no events.
        match self.launch.open {
            Some(Open::Loading) => return Task::none(),
            Some(Open::Error) => return Task::done(Message::Loaded(Err(DEMO_ERROR.into()))),
            _ => {}
        }
        let empty = self.launch.open == Some(Open::Empty);
        let (start, end) = self.load_range();
        let (start, end) = (to_utc(start.and_time(NaiveTime::MIN)), to_utc(end.and_time(NaiveTime::MIN)));
        let started = Instant::now();
        let source = self.source.clone();
        Task::perform(
            async move {
                let collections = source.collections().await.map_err(|e| e.to_string())?;
                let events =
                    if empty { Vec::new() } else { source.events(start, end).await.map_err(|e| e.to_string())? };
                Ok((collections, events))
            },
            // How long the core took to answer, with `TORRO_TIMING` (issue #206).
            move |result| {
                timing::took("load", started);
                Message::Loaded(result)
            },
        )
    }
}

/// The floating card "Night" (`widgets::popover`): the moon and "Calendar" with ✕ at the top, the
/// title, "From" and "Until" as dropdowns of the quarter hours (with search, issue #554, opened by
/// `menus`), "Save" and "No night" at the bottom. The same fields as the row "Night" in the control
/// centre.
fn night_card<'a>(card: NightCard, menus: &Dropdown<End>) -> Element<'a, Message> {
    let moon = icon::icon(Icon::Moon, icon::SIZE).style(|t: &Theme, _| svg::Style { color: Some(palette(t).text_3) });
    let head = row![
        moon,
        typo::text(typo::meta(), tr("Calendar")).style(theme::text_3),
        blank::horizontal(),
        widgets::icon_button(Icon::X, tr("Close"), Some(Message::CloseNight)),
    ]
    .spacing(space::s())
    .align_y(Alignment::Center);
    let time = |label: &'a str, value: Quarter, end: End| {
        let field = menus.button(end, value.to_string(), Message::NightMenus);
        let row = row![typo::text(typo::body(), label).style(theme::text_2), blank::horizontal(), field]
            .align_y(Alignment::Center);
        widgets::prop_row(None, row, None)
    };
    let rows = vec![time(tr("From"), card.from, End::From), time(tr("Until"), card.to, End::Until)];
    let actions = vec![
        widgets::text_button(None, tr("Save"), style::button::secondary, Some(Message::SaveNight)),
        widgets::text_button(None, tr("No night"), style::button::ghost, Some(Message::NoNight)),
    ];
    widgets::popover(head, tr("Night"), rows, actions)
}

/// The open dropdown of the night's card: the 96 quarter hours with search, the picked one marked,
/// under its button in the card.
fn night_menu<'a>(card: NightCard, menus: &'a Dropdown<End>) -> Option<Element<'a, Message>> {
    let end = menus.open()?;
    let (chosen, on_pick): (Quarter, fn(Quarter) -> Message) = match end {
        End::From => (card.from, Message::NightFrom),
        End::Until => (card.to, Message::NightTo),
    };
    let items = Quarter::all()
        .map(|quarter| MenuItem::plain(quarter.to_string(), on_pick(quarter)).current(quarter == chosen))
        .collect();
    Some(menus.view(end, vec![MenuSection::new(items)], widgets::menu_width(), Align::End, Message::NightMenus))
}

/// Opens a link of "Open in Maps" (task TE.8) that passed `editor::openable_map`: a `geo:` link with
/// the program Linux has for it (`xdg-open`), anything else in the browser.
fn open_map(url: &str) -> Result<(), String> {
    #[cfg(target_os = "linux")]
    if url.starts_with("geo:") {
        let status = std::process::Command::new("xdg-open").arg(url).status().map_err(|err| err.to_string())?;
        return if status.success() { Ok(()) } else { Err(format!("xdg-open ended with {status}")) };
    }
    webbrowser::open(url).map_err(|err| err.to_string())
}

/// The sentence the window shows when a save failed with the error `code` of the core (`message`
/// is the core's, in English): what happened and what to do now. The calendar loads again either way.
fn save_failed(code: &str, message: &str) -> String {
    match code {
        "conflict" => {
            tr("The event was changed elsewhere. It has been loaded again; open it to change it.").to_string()
        }
        "not-found" => tr("The event is no longer there. The calendar has been loaded again.").to_string(),
        "unsupported" => tr("This change only works for this event. Choose This event and try again.").to_string(),
        _ => trf("Save failed: {error}", &[("error", &message)]),
    }
}

/// Whether `a` and `b` are the same event: the same uid in the same calendar, and for the
/// occurrences of a series (which share their uid) the same key, else the same start.
/// The index in `events` of the occurrence of the event `uid` that `--event` opens: the first that has not ended by
/// `now` (one running now counts), else the last that has; `None` when `events` hold none with that uid.
fn next_occurrence(events: &[Event], uid: &str, now: NaiveDateTime) -> Option<usize> {
    let mut found: Vec<usize> = (0..events.len()).filter(|&index| events[index].uid == uid).collect();
    found.sort_by_key(|&index| local_start(&events[index]));
    let ends = |index: usize| {
        let event = &events[index];
        event.end.as_ref().map_or_else(|| local_start(event), local_time)
    };
    found.iter().copied().find(|&index| ends(index) > now).or(found.last().copied())
}

/// When `event` starts on this computer's clock; an all-day event at the start of its day.
fn local_start(event: &Event) -> NaiveDateTime {
    local_time(&event.start)
}

fn local_time(time: &EventTime) -> NaiveDateTime {
    match time {
        EventTime::Date(day) => day.and_time(NaiveTime::MIN),
        EventTime::DateTime(at) => to_local(*at),
    }
}

fn same_event(a: &Event, b: &Event) -> bool {
    // An occurrence is known by its key, which stays when it is moved (task TE.7).
    let same_occurrence = match (a.recurrence_id, b.recurrence_id) {
        (Some(a), Some(b)) => a == b,
        _ => a.start == b.start,
    };
    a.uid == b.uid && a.collection == b.collection && (!a.recurring || same_occurrence)
}

/// The title of an account's group in the sidebar and the menu (task K.31): its host, which is
/// short and still tells accounts apart. Only when another shown account has the same host, the
/// full address, so the two groups stay apart. `shown` holds the accounts that have a group.
fn group_title<'a>(account: &'a PimAccount, shown: &[&PimAccount]) -> &'a str {
    let twin = shown.iter().any(|other| other.id != account.id && other.host() == account.host());
    if twin { account.label.as_str() } else { account.host() }
}

/// The error state's text when the account or the events could not be loaded.
fn load_failed(err: &str) -> String {
    trf("The calendar could not be loaded: {error}", &[("error", &err)])
}

/// How wide a header title with its quiet `note` is drawn (`shell::header_title`): the title in
/// `body_strong`, the note in `body`, 6 apart.
fn title_words(title: &str, note: Option<&str>) -> f32 {
    let note = note.map_or(0.0, |note| 6.0 + typo::text_width(note, typo::body()));
    typo::text_width(title, typo::body_strong()) + note
}

#[cfg(test)]
mod tests {
    use super::*;

    fn demo_app() -> App {
        App::new(Source::from_args(["--demo".to_string()]), Launch::default()).0
    }

    #[test]
    fn the_sidebar_collapses_in_wide_and_opens_the_drawer_elsewhere() {
        let mut app = demo_app();
        assert_eq!(app.sidebar, SidebarMode::Expanded, "expanded until ui.json says otherwise");
        let _ = app.update(Message::UiState(UiState { sidebar: SidebarMode::Rail }));
        let _ = app.update(Message::Resized(Size::new(1440.0, 900.0)));
        let _ = app.update(Message::ToggleSidebar);
        assert_eq!((app.sidebar, app.drawer), (SidebarMode::Expanded, false), "wide: the choice flips");
        for size in [Size::new(800.0, 600.0), Size::new(420.0, 780.0)] {
            let _ = app.update(Message::Resized(size));
            let _ = app.update(Message::ToggleSidebar);
            assert!(app.drawer, "{size:?}: the panel button opens the drawer");
            let _ = app.update(Message::ToggleSidebar);
            assert!(!app.drawer, "{size:?}: and closes it");
            assert_eq!(app.sidebar, SidebarMode::Expanded, "{size:?}: the wide choice stays");
        }
    }

    /// Issue #601: `panel-right` hides "Up next" beside the day (and the radar's days); the switch is
    /// there only where the view has the column, and a stored choice applies at start.
    #[test]
    fn the_right_column_hides_the_properties_where_the_view_has_them() {
        let mut app = demo_app();
        let _ = app.update(Message::AccountLoaded(Ok(one_account())));
        let (collections, events, _) = torro_pim::demo::sample(app.now.date());
        let _ = app.update(Message::Loaded(Ok((collections, events))));
        let _ = app.update(Message::Resized(Size::new(1600.0, 900.0)));
        let _ = app.update(Message::SetView(CalView::Week));
        assert!(app.props(SizeClass::Wide).is_none() && !app.has_right_column(SizeClass::Wide), "week: none");
        let _ = app.update(Message::SetView(CalView::Day));
        assert!(app.props(SizeClass::Wide).is_some() && app.has_right_column(SizeClass::Wide));
        let _ = app.update(Message::ToggleRightColumn);
        assert!(app.props(SizeClass::Wide).is_none(), "hidden");
        assert!(app.has_right_column(SizeClass::Wide), "the switch stays to show it again");
        let _ = app.view();
        let _ = app.update(Message::StoredRightColumn(Some(true)));
        assert!(app.props(SizeClass::Wide).is_some(), "a stored choice applies");
        let _ = app.update(Message::Resized(Size::new(800.0, 600.0)));
        assert!(!app.has_right_column(SizeClass::Medium), "medium has no column, no switch");
    }

    /// Issue #604: sidebar, properties column and the event's panel are dragged inside their limits,
    /// come back from `ui.json` and go back to the default on a double click; the window builds with
    /// every divider and while one is dragged.
    #[test]
    fn the_sidebar_properties_and_panel_are_dragged() {
        let mut app = demo_app();
        let _ = app.update(Message::Resized(Size::new(1600.0, 900.0)));
        let stored = HashMap::from([(SIDE_KEY.to_string(), 300.0), (PROPS_KEY.to_string(), 360.0)]);
        let _ = app.update(Message::StoredWidths(stored));
        assert_eq!((app.sidebar_room(), app.props_room(), app.panel_room()), (300.0, 360.0, size::panel()));
        assert_eq!(app.content_room(), 1600.0 - 300.0 - layout::inset(), "the content follows the sidebar");
        let _ = app.update(Message::PropsWidth(SplitEvent::Grab));
        let _ = app.update(Message::PropsWidth(SplitEvent::Drag(9999.0)));
        let _ = app.view();
        let _ = app.update(Message::PropsWidth(SplitEvent::Release));
        assert_eq!(app.props_room(), 2.0 * size::props(), "at most twice the default");
        let _ = app.update(Message::PanelWidth(SplitEvent::Grab));
        let _ = app.update(Message::PanelWidth(SplitEvent::Drag(10.0)));
        let _ = app.update(Message::PanelWidth(SplitEvent::Release));
        assert_eq!(app.panel_room(), 0.75 * size::panel(), "at least three quarters");
        let _ = app.update(Message::NewEventHere);
        assert!(app.panel_beside(app.class()), "the panel stands beside the view");
        let _ = app.view();
        let _ = app.update(Message::SidebarWidth(SplitEvent::Reset));
        let _ = app.update(Message::PanelWidth(SplitEvent::Reset));
        assert_eq!((app.sidebar_room(), app.panel_room()), (size::sidebar(), size::panel()));
        // Over the view the panel keeps its width; the window still builds.
        let _ = app.update(Message::Resized(Size::new(800.0, 600.0)));
        let _ = app.view();
    }

    /// The message of pressing `key` with `modifiers` while nothing has taken it.
    fn press(key: &str, modifiers: iced::keyboard::Modifiers) -> Option<Message> {
        use iced::keyboard::{Event, Key, Location, key::Physical};
        let press = iced::Event::Keyboard(Event::KeyPressed {
            key: Key::Character(key.into()),
            modified_key: Key::Character(key.into()),
            physical_key: Physical::Unidentified(iced::keyboard::key::NativeCode::Unidentified),
            location: Location::Standard,
            modifiers,
            text: Some(key.into()),
            repeat: false,
        });
        shortcut(press, iced::event::Status::Ignored, iced::window::Id::unique())
    }

    #[test]
    fn the_bracket_toggles_the_sidebar() {
        let message = press("[", iced::keyboard::Modifiers::empty());
        assert!(matches!(message, Some(Message::ToggleSidebar)));
    }

    #[test]
    fn t_goes_to_today_and_shift_t_to_the_timeline() {
        use iced::keyboard::Modifiers;
        assert!(matches!(press("t", Modifiers::empty()), Some(Message::Today)));
        assert!(matches!(press("t", Modifiers::SHIFT), Some(Message::SetView(CalView::Timeline))));
    }

    #[test]
    fn the_timeline_shows_the_day_before_and_seven_after_and_steps_a_week() {
        let mut app = launched(&["--demo", "--now", "2026-10-13T14:20"]);
        let _ = app.update(Message::Resized(WIDE));
        let _ = app.update(Message::SetView(CalView::Timeline));
        assert_eq!(app.range(), (date(2026, 10, 12), date(2026, 10, 20)));
        assert_eq!(app.load_range(), (date(2026, 10, 12), date(2026, 10, 21)), "the last night until 06:00");
        let _ = app.update(Message::Next);
        assert_eq!(app.anchor, date(2026, 10, 20));
        assert_eq!(app.title_parts(), (format!("{} 2026", month_name(10)), Some(trf("Week {week}", &[("week", &43)]))));
        let _ = app.update(Message::Resized(NARROW));
        assert_eq!((app.view, app.shown()), (CalView::Timeline, CalView::Day), "narrow shows the day");
    }

    #[test]
    fn the_timeline_scrolls_to_now_once_its_scrollable_reports_its_width() {
        let mut app = launched(&["--demo", "--now", "2026-10-13T14:20"]);
        let _ = app.update(Message::Resized(WIDE));
        let _ = app.update(Message::SetView(CalView::Timeline));
        let report = Message::Timeline(timeline::Change::Scrolled { offset: 0.0, width: 1100.0 });
        assert!(app.update(report.clone()).units() > 0, "the scroll waited for the width");
        assert_eq!(app.update(report).units(), 0);
        assert!(app.update(Message::Today).units() > 0);
        let _ = app.update(Message::Timeline(timeline::Change::ToggleNights));
        let _ = app.view();
    }

    #[test]
    fn the_window_builds_with_rail_and_drawer_in_every_layout() {
        let mut app = demo_app();
        let _ = app.update(Message::AccountLoaded(Ok(one_account())));
        for sidebar in [SidebarMode::Expanded, SidebarMode::Rail] {
            let _ = app.update(Message::UiState(UiState { sidebar }));
            for size in [Size::new(1440.0, 900.0), Size::new(800.0, 600.0), Size::new(420.0, 780.0)] {
                let _ = app.update(Message::Resized(size));
                let _ = app.update(Message::ToggleDrawer);
                let _ = app.view();
            }
        }
    }

    #[test]
    fn two_accounts_group_the_calendars_and_one_keeps_the_flat_list() {
        let mut app = launched(&["--demo"]);
        let names = |app: &App| {
            let groups = shell::account_groups(&app.accounts, app.calendars(), |c| c.0.id.as_str());
            groups.ok().map(|groups| {
                groups.iter().map(|g| g.items.iter().map(|c| c.0.name.clone()).collect::<Vec<_>>()).collect::<Vec<_>>()
            })
        };
        assert_eq!(
            names(&app),
            Some(vec![vec!["Work".to_string()], vec!["Personal".to_string(), "Family".to_string()]]),
            "the demo's two accounts, each with its calendars"
        );
        let _ = app.update(Message::AccountLoaded(Ok(vec![account(torro_pim::demo::WORK_ACCOUNT)])));
        assert_eq!(names(&app), None, "a single account is not grouped");
    }

    #[test]
    fn an_account_title_folds_and_unfolds_its_calendars() {
        let mut app = launched(&["--demo"]);
        let work = torro_pim::demo::WORK_ACCOUNT.to_string();
        let _ = app.update(Message::ToggleAccount(work.clone()));
        assert!(app.folded.contains(&work));
        // Folding hides rows in the sidebar only; the calendars keep showing their events.
        assert!(app.hidden.is_empty());
        let _ = app.update(Message::ToggleAccount(work.clone()));
        assert!(app.folded.is_empty());
    }

    #[test]
    fn the_grouped_sidebar_and_menu_build_in_every_layout() {
        for accounts in [one_account(), two_accounts()] {
            let mut app = launched(&["--demo"]);
            let _ = app.update(Message::AccountLoaded(Ok(accounts)));
            let _ = app.update(Message::ToggleAccount(torro_pim::demo::HOME_ACCOUNT.into()));
            for sidebar in [SidebarMode::Expanded, SidebarMode::Rail] {
                let _ = app.update(Message::UiState(UiState { sidebar }));
                for size in [Size::new(1440.0, 900.0), Size::new(800.0, 600.0), Size::new(420.0, 780.0)] {
                    let _ = app.update(Message::Resized(size));
                    let _ = app.update(Message::ToggleDrawer);
                    let _ = app.view();
                    let _ = app.view_menu();
                }
            }
        }
    }

    #[test]
    fn the_radar_gets_the_visible_calendars_with_name_colour_and_host() {
        let mut app = launched(&["--demo"]);
        let rings = app.calendar_order();
        let named: Vec<(&str, Option<&str>)> = rings.iter().map(|r| (r.name.as_str(), r.host.as_deref())).collect();
        assert_eq!(
            named,
            [
                ("Work", Some("work.example.org")),
                ("Personal", Some("home.example.org")),
                ("Family", Some("home.example.org"))
            ]
        );
        let work = app.collections.iter().find(|c| c.id == rings[0].id).expect("work");
        assert_eq!(rings[0].colour, collection_color(work.color.as_deref()));
        // A hidden calendar has no ring.
        let _ = app.update(Message::ToggleCollection(rings[1].id.clone()));
        let names: Vec<String> = app.calendar_order().into_iter().map(|r| r.name).collect();
        assert_eq!(names, ["Work", "Family"]);
    }

    #[test]
    fn a_group_is_named_by_its_host_unless_two_shown_accounts_share_it() {
        let anna = account("nextcloud:anna@cloud.example.org");
        let bob = account("nextcloud:bob@imt.example.org");
        let twin = account("nextcloud:bob@cloud.example.org");
        assert_eq!(group_title(&anna, &[&anna, &bob]), "cloud.example.org", "other hosts: the host");
        assert_eq!(group_title(&anna, &[&anna, &twin]), "nextcloud:anna@cloud.example.org", "same host: address");
        assert_eq!(group_title(&twin, &[&anna, &twin]), "nextcloud:bob@cloud.example.org", "both get the address");
        assert_eq!(group_title(&anna, &[&anna]), "cloud.example.org", "an account alone is not its own twin");
        assert_eq!(group_title(&anna, &[]), "cloud.example.org", "no group shown: the host");
    }

    #[test]
    fn theme_follows_appearance_and_desktop() {
        let mut app = demo_app();
        let _ = app.update(Message::SystemMode(Mode::Light));
        assert_eq!(app.theme(), theme::light(), "System follows the desktop");
        let _ = app.update(Message::Appearance(Ok(Appearance::Dark)));
        assert_eq!(app.theme(), theme::theme(), "Dark ignores a light desktop");
        let _ = app.update(Message::Appearance(Ok(Appearance::Light)));
        let _ = app.update(Message::SystemMode(Mode::Dark));
        assert_eq!(app.theme(), theme::light(), "Light ignores a dark desktop");
    }

    #[test]
    fn a_failed_settings_request_keeps_the_appearance() {
        let mut app = demo_app();
        let _ = app.update(Message::Appearance(Ok(Appearance::Light)));
        let _ = app.update(Message::Appearance(Err("core is not running".into())));
        assert_eq!(app.theme(), theme::light());
    }

    fn date(y: i32, m: u32, d: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, d).expect("valid date")
    }

    #[test]
    fn the_small_month_browses_without_moving_the_view() {
        let mut app = demo_app();
        let anchor = app.anchor;
        let _ = app.update(Message::MiniMonth(2));
        assert_eq!(app.anchor, anchor, "the main view stays");
        assert_eq!(app.mini_month, mini_month::shift(anchor, 2));
        let _ = app.update(Message::GoTo(date(2026, 3, 18)));
        assert_eq!((app.anchor, app.mini_month), (date(2026, 3, 18), date(2026, 3, 1)), "a day click moves both");
        let _ = app.update(Message::Today);
        assert_eq!(app.mini_month, mini_month::shift(app.now.date(), 0), "the small month follows the anchor");
    }

    #[test]
    fn menus_and_drawer_open_one_at_a_time_and_close_together() {
        let mut app = demo_app();
        let _ = app.update(Message::ToggleMenu(Menu::View));
        assert_eq!(app.menu, Some(Menu::View));
        let _ = app.update(Message::ToggleDrawer);
        assert_eq!((app.menu, app.drawer), (None, true), "opening the drawer closes the menu");
        let _ = app.update(Message::CloseMenu);
        assert_eq!((app.menu, app.drawer), (None, false));
    }

    /// Issue #543: six views are more than a segmented control holds, so the wide header has
    /// "Week ▾" too, and its menu opens there as in the medium and narrow ones.
    #[test]
    fn the_wide_header_opens_the_view_menu() {
        let mut app = demo_app();
        let _ = app.update(Message::Resized(class_size(SizeClass::Wide)));
        assert_eq!(app.class(), SizeClass::Wide);
        let _ = app.update(Message::ToggleMenu(Menu::View));
        assert_eq!(app.menu, Some(Menu::View));
        let _ = app.view();
        let _ = app.update(Message::SetView(CalView::Agenda));
        assert_eq!((app.view, app.menu), (CalView::Agenda, None));
    }

    #[test]
    fn choosing_a_view_closes_the_menu_and_keeps_it() {
        let mut app = demo_app();
        let _ = app.update(Message::ToggleMenu(Menu::View));
        let _ = app.update(Message::SetView(CalView::Month));
        assert_eq!((app.view, app.menu), (CalView::Month, None));
    }

    #[test]
    fn toggling_a_calendar_keeps_the_menu_open() {
        let mut app = demo_app();
        let _ = app.update(Message::ToggleMenu(Menu::View));
        let _ = app.update(Message::ToggleCollection("work".into()));
        assert_eq!(app.menu, Some(Menu::View));
        assert!(app.hidden.contains("work"));
    }

    #[test]
    fn the_week_title_names_the_month_of_its_thursday_and_the_week() {
        let mut app = demo_app();
        // Week 40 of 2026 runs from Mon 28 Sep to Sun 4 Oct; its Thursday is 1 October.
        app.anchor = date(2026, 9, 29);
        let (title, note) = app.title_parts();
        assert_eq!(title, format!("{} 2026", month_name(10)));
        assert_eq!(note, Some(trf("Week {week}", &[("week", &40)])));
    }

    #[test]
    fn the_layout_follows_the_window_size() {
        let mut app = demo_app();
        let _ = app.update(Message::Resized(Size::new(420.0, 780.0)));
        assert_eq!(layout::of(app.size), SizeClass::Narrow);
        let _ = app.update(Message::Resized(Size::new(1440.0, 900.0)));
        assert_eq!(layout::of(app.size), SizeClass::Wide);
    }

    #[test]
    fn retry_clears_the_error_and_loads_again() {
        let mut app = demo_app();
        let _ = app.update(Message::AccountLoaded(Ok(one_account())));
        let _ = app.update(Message::Loaded(Err("offline".into())));
        assert_eq!(app.error, Some(load_failed("offline")));
        let _ = app.update(Message::Retry);
        assert_eq!((app.error.clone(), app.loading), (None, true));
    }

    const NARROW: Size = Size::new(420.0, 780.0);
    const WIDE: Size = Size::new(1440.0, 900.0);
    const MINI: Size = Size::new(240.0, 160.0);

    /// Issue #396: a failure after the first load – a reload, a save – leaves the events where they
    /// are and stands as a line over the view; the glance of a tile stays as well.
    #[test]
    fn an_error_after_the_first_load_keeps_the_view() {
        let mut app = demo_app();
        let _ = app.update(Message::AccountLoaded(Ok(one_account())));
        let (collections, events, _) = torro_pim::demo::sample(app.now.date());
        let _ = app.update(Message::Loaded(Ok((collections, events.clone()))));
        let _ = app.update(Message::Loaded(Err("offline".into())));
        assert!(app.loaded, "still loaded");
        assert_eq!(app.events, events, "the events stay");
        assert_eq!(app.error, Some(load_failed("offline")));
        for size in [WIDE, NARROW, MINI] {
            let _ = app.update(Message::Resized(size));
            assert_eq!(app.surface() == Surface::Window, is_glance(app.class()) && !app.loaded, "{size:?}");
            let _ = app.view();
        }
    }

    #[test]
    fn narrow_shows_a_week_as_a_day_and_a_month_as_the_agenda_and_keeps_the_choice() {
        let mut app = demo_app();
        let _ = app.update(Message::Resized(NARROW));
        assert_eq!((app.view, app.shown()), (CalView::Week, CalView::Day));
        let _ = app.update(Message::SetView(CalView::Month));
        assert_eq!((app.view, app.shown()), (CalView::Month, CalView::Agenda));
        let _ = app.update(Message::Resized(WIDE));
        assert_eq!((app.view, app.shown()), (CalView::Month, CalView::Month), "the month comes back");
    }

    #[test]
    fn the_narrow_day_steps_by_a_day_and_loads_its_week() {
        let mut app = demo_app();
        let _ = app.update(Message::Resized(NARROW));
        app.anchor = date(2026, 10, 7);
        assert_eq!(app.range(), (date(2026, 10, 7), date(2026, 10, 8)));
        assert_eq!(app.step(1), date(2026, 10, 8));
        assert_eq!(app.load_range(), (date(2026, 10, 5), date(2026, 10, 12)), "Monday to Sunday for the strip");
    }

    #[test]
    fn mini_and_strip_load_from_today_and_keep_the_view_and_the_date() {
        let mut app = demo_app();
        let _ = app.update(Message::SetView(CalView::Month));
        app.anchor = date(2026, 3, 18);
        let today = app.now.date();
        for size in [MINI, Size::new(1200.0, 200.0)] {
            let _ = app.update(Message::Resized(size));
            assert_eq!(app.load_range(), (today, today + Days::days(AGENDA_DAYS)));
            assert_eq!((app.view, app.anchor), (CalView::Month, date(2026, 3, 18)));
        }
    }

    #[test]
    fn an_open_editor_survives_a_trip_through_mini() {
        let mut app = demo_app();
        let _ = app.update(Message::NewEvent { date: date(2026, 10, 7), time: None });
        let _ = app.update(Message::Resized(MINI));
        assert!(app.editor.is_some());
        let _ = app.update(Message::Resized(NARROW));
        assert!(app.editor.is_some(), "and opens over the window in narrow");
    }

    /// A launched demo app with the window at `size` and the event `index` open in the panel.
    fn with_open_event(size: Size, index: usize) -> App {
        let mut app = launched(&["--demo", "--now", "2026-10-07T14:20"]);
        let _ = app.update(Message::Resized(size));
        let _ = app.update(Message::OpenEvent(index));
        app
    }

    /// The index of the first event of the demo that can be edited.
    fn editable(app: &App) -> usize {
        app.events.iter().position(|event| !event.recurring).expect("the demo has editable events")
    }

    #[test]
    fn the_panel_stands_beside_the_view_only_in_wide_windows() {
        let app = with_open_event(WIDE, 0);
        assert!(app.panel_beside(SizeClass::Wide), "it takes the place of the properties column");
        for size in [Size::new(800.0, 600.0), NARROW] {
            let mut app = with_open_event(size, 0);
            assert!(!app.panel_beside(app.class()), "{size:?}: over the view");
            let _ = app.update(Message::Editor(editor::Message::Close));
            assert!(!app.panel_beside(SizeClass::Wide), "closed, nothing stands beside");
        }
    }

    #[test]
    fn the_window_builds_with_the_panel_in_every_layout_and_view() {
        for size in [WIDE, Size::new(800.0, 600.0), NARROW, MINI] {
            let mut app = with_open_event(size, 0);
            for view in CalView::ALL {
                let _ = app.update(Message::SetView(view));
                let _ = app.view();
            }
            let _ = app.update(Message::NewEvent { date: date(2026, 10, 8), time: None });
            let _ = app.update(Message::Editor(editor::Message::ToggleCalendars));
            let _ = app.view();
        }
    }

    #[test]
    fn the_open_event_is_selected_in_the_views_and_found_again_after_a_reload() {
        let mut app = with_open_event(WIDE, 0);
        let index = editable(&app);
        let _ = app.update(Message::OpenEvent(index));
        assert_eq!(app.view_data().selected, Some(index));
        // A reload in another order renumbers the events; the selection follows the event.
        let (collections, mut events, _) = torro_pim::demo::sample(app.now.date());
        events.reverse();
        let _ = app.update(Message::Loaded(Ok((collections, events))));
        let moved = app.view_data().selected.expect("still selected");
        assert_eq!(app.events[moved].uid, app.editor.as_ref().and_then(Editor::event).expect("open").uid);
        // Occurrences of a series share their uid; only the one clicked is selected.
        let first = app.events.iter().position(|event| event.recurring).expect("the demo has a series");
        let _ = app.update(Message::OpenEvent(first));
        assert_eq!(app.view_data().selected, Some(first));
        let _ = app.update(Message::NewEventHere);
        assert_eq!(app.view_data().selected, None, "a draft is not in the calendar yet");
    }

    #[test]
    fn opening_another_event_saves_the_pending_change_first() {
        let mut app = with_open_event(WIDE, 0);
        let index = editable(&app);
        let _ = app.update(Message::OpenEvent(index));
        let edits = app.edits;
        let _ = app.update(Message::Editor(editor::Message::Location("Room 9".into())));
        assert_eq!(app.update(Message::OpenEvent(index)).units(), 0, "a second click keeps the panel as it is");
        assert_eq!(app.edits, edits);
        let other = app.events.iter().rposition(|event| !event.recurring).expect("another event");
        assert!(app.update(Message::OpenEvent(other)).units() > 0, "the pending location is saved");
        assert_eq!(app.edits, edits + 1);
        assert_eq!(app.view_data().selected, Some(other));
    }

    #[test]
    fn an_answer_for_an_earlier_editor_does_not_reach_the_next() {
        let mut app = with_open_event(WIDE, 0);
        let index = editable(&app);
        let _ = app.update(Message::OpenEvent(index));
        let earlier = app.edits;
        let event = app.events[index].clone();
        let _ = app.update(Message::NewEventHere);
        let _ = app.update(Message::Editor(editor::Message::Title(iced::widget::text_editor::Action::Edit(
            iced::widget::text_editor::Edit::Insert('X'),
        ))));
        let _ = app.update(Message::Editor(editor::Message::Flush));
        let _ = app.update(Message::Saved(earlier, Ok(Box::new((event, 0)))));
        assert!(app.editor.as_ref().is_some_and(|editor| editor.event().is_none()), "the draft stays a draft");
    }

    #[test]
    fn escape_closes_the_menu_first_then_the_panel() {
        let mut app = with_open_event(Size::new(800.0, 600.0), 0);
        let _ = app.update(Message::ToggleMenu(Menu::View));
        let _ = app.update(Message::Escape);
        assert_eq!((app.menu, app.editor.is_some()), (None, true));
        let _ = app.update(Message::Escape);
        assert!(app.editor.is_none());
        let _ = app.update(Message::Escape);
        assert!(app.editor.is_none(), "nothing left to close");
    }

    #[test]
    fn deleting_closes_the_panel() {
        let mut app = with_open_event(WIDE, 0);
        let index = editable(&app);
        let _ = app.update(Message::OpenEvent(index));
        let _ = app.update(Message::Editor(editor::Message::Delete));
        assert!(app.editor.is_some(), "it asks first");
        assert!(app.update(Message::Editor(editor::Message::ConfirmDelete(None))).units() > 0);
        assert!(app.editor.is_none());
    }

    fn args(words: &[&str]) -> Vec<String> {
        words.iter().map(|word| word.to_string()).collect()
    }

    fn connected() -> AccountState {
        AccountState::Connected { server: "demo".into(), login_name: "demo".into(), last_sync: None, problem: None }
    }

    /// A connected account with this id, named like it.
    fn account(id: &str) -> PimAccount {
        PimAccount { id: id.into(), label: id.into(), kind: "nextcloud".into(), state: connected(), scopes: None }
    }

    fn one_account() -> Vec<PimAccount> {
        vec![account("work")]
    }

    /// The accounts of `--demo`: the sample spreads over two.
    fn two_accounts() -> Vec<PimAccount> {
        vec![account(torro_pim::demo::WORK_ACCOUNT), account(torro_pim::demo::HOME_ACCOUNT)]
    }

    /// A demo app started with these words, its account and its first events loaded.
    fn launched(words: &[&str]) -> App {
        let launch = Launch::parse(&args(words)).expect("valid parameters");
        let (mut app, _) = App::new(launch.source(&args(words)), launch);
        let (collections, events, _) = torro_pim::demo::sample(app.now.date());
        let _ = app.update(Message::AccountLoaded(Ok(two_accounts())));
        let _ = app.update(Message::Loaded(Ok((collections, events))));
        app
    }

    /// Task TE.8: `--demo --open editor` shows a place with its map, from the demo's own places and
    /// sketch, so the visual check sees the map without any service.
    #[test]
    fn the_demo_editor_shows_a_place_with_its_map() {
        let mut app = launched(&["--demo", "--open", "editor", "--now", "2026-10-13T10:30"]);
        assert!(app.maps.as_ref().is_some_and(|maps| maps.enabled), "the demo shows maps on");
        let dark = app.theme().extended_palette().is_dark;
        let editor = app.editor.as_mut().expect("the editor is open");
        let geo = editor.event().and_then(|event| event.geo).expect("the event has a place");
        assert_eq!(editor.map_wanted(dark), None, "its map was asked for when the editor opened");
        let _ = app.update(Message::Map(app.edits, geo, dark, Some(editor::demo_map(&app.theme()))));
        let _ = app.update(Message::Places(app.edits, "Hafenstr".into(), Ok(editor::demo_places())));
        let _ = app.view();
    }

    /// Issue #459: the window shows the shell with its top row – panel button and the settings in
    /// one row – in every layout with a sidebar or drawer; signing in and the glance keep
    /// the band.
    #[test]
    fn the_window_has_the_top_row_where_it_shows_the_shell() {
        let mut app = launched(&["--demo"]);
        for size in [WIDE, Size::new(800.0, 600.0), NARROW] {
            let _ = app.update(Message::Resized(size));
            assert!(app.has_top_row(), "{size:?}");
            let _ = app.view();
            let _ = app.update(Message::ToggleSettings);
            assert!(app.has_top_row(), "{size:?}: the settings stand under it too");
            let _ = app.view();
            let _ = app.update(Message::ToggleSettings);
        }
        let _ = app.update(Message::Resized(MINI));
        assert!(!app.has_top_row(), "a glance has no top row");
        let _ = app.view();
        let mut start = demo_app();
        let _ = start.update(Message::Resized(WIDE));
        assert!(!start.has_top_row(), "before the account is known");
        let _ = start.update(Message::AccountLoaded(Ok(Vec::new())));
        assert!(!start.has_top_row(), "signing in fills the window");
        let _ = start.view();
    }

    /// Issue #459: a narrow header has no room for refresh beside the top row's pieces; its "Day ▾"
    /// menu carries it, and a refresh closes the menu.
    #[test]
    fn a_narrow_window_refreshes_from_the_view_menu() {
        let mut app = launched(&["--demo"]);
        let _ = app.update(Message::Resized(NARROW));
        let _ = app.update(Message::ToggleMenu(Menu::View));
        assert_eq!(app.menu, Some(Menu::View));
        let _ = app.view();
        let _ = app.update(Message::Refresh);
        assert_eq!(app.menu, None, "the refresh closes the menu");
    }

    #[test]
    fn the_title_band_repeats_what_lies_over_the_window() {
        let mut app = launched(&["--demo"]);
        let _ = app.update(Message::Resized(Size::new(800.0, 600.0)));
        assert_eq!(app.cover(), Cover::Nothing);
        app.drawer = true;
        assert_eq!(app.cover(), Cover::Drawer, "the drawer over a medium window");
        let _ = app.update(Message::Resized(Size::new(240.0, 160.0)));
        assert_eq!(app.cover(), Cover::Nothing, "a glance shows no drawer");

        let mut edit = launched(&["--demo", "--open", "editor"]);
        edit.drawer = true;
        for (size, cover) in [
            (Size::new(800.0, 600.0), Cover::Panel),
            (Size::new(420.0, 780.0), Cover::Filled(Surface::Panel)),
            (Size::new(1600.0, 1000.0), Cover::Nothing),
        ] {
            let _ = edit.update(Message::Resized(size));
            assert_eq!(edit.cover(), cover, "{size:?}: the editor's panel lies above the drawer");
        }
    }

    /// Issue #797: `--event=<uid>` is read without `--demo` as well, also a uid that looks like a flag; an empty one,
    /// one with control characters or one too long is refused.
    #[test]
    fn the_start_event_is_a_uid() {
        let event = |words: &[&str]| Launch::parse(&args(words)).map(|launch| launch.event);
        assert_eq!(event(&["--event=7d1e-5b2a"]), Ok(Some("7d1e-5b2a".into())));
        assert_eq!(event(&["--event=--demo"]), Ok(Some("--demo".into())));
        assert_eq!(event(&["--event", "7d1e"]), Ok(Some("7d1e".into())));
        assert_eq!(event(&["--demo", "--events"]), Ok(None));
        let long = format!("--event={}", "a".repeat(EVENT_MAX + 1));
        for bad in [&["--event="][..], &["--event=a\nb"], &[long.as_str()]] {
            assert!(matches!(event(bad), Err(LaunchError::BadEvent(_))), "{bad:?}");
        }
        assert_eq!(event(&["--event"]), Err(LaunchError::MissingValue("--event")));
    }

    /// `event` as an occurrence of a series `uid` from `start` for an hour.
    fn occurrence(event: &Event, uid: &str, start: NaiveDateTime) -> Event {
        let at = to_utc(start);
        let start = EventTime::DateTime(at);
        Event {
            uid: uid.into(),
            start,
            end: Some(EventTime::DateTime(at + Days::hours(1))),
            recurring: true,
            recurrence_id: Some(start),
            ..event.clone()
        }
    }

    /// Issue #797: `--event=<uid>` looks for the event in every day the core caches, then opens the week of its next
    /// occurrence with it chosen, and loads that week; an unknown uid leaves the window as it starts.
    #[test]
    fn the_start_event_opens_its_week_with_it_chosen() {
        let start = |uid: &str| {
            let words = ["--demo", "--now", "2026-10-07T14:20", &format!("--event={uid}")].map(str::to_string);
            let launch = Launch::parse(&words).expect("valid parameters");
            let (app, _) = App::new(launch.source(&words), launch);
            app
        };
        let mut app = start("sought");
        let today = app.now.date();
        let wide = (today - Days::days(SEEK_BACK_DAYS), today + Days::days(SEEK_AHEAD_DAYS));
        assert_eq!(app.load_range(), wide, "the first load looks in every cached day");
        let (collections, mut events, _) = torro_pim::demo::sample(today);
        let base = events.iter().find(|event| !event.recurring).cloned().expect("the demo has single events");
        let (past, next) = (today - Days::days(14), today + Days::days(10));
        let at_nine = |day: NaiveDate| day.and_time(NaiveTime::from_hms_opt(9, 0, 0).unwrap_or(NaiveTime::MIN));
        events.push(occurrence(&base, "sought", at_nine(next)));
        events.push(occurrence(&base, "sought", at_nine(past)));
        let _ = app.update(Message::AccountLoaded(Ok(two_accounts())));
        let _ = app.update(Message::Loaded(Ok((collections.clone(), events.clone()))));
        assert_eq!((app.view, app.anchor), (CalView::Week, next), "the week of the next occurrence");
        let open = app.editor.as_ref().and_then(Editor::event).expect("the event is open");
        assert_eq!((open.uid.as_str(), local_start(open)), ("sought", at_nine(next)));
        assert!(app.launch.event.is_none(), "taken once");
        assert_ne!(app.load_range(), wide, "then the week is loaded");
        // The reload of the week finds it again, chosen.
        let _ = app.update(Message::Loaded(Ok((collections.clone(), events.clone()))));
        let chosen = app.view_data().selected.expect("chosen in the week");
        assert_eq!(local_start(&app.events[chosen]), at_nine(next));

        let mut unknown = start("gone");
        let _ = unknown.update(Message::AccountLoaded(Ok(two_accounts())));
        let _ = unknown.update(Message::Loaded(Ok((collections, events))));
        assert!(unknown.editor.is_none(), "nothing open");
        assert_eq!(unknown.anchor, today, "the window as it starts");
        assert!(unknown.launch.event.is_none());
        assert_ne!(unknown.load_range(), wide, "loaded again for today");
    }

    /// The occurrence `--event` opens: the first not ended by now, a running one included; all past, the last.
    #[test]
    fn the_next_occurrence_is_the_first_not_ended() {
        let now = NaiveDate::from_ymd_opt(2026, 10, 7).and_then(|day| day.and_hms_opt(14, 20, 0)).expect("a time");
        let (_, events, _) = torro_pim::demo::sample(now.date());
        let base = events.iter().find(|event| !event.recurring).cloned().expect("a single event");
        let hours = |hours: i64| now + Days::hours(hours);
        let series = vec![
            occurrence(&base, "s", hours(48)),
            occurrence(&base, "s", hours(-48)),
            occurrence(&base, "s", now - Days::minutes(30)),
            occurrence(&base, "other", hours(1)),
        ];
        assert_eq!(next_occurrence(&series, "s", now), Some(2), "the one running now");
        assert_eq!(next_occurrence(&series, "s", hours(2)), Some(0), "the next one");
        assert_eq!(next_occurrence(&series, "s", hours(72)), Some(0), "all past: the last");
        assert_eq!(next_occurrence(&series, "gone", now), None);
    }

    #[test]
    fn every_state_of_open_is_parsed_in_both_spellings() {
        for (name, open) in Open::ALL {
            let expected = Launch { open: Some(open), ..Launch::default() };
            assert_eq!(Launch::parse(&args(&["--demo", "--open", name])), Ok(expected.clone()), "{name}");
            assert_eq!(Launch::parse(&args(&["--demo", &format!("--open={name}")])), Ok(expected), "{name}");
        }
        assert_eq!(Launch::parse(&args(&["--demo"])), Ok(Launch::default()));
        assert_eq!(Launch::parse(&[]), Ok(Launch::default()));
    }

    #[test]
    fn appearance_and_now_are_parsed() {
        let launch = Launch::parse(&args(&["--demo", "--appearance", "light", "--now", "2026-10-12T10:30"]))
            .expect("valid parameters");
        assert_eq!(launch.appearance, Some(Appearance::Light));
        assert_eq!(launch.now, Some(date(2026, 10, 12).and_hms_opt(10, 30, 0).expect("valid time")));
        for (word, appearance) in
            [("light", Appearance::Light), ("dark", Appearance::Dark), ("system", Appearance::System)]
        {
            let launch = Launch::parse(&args(&["--appearance", word])).expect("works without --demo");
            assert_eq!(launch.appearance, Some(appearance));
        }
    }

    #[test]
    fn a_design_is_chosen_only_with_the_demo() {
        let launch = Launch::parse(&args(&["--demo", "--design", "torro"])).expect("the standard is always there");
        assert_eq!(launch.design.as_deref(), Some("torro"));
        assert_eq!(Launch::parse(&args(&["--design", "torro"])), Err(LaunchError::NeedsDemo("--design")));

        // Task L.22: a font and a colour scheme of their own, each from its folder, also only with the demo.
        let parts = Launch::parse(&args(&["--demo", "--font", "torro", "--color-scheme", "torro"])).expect("standards");
        assert_eq!((parts.font.as_deref(), parts.color_scheme.as_deref()), (Some("torro"), Some("torro")));
        assert_eq!((parts.forced().design, parts.forced().font.as_deref()), (None, Some("torro")));
        assert_eq!(Launch::parse(&args(&["--font", "torro"])), Err(LaunchError::NeedsDemo("--font")));
        assert_eq!(Launch::parse(&args(&["--color-scheme", "torro"])), Err(LaunchError::NeedsDemo("--color-scheme")));
        let unknown = Launch::parse(&args(&["--demo", "--color-scheme", "no-such-scheme"])).expect_err("unknown");
        assert!(unknown.to_string().contains("--color-scheme"), "{unknown}");
        assert_eq!(Launch::parse(&args(&["--demo", "--design"])), Err(LaunchError::MissingValue("--design")));
        // Which ids are valid is `torro_gui::design::is_choice`'s test; it reads the user's designs folder.
    }

    /// Issue #484: the medium header keeps "New event" with its word while the window holds the title,
    /// the buttons and the word, and shrinks it to "+" below that; the timeline's "Nights" asks for
    /// more room than the week. Since issue #601 the top row's title takes room too: the standard's
    /// 800 shrinks the button of the week.
    #[test]
    fn the_medium_header_shrinks_new_event_only_when_it_lacks_room() {
        let mut app = launched(&["--demo"]);
        let fits = |app: &mut App, view: CalView, width: f32| {
            app.view = view;
            app.size = Size::new(width, 600.0);
            let (title, note) = app.title_parts();
            app.medium_header_fits(title_words(&title, note.as_deref()))
        };
        assert!(fits(&mut app, CalView::Week, 1000.0), "a wide medium window has room");
        // Issue #601: beside the top row's title the standard's 800 no longer holds the word.
        assert!(!fits(&mut app, CalView::Week, 800.0), "800 shrinks the button beside the title");
        assert!(!fits(&mut app, CalView::Week, 620.0), "a slim one does not");
        let least = |app: &mut App, view: CalView| (600..1024).find(|w| fits(app, view, *w as f32));
        let (week, timeline) = (least(&mut app, CalView::Week), least(&mut app, CalView::Timeline));
        assert!(timeline > week, "Nights asks for more: {week:?} < {timeline:?}");
    }

    /// The message "design changed" (task L.3, issue #484): the stored setting arrives and the window
    /// follows it; an id that is no spacing level (an old design of the designs folder) gives the
    /// standard. Dense itself is only read here the way the window reads it, not switched to: it has
    /// other values, and the tests beside this one read the standard's tokens.
    #[test]
    fn the_stored_design_is_drawn_and_an_unknown_one_gives_the_standard() {
        let mut app = launched(&["--demo"]);
        app.design = Follow::new(None).in_folders(design::Folders::default());
        let _ = app.update(Message::Design(design::Message::Stored(Ok(design::Chosen {
            design: "plex".into(),
            ..design::Chosen::standard()
        }))));
        assert!(design::active().is_standard(), "an old design is no level: the standard");
        let _: Element<'_, Message> = app.view();
        let chosen = design::Chosen { design: "dense".into(), ..design::Chosen::standard() };
        assert_eq!(design::Folders::default().select(&chosen).design.id, "dense", "what the window would draw");
    }

    #[test]
    fn bad_parameters_name_the_valid_values() {
        let err = Launch::parse(&args(&["--demo", "--open", "popup"])).expect_err("unknown state");
        let text = err.to_string();
        assert!(text.contains("\"popup\"") && text.contains("--open"), "{text}");
        for (name, _) in Open::ALL {
            assert!(text.contains(name), "{name} is listed in: {text}");
        }
        let err = Launch::parse(&args(&["--appearance", "sepia"])).expect_err("unknown appearance");
        assert!(err.to_string().ends_with("valid values: light, dark, system"), "{err}");
        assert_eq!(Launch::parse(&args(&["--demo", "--open"])), Err(LaunchError::MissingValue("--open")));
        assert_eq!(Launch::parse(&args(&["--open", "week"])), Err(LaunchError::NeedsDemo("--open")));
        assert_eq!(Launch::parse(&args(&["--now", "2026-10-12T10:30"])), Err(LaunchError::NeedsDemo("--now")));
        for bad in ["tomorrow", "2026-10-12", "2026-10-12 10:30", "2026-13-01T10:30"] {
            assert_eq!(Launch::parse(&args(&["--demo", "--now", bad])), Err(LaunchError::BadNow(bad.into())), "{bad}");
        }
    }

    #[test]
    fn the_view_states_choose_the_view() {
        for (word, view) in [
            ("day", CalView::Day),
            ("week", CalView::Week),
            ("month", CalView::Month),
            ("agenda", CalView::Agenda),
            ("timeline", CalView::Timeline),
            ("radar", CalView::Radar),
        ] {
            assert_eq!(launched(&["--demo", "--open", word]).view, view);
        }
    }

    fn at(day: u32, hour: u32, minute: u32) -> NaiveDateTime {
        date(2026, 10, day).and_hms_opt(hour, minute, 0).expect("valid time")
    }

    /// The radar of the demo on Tuesday 13 October 2026 at 14:20, wide.
    fn radar_app() -> App {
        let mut app = launched(&["--demo", "--open", "radar", "--now", "2026-10-13T14:20"]);
        let _ = app.update(Message::Resized(WIDE));
        app
    }

    #[test]
    fn the_radar_pages_days_and_turns_the_hour_on_the_dial() {
        let mut app = radar_app();
        assert_eq!((app.shown(), app.radar_start()), (CalView::Radar, at(13, 14, 20)), "today at now");
        assert_eq!(
            app.range(),
            (date(2026, 10, 12), date(2026, 10, 21)),
            "the evening before to the mini radars' last day"
        );
        let _ = app.update(Message::Turn(views::radar::HOUR_STEP));
        let _ = app.update(Message::Turn(-views::radar::WHEEL_STEP));
        assert_eq!((app.turn, app.radar_start()), (45, at(13, 15, 5)), "an hour on, a quarter back");
        // Turned past midnight the header names the next day; the day itself stays.
        let _ = app.update(Message::Turn(10 * 60));
        assert_eq!((app.anchor, app.radar_start().date()), (date(2026, 10, 13), date(2026, 10, 14)));
        assert_eq!(app.title_parts().0, format_long_date(date(2026, 10, 14)));
        for _ in 0..30 {
            let _ = app.update(Message::Turn(views::radar::HOUR_STEP));
        }
        assert_eq!(app.turn, 24 * 60, "a day ahead at most");
        let _ = app.update(Message::SetView(CalView::Week));
        let _ = app.update(Message::SetView(CalView::Radar));
        assert_eq!(app.turn, 24 * 60, "kept while another view is shown");
        // › and → page a day, the dial back at the start of that day: 08:00 or earlier.
        let _ = app.update(Message::Next);
        assert_eq!((app.anchor, app.turn), (date(2026, 10, 14), 0));
        let start = app.radar_start();
        assert_eq!(start.date(), date(2026, 10, 14));
        assert!(start.time() <= NaiveTime::from_hms_opt(8, 0, 0).expect("time"), "{start}");
        assert!(start.time() >= NaiveTime::from_hms_opt(6, 0, 0).expect("time"), "{start}");
        let _ = app.update(Message::Turn(30));
        let _ = app.update(Message::Prev);
        let _ = app.update(Message::Prev);
        assert_eq!((app.anchor, app.turn), (date(2026, 10, 12), 0), "‹ twice: Monday");
        let _ = app.update(Message::Today);
        assert_eq!((app.anchor, app.turn, app.radar_start()), (date(2026, 10, 13), 0, at(13, 14, 20)));
    }

    #[test]
    fn the_arrows_page_the_radar_by_days() {
        use iced::keyboard::{Event, Key, Location, Modifiers, key::Named, key::Physical};
        let arrow = |named: Named| {
            iced::Event::Keyboard(Event::KeyPressed {
                key: Key::Named(named),
                modified_key: Key::Named(named),
                physical_key: Physical::Unidentified(iced::keyboard::key::NativeCode::Unidentified),
                location: Location::Standard,
                modifiers: Modifiers::empty(),
                text: None,
                repeat: false,
            })
        };
        let id = iced::window::Id::unique();
        let ignored = iced::event::Status::Ignored;
        let mut app = radar_app();
        let right = shortcut(arrow(Named::ArrowRight), ignored, id).expect("→ is taken");
        let _ = app.update(right);
        assert_eq!((app.anchor, app.turn), (date(2026, 10, 14), 0));
        let left = shortcut(arrow(Named::ArrowLeft), ignored, id).expect("← is taken");
        let _ = app.update(left);
        assert_eq!(app.anchor, date(2026, 10, 13));
        // ↑ ↓ are the radar's alone: an hour earlier or later.
        assert!(shortcut(arrow(Named::ArrowDown), ignored, id).is_none(), "not for the other views");
        let down = radar_shortcut(arrow(Named::ArrowDown), ignored, id);
        assert!(matches!(down, Some(Message::Turn(60))), "{down:?}");
        let up = radar_shortcut(arrow(Named::ArrowUp), ignored, id);
        assert!(matches!(up, Some(Message::Turn(-60))), "{up:?}");
        assert!(radar_shortcut(arrow(Named::ArrowUp), iced::event::Status::Captured, id).is_none());
        assert!(radar_shortcut(arrow(Named::ArrowRight), ignored, id).is_none(), "← → stay with paging");
        let _ = app.update(down.expect("down"));
        assert_eq!(app.radar_start(), at(13, 15, 20));
    }

    #[test]
    fn a_day_in_the_small_month_or_the_week_strip_stays_in_the_radar() {
        let mut app = radar_app();
        let _ = app.update(Message::Turn(90));
        // The small month (wide) and the week strip (narrow) both send `GoTo`.
        let _ = app.update(Message::GoTo(date(2026, 11, 3)));
        assert_eq!(
            (app.view, app.shown(), app.anchor, app.turn),
            (CalView::Radar, CalView::Radar, date(2026, 11, 3), 0)
        );
        assert_eq!(app.mini_month, date(2026, 11, 1));
        let _ = app.update(Message::Resized(NARROW));
        let _ = app.update(Message::GoTo(date(2026, 11, 5)));
        assert_eq!((app.shown(), app.anchor), (CalView::Radar, date(2026, 11, 5)));
        // The 5th is on the page the 3rd opened (4th to 10th), so it stays.
        assert_eq!(app.load_range(), (date(2026, 11, 2), date(2026, 11, 11)), "the strip's week and the radar's days");
        let _ = app.view();
    }

    #[test]
    fn a_mini_radar_opens_its_day_in_the_radar_unturned() {
        let mut app = radar_app();
        // The range reaches through the seventh day after the shown one, so its mini radar is full.
        let (_, after) = app.range();
        assert_eq!(after, app.anchor + Days::days(views::radar::COMING_DAYS + 1));
        let _ = app.view();
        // A tile sends `GoTo` its day: the radar stays and opens it at its start, unturned.
        let _ = app.update(Message::Turn(90));
        let _ = app.update(Message::GoTo(date(2026, 10, 16)));
        assert_eq!(
            (app.view, app.shown(), app.anchor, app.turn),
            (CalView::Radar, CalView::Radar, date(2026, 10, 16), 0)
        );
        assert_eq!(app.radar_start().date(), date(2026, 10, 16));
        for class in [Size::new(800.0, 600.0), NARROW] {
            let _ = app.update(Message::Resized(class));
            let _ = app.view();
        }
    }

    #[test]
    fn a_mini_radar_clicked_leaves_the_tiles_where_they_are_and_arrows_browse_them() {
        let mut app = radar_app();
        let today = app.anchor;
        assert_eq!(app.coming, today + Days::days(1), "the page starts after the shown day");
        // A tile three days on: the radar shows it, the page stays.
        let _ = app.update(Message::GoTo(today + Days::days(3)));
        assert_eq!((app.anchor, app.coming), (today + Days::days(3), today + Days::days(1)));
        // ‹ › browse a week at a time; the radar stays on its day and the range loads both.
        let _ = app.update(Message::ComingPage(1));
        assert_eq!((app.anchor, app.coming), (today + Days::days(3), today + Days::days(8)));
        assert_eq!(app.range(), (today + Days::days(2), today + Days::days(15)));
        let _ = app.view();
        // A tile of the browsed page keeps it too.
        let _ = app.update(Message::GoTo(today + Days::days(10)));
        assert_eq!(app.coming, today + Days::days(8));
        let _ = app.update(Message::ComingPage(-2));
        assert_eq!(app.coming, today - Days::days(6));
        assert_eq!(app.range(), (today - Days::days(6), today + Days::days(13)));
        // "Today" on that page keeps it, today's tile marked…
        let _ = app.update(Message::Today);
        assert_eq!((app.anchor, app.coming), (today, today - Days::days(6)));
        // …and leaves a page without today behind: it starts after today again.
        let _ = app.update(Message::ComingPage(3));
        let _ = app.update(Message::Today);
        assert_eq!((app.anchor, app.coming), (today, today + Days::days(1)));
    }

    #[test]
    fn the_radar_key_is_r() {
        use iced::keyboard::{Event, Key, Location, Modifiers, key::Physical};
        let press = iced::Event::Keyboard(Event::KeyPressed {
            key: Key::Character("r".into()),
            modified_key: Key::Character("r".into()),
            physical_key: Physical::Unidentified(iced::keyboard::key::NativeCode::Unidentified),
            location: Location::Standard,
            modifiers: Modifiers::empty(),
            text: Some("r".into()),
            repeat: false,
        });
        let message = shortcut(press, iced::event::Status::Ignored, iced::window::Id::unique());
        assert!(matches!(message, Some(Message::SetView(CalView::Radar))));
        assert_eq!(CalView::Radar.key(), "R");
    }

    #[test]
    fn the_menu_states_start_with_the_menu_open() {
        let menu = launched(&["--demo", "--open", "menu"]);
        assert_eq!((menu.menu, menu.drawer), (Some(Menu::View), false));
        let drawer = launched(&["--demo", "--open", "drawer"]);
        assert_eq!((drawer.menu, drawer.drawer), (None, true));
    }

    #[test]
    fn the_editor_states_open_once_the_events_are_in() {
        let (app, _) = App::new(Source::from_args(args(&["--demo"])), Launch::default());
        assert!(app.editor.is_none());
        let edit = launched(&["--demo", "--open", "editor"]);
        let mut editor = edit.editor.clone().expect("the editor is open");
        // Only an existing event can be deleted: this one is the first that is not a series.
        assert!(matches!(editor.update(editor::Message::Delete), editor::Action::None), "it asks first");
        assert!(
            matches!(editor.update(editor::Message::ConfirmDelete(None)), editor::Action::Delete(event, None) if !event.recurring)
        );
        let new = launched(&["--demo", "--open", "editor-new"]);
        let editor = new.editor.as_ref().expect("the editor is open");
        assert!(editor.event().is_none(), "it is a draft");
        let read_only = launched(&["--demo", "--open", "editor-read-only"]);
        let mut editor = read_only.editor.clone().expect("the editor is open");
        assert!(editor.event().is_some_and(|event| !event.recurring));
        assert!(matches!(editor.update(editor::Message::Delete), editor::Action::None));
        assert!(
            matches!(editor.update(editor::Message::ConfirmDelete(None)), editor::Action::None),
            "as if its calendar were read-only: nothing to delete"
        );
        // Task TE.7: an occurrence of the standup, edited like any other event, with its scope.
        let series = launched(&["--demo", "--open", "editor-series"]);
        let mut editor = series.editor.clone().expect("the editor is open");
        assert!(editor.event().is_some_and(|event| event.recurring && !event.exceptions.is_empty()));
        let _ = editor.update(editor::Message::Location("Room 7".into()));
        assert!(
            matches!(editor.update(editor::Message::Flush), editor::Action::Save(_, Some(SeriesScope::Occurrence))),
            "This event at first"
        );
        // Closing it does not bring it back with the next reload.
        let mut closed = launched(&["--demo", "--open", "editor"]);
        let _ = closed.update(Message::Editor(editor::Message::Close));
        let (collections, events, _) = torro_pim::demo::sample(closed.now.date());
        let _ = closed.update(Message::Loaded(Ok((collections, events))));
        assert!(closed.editor.is_none());
    }

    #[test]
    fn loading_never_ends_and_the_error_comes_at_once() {
        let mut loading = launched(&["--demo", "--open", "loading"]);
        assert_eq!(loading.load().units(), 0, "nothing is asked for");
        let mut error = launched(&["--demo", "--open", "error"]);
        assert_eq!(error.load().units(), 1, "the error is the answer");
        let _ = error.update(Message::Loaded(Err(DEMO_ERROR.into())));
        assert_eq!(error.error, Some(load_failed(DEMO_ERROR)));
    }

    #[test]
    fn now_fixes_the_time_and_the_demo_data_around_it() {
        let words = ["--demo", "--now", "2026-03-04T08:15"];
        let mut app = launched(&words);
        let pinned = date(2026, 3, 4).and_hms_opt(8, 15, 0).expect("valid time");
        assert_eq!((app.now, app.anchor), (pinned, pinned.date()));
        let _ = app.update(Message::Tick);
        assert_eq!(app.now, pinned, "the clock does not run on");
        let _ = app.update(Message::Today);
        assert_eq!(app.anchor, pinned.date());
        assert!(app.launch.source(&args(&words)).is_demo());
    }

    #[test]
    fn the_appearance_parameter_beats_the_stored_one_in_this_process_only() {
        let mut app = launched(&["--appearance", "light", "--demo"]);
        let _ = app.update(Message::Appearance(Ok(Appearance::Dark)));
        assert_eq!(app.theme(), theme::light());
        assert_eq!(app.appearance, Appearance::Dark, "the stored value is kept as it is");
        let mut system = launched(&["--appearance", "system", "--demo"]);
        let _ = system.update(Message::Appearance(Ok(Appearance::Dark)));
        let _ = system.update(Message::SystemMode(Mode::Light));
        assert_eq!(system.theme(), theme::light(), "system follows the desktop whatever is stored");
    }

    #[test]
    fn without_a_preference_the_system_appearance_is_dark() {
        assert_eq!(demo_app().theme(), theme::theme());
    }

    /// Zooming in shrinks the window in logical pixels, so the layout changes like a browser's:
    /// 1440 wide at 150 % is 960, the medium layout. The demo keeps the zoom in the process.
    #[test]
    fn zooming_in_switches_the_size_class_like_a_browser() {
        use torro_gui::zoom::Step;
        let mut app = launched(&["--demo"]);
        let _ = app.update(Message::Resized(Size::new(1440.0, 900.0)));
        assert_eq!(app.class(), SizeClass::Wide);
        for _ in 0..3 {
            let _ = app.update(Message::Zoom(zoom::Message::Step(Step::In)));
        }
        assert_eq!(app.scale_factor(), 1.5);
        assert!((app.size.width - 960.0).abs() < 0.01, "{:?}", app.size);
        assert_eq!(app.class(), SizeClass::Medium);
        let _ = app.update(Message::Zoom(zoom::Message::Step(Step::Reset)));
        assert_eq!((app.scale_factor(), app.class()), (1.0, SizeClass::Wide));
    }

    fn quarter(hour: u32, minute: u32) -> Quarter {
        Quarter::new(hour, minute).expect("quarter")
    }

    #[test]
    fn the_stored_night_is_taken_over_unless_a_save_is_on_its_way() {
        let mut app = launched(&["--demo"]);
        assert_eq!(app.night, Night::DEFAULT);
        let late = Night { from: quarter(23, 30), to: quarter(7, 0) };
        let early = WorkingHours { from: quarter(7, 30), to: quarter(16, 0) };
        let _ = app.update(Message::Night(Ok((late, early))));
        assert_eq!(app.night, late, "a change made elsewhere arrives");
        assert_eq!(app.working_hours, early, "and the working hours with it");
        let _ = app.update(Message::Night(Err("starting".into())));
        assert_eq!(app.night, late, "a core that does not answer keeps the night");
        app.night_saving = true;
        let _ = app.update(Message::Night(Ok((Night::DEFAULT, WorkingHours::DEFAULT))));
        assert_eq!(app.night, late, "the stored night is the old one while ours is on its way");
        assert_eq!(app.working_hours, WorkingHours::DEFAULT, "the working hours are not on their way from here");
        let _ = app.update(Message::NightSaved(Ok(())));
        assert!(!app.night_saving);
    }

    #[test]
    fn the_card_sets_the_night_or_none() {
        let mut app = launched(&["--demo", "--open", "timeline"]);
        let moon = Rectangle::new(iced::Point::new(900.0, 300.0), Size::new(24.0, 24.0));
        let _ = app.update(Message::EditNight { fold: None, at: Some(moon) });
        assert_eq!(
            app.night_card.map(|card| (card.at, card.from, card.to)),
            Some((Some(moon), quarter(22, 0), quarter(6, 0)))
        );
        let _ = app.update(Message::NightFrom(quarter(23, 30)));
        let _ = app.update(Message::NightTo(quarter(7, 0)));
        assert_eq!(app.night, Night::DEFAULT, "nothing changes before Save");
        let _ = app.update(Message::SaveNight);
        assert_eq!((app.night, app.night_card), (Night { from: quarter(23, 30), to: quarter(7, 0) }, None));
        let _ = app.update(Message::EditNight { fold: None, at: None });
        let _ = app.update(Message::NoNight);
        assert!(app.night.is_none() && app.night_card.is_none(), "{:?}", app.night);
        let _ = app.view();
    }

    #[test]
    fn escape_and_a_click_beside_close_the_card_without_saving() {
        let mut app = launched(&["--demo", "--open", "night"]);
        assert!(app.night_card.is_some(), "--open night opens it");
        let _ = app.update(Message::NightFrom(quarter(20, 0)));
        let _ = app.update(Message::Escape);
        assert_eq!((app.night_card, app.night), (None, Night::DEFAULT));
        let _ = app.update(Message::EditNight { fold: None, at: None });
        let _ = app.update(Message::CloseNight);
        assert_eq!(app.night_card, None);
    }

    /// Issue #554: "From" in the card is a Torro dropdown with search over the card; Escape closes
    /// the dropdown before the card, and a quarter hour closes it and takes the time.
    #[test]
    fn the_cards_dropdown_closes_before_the_card() {
        let mut app = launched(&["--demo", "--open", "night"]);
        let _ = app.update(Message::NightMenus(DropdownEvent::Toggle(End::From)));
        assert!(app.night_menus.is_open(&End::From));
        let _ = app.view();
        let _ = app.update(Message::Escape);
        assert!(app.night_menus.open().is_none() && app.night_card.is_some(), "the dropdown first");
        let _ = app.update(Message::NightMenus(DropdownEvent::Toggle(End::Until)));
        let _ = app.update(Message::NightTo(quarter(7, 0)));
        assert!(app.night_menus.open().is_none(), "a choice closes it");
        assert_eq!(app.night_card.map(|card| card.to), Some(quarter(7, 0)));
        let _ = app.update(Message::NightMenus(DropdownEvent::Toggle(End::From)));
        let _ = app.update(Message::CloseNight);
        assert!(app.night_menus.open().is_none(), "closing the card closes its dropdown");
    }

    /// Issue #554: an open dropdown of a settings page takes Escape before the settings close.
    #[test]
    fn escape_closes_a_settings_dropdown_first() {
        let mut app = launched(&["--demo", "--open", "week"]);
        let _ = app.update(Message::ToggleSettings);
        if let Some(pane) = app.settings.as_mut() {
            pane.host.open("reminders");
        }
        let toggle =
            calendar::reminders::Message::Menus(DropdownEvent::Toggle(calendar::reminders::Choice::DefaultLead));
        let _ = app.update(Message::SettingsPage(SettingsMessage::Reminders(toggle)));
        assert!(app.settings.as_ref().is_some_and(|pane| settings_escape(pane).is_some()));
        let _ = app.view();
        let _ = app.update(Message::Escape);
        assert!(app.settings.is_some(), "the dropdown closed, the settings stay");
        assert!(app.settings.as_ref().is_some_and(|pane| settings_escape(pane).is_none()));
        let _ = app.update(Message::Escape);
        assert!(app.settings.is_none());
    }

    /// Second review of #554: with the section menu of the narrow header open, Escape closes that
    /// menu through the host, and only the next one the settings.
    #[test]
    fn escape_closes_the_section_menu_before_the_settings() {
        let mut app = launched(&["--demo", "--open", "week"]);
        let _ = app.update(Message::ToggleSettings);
        let _ = app.update(Message::SettingsHost(torro_settings_ui::host::Message::Menu));
        let _ = app.update(Message::Escape);
        assert!(app.settings.is_some(), "the section menu closed, the settings stay");
        let _ = app.update(Message::Escape);
        assert!(app.settings.is_none());
    }

    #[test]
    fn a_double_click_folds_back_the_night_its_first_click_opened() {
        let mut app = launched(&["--demo", "--open", "timeline"]);
        let evening = app.anchor;
        let _ = app.update(Message::Timeline(timeline::Change::ToggleNight(evening)));
        assert!(format!("{:?}", app.timeline).contains(&format!("open: {{{evening:?}}}")), "the first click");
        let _ = app.update(Message::EditNight { fold: Some(evening), at: None });
        assert!(app.night_card.is_some());
        assert!(format!("{:?}", app.timeline).contains("open: {}"), "folded again: {:?}", app.timeline);
    }

    #[test]
    fn without_a_night_the_header_button_opens_the_card() {
        let mut app = launched(&["--demo", "--open", "timeline"]);
        let _ = app.update(Message::Resized(Size::new(1440.0, 900.0)));
        app.night = Night::none_at(quarter(22, 0));
        let _ = app.view();
        let _ = app.update(Message::EditNight { fold: None, at: None });
        assert!(app.night_card.is_some_and(|card| card.at.is_none()));
        let _ = app.view();
    }

    // -- Settings in the content area (task S.19) ------------------------------------------------

    /// The gear (`ToggleSettings`) opens the settings at the first section and closes them again;
    /// while they are open the window still builds in every layout.
    #[test]
    fn the_gear_toggles_the_settings_open_and_closed() {
        let mut app = launched(&["--demo"]);
        assert!(app.settings.is_none());
        let _ = app.update(Message::ToggleSettings);
        let pane = app.settings.as_ref().expect("the settings are open");
        assert_eq!(pane.host.current().id, "calendars", "the gear lands on the first section");
        for class in [SizeClass::Wide, SizeClass::Medium, SizeClass::Narrow] {
            let _ = app.update(Message::Resized(class_size(class)));
            let _ = app.view();
        }
        let _ = app.update(Message::ToggleSettings);
        assert!(app.settings.is_none(), "a second press closes them");
    }

    /// Issue #410: Accounts and AI stand behind the gear; a button of the start without an account
    /// opens Accounts with the add-account dialog of its kind, and the window draws the settings
    /// before the first account too.
    #[test]
    fn a_button_of_the_start_adds_its_account_in_the_app() {
        let launch = Launch::parse(&args(&["--demo", "--settings", "accounts"])).expect("Accounts is a word");
        assert_eq!(launch.settings.as_deref(), Some("accounts"));
        let mut app = launched(&["--demo"]);
        let _ = app.update(Message::Connect(connect::Message::Add("mail".into())));
        let pane = app.settings.as_ref().expect("the settings are open");
        assert_eq!(pane.host.current().id, "accounts");
        app.account = Some(AccountState::NotConnected);
        for class in [SizeClass::Wide, SizeClass::Narrow] {
            let _ = app.update(Message::Resized(class_size(class)));
            let _ = app.view();
        }
        app.settings = None;
        let _ = app.view();
    }

    /// `--settings <section>` opens the window with that section already open; an unknown word
    /// is refused with the valid ones.
    #[test]
    fn settings_opens_at_the_word_s_section() {
        for section in SETTINGS_SECTIONS {
            let app = launched(&["--demo", "--settings", section.id]);
            let pane = app.settings.as_ref().expect(section.id);
            assert_eq!(pane.host.current().id, section.id);
        }
        let err = Launch::parse(&args(&["--settings", "bogus"])).expect_err("unknown section");
        assert!(matches!(err, LaunchError::UnknownValue { flag: "--settings", .. }), "{err:?}");
        assert_eq!(Launch::parse(&args(&["--settings"])), Err(LaunchError::MissingValue("--settings")));
        // Unlike `--open`, `--settings` needs no `--demo`.
        assert!(Launch::parse(&args(&["--settings", "night"])).is_ok());
    }

    /// Issue #408: "Open Tasks" is there only while the tasks app is installed.
    #[test]
    fn open_tasks_needs_the_tasks_app() {
        assert!(matches!(tasks_jump(|_| true), Some(Message::OpenApp(app)) if app == AppId::TASKS.binary));
        assert!(tasks_jump(|app| app != AppId::TASKS).is_none());
    }

    /// Issue #408: `--settings` takes the suite's pages too, which the calendar shows without the
    /// main application.
    #[test]
    fn the_settings_open_at_the_suite_pages() {
        for word in ["appearance", "general"] {
            let launch = Launch::parse(&args(&["--demo", "--settings", word])).expect("valid");
            assert_eq!(launch.settings.as_deref(), Some(word));
        }
    }

    /// A click in the sidebar that shows the calendar again (a view, a calendar, "Open Tasks")
    /// closes the settings first; one that does not (an account's fold) leaves them open.
    #[test]
    fn a_sidebar_click_leaves_the_settings_the_rest_does_not() {
        let mut app = launched(&["--demo"]);
        let _ = app.update(Message::ToggleSettings);
        assert!(app.settings.is_some());
        let _ = app.update(Message::ToggleCollection("work".into()));
        assert!(app.settings.is_none(), "a calendar's switch in the sidebar shows the calendar");

        let _ = app.update(Message::ToggleSettings);
        let _ = app.update(Message::ToggleAccount("work".into()));
        assert!(app.settings.is_some(), "folding an account does not leave the settings");
    }

    /// A change behind the gear reaches the calendar at once: when the host reports the change
    /// stored ([`Outcome::Changed`]), the window asks for its events again instead of waiting up
    /// to a minute for the next tick – a calendar just hidden must leave the sidebar and the week
    /// now.
    #[test]
    fn a_change_in_the_settings_loads_the_calendar_again() {
        let mut app = launched(&["--demo"]);
        let _ = app.update(Message::ToggleSettings);
        app.loading = false;
        let fresh = Box::new(Ok(torro_settings_ui::Data::default()));
        let task =
            app.update(Message::SettingsHost(torro_settings_ui::host::Message::Sent { changed: true, result: fresh }));
        assert!(app.loading, "the events are on their way again");
        assert!(task.units() > 0, "and the night and the appearance with them");

        // A change that failed changed nothing, so nothing is loaded again.
        app.loading = false;
        let failed = Box::new(Err("not connected".to_string()));
        let task =
            app.update(Message::SettingsHost(torro_settings_ui::host::Message::Sent { changed: true, result: failed }));
        assert!(!app.loading && task.units() == 0, "the host shows the notice, the calendar stays as it is");
    }

    /// The loads after a change are the ones a tick does, under the same conditions (found in the
    /// second review of #210): an editor keeps the event it holds while the settings cover it
    /// (task S.19), so the events wait for it, as they do on every tick. The appearance and the
    /// night come either way.
    #[test]
    fn a_change_in_the_settings_leaves_an_open_editor_alone() {
        let mut app = launched(&["--demo", "--now", "2026-10-07T14:20"]);
        let _ = app.update(Message::Resized(WIDE));
        let _ = app.update(Message::OpenEvent(editable(&app)));
        let _ = app.update(Message::ToggleSettings);
        assert!(app.editor.is_some() && app.settings.is_some(), "the editor is behind the settings");

        app.loading = false;
        let task = app.settings_outcome(Outcome::Changed);
        assert!(!app.loading, "the events wait for the editor, as they do on a tick");
        assert!(app.editor.is_some(), "and the editor keeps what it holds");
        assert!(task.units() > 0, "the appearance and the night come anyway");

        // Without the editor the events come at once.
        app.editor = None;
        let _ = app.settings_outcome(Outcome::Changed);
        assert!(app.loading);
    }

    /// Escape closes a menu, the drawer or the night's card first, then the settings, and only
    /// then what is open in the side panel.
    #[test]
    fn escape_closes_the_menu_then_the_settings_then_the_panel() {
        let mut app = launched(&["--demo"]);
        let _ = app.update(Message::ToggleSettings);
        let _ = app.update(Message::ToggleMenu(Menu::View));
        let _ = app.update(Message::Escape);
        assert!(app.menu.is_none() && app.settings.is_some(), "the menu first");
        let _ = app.update(Message::Escape);
        assert!(app.settings.is_none());
    }

    /// An editor behind the open settings is out of sight: Escape closes the settings, which is
    /// what can be seen, and only the next one closes the editor. The editor keeps its event
    /// meanwhile.
    #[test]
    fn escape_closes_the_settings_before_the_hidden_editor() {
        let mut app = launched(&["--demo", "--now", "2026-10-07T14:20"]);
        let _ = app.update(Message::Resized(WIDE));
        let _ = app.update(Message::OpenEvent(editable(&app)));
        assert!(app.editor.is_some(), "an event is open in the panel");
        let _ = app.update(Message::ToggleSettings);
        assert!(app.settings.is_some() && app.editor.is_some(), "the settings cover the editor, they do not close it");
        let _ = app.update(Message::Escape);
        assert!(app.settings.is_none(), "the key acts on what is on screen");
        assert!(app.editor.is_some(), "and the editor is back with what it held");
        let _ = app.update(Message::Escape);
        assert!(app.editor.is_none(), "the next one closes the editor");
    }

    /// Each section sends exactly the request its own library tests expect; this only checks the
    /// dispatch reaches the right one.
    #[test]
    fn settings_dispatch_reaches_the_right_section() {
        let data = torro_settings_ui::Data::default();
        let mut sections = SettingsSections::default();
        let shown = settings_update(
            &mut sections,
            SettingsMessage::Calendars(collections::Message::Shown { collection: "a/work".into(), shown: false }),
            &data,
        );
        assert_eq!(
            shown,
            torro_settings_ui::Action::send(torro_ipc::Request::SetCollectionShown {
                collection: "a/work".into(),
                shown: false
            })
        );
        let reminders = settings_update(
            &mut sections,
            SettingsMessage::Reminders(calendar::reminders::Message::Enabled(true)),
            &data,
        );
        let torro_settings_ui::Action::Send(requests) = reminders else { panic!("expected Send") };
        assert!(matches!(
            requests.as_slice(),
            [torro_ipc::Request::SetSetting { key: torro_ipc::SettingKey::Reminders, .. }]
        ));
        let night = settings_update(
            &mut sections,
            SettingsMessage::Night(calendar::night::Message::From(quarter(23, 30))),
            &data,
        );
        let torro_settings_ui::Action::Send(requests) = night else { panic!("expected Send") };
        assert!(matches!(
            requests.as_slice(),
            [torro_ipc::Request::SetSetting { key: torro_ipc::SettingKey::Night, .. }]
        ));
        let working = calendar::working_hours::Message::To(quarter(16, 0));
        let working = settings_update(&mut sections, SettingsMessage::WorkingHours(working), &data);
        let torro_settings_ui::Action::Send(requests) = working else { panic!("expected Send") };
        assert!(matches!(
            requests.as_slice(),
            [torro_ipc::Request::SetSetting { key: torro_ipc::SettingKey::WorkingHours, .. }]
        ));
    }

    /// The size whose class is `class` (the three the design skill names for the Sichtprüfung).
    fn class_size(class: SizeClass) -> Size {
        match class {
            SizeClass::Wide => Size::new(1100.0, 760.0),
            SizeClass::Medium => Size::new(500.0, 760.0),
            _ => Size::new(360.0, 760.0),
        }
    }
}
