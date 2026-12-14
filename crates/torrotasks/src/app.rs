//! The tasks window: state, loading, quick add, saving, and the Linear window around it (task
//! T.1): `torro_gui::shell` with the sidebar (filters, lists, "Open Calendar", "Settings") in the
//! wide layout and a navigation menu ("Today ▾") plus drawer in the narrow one. In the wide layout
//! the sidebar collapses to a rail of icons (U.2: panel button or `[`, remembered in `ui.json`);
//! the medium layout always shows that rail. The list (`list.rs`) and the detail (`detail.rs`)
//! only render and report clicks as [`Message`]s.
//!
//! The columns (redesign R.2 in `docs/tasks/design.md`, mock-up
//! `docs/prototypes/tasks/redesign.html`) – see [`Columns`]: without an open task the list stands
//! alone and fills the content (issue #436). With one open, wide windows whose content
//! is at least [`THREE_COLUMNS_FROM`] wide show three columns – the list ([`size::list()`]), the
//! detail and the properties ([`size::props()`]) –, narrower wide and medium windows the list
//! ([`size::list_medium()`]) and the detail, narrow windows the detail instead of the list. A
//! line separates the columns. Each column has its own head in the window's header bar: the list's
//! (filter, "{n} open", Display, "New task") over the list, the detail's (path, ↑ ↓, close) over
//! detail and properties; the header line runs under both.
//!
//! Detail and properties come from `detail.rs` (task R.3) and are put in at three places:
//! [`App::detail_head`] (in the header bar), [`App::detail_column`] and
//! [`App::properties_column`]; [`App::fit`] tells the detail which layout it is in. Its editors
//! and its "…" menu float over the window like the app's menus.
//!
//! The detail has no Save button: it hands out saves as it changes, and while title or notes wait
//! to be saved a one-second timer sends `Flush` ([`AUTOSAVE`]).
//!
//! The list head has one primary button, "New task", that focuses the quick add row (the same
//! message as "New" in the sidebar's first row). The Display menu groups the list (due date, list,
//! priority, none), shows or hides completed tasks and syncs ("Sync now", with the time of the
//! last sync). There is no filter function yet, so no "Filter" button, and no "Refresh" button:
//! syncing lives in the Display menu and on `R`.
//!
//! The window size picks the layout ([`layout::of`], design skill section 6): mini and strip are
//! glances without any frame (`glance.rs`: the numbers "3 overdue · 5 today" and the next open
//! tasks, to be ticked off and nothing else); narrow, medium and wide are as described above. The
//! size is kept in the state ([`Message::Resized`]), so the keys can be switched off in a glance;
//! filter, selection, open detail, folded groups and quick add text survive every change of size.
//!
//! Issues of a GitHub filter list have a check (task G.5): ticking one closes it on GitHub through
//! the core's `save_todo` ([`Message::IssueChanged`]), and a quiet card at the bottom says "Issue
//! closed" with "Undo" (reopens it) for [`NOTICE_FOR`]. Pull requests have none; where the
//! account's token may not write issues ([`PimAccount::may_close_issues`]) the check is locked.
//!
//! The keyboard (T.3): ↑/↓ or j/k move a cursor through the rows as the list shows them (groups
//! and subtasks included) – with a task open they open the next one –, Enter opens the task under
//! it, Space ticks it, N focuses the quick add row, R syncs, Escape closes menu, drawer or detail
//! (see [`Message::Escape`]). The cursor is the highlighted row; the list scrolls to keep it in
//! view. Plain keys are ignored while a text field has the focus ([`shortcut`], [`typing`]) or a
//! menu is open.
//!
//! GitHub links (task G.6): a GitHub address or `owner/repo#12` in quick add ([`Link::pasted`])
//! goes to the core's `add_link` instead of becoming a task titled with it: in a task list a link
//! task with GitHub's title (and the due date quick add gives there), in a filter list – whose quick
//! add row says "Paste a GitHub link to pin…" – a pinned item. "Add to list ▸" in the detail of a
//! filter list's item does the same for the list picked; a card then says "Added to {list}" when
//! that is not the list shown (task G.6b). A link has the issue's check in the list
//! and the detail; ticking one goes the way of an issue of a filter list, so "Issue closed · Undo"
//! shows when the core closed the issue too – only when its answer reports the issue closed and
//! it was not before. In a list shared with others the core closes nothing (task G.6c), so no card.
//!
//! New lists (task G.8): one "New list…" under all lists of the sidebar and in the navigation menu
//! opens the dialog of `new_list.rs`, which asks what to make. A task list it makes itself
//! (`tasks.create_list`); the app then shows the new list and says "List “{name}” created". For a
//! GitHub filter list it hands over to the filter list dialog, with all GitHub accounts to choose
//! from and a back arrow to the choice.
//!
//! GitHub filter lists (tasks G.4, G.11): the "…" menu in the head of a filter list has "Edit
//! filter…" and "Delete list…". The dialog itself is `filter.rs`; the app only opens it, runs its
//! tasks and acts on its [`filter::Outcome`] (show the saved list, leave a deleted one, reload after
//! a conflict, back to the choice). The repository chosen last for a filter list is the app's: read
//! from `ui.json` at start, preselected in the next new list, written when a list is created or saved
//! (not in the demo, which stores nothing).
//!
//! Manual order (task P.3b): a single writable list can be ordered by hand – Display › Order "Due
//! date" / "Manual", stored per list in the suite settings (`settings.set_setting` `list_order`,
//! read with the settings on every tick; `--demo` keeps it in the process). In "Manual" the list
//! has no groups (`list.rs`); Alt+↑/↓ moves the task under the cursor one step among the tasks it is
//! ordered with, and a row can be dragged by its grip. A move shows at once and goes to the core's
//! `tasks.move_todo` ([`Moving`], one at a time); an error puts the list back, says so and reloads.
//!
//! Dragging to the sidebar (task G.6c): in a GitHub filter list, and in a writable list with
//! another list of its account, every row has the grip. Dragged onto a list of the sidebar that
//! takes it ([`App::drop_targets`]; that row shows a ring, `shell::drop_target`), an item of a
//! filter list becomes a link there (`tasks.add_link`, "Added to {list}"), a task moves there
//! (`tasks.save_todo` with the new list, "Moved to {list}"). Lists of another account are no
//! targets: the core refuses such a move (`unsupported`).
//!
//! Settings (task S.19, `docs/settings.md`): the gear turns the content area into one section,
//! Lists – which the suite shows, grouped by account (`torro_settings_ui::collections`,
//! `Role::TaskList`) – and back ([`App::toggle_settings`]). Shown by the library's [`Host`],
//! talking to the core through [`App::settings_backend`]; the sidebar stays, and a click there
//! that shows the list again closes the settings ([`App::leave_settings`]). `--settings lists`
//! opens the window with them open; the hint without an account still opens the control centre
//! at Accounts, unchanged. A dialog that was open stays open behind them, out of sight: no key
//! reaches it while it cannot be seen (Escape and the dialog's own keys act on the settings
//! instead, [`Message::Escape`]), and it comes back with what it held.

use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::fmt;
use std::sync::Arc;
use std::time::{Duration, Instant};

use chrono::{DateTime, Local, NaiveDate, NaiveDateTime, Utc};
use iced::theme::Mode;
use iced::widget::operation::{self, AbsoluteOffset};
use iced::widget::{Space, column, container, row, rule, stack, svg, text, text_input};
use iced::{Alignment, Background, Color, Element, Fill, Padding, Size, Subscription, Task, Theme};
use torro_core::AppId;
use torro_core::i18n::{tr, trf};
use torro_core::settings::ListOrder;
use torro_core::timing;
use torro_gui::connect::{self, Connect};
use torro_gui::design::{self, Follow};
use torro_gui::icon::{self, Icon};
use torro_gui::layout::{self, SizeClass};
use torro_gui::shell::{self, Cover, SidebarMode, Surface, Switcher, TitleButtons, TopRow};
use torro_gui::source::Source;
use torro_gui::split::{self, Limits, Split, SplitEvent};
use torro_gui::theme::{self, Appearance, palette, size, space};
use torro_gui::ui_state::{self, UiState};
use torro_gui::widgets::{self, Align, Anchor, Mark, MenuItem, MenuSection, Placement, Trail, collection_color};
use torro_gui::zoom::{self, Zoom};
use torro_gui::{style, typo};
use torro_ipc::{Request, Response, SettingKey};
use torro_pim::account::{GITHUB_KIND, account_of, combined_state_for};
use torro_pim::demo::DemoSource;
use torro_pim::model::{GitHubFilter, GitHubKind, GitHubState, Link};
use torro_pim::source::{day_move_plan, focus_taken, move_plan, postpone_plan, takes_slot};
use torro_pim::{
    AccountState, Collection, CollectionKind, EventTime, Focus, PimAccount, PimSource, ProviderError, Todo,
};
use torro_settings_ui::accounts::Group;
use torro_settings_ui::{Backend as SettingsBackend, Host, Outcome, Page, Section, collections};

use crate::detail::{self, Detail, Fit};
use crate::filter;
use crate::glance::{self, GlanceData};
use crate::list::{self, ListData};
use crate::new_list;

/// Which tasks the list shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Filter {
    /// Due today or overdue, from all lists.
    Today,
    /// With a due date, from all lists.
    Planned,
    /// Everything.
    All,
    /// One list ([`Collection::id`]).
    List(String),
}

/// The menu that is open over the window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Menu {
    /// The navigation menu of the medium and narrow layouts ("Today ▾").
    Nav,
    /// The Display menu in the header ("Show completed").
    Display,
    /// The "…" menu in the head of a GitHub filter list: "Edit filter…", "Delete list…".
    List,
}

/// The settings of this window (task S.19): which lists the suite shows, grouped by account.
/// [`Section::id`] is what `--settings <id>` takes.
const SETTINGS_SECTIONS: [Section; 1] = [Section { id: "lists", icon: Icon::ListTodo, label: "Lists" }];

/// The providers of accounts this app uses, behind its gear under Accounts (issue #410): the
/// suite's accounts stay one for every app, and these are the ones whose calendars and lists it
/// shows.
const ACCOUNT_PROVIDERS: [Group; 3] = [Group::Nextcloud, Group::Mail, Group::GitHub];

/// The kinds of account the start without an account offers, one button each (issue #410): the
/// providers under Accounts, Nextcloud first.
const CONNECT_KINDS: [&str; 3] = ["nextcloud", "mail", "github"];

/// The settings in the content area while they are open: the library's [`Host`] with
/// [`SETTINGS_SECTIONS`]. Its one section keeps no state of its own: everything it shows comes
/// straight from [`Host::data`].
struct SettingsPane {
    host: Host,
}

/// [`torro_settings_ui::Backend`] for a window on the core: one request, one answer over the
/// socket, an error answer as its message for people. The host never calls [`torro_ipc::client`]
/// itself, so a visual check with `--demo` cannot reach it (`torro_settings_ui`'s own doc).
struct CoreSettings {
    socket: std::path::PathBuf,
}

impl SettingsBackend for CoreSettings {
    fn call(&self, request: Request) -> torro_settings_ui::Answer {
        let socket = self.socket.clone();
        Box::pin(async move {
            match torro_ipc::client::call(&socket, &request).await {
                Ok(Response::Error { message, .. }) => Err(message),
                Ok(answer) => Ok(answer),
                Err(err) => Err(err.to_string()),
            }
        })
    }

    /// The answer as the core gave it, a refusal with its code (issue #410, `Backend::ask`).
    fn ask(&self, request: Request) -> torro_settings_ui::Answer {
        let socket = self.socket.clone();
        Box::pin(async move { torro_ipc::client::call(&socket, &request).await.map_err(|err| err.to_string()) })
    }
}

/// Whether `message` means the content area is to show the list again (task S.19): a click in
/// the sidebar or the navigation menu (a filter, "New list…", another app), none of which exist
/// while the settings are open.
fn shows_list(message: &Message) -> bool {
    matches!(message, Message::SetFilter(_) | Message::OpenNewList | Message::OpenApp(_) | Message::Switcher(_))
}

/// A state the window can start in (`--demo --open <state>`), so that every state can be
/// photographed from a script without clicking.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Open {
    /// The detail of the first task in the list.
    Detail,
    /// The navigation menu ("Today ▾"); only the medium and narrow header have it.
    Menu,
    /// The Display menu in the header.
    Display,
    /// The sidebar drawer of the medium and narrow layouts.
    Drawer,
    /// The detail of the first task with its due date card open.
    Due,
    /// The detail of the first open pull request in the list (a GitHub item with checks and
    /// review), so its detail can be photographed as well.
    PullRequest,
    /// The detail of the first task with its "…" menu open (Copy link, Delete task).
    More,
    /// The first GitHub filter list whose last refresh failed (else the first one): its symbol in
    /// the sidebar, the hint over the list, the rows grouped by repository.
    FilterList,
    /// The first item pinned in a filter list, in the detail with its "…" menu open (Unpin).
    Pinned,
    /// The same item with "Add to list ▸" of its "…" menu open beside it (issue #906).
    MoreList,
    /// The first writable task list in manual order (task P.3b): one run of rows, no groups.
    Manual,
    /// The same with the Display menu open on its "Order" section.
    Order,
    /// The same with its first row being dragged and the marker two places further down.
    Drag,
    /// The first filter list with its first row dragged onto the first writable list of the
    /// sidebar, which shows the ring of a drop target (task G.6c).
    Drop,
    /// The dialog "New GitHub filter list" of the first GitHub account, as after the choice.
    FilterNew,
    /// The same with the dropdown of repositories open.
    FilterRepos,
    /// The dialog "Edit filter list" of the first filter list, shown behind it.
    FilterEdit,
    /// "Edit filter list" of the first filter list scrolled to its end: name, colour, "GitHub
    /// search" with the searches.
    FilterSearch,
    /// The dialog "Edit filter list" of the first filter list with one search in one repository
    /// ("Torro bugs" in the demo): its labels chosen as chips.
    FilterRepo,
    /// The question before deleting the first filter list.
    FilterDelete,
    /// "New list…": the choice between a task list and a GitHub filter list (task G.8).
    NewList,
    /// "New task list", the form after the choice, on the first Nextcloud account.
    NewTaskList,
    /// A task list "Reading" just made through the form: the new list shown, the card "List
    /// “Reading” created" at the bottom.
    ListCreated,
    /// The error state with its "Retry".
    Error,
    /// No tasks at all.
    Empty,
    /// The loading state, kept for good.
    Loading,
}

impl Open {
    const ALL: [(&'static str, Open); 26] = [
        ("detail", Open::Detail),
        ("menu", Open::Menu),
        ("display", Open::Display),
        ("drawer", Open::Drawer),
        ("due", Open::Due),
        ("pr", Open::PullRequest),
        ("more", Open::More),
        ("filter", Open::FilterList),
        ("pinned", Open::Pinned),
        ("more-list", Open::MoreList),
        ("manual", Open::Manual),
        ("order", Open::Order),
        ("drag", Open::Drag),
        ("drop", Open::Drop),
        ("filter-new", Open::FilterNew),
        ("filter-repos", Open::FilterRepos),
        ("filter-edit", Open::FilterEdit),
        ("filter-repo", Open::FilterRepo),
        ("filter-search", Open::FilterSearch),
        ("filter-delete", Open::FilterDelete),
        ("new-list", Open::NewList),
        ("new-task-list", Open::NewTaskList),
        ("list-created", Open::ListCreated),
        ("error", Open::Error),
        ("empty", Open::Empty),
        ("loading", Open::Loading),
    ];
}

/// The start parameters of the window besides `--demo` (which [`Source`] reads):
///
/// - `--open <state>`: start in this [`Open`] state; needs `--demo`.
/// - `--appearance light|dark|system`: use this appearance in this process instead of the stored
///   one. Nothing is stored.
/// - `--design <id>`, `--font <id>`, `--color-scheme <id>`: draw with this design, font or colour scheme (task L.22, each from its own folder) instead of the standard (task L.3); needs `--demo`.
///   An id that is not a valid pack is refused with the valid ones.
/// - `--now <YYYY-MM-DDTHH:MM>`: a fixed "now" (only its day counts here) and demo data around
///   it, for pictures that can be made again; needs `--demo`. The detail counts from that day as
///   well ([`Detail::on_day`]).
/// - `--settings <section>`: open the window with its settings in the content area (task S.19),
///   at this section; works without `--demo` too.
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
    /// The task the app starts on (task E8.7b): `--task=<uid>`, read and checked by `main`
    /// (`start_task`), as the core passes it for `apps.open_app` with a `task:` target. The app
    /// opens it in the detail once the tasks are in ([`App::open_start_task`]).
    pub task: Option<String>,
    pub settings: Option<String>,
}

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
            &torro_settings_ui::outside::sections(AppId::TASKS),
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
        Ok(Launch { open, appearance, now, design, font, color_scheme, task: None, settings })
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
const DEMO_ERROR: &str = "The server did not answer (demo)";

/// The id of the quick add field, so "New" can focus it.
const QUICK_ADD: &str = "quick-add";
/// Where the quick add text starts: on the axis of the rows' titles – past the leading symbol
/// (16 in, 16 wide, 12 after it) and the priority column (14, 8 after it).
fn quick_add_start() -> f32 {
    space::l() + icon::SIZE + space::m() + icon::SIZE_SM + space::s()
}
/// Where the quick add text ends: before the key hint "N" at the right.
fn quick_add_end() -> f32 {
    space::l() + space::xl() + space::s()
}
/// Wide windows show the properties column beside the detail from this content width on (the
/// panel next to the sidebar or rail): list 460 + detail + properties 300 (mock-up).
pub const THREE_COLUMNS_FROM: f32 = 1320.0;
/// List ([`size::list_medium()`]) and detail side by side from this content width on: the detail
/// then gets at least the width of the properties column ([`size::props()`]), the narrowest column
/// the design gives a task's facts. Below it (medium windows under about 740) the detail beside
/// the list would be a sliver of wrapped words – there it replaces the list as in narrow windows.
/// The content's two border lines and the line between the columns count as well.
pub fn list_detail_from() -> f32 {
    size::list_medium() + size::props() + 3.0 * LINE
}
/// The list head keeps the label of "Display" from this list width on; narrower it is an icon
/// with a tooltip (mock-up: `@container list (max-width:439px)`).
const HEAD_LABELS_FROM: f32 = 440.0;
/// The one-pixel lines between the columns.
const LINE: f32 = size::HAIRLINE;
/// How long after the last keystroke typed title or notes are saved.
const AUTOSAVE: Duration = Duration::from_secs(1);
/// How long "Issue closed · Undo" stays (task G.5): long enough to reach "Undo", short enough not
/// to linger in a tile that runs all day.
pub const NOTICE_FOR: Duration = Duration::from_secs(8);

/// The card after an issue was closed (task G.5): "Issue closed" with "Undo".
#[derive(Debug, Clone)]
struct Notice {
    /// The closed issue as the core answered, for "Undo" when the list does not hold it any more.
    todo: Todo,
    /// When it was closed; the card goes after [`NOTICE_FOR`] ([`Message::NoticeTick`]).
    since: iced::time::Instant,
    /// The name of the list a GitHub link went to when it is not the one shown (task G.6b): the
    /// card then says "Added to {list}", without "Undo".
    added_to: Option<String>,
    /// With `added_to`: the task was moved there by dragging it onto the list (task G.6c), so the
    /// card says "Moved to {list}".
    moved: bool,
}

/// The card after a task list was made (task G.8): "List “{name}” created".
#[derive(Debug, Clone)]
struct Created {
    name: String,
    /// When it was made; the card goes after [`NOTICE_FOR`] ([`Message::NoticeTick`]).
    since: iced::time::Instant,
}

/// Moves of a list in manual order on their way to the core (task P.3b), sent one at a time: a
/// move names its tasks by `href` and needs their current etags, which the answer to the one
/// before brings. Each move shows at once ([`App::move_task`]).
#[derive(Debug, Clone)]
struct Moving {
    /// The tasks as they were before the first move not answered yet: what an error goes back to.
    undo: Vec<Todo>,
    /// Moves behind the one in flight, oldest first: the task and the one it goes in front of
    /// (`None`: the end of its level), by `href`.
    queued: VecDeque<(String, Option<String>)>,
}

/// Which task: its list and uid (task G.3b). The uid alone is not enough, since the same issue is
/// in every filter list that finds it, with the same uid; the cursor, the open detail and a drag
/// must stay on the copy the user chose.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Key {
    collection: String,
    uid: String,
}

impl Key {
    fn of(todo: &Todo) -> Key {
        Key { collection: todo.collection.clone(), uid: todo.uid.clone() }
    }

    /// `todo` is the task this names.
    fn is(&self, todo: &Todo) -> bool {
        todo.uid == self.uid && todo.collection == self.collection
    }
}

/// A row being dragged by its grip (task P.3b).
#[derive(Debug, Clone, PartialEq, Eq)]
struct Drag {
    /// The dragged task, so a reload during the drag does not mix up rows.
    key: Key,
    /// Where the marker stands: a place of [`list::drop_places`]; `None` until the pointer moved.
    place: Option<usize>,
    /// The list of the sidebar the pointer is on, when it takes the task ([`App::drop_targets`],
    /// task G.6c): the drop goes there, and the list's marker hides meanwhile.
    over: Option<String>,
}

/// The columns below the header bar (mock-up `redesign.html`), chosen by [`columns`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Columns {
    /// No task open: the list alone, as wide as the content (issue #436).
    List,
    /// Narrow windows with a task open: the detail instead of the list.
    Detail,
    /// The list ([`size::list_medium()`]) and the detail; the properties are chips in the detail.
    ListDetail,
    /// The list ([`size::list()`]), the detail and the properties column ([`size::props()`]).
    ListDetailProps,
}

/// The key in `ui.json` of the expanded sidebar's width (issue #604).
const SIDE_KEY: &str = "sidebar";
/// The key of the list's width beside the detail and the properties column.
const LIST_KEY: &str = "list";
/// The key of the list's width beside the detail alone (wide windows below [`THREE_COLUMNS_FROM`], medium).
const LIST_MEDIUM_KEY: &str = "list-medium";
/// The key of the properties column's width.
const PROPS_KEY: &str = "props";

/// The widths the person dragged (issue #604), one [`Split`] for each divider. They hold for the
/// whole app, not one filter list, so nothing jumps when the list changes.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
struct Widths {
    side: Split,
    list: Split,
    list_medium: Split,
    props: Split,
}

impl Widths {
    /// The widths stored in `ui.json`; one dragged before the file answered wins.
    fn stored(&mut self, stored: &HashMap<String, f32>) {
        for (key, split) in [
            (SIDE_KEY, &mut self.side),
            (LIST_KEY, &mut self.list),
            (LIST_MEDIUM_KEY, &mut self.list_medium),
            (PROPS_KEY, &mut self.props),
        ] {
            split.restore(stored.get(key).copied());
        }
    }
}

/// The columns for a window of `class` whose content (the panel beside sidebar or rail; the whole
/// window in narrow ones) is `content` wide, with a task open in the detail or not. Mini and strip
/// show a glance and no columns; they count as narrow here. A medium window too small for list
/// and detail side by side ([`list_detail_from()`]) shows the detail instead of the list, as a
/// narrow one does.
pub fn columns(class: SizeClass, content: f32, detail_open: bool) -> Columns {
    match (class, detail_open) {
        (_, false) => Columns::List,
        (SizeClass::Wide, true) if content >= THREE_COLUMNS_FROM => Columns::ListDetailProps,
        (SizeClass::Wide | SizeClass::Medium, true) if content >= list_detail_from() => Columns::ListDetail,
        (_, true) => Columns::Detail,
    }
}

/// The width of the content for a window `width` wide in `class`: the window less the sidebar
/// (`sidebar`: expanded or rail) and the inset margin in the wide and medium layouts, the whole
/// window otherwise.
pub fn content_width(class: SizeClass, sidebar: SidebarMode, width: f32) -> f32 {
    let side = match (class, sidebar) {
        (SizeClass::Wide, SidebarMode::Expanded) => size::sidebar(),
        (SizeClass::Wide, SidebarMode::Rail) | (SizeClass::Medium, _) => shell::rail(),
        (SizeClass::Narrow | SizeClass::Mini | SizeClass::Strip, _) => return width,
    };
    (width - side - layout::inset()).max(0.0)
}

/// The width of the list column in `columns`, inside a content `content` wide: alone the whole
/// panel (inside its border; the whole width in narrow windows), beside the detail [`size::list()`]
/// or [`size::list_medium()`]. Rows shorten after it ([`list::RowParts`]) and give a wider list to
/// the titles.
pub fn list_width(class: SizeClass, columns: Columns, content: f32) -> f32 {
    match columns {
        // Issue #436: a list capped at a reading width left most of a wide window empty beside it,
        // with the titles cut short. Like Linear's lists it takes the whole panel; the cells keep
        // their widths and the title gets the rest.
        Columns::List if matches!(class, SizeClass::Wide | SizeClass::Medium) => (content - 2.0 * LINE).max(0.0),
        Columns::List | Columns::Detail => content,
        Columns::ListDetail => size::list_medium(),
        Columns::ListDetailProps => size::list(),
    }
}

/// What quick add gives a new task when "+" of `group` was pressed (`None`: the quick add row
/// itself): `(due, priority, list)`. A due group sets its day – yesterday for "Overdue", today,
/// tomorrow for "Tomorrow", the day after for "Later", none for "No date" –, a priority group its priority, a list group its
/// list. Otherwise a task added under "Today" is due today, as before.
pub fn quick_add_fields(
    group: Option<&list::Group>,
    filter: &Filter,
    today: NaiveDate,
) -> (Option<EventTime>, Option<u8>, Option<String>) {
    use list::Group;
    let day = |date: Option<NaiveDate>| date.map(EventTime::Date);
    let by_filter = day((*filter == Filter::Today).then_some(today));
    match group {
        Some(Group::Overdue) => (day(today.pred_opt()), None, None),
        Some(Group::Today) => (day(Some(today)), None, None),
        Some(Group::Tomorrow) => (day(today.succ_opt()), None, None),
        Some(Group::Later) => (day(today.succ_opt().and_then(|d| d.succ_opt())), None, None),
        Some(Group::NoDate) => (None, None, None),
        Some(Group::List(id)) => (by_filter, None, Some(id.clone())),
        Some(Group::Priority(prio)) => (by_filter, prio.ical(), None),
        Some(Group::Completed | Group::Repo(_) | Group::All) | None => (by_filter, None, None),
    }
}

/// Minutes in an hour and in a day, for [`ago`].
const HOUR: i64 = 60;
const DAY: i64 = 24 * HOUR;

/// How long ago `then` was, for "Synced 2 min ago": "just now", "5 min ago", "3 h ago", "2 d ago".
pub fn ago(then: DateTime<Utc>, now: DateTime<Utc>) -> String {
    let minutes = (now - then).num_minutes();
    if minutes < 1 {
        tr("just now").into()
    } else if minutes < HOUR {
        trf("{n} min ago", &[("n", &minutes)])
    } else if minutes < DAY {
        trf("{n} h ago", &[("n", &(minutes / HOUR))])
    } else {
        trf("{n} d ago", &[("n", &(minutes / DAY))])
    }
}

pub struct App {
    source: Source,
    /// The start parameters; `open` also keeps the forced states (error, empty, loading) alive.
    launch: Launch,
    /// The one-time part of `launch.open` (the detail) has been done.
    opened: bool,
    /// Until the core answered at the start ([`Message::CoreReady`], issue #206): the timer waits too,
    /// so it cannot show an error for a core that is still starting.
    waiting: bool,
    today: NaiveDate,
    /// The window size, for the size class ([`layout::of`]). Kept from the window events rather
    /// than asked of the view, so that subscriptions and tests know the class too.
    size: Size,
    account: Option<AccountState>,
    /// Every account behind the data, for grouping the lists in the sidebar (task M1.3).
    accounts: Vec<PimAccount>,
    /// Accounts whose lists the sidebar has folded away. Window state, nothing is stored.
    folded: HashSet<String>,
    connect: Connect,
    collections: Vec<Collection>,
    todos: Vec<Todo>,
    filter: Filter,
    show_completed: bool,
    /// How the list groups its rows (Display menu). Window state, nothing is stored.
    group_by: list::GroupBy,
    /// How a GitHub filter list groups its rows: by repository until the Display menu says
    /// otherwise (task G.3). Kept apart from `group_by`, which filter lists do not offer all of.
    filter_group_by: list::GroupBy,
    /// Groups folded away in the list. Window state.
    collapsed: HashSet<list::Group>,
    /// The group whose "+" was pressed: the next quick add task goes there ([`quick_add_fields`]).
    quick_group: Option<list::Group>,
    /// Whether tasks have been loaded once; until then the list shows loading (or the error).
    loaded: bool,
    quick_add: String,
    /// Index into `todos` of the task open in the detail panel.
    selected: Option<usize>,
    /// The task under the keyboard cursor: the highlighted row. A [`Key`], not an index, so it
    /// survives reloads; clicking a row or opening a task moves it there.
    cursor: Option<Key>,
    /// The list's scroll offset and visible height, as last reported; none until it scrolls.
    scroll: Option<(f32, f32)>,
    detail: Option<Detail>,
    error: Option<String>,
    appearance: Appearance,
    system_mode: Mode,
    /// The open menu, if any.
    menu: Option<Menu>,
    /// Whether the sidebar drawer is open (medium and narrow layouts).
    drawer: bool,
    /// The sidebar the user chose for the wide layout, kept in `ui.json`.
    sidebar: SidebarMode,
    /// The widths the person dragged (issue #604), kept in `ui.json` for the whole app: the expanded
    /// sidebar ([`SIDE_KEY`]), the list beside the detail in three columns ([`LIST_KEY`]) and in two
    /// ([`LIST_MEDIUM_KEY`]), the properties column ([`PROPS_KEY`]).
    widths: Widths,
    /// The suite-wide zoom (Ctrl + Plus / Minus / 0), the factor of the whole window.
    zoom: Zoom,
    /// Follows the design pack the suite settings name (task L.3).
    design: Follow,
    /// "Issue closed · Undo" after ticking an issue of a filter list (task G.5).
    notice: Option<Notice>,
    /// The dialog of a GitHub filter list, while it is open (task G.4).
    filter_dialog: Option<filter::Dialog>,
    /// "New list…", while it is open (task G.8).
    new_list: Option<new_list::Dialog>,
    /// The repository chosen last for a GitHub filter list (task G.11), for every account: from
    /// `ui.json`, preselected in a new filter list.
    last_repo: Option<String>,
    /// "List “{name}” created" after a task list was made.
    created: Option<Created>,
    /// How the task lists are ordered (Display › Order, task P.3b), by list id; a list not named
    /// here is ordered by due date. From the suite settings; `--demo` keeps it in the process.
    list_orders: BTreeMap<String, ListOrder>,
    /// Changes of `list_orders` on their way to the core; until they are answered, the settings
    /// fetched meanwhile are older than what the window shows and are not taken.
    orders_saving: usize,
    /// Moves of a list in manual order the core has not answered yet.
    moving: Option<Moving>,
    /// The row being dragged by its grip, if any.
    drag: Option<Drag>,
    /// How many focus slots a day has (`focus_slots`, issue #596): from the suite settings, three
    /// until they are read; `--demo` keeps it in the process.
    focus_slots: usize,
    /// "Focus is full": a task that should get `focus` while every slot of today is taken, until the
    /// person picks the task that gives its slot up or cancels (issue #596).
    focus_full: Option<(Key, Focus)>,
    /// With "Focus is full" for a plan (PR #625): the day the waiting task goes to and the task it
    /// goes in front of; after the choice the slot is freed, then the task is planned.
    focus_plan: Option<(NaiveDate, Option<Key>)>,
    /// Changes of the focus slots on their way to the core; settings fetched meanwhile are older.
    slots_saving: usize,
    /// The settings in the content area, while they are open (task S.19).
    settings: Option<SettingsPane>,
    /// What the settings showed when they last closed, for the next time they open (issue #394):
    /// they are there at once with it and update in place.
    settings_memory: torro_settings_ui::Memory,
}

// A message may carry a whole task; two kinds do (`Saved`, `IssueChanged`), so Clippy no longer
// counts one variant as oversized. Boxing them would only add an allocation.
#[derive(Debug, Clone)]
pub enum Message {
    /// The free top row (or the band of a window without it) was pressed: drag the window (see
    /// [`shell::TopRow`], [`shell::titlebar`]).
    DragWindow,
    /// Another start of the tasks app asked for this window (issue #279, [`torro_gui::instance`]):
    /// bring it to the front.
    Raise,
    /// The window has this size (at start and after every resize).
    Resized(Size),
    /// The core answered at the start, or did not within `CORE_START_WAIT` (issue #206): the first
    /// load follows either way.
    CoreReady,
    AccountLoaded(Result<Vec<PimAccount>, String>),
    /// An account's title in the sidebar: fold or unfold its lists.
    ToggleAccount(String),
    Connect(connect::Message),
    Loaded(Result<(Vec<Collection>, Vec<Todo>), String>),
    SetFilter(Filter),
    ShowCompleted(bool),
    QuickAddChanged(String),
    QuickAddSubmit,
    /// From the list: tick or untick `todos[index]`.
    ToggleDone(usize),
    /// From the list: open `todos[index]` in the detail panel.
    Select(usize),
    /// A group head: fold or unfold the group.
    ToggleGroup(list::Group),
    /// "+" in a group head: the next quick add task goes into this group ([`quick_add_fields`]).
    AddInGroup(list::Group),
    /// The Display menu: group the list like this.
    SetGroupBy(list::GroupBy),
    Detail(detail::Message),
    Saved(Result<Todo, String>),
    Deleted(Result<(), String>),
    /// The core's answer to "Unpin" ([`detail::Action::Unpin`]).
    Unpinned(Result<(), String>),
    /// The core's answer to closing or reopening an issue of a filter list (task G.5): the issue
    /// as GitHub reports it now.
    IssueChanged(Result<Todo, String>),
    /// "Undo" in the "Issue closed" card: reopen it.
    Undo,
    /// The core's answer to a GitHub link pasted into quick add or "Add to list ▸" (task G.6): the
    /// task the list holds, and the due date and priority quick add gives a new task there
    /// ([`quick_add_fields`]), which a link in a task list then gets.
    LinkAdded(Result<Todo, String>, Option<EventTime>, Option<u8>),
    /// The clock while the card shows; it goes after [`NOTICE_FOR`].
    NoticeTick(iced::time::Instant),
    Refresh,
    Tick,
    /// The desktop's light/dark preference (once at start, then whenever it changes).
    SystemMode(Mode),
    /// The appearance stored in the suite settings; an error keeps the one we have.
    Appearance(Result<Appearance, String>),
    /// The zoom keys, the stored zoom and its badge.
    Zoom(zoom::Message),
    /// The design pack stored in the suite settings, and its fonts loaded.
    Design(design::Message),
    /// From the tools at the top of the sidebar: search and "New".
    Switcher(Switcher),
    /// Open or close the navigation menu ("Today ▾").
    ToggleNav,
    /// Open or close the Display menu in the header.
    ToggleDisplay,
    /// The panel button at the top of the sidebar, or `[`: collapses or expands the sidebar (wide),
    /// opens or closes the drawer (medium, narrow).
    ToggleSidebar,
    /// The view state stored in `ui.json`, loaded at start.
    UiState(UiState),
    /// The handle at the edge of the expanded sidebar (issue #604).
    SidebarWidth(SplitEvent),
    /// The divider between the list and the detail in three columns.
    ListWidth(SplitEvent),
    /// The divider between the list and the detail in two columns.
    ListMediumWidth(SplitEvent),
    /// The divider before the properties column.
    PropsWidth(SplitEvent),
    /// The widths stored in `ui.json`, loaded at start.
    StoredWidths(HashMap<String, f32>),
    /// The repository chosen last for a filter list, read from `ui.json` at start.
    LastRepo(Option<String>),
    /// Close the open menu and the drawer (click beside them).
    CloseMenu,
    /// Escape: closes the innermost open thing that can be seen – a menu or the drawer, then the
    /// settings while they cover the content area, then a dialog, then the detail's editor and the
    /// detail.
    Escape,
    /// Start or raise another app of the suite ([`AppId::binary`]) through the core.
    OpenApp(&'static str),
    /// The core's answer to [`Message::OpenApp`].
    AppOpened(Result<(), String>),
    /// The gear in the band or "Settings" in the sidebar/navigation menu: the settings take the
    /// content area, or give it back to the tasks (task S.19).
    ToggleSettings,
    /// One of the settings' own messages ([`Host`]).
    SettingsHost(torro_settings_ui::host::Message),
    /// What a widget of the open settings section reported.
    SettingsPage(collections::Message),
    /// The list scrolled (or was laid out): its offset and visible height.
    Scrolled(f32, f32),
    /// A key from [`shortcut`]; whether a text field is being typed in is checked first.
    Shortcut(Shortcut),
    /// The answer of that check: `true` if a text field has the focus, which swallows the key.
    ShortcutChecked(Shortcut, bool),
    /// Open the dialog of a GitHub filter list ("New filter list…", "Edit filter…", "Delete list…").
    OpenFilterDialog(filter::Open),
    /// From the open filter list dialog.
    Filter(filter::Message),
    /// "New list…" in the sidebar or the navigation menu: open the choice (task G.8).
    OpenNewList,
    /// From the open "New list…" dialog.
    NewList(new_list::Message),
    /// Open or close the "…" menu in the head of a filter list.
    ToggleListMenu,
    /// Display › Order: order the list shown like this (task P.3b). Only a single writable list
    /// has an order of its own.
    SetListOrder(ListOrder),
    /// The orders of the task lists as stored in the suite settings; an error keeps the ones we have.
    ListOrders(Result<BTreeMap<String, ListOrder>, String>),
    /// The core's answer to storing an order ([`Message::SetListOrder`]).
    ListOrderSaved(Result<(), String>),
    /// The grip of `todos[index]` was pressed: the drag begins.
    DragStart(usize),
    /// The pointer is at this height in the list's content while a row is dragged.
    DragMove(f32),
    /// The mouse button was released while a row is dragged: the task goes where the marker is, or
    /// onto the list of the sidebar the pointer is on.
    DragEnd,
    /// While a row is dragged, the pointer came onto this list of the sidebar, which takes it
    /// (task G.6c).
    DragOver(String),
    /// The pointer left this list of the sidebar again.
    DragLeave(String),
    /// The core's answer to moving a task to another list by dragging it there (task G.6c).
    TaskMoved(Result<Todo, String>),
    /// The core's answer to a move in manual order: the tasks it wrote, with their new etags.
    Moved(Result<Vec<Todo>, ProviderError>),
    /// A failed move, said again once the reload it started has come back (a reload clears the
    /// error line).
    MoveFailed(String),
    /// The mark of `todos[index]` (or F): its focus goes one step on, normal → focus → strong →
    /// normal (issue #596).
    CycleFocus(usize),
    /// "To tomorrow" in the head "Today" (or Shift+T): today's focus plan moves to tomorrow.
    PostponeFocusPlan,
    /// "Focus is full": this task gives its slot up for the one waiting.
    ReleaseFocus(Key),
    /// "Focus is full" closed without a choice.
    CloseFocusFull,
    /// The core's answer to a change of focus or a plan of the day: the tasks it wrote.
    Planned(Result<Vec<Todo>, ProviderError>),
    /// The suite settings' focus slots, read on start and every tick.
    FocusSlotsRead(Result<u8, String>),
    /// Display › Focus slots: a day has this many.
    SetFocusSlots(u8),
    /// The core's answer to storing the focus slots.
    FocusSlotsSaved(Result<(), String>),
}

/// What a plain key does in the list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shortcut {
    /// ↑: the previous row.
    Up,
    /// ↓: the next row.
    Down,
    /// Enter: open the task under the cursor.
    Open,
    /// Space: tick or untick the task under the cursor.
    Toggle,
    /// N: a new task, in the quick add row.
    New,
    /// R: sync now ("Sync now" in the Display menu).
    Sync,
    /// `[`: collapse or expand the sidebar ([`Message::ToggleSidebar`]).
    Sidebar,
    /// Alt+↑: move the task under the cursor one step up (a list in manual order).
    MoveUp,
    /// Alt+↓: move it one step down.
    MoveDown,
    /// F: the focus of the task under the cursor goes one step on (issue #596).
    Focus,
    /// 0–4: its priority, 0 none, 1 low … 4 urgent.
    Priority(list::Prio),
    /// T: it moves to tomorrow, in front of tomorrow's tasks.
    Tomorrow,
    /// Shift+T: today's focus plan moves to tomorrow.
    PostponePlan,
    /// ←: closes the submenu of the detail's open "…" menu (issue #906); nothing in the list.
    Left,
    /// →: opens the submenu under the cursor of the detail's open "…" menu; nothing in the list.
    Right,
}

/// Keyboard shortcuts of the list, like the calendar's: keys a widget already used (typing in a
/// text field, Enter in quick add) are ignored, and so is anything with Ctrl, Alt or the logo key –
/// except Alt+↑/↓, which move a task in manual order.
fn shortcut(event: iced::Event, status: iced::event::Status, _window: iced::window::Id) -> Option<Message> {
    use iced::keyboard::{Event as Key, Key as Name, key::Named};
    if status == iced::event::Status::Captured {
        return None;
    }
    let iced::Event::Keyboard(Key::KeyPressed { key, modifiers, .. }) = event else { return None };
    if shell::is_sidebar_key(&key, modifiers) {
        return Some(Message::Shortcut(Shortcut::Sidebar));
    }
    if modifiers.alt() && !modifiers.control() && !modifiers.logo() {
        return match key.as_ref() {
            Name::Named(Named::ArrowUp) => Some(Message::Shortcut(Shortcut::MoveUp)),
            Name::Named(Named::ArrowDown) => Some(Message::Shortcut(Shortcut::MoveDown)),
            _ => None,
        };
    }
    if modifiers.control() || modifiers.alt() || modifiers.logo() {
        return None;
    }
    let shortcut = match key.as_ref() {
        Name::Named(Named::ArrowUp) | Name::Character("k") => Shortcut::Up,
        Name::Named(Named::ArrowDown) | Name::Character("j") => Shortcut::Down,
        Name::Named(Named::Enter) => Shortcut::Open,
        Name::Named(Named::ArrowLeft) => Shortcut::Left,
        Name::Named(Named::ArrowRight) => Shortcut::Right,
        Name::Named(Named::Space) => Shortcut::Toggle,
        Name::Character("n") => Shortcut::New,
        Name::Character("r") => Shortcut::Sync,
        Name::Character("f") => Shortcut::Focus,
        Name::Character("t" | "T") if modifiers.shift() => Shortcut::PostponePlan,
        Name::Character("t" | "T") => Shortcut::Tomorrow,
        Name::Character("0") => Shortcut::Priority(list::Prio::None),
        Name::Character("1") => Shortcut::Priority(list::Prio::Low),
        Name::Character("2") => Shortcut::Priority(list::Prio::Medium),
        Name::Character("3") => Shortcut::Priority(list::Prio::High),
        Name::Character("4") => Shortcut::Priority(list::Prio::Urgent),
        _ => return None,
    };
    Some(Message::Shortcut(shortcut))
}

/// The ids of the text fields that can have the focus next to the list. Some keys (↑/↓, Enter in a
/// field without a submit action) are not taken by a field, so the status of the event alone does
/// not tell that someone is typing; the fields are asked instead. A new text field in this window
/// belongs here. (The title and notes editors take every key they get, so they need no entry.)
const TEXT_FIELDS: [&str; 3] = [QUICK_ADD, detail::DUE_INPUT, detail::SUBTASK_INPUT];

/// The end of a drag: the left mouse button released anywhere in the window, inside the list or
/// not (the list only hears what happens over it).
fn drag_release(event: iced::Event, _status: iced::event::Status, _window: iced::window::Id) -> Option<Message> {
    match event {
        iced::Event::Mouse(iced::mouse::Event::ButtonReleased(iced::mouse::Button::Left)) => Some(Message::DragEnd),
        _ => None,
    }
}

/// Whether one of [`TEXT_FIELDS`] has the focus. A field that is not on screen does not answer.
fn typing() -> Task<bool> {
    Task::batch(TEXT_FIELDS.map(operation::is_focused)).collect().map(|answers| answers.contains(&true))
}

impl App {
    pub fn new(source: Source, launch: Launch) -> (App, Task<Message>) {
        let open = launch.open;
        let zoom = Zoom::for_source(&source);
        let design = Follow::for_source(&source);
        let mut app = App {
            source,
            today: launch.now.map_or_else(|| Local::now().date_naive(), |now| now.date()),
            size: torro_gui::window(AppId::TASKS).size,
            account: None,
            accounts: Vec::new(),
            folded: HashSet::new(),
            connect: Connect,
            collections: Vec::new(),
            todos: Vec::new(),
            filter: Filter::Today,
            show_completed: false,
            group_by: list::GroupBy::default(),
            filter_group_by: list::GroupBy::Repo,
            collapsed: HashSet::new(),
            quick_group: None,
            loaded: false,
            quick_add: String::new(),
            selected: None,
            cursor: None,
            scroll: None,
            detail: None,
            error: None,
            appearance: Appearance::System,
            system_mode: Mode::None,
            menu: match open {
                Some(Open::Menu) => Some(Menu::Nav),
                Some(Open::Display | Open::Order) => Some(Menu::Display),
                _ => None,
            },
            drawer: matches!(open, Some(Open::Drawer)),
            sidebar: SidebarMode::default(),
            widths: Widths::default(),
            zoom,
            design,
            launch,
            opened: false,
            waiting: true,
            notice: None,
            filter_dialog: None,
            new_list: None,
            last_repo: None,
            created: None,
            list_orders: BTreeMap::new(),
            orders_saving: 0,
            moving: None,
            drag: None,
            focus_slots: usize::from(torro_core::settings::FocusSlots::DEFAULT.get()),
            focus_full: None,
            focus_plan: None,
            slots_saving: 0,
            settings: None,
            settings_memory: torro_settings_ui::Memory::default(),
        };
        // The size, and the traffic lights onto the title band's line (U.11).
        let size = Task::batch([
            iced::window::latest().and_then(iced::window::size).map(Message::Resized),
            torro_gui::place_traffic_lights(),
        ]);
        // The demo stores nothing and reads no repository of the user's: its pictures stay the same.
        let last_repo = if app.source.is_demo() {
            Task::none()
        } else {
            ui_state::load_last_repo_task(AppId::TASKS).map(Message::LastRepo)
        };
        let widths = if app.source.is_demo() {
            Task::none()
        } else {
            ui_state::load_splits_task(AppId::TASKS).map(Message::StoredWidths)
        };
        let mut tasks = vec![
            ui_state::load_task(AppId::TASKS).map(Message::UiState),
            last_repo,
            widths,
            // The first load waits for a core that is still starting (issue #206).
            {
                let source = app.source.clone();
                Task::perform(async move { source.ready().await }, |_| Message::CoreReady)
            },
            app.fetch_appearance(),
            app.fetch_list_orders(),
            app.fetch_focus_slots(),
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
        trf("Tasks · {filter}", &[("filter", &self.filter_name(&self.filter))])
    }

    pub fn subscription(&self) -> Subscription<Message> {
        let every = if self.connected() { Duration::from_secs(60) } else { Duration::from_secs(2) };
        let mut subscriptions = vec![
            torro_gui::theme::system_mode_changes().map(Message::SystemMode),
            iced::window::resize_events().map(|(_, size)| Message::Resized(size)),
            // Zoom keys work everywhere, glance views and the open detail included.
            self.zoom.subscription().map(Message::Zoom),
            // The design pack polls the core every 2 s itself and wakes the window only for a change.
            self.design.subscription().map(Message::Design),
            // A second start of the app brings this window to the front (issue #279), in every size.
            torro_gui::instance::subscription().map(|()| Message::Raise),
        ];
        // Mini and strip are displays: no keys, and nothing open that Escape could close. (A key
        // like Space must not tick off a task nobody sees.)
        if !self.is_glance() {
            // Escape closes an open menu, drawer, dialog, the settings (task S.19) or the detail;
            // nothing listens while none is open.
            if self.menu.is_some()
                || self.drawer
                || self.detail.is_some()
                || self.filter_dialog.is_some()
                || self.new_list.is_some()
                || self.drag.is_some()
                || self.settings.is_some()
            {
                subscriptions.push(widgets::escape().map(|()| Message::Escape));
            }
            // Only while a row is dragged: the release ends it wherever it happens.
            if self.drag.is_some() {
                subscriptions.push(iced::event::listen_with(drag_release));
            }
            // The keys of the list are not for a list behind a dialog, nor while the settings
            // cover it (task S.19): its own widgets take the keys, not the list's.
            if self.connected() && self.filter_dialog.is_none() && self.new_list.is_none() && self.settings.is_none() {
                subscriptions.push(iced::event::listen_with(shortcut));
            }
            // Its keys 1 and 2, only where the dialog shows – not while the settings cover it
            // ([`App::window`] draws it only without them).
            if let Some(dialog) = self.new_list.as_ref().filter(|_| self.settings.is_none()) {
                subscriptions.push(dialog.subscription().map(Message::NewList));
            }
        }
        if let Some(dialog) = &self.filter_dialog {
            subscriptions.push(dialog.subscription().map(Message::Filter));
        }
        // A submenu of the "…" menu waits for the pointer to rest (issue #906).
        if self.detail.as_ref().is_some_and(Detail::more_waiting) {
            subscriptions.push(
                iced::time::every(widgets::CASCADE_TICK)
                    .map(|now| Message::Detail(detail::Message::More(widgets::CascadeEvent::Tick(now)))),
            );
        }
        if self.detail.as_ref().is_some_and(Detail::wants_autosave) {
            subscriptions.push(iced::time::every(AUTOSAVE).map(|_| Message::Detail(detail::Message::Flush)));
        }
        // A download under Settings › Accounts asks how far it is (issue #410).
        if let Some(pane) = &self.settings {
            subscriptions.push(pane.host.subscription().map(Message::SettingsHost));
        }
        // Only while "Issue closed" or "List … created" shows: nothing ticks in a quiet window.
        if self.notice.is_some() || self.created.is_some() {
            subscriptions.push(iced::time::every(Duration::from_secs(1)).map(Message::NoticeTick));
        }
        if !self.waiting {
            subscriptions.push(iced::time::every(every).map(|_| Message::Tick));
        }
        // A drag ends wherever the button is released (`split::release`); only while one runs.
        if self.widths.side.dragging {
            subscriptions.push(split::release().map(|()| Message::SidebarWidth(SplitEvent::Release)));
        }
        if self.widths.list.dragging {
            subscriptions.push(split::release().map(|()| Message::ListWidth(SplitEvent::Release)));
        }
        if self.widths.list_medium.dragging {
            subscriptions.push(split::release().map(|()| Message::ListMediumWidth(SplitEvent::Release)));
        }
        if self.widths.props.dragging {
            subscriptions.push(split::release().map(|()| Message::PropsWidth(SplitEvent::Release)));
        }
        Subscription::batch(subscriptions)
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

    pub fn update(&mut self, message: Message) -> Task<Message> {
        // The sidebar stays while the settings are open; a click there that would show the list
        // again closes them first (task S.19, design skill "Wie es aussieht").
        if self.settings.is_some() && shows_list(&message) {
            self.leave_settings();
        }
        match message {
            Message::DragWindow => return torro_gui::drag_window(),
            Message::Raise => return torro_gui::instance::bring_to_front(),
            Message::Resized(size) => self.size = size,
            Message::CoreReady => {
                self.waiting = false;
                return self.fetch_account();
            }
            Message::AccountLoaded(Ok(accounts)) => {
                let was_connected = self.connected();
                // Every account that can hold task lists, GitHub (filter lists) included.
                self.account = Some(combined_state_for(&accounts, CollectionKind::Todos));
                self.accounts = accounts;
                if self.connected() && !was_connected {
                    return self.load();
                }
            }
            Message::AccountLoaded(Err(err)) => self.error = Some(load_failed(&err)),
            Message::Connect(message) => match self.connect.update(message) {
                // The account is connected in this app, behind its gear (issue #410); the polling in
                // `Tick` picks it up.
                connect::Action::Add(kind) => return self.add_account(&kind),
            },
            Message::Loaded(result) => match result {
                Ok((collections, mut todos)) => {
                    let place = self.cursor_place();
                    if self.source.is_demo() {
                        todos.iter_mut().for_each(|todo| demo_mail_link(todo, self.today));
                    }
                    self.collections = collections;
                    self.todos = todos;
                    self.loaded = true;
                    self.error = None;
                    if let Some(dialog) = self.filter_dialog.as_mut() {
                        dialog.reloaded(&self.collections);
                    }
                    self.keep_cursor(place);
                    // Keep the detail panel on the same task after a reload.
                    let selected = self.detail.as_ref().map(|d| Key::of(&d.original));
                    self.selected = selected.and_then(|key| self.todos.iter().position(|t| key.is(t)));
                    let lists = self.writable_lists();
                    let pinned = self.detail.as_ref().is_some_and(|detail| self.is_pinned(&detail.original));
                    let issue_check = self.detail.as_ref().and_then(|detail| self.issue_check(&detail.original));
                    match (self.selected, self.detail.as_mut()) {
                        (Some(_), Some(detail)) => {
                            detail.refresh(&lists, &self.todos);
                            detail.pinned = pinned;
                            detail.issue_check = issue_check;
                        }
                        _ => self.detail = None,
                    }
                    let start = self.open_start_task();
                    return Task::batch([start, self.open_launched()]);
                }
                Err(err) => self.error = Some(load_failed(&err)),
            },
            Message::ToggleAccount(id) => {
                if !self.folded.remove(&id) {
                    self.folded.insert(id);
                }
            }
            Message::SetFilter(filter) => {
                self.filter = filter;
                self.cursor = None;
                self.scroll = None;
                self.quick_group = None;
                self.close_menus();
                return self.close_detail();
            }
            Message::ShowCompleted(show) => self.show_completed = show,
            Message::QuickAddChanged(value) => self.quick_add = value,
            Message::QuickAddSubmit => {
                let summary = self.quick_add.trim().to_string();
                let (due, priority, list) = quick_add_fields(self.quick_group.as_ref(), &self.filter, self.today);
                // A filter list takes GitHub links only: they are pinned there (task G.6).
                if let Filter::List(id) = &self.filter
                    && self.filter_source(id).is_some()
                {
                    if summary.is_empty() {
                        return Task::none();
                    }
                    if Link::pasted(&summary).is_none() {
                        self.error =
                            Some(tr("Only links to GitHub issues and pull requests can be pinned here").into());
                        return Task::none();
                    }
                    let id = id.clone();
                    self.quick_add.clear();
                    return self.add_link(id, summary, None, None);
                }
                let writable = list.filter(|id| self.writable_lists().iter().any(|c| &c.id == id));
                let Some(collection) = writable.or_else(|| self.target_list()) else {
                    self.error = Some(tr("No task list yet").into());
                    return Task::none();
                };
                if summary.is_empty() {
                    return Task::none();
                }
                self.quick_add.clear();
                self.quick_group = None;
                // A pasted GitHub link becomes a link task with GitHub's title (task G.6).
                if Link::pasted(&summary).is_some() {
                    return self.add_link(collection, summary, due, priority);
                }
                let todo = Todo {
                    uid: String::new(),
                    collection,
                    href: None,
                    etag: None,
                    summary,
                    due,
                    priority,
                    completed: false,
                    parent: None,
                    description: None,
                    url: None,
                    categories: Vec::new(),
                    sort_order: None,
                    link: None,
                    focus: Default::default(),
                };
                return self.save(todo);
            }
            Message::ToggleDone(index) => {
                if let Some(todo) = self.toggled(index) {
                    // A link closes its issue too (task G.6): the answer may bring "Issue closed".
                    if self.filter_source(&todo.collection).is_some() || list::github_of(&todo).is_some() {
                        return self.change_issue(todo);
                    }
                    return self.save(todo);
                }
            }
            Message::Select(index) => return self.select(index),
            Message::ToggleGroup(group) => {
                if !self.collapsed.remove(&group) {
                    self.collapsed.insert(group);
                }
            }
            Message::AddInGroup(group) => {
                self.quick_group = Some(group);
                self.close_menus();
                return operation::focus(QUICK_ADD);
            }
            Message::SetGroupBy(group_by) => {
                if self.shown_filter_list().is_some() {
                    self.filter_group_by = group_by;
                } else {
                    self.group_by = group_by;
                }
                // Folds and the "+" group belong to the old groups.
                self.collapsed.clear();
                self.quick_group = None;
                self.scroll = None;
                self.menu = None;
            }
            Message::Detail(message) => {
                let Some(detail) = self.detail.as_mut() else { return Task::none() };
                let action = detail.update(message);
                return self.detail_action(action);
            }
            Message::Saved(result) => match result {
                Ok(saved) => {
                    // The panel keeps editing on top of the stored version, with its new etag,
                    // and sends what was typed meanwhile.
                    let follow_up = match self.detail.as_mut() {
                        Some(detail) if detail.original.uid == saved.uid => detail.stored(&saved),
                        _ => detail::Action::None,
                    };
                    return Task::batch([self.detail_action(follow_up), self.load()]);
                }
                Err(err) => {
                    if let Some(detail) = self.detail.as_mut() {
                        detail.save_failed();
                    }
                    self.error = Some(trf("Save failed: {error}", &[("error", &err)]));
                }
            },
            Message::Deleted(result) => match result {
                Ok(()) => return self.load(),
                Err(err) => self.error = Some(trf("Delete failed: {error}", &[("error", &err)])),
            },
            // The reload closes the detail when no search finds the item any more.
            Message::Unpinned(result) => match result {
                Ok(()) => return self.load(),
                Err(err) => self.error = Some(trf("Unpin failed: {error}", &[("error", &err)])),
            },
            Message::IssueChanged(result) => return self.issue_changed(result),
            Message::LinkAdded(result, due, priority) => return self.link_added(result, due, priority),
            Message::Undo => {
                if let Some(todo) = self.undo() {
                    return self.change_issue(todo);
                }
            }
            Message::NoticeTick(now) => {
                if self.notice.as_ref().is_some_and(|notice| now.saturating_duration_since(notice.since) >= NOTICE_FOR)
                {
                    self.notice = None;
                }
                if self.created.as_ref().is_some_and(|card| now.saturating_duration_since(card.since) >= NOTICE_FOR) {
                    self.created = None;
                }
            }
            Message::Refresh => {
                // "Sync now" in the Display menu: the menu has done its job.
                self.menu = None;
                let source = self.source.clone();
                let sync =
                    Task::perform(async move { source.sync().await.map_err(|e| e.to_string()) }, |_| Message::Tick);
                return sync.chain(self.load());
            }
            Message::Tick => {
                self.today = self.launch.now.map_or_else(|| Local::now().date_naive(), |now| now.date());
                let appearance = Task::batch([
                    self.fetch_appearance(),
                    self.fetch_list_orders(),
                    self.fetch_focus_slots(),
                    self.zoom.fetch().map(Message::Zoom),
                ]);
                // The accounts come with every tick: one may have been added or removed.
                let accounts = self.fetch_account();
                if !self.connected() {
                    return Task::batch([appearance, accounts]);
                }
                // An open detail keeps what it holds until it is closed or saved; but a glance
                // shows no detail and must not go stale, and the detail follows a reload anyway.
                if self.detail.is_none() || self.is_glance() {
                    return Task::batch([appearance, accounts, self.load()]);
                }
                return Task::batch([appearance, accounts]);
            }
            Message::SystemMode(mode) => self.system_mode = mode,
            Message::Appearance(Ok(appearance)) => self.appearance = appearance,
            // The core may be starting up; keep the colours we have.
            Message::Appearance(Err(_)) => {}
            // No canvas keeps a cache: the next frame draws with the new design, the task loads its
            // fonts.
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
            Message::Switcher(Switcher::New) => {
                // "New" is a new task: the quick add field takes it.
                self.close_menus();
                return operation::focus(QUICK_ADD);
            }
            // The app has no search yet; the button only closes what is open.
            Message::Switcher(Switcher::Search) => self.close_menus(),
            Message::ToggleNav => self.toggle_menu(Menu::Nav),
            Message::ToggleDisplay => self.toggle_menu(Menu::Display),
            Message::ToggleSidebar => return self.toggle_sidebar(),
            Message::UiState(state) => self.sidebar = state.sidebar,
            Message::SidebarWidth(event) => {
                let limits = self.sidebar_limits();
                return self.drag(SIDE_KEY, |widths| &mut widths.side, event, limits);
            }
            Message::ListWidth(event) => {
                let limits = self.list_limits(Columns::ListDetailProps);
                return self.drag(LIST_KEY, |widths| &mut widths.list, event, limits);
            }
            Message::ListMediumWidth(event) => {
                let limits = self.list_limits(Columns::ListDetail);
                return self.drag(LIST_MEDIUM_KEY, |widths| &mut widths.list_medium, event, limits);
            }
            Message::PropsWidth(event) => {
                let limits = self.props_limits();
                return self.drag(PROPS_KEY, |widths| &mut widths.props, event, limits);
            }
            Message::StoredWidths(stored) => self.widths.stored(&stored),
            Message::LastRepo(repo) => self.last_repo = repo,
            Message::CloseMenu => self.close_menus(),
            // The dialogs come before the detail, but behind the settings: those cover the header
            // and the content area, so [`App::window`] draws no dialog while they are open. Escape
            // must act on what can be seen – a key that does nothing visible is a key that looks
            // broken –, and the dialog comes back with what it held once the settings step aside
            // (the same order as in the calendar, commit 44ee2e2).
            Message::Escape if self.filter_dialog.is_some() && self.settings.is_none() => {
                return self.update(Message::Filter(filter::Message::Escape));
            }
            Message::Escape if self.new_list.is_some() && self.settings.is_none() => {
                return self.update(Message::NewList(new_list::Message::Cancel));
            }
            // Escape drops the dragged row where it was.
            Message::Escape if self.drag.is_some() => self.drag = None,
            Message::Escape if self.focus_full.is_some() => self.close_focus_full(),
            Message::Escape => {
                // Innermost first: a menu or the drawer, then the settings (task S.19: its one
                // section has no dialog or question of its own, so the host closes it directly),
                // then what is open in the detail.
                if self.menu.is_some() || self.drawer {
                    self.close_menus();
                } else if self.settings.is_some() {
                    // Through the host: its open section menu or a page's own menu closes first
                    // (review of #554), else the host answers `Outcome::Close`.
                    return self.update(Message::SettingsHost(torro_settings_ui::host::Message::Back));
                } else {
                    return self.update(Message::Detail(detail::Message::Escape));
                }
            }
            Message::OpenApp(app) => {
                self.close_menus();
                let source = self.source.clone();
                return Task::perform(open_app(source, app), Message::AppOpened);
            }
            Message::AppOpened(Ok(())) => {}
            Message::AppOpened(Err(err)) => {
                self.error = Some(trf("Could not open the app: {error}", &[("error", &err)]))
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
                    pane.host.act(collections::update(message))
                };
                return self.settings_outcome(outcome);
            }
            Message::Scrolled(offset, height) => self.scroll = Some((offset, height)),
            Message::Shortcut(key) => {
                return typing().map(move |typing| Message::ShortcutChecked(key, typing));
            }
            Message::OpenFilterDialog(open) => return self.open_filter_dialog(open),
            Message::Filter(message) => return self.filter_message(message),
            Message::OpenNewList => {
                self.close_menus();
                self.new_list = Some(new_list::Dialog::new(self.list_offer()));
            }
            Message::NewList(message) => return self.new_list_message(message),
            Message::ToggleListMenu => self.toggle_menu(Menu::List),
            Message::SetListOrder(order) => return self.set_list_order(order),
            Message::ListOrders(Ok(orders)) if self.orders_saving == 0 => self.list_orders = orders,
            // Older than a change on its way, or the core is not answering: keep what we have.
            Message::ListOrders(_) => {}
            Message::ListOrderSaved(result) => {
                self.orders_saving = self.orders_saving.saturating_sub(1);
                if let Err(err) = result {
                    self.error = Some(trf("Couldn't save the order: {error}", &[("error", &err)]));
                    // What is stored comes back with the next fetch.
                    return self.fetch_list_orders();
                }
            }
            Message::CycleFocus(index) => {
                if let Some(todo) = self.todos.get(index) {
                    let (key, next) = (Key::of(todo), todo.focus.next());
                    return self.set_focus(key, next);
                }
            }
            Message::PostponeFocusPlan => return self.postpone_focus_plan(),
            Message::ReleaseFocus(release) => return self.release_focus(release),
            Message::CloseFocusFull => self.close_focus_full(),
            Message::Planned(result) => return self.planned(result),
            Message::FocusSlotsRead(Ok(slots)) if self.slots_saving == 0 => self.focus_slots = usize::from(slots),
            Message::FocusSlotsRead(_) => {}
            Message::SetFocusSlots(slots) => return self.set_focus_slots(slots),
            Message::FocusSlotsSaved(result) => {
                self.slots_saving = self.slots_saving.saturating_sub(1);
                if let Err(err) = result {
                    self.error = Some(trf("Couldn't save the focus slots: {error}", &[("error", &err)]));
                    return self.fetch_focus_slots();
                }
            }
            Message::DragStart(index) => self.start_drag(index),
            Message::DragMove(y) => self.drag_to(y),
            Message::DragEnd => return self.drop_dragged(),
            Message::DragOver(list) => self.drag_over(list),
            Message::DragLeave(list) => {
                // Leaving one row and coming onto the next can arrive in either order.
                if let Some(drag) = self.drag.as_mut().filter(|drag| drag.over.as_ref() == Some(&list)) {
                    drag.over = None;
                }
            }
            Message::TaskMoved(result) => return self.task_moved(result),
            Message::Moved(result) => return self.moved(result),
            Message::MoveFailed(text) => self.error = Some(text),
            Message::ShortcutChecked(key, typing) => {
                // `[` works wherever the sidebar is (it also closes the drawer it opened).
                if !typing && key == Shortcut::Sidebar {
                    return self.toggle_sidebar();
                }
                // The detail's open "…" menu takes the arrows and Enter (issue #906).
                if !typing && self.detail.as_ref().is_some_and(Detail::more_open) {
                    let key = match key {
                        Shortcut::Up => Some(widgets::CascadeKey::Up),
                        Shortcut::Down => Some(widgets::CascadeKey::Down),
                        Shortcut::Left => Some(widgets::CascadeKey::Left),
                        Shortcut::Right => Some(widgets::CascadeKey::Right),
                        Shortcut::Open => Some(widgets::CascadeKey::Enter),
                        _ => None,
                    };
                    return match key {
                        Some(key) => {
                            self.update(Message::Detail(detail::Message::More(widgets::CascadeEvent::Key(key))))
                        }
                        None => Task::none(),
                    };
                }
                // Menus and the drawer are in front of the list; the keys are not for the list then.
                if !typing && self.menu.is_none() && !self.drawer {
                    return self.run_shortcut(key);
                }
            }
        }
        Task::none()
    }

    /// Carries out a plain key of the list.
    fn run_shortcut(&mut self, key: Shortcut) -> Task<Message> {
        match key {
            Shortcut::Up => self.step(false),
            Shortcut::Down => self.step(true),
            Shortcut::Open => match self.cursor_index() {
                Some(index) => self.select(index),
                None => Task::none(),
            },
            Shortcut::Toggle => match self.cursor_index() {
                Some(index) => self.update(Message::ToggleDone(index)),
                None => Task::none(),
            },
            // The same as "New task" in the header.
            Shortcut::New => self.update(Message::Switcher(Switcher::New)),
            Shortcut::Sync => self.update(Message::Refresh),
            Shortcut::Sidebar => self.toggle_sidebar(),
            Shortcut::MoveUp => self.move_step(true),
            Shortcut::MoveDown => self.move_step(false),
            Shortcut::Focus => match self.cursor_index() {
                Some(index) => self.update(Message::CycleFocus(index)),
                None => Task::none(),
            },
            Shortcut::Priority(prio) => match self.cursor_index() {
                Some(index) => self.set_priority(index, prio),
                None => Task::none(),
            },
            Shortcut::Tomorrow => match self.cursor_index() {
                Some(index) => self.plan_for_tomorrow(index),
                None => Task::none(),
            },
            Shortcut::PostponePlan => self.update(Message::PostponeFocusPlan),
            // Only for the detail's "…" menu (issue #906).
            Shortcut::Left | Shortcut::Right => Task::none(),
        }
    }

    /// The panel button and `[`: in the wide layout the other sidebar mode, remembered for the
    /// next start (not in the demo, which stores nothing); else the drawer opens or closes.
    fn toggle_sidebar(&mut self) -> Task<Message> {
        if !shell::has_sidebar(self.class()) {
            self.menu = None;
            self.drawer = !self.drawer;
            return Task::none();
        }
        self.close_menus();
        self.sidebar = self.sidebar.toggled();
        if self.source.is_demo() {
            return Task::none();
        }
        ui_state::save_task(AppId::TASKS, UiState { sidebar: self.sidebar })
    }

    /// The layout class of the window.
    fn class(&self) -> SizeClass {
        layout::of(self.size)
    }

    /// The room under the title band, which the glances and the filter dialog fill
    /// ([`shell::below_titlebar`]).
    fn content_size(&self) -> Size {
        if self.has_top_row() {
            shell::below_top_row(self.size, self.zoom.factor())
        } else {
            shell::below_titlebar(self.size, self.zoom.factor())
        }
    }

    /// Mini or strip: a display without header, sidebar, menus or dialogs.
    fn is_glance(&self) -> bool {
        matches!(self.class(), SizeClass::Mini | SizeClass::Strip)
    }

    /// `todos[index]` with its done state flipped, ready to be saved; none if there is no such
    /// task, or it is a match of a GitHub filter list that cannot be ticked: a pull request, or an
    /// issue whose account may not close issues ([`App::issue_check`], task G.5). The one thing a
    /// glance lets you do.
    fn toggled(&self, index: usize) -> Option<Todo> {
        let mut todo = self.todos.get(index)?.clone();
        if self.filter_source(&todo.collection).is_some() && self.issue_check(&todo) != Some(true) {
            return None;
        }
        todo.completed = !todo.completed;
        Some(todo)
    }

    /// The definition of the GitHub filter list `id` ([`Collection::source`]); `None` for every
    /// other list.
    fn filter_source(&self, id: &str) -> Option<&GitHubFilter> {
        self.collections.iter().find(|c| c.id == id)?.source.as_ref()
    }

    /// The filter list the list shows, if the filter is one.
    fn shown_filter_list(&self) -> Option<&GitHubFilter> {
        match &self.filter {
            Filter::List(id) => self.filter_source(id),
            _ => None,
        }
    }

    /// `todo` is pinned in its filter list: `source.pinned` holds its link id.
    fn is_pinned(&self, todo: &Todo) -> bool {
        let (Some(source), Some(link)) = (self.filter_source(&todo.collection), todo.link.as_ref()) else {
            return false;
        };
        source.pinned.contains(&link.id)
    }

    /// How the list groups now: a filter list by its own choice (repository at first), every other
    /// view by the one choice of the Display menu.
    fn grouping(&self) -> list::GroupBy {
        if self.shown_filter_list().is_some() { self.filter_group_by } else { self.group_by }
    }

    /// Collection id → its colour.
    fn colors(&self) -> HashMap<String, Color> {
        self.collections.iter().map(|c| (c.id.clone(), collection_color(c.color.as_deref()))).collect()
    }

    /// The columns the window shows now: by the fixed thresholds, against the content beside the
    /// sidebar as wide as it was dragged (issue #604, decision 4).
    fn columns(&self) -> Columns {
        columns(self.class(), self.content_room(), self.detail.is_some())
    }

    /// The width of the content now ([`content_width`]), less the sidebar as wide as it was dragged.
    fn content_room(&self) -> f32 {
        let class = self.class();
        let content = content_width(class, self.sidebar, self.size.width);
        match shell::sidebar_mode(class, self.sidebar) {
            Some(SidebarMode::Expanded) => (content + size::sidebar() - self.sidebar_room()).max(0.0),
            _ => content,
        }
    }

    /// The width of the columns inside the content's border.
    fn panes(&self) -> f32 {
        // Flush (inset 0) the panel has only the line beside the sidebar, inset its border on both sides.
        let lines = if layout::inset() <= 0.0 { 1.0 } else { 2.0 };
        (self.content_room() - lines * size::HAIRLINE).max(0.0)
    }

    /// What the edge of the expanded sidebar moves in (issue #604): the content keeps room for the
    /// list beside the detail ([`list_detail_from()`]).
    fn sidebar_limits(&self) -> Limits {
        shell::sidebar_limits(self.size.width, list_detail_from())
    }

    /// The width of the expanded sidebar now: dragged or `size::sidebar()`.
    fn sidebar_room(&self) -> f32 {
        self.widths.side.width(self.sidebar_limits())
    }

    /// What the divider before the properties column moves in: the column three quarters to twice
    /// [`size::props()`], and list and detail keep their least beside it. The properties are clamped
    /// first, the list then gets what is left ([`App::list_limits`]).
    fn props_limits(&self) -> Limits {
        let rest = 0.75 * size::list() + split::divider_width() + split::min_pane();
        split::limits_around(size::props(), self.panes(), rest)
    }

    /// The width of the properties column now.
    fn props_room(&self) -> f32 {
        self.widths.props.width(self.props_limits())
    }

    /// What the divider between list and detail moves in for `columns`: the list three quarters to
    /// twice its default ([`size::list()`] beside detail and properties, [`size::list_medium()`]
    /// beside the detail alone), and the detail keeps `split::min_pane()`.
    fn list_limits(&self, columns: Columns) -> Limits {
        match columns {
            Columns::ListDetailProps => {
                let total = self.panes() - self.props_room() - split::divider_width();
                split::limits_around(size::list(), total, split::min_pane())
            }
            _ => split::limits_around(size::list_medium(), self.panes(), split::min_pane()),
        }
    }

    /// The width of the list column now: dragged beside the detail, else [`list_width`].
    fn list_width(&self) -> f32 {
        let columns = self.columns();
        match columns {
            Columns::ListDetailProps => self.widths.list.width(self.list_limits(columns)),
            Columns::ListDetail => self.widths.list_medium.width(self.list_limits(columns)),
            Columns::List | Columns::Detail => list_width(self.class(), columns, self.content_room()),
        }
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
            return ui_state::save_split_task(AppId::TASKS, key.to_owned(), split(&mut self.widths).chosen);
        }
        Task::none()
    }

    /// What the list shows. Rows name their list (pill or dot) unless the filter is one list.
    fn list_data(&self) -> ListData<'_> {
        ListData {
            todos: &self.todos,
            colors: self.colors(),
            names: self.collections.iter().map(|c| (c.id.clone(), c.name.clone())).collect(),
            filter: &self.filter,
            show_completed: self.show_completed,
            today: self.today,
            selected: self.cursor_index(),
            show_list: !matches!(self.filter, Filter::List(_)),
            group_by: self.grouping(),
            collapsed: &self.collapsed,
            width: self.list_width(),
            palette: palette(&self.theme()),
            read_only: self.shown_filter_list().is_some(),
            issue_lists: self.issue_lists(),
            manual: self.manual(),
            grips: self.grips(),
            writable: self.writable_lists().into_iter().map(|list| list.id).collect(),
            focus_slots: self.focus_slots,
            // Over a list of the sidebar the drop goes there: no marker in the list meanwhile.
            drag: self.drag.as_ref().and_then(|drag| {
                let place = drag.place.filter(|_| drag.over.is_none());
                Some((self.key_index(&drag.key)?, place))
            }),
        }
    }

    /// Index into `todos` of the task under the cursor, if it is in the list.
    fn cursor_index(&self) -> Option<usize> {
        let key = self.cursor.as_ref()?;
        self.key_index(key)
    }

    /// Where the cursor row is among the shown rows.
    fn cursor_place(&self) -> Option<usize> {
        let index = self.cursor_index()?;
        list::order(&self.list_data()).iter().position(|&i| i == index)
    }

    /// After a reload: a cursor whose task is gone (ticked off, deleted elsewhere) moves to the row
    /// that took its place, so ticking tasks one after the other with Space just works.
    fn keep_cursor(&mut self, place: Option<usize>) {
        let (Some(place), true) = (place, self.cursor_index().is_none()) else { return };
        let order = list::order(&self.list_data());
        self.cursor = order.get(place.min(order.len().saturating_sub(1))).map(|&i| Key::of(&self.todos[i]));
    }

    /// Moves the cursor one row down or up, and stops at the first and last row. With no cursor
    /// yet, ↓ chooses the first row and ↑ the last. With a task open in the detail, the detail
    /// follows the cursor (Linear's j/k).
    fn step(&mut self, forward: bool) -> Task<Message> {
        let order = list::order(&self.list_data());
        let Some(last) = order.len().checked_sub(1) else { return Task::none() };
        let next = match (self.cursor_place(), forward) {
            (None, true) => 0,
            (None, false) => last,
            (Some(place), true) => (place + 1).min(last),
            (Some(place), false) => place.saturating_sub(1),
        };
        self.cursor = Some(Key::of(&self.todos[order[next]]));
        let reveal = self.reveal(order[next]);
        let opened = self.detail.as_ref().is_some_and(|detail| !Key::of(&self.todos[order[next]]).is(&detail.original));
        if opened {
            return Task::batch([self.select(order[next]), reveal]);
        }
        reveal
    }

    /// Scrolls the list the least that shows `todos[index]` completely.
    fn reveal(&mut self, index: usize) -> Task<Message> {
        let Some((offset, height)) = self.scroll else { return Task::none() };
        let Some((top, bottom)) = list::row_span(&self.list_data(), index) else { return Task::none() };
        let target = if top < offset {
            top
        } else if bottom > offset + height {
            bottom - height
        } else {
            return Task::none();
        };
        // The viewport is only reported on the next frame; keys can repeat faster than that.
        self.scroll = Some((target, height));
        operation::scroll_to(list::SCROLL, AbsoluteOffset { x: None, y: Some(target) })
    }

    /// The window with the zoom badge over it. The shell brings its top row (issue #459); the views
    /// without it (signing in, the glance, a dialog that fills a narrow window) keep the band.
    pub fn view(&self) -> Element<'_, Message> {
        let content = match self.focus_full_view() {
            Some(dialog) => widgets::modal(self.content(), dialog, widgets::DIALOG_WIDTH, Message::CloseFocusFull),
            None => self.content(),
        };
        let content = self.zoom.view(content);
        if self.has_top_row() {
            return widgets::ctrl_guard(content);
        }
        let (surface, cover) = (self.surface(), self.cover());
        let buttons = TitleButtons::none();
        widgets::ctrl_guard(shell::titlebar(content, self.zoom.factor(), surface, cover, buttons, Message::DragWindow))
    }

    /// Whether [`App::content`] is the shell with its top row: not before the account is known, not
    /// while signing in (unless the settings are open), not as a glance, and not while a dialog fills
    /// a narrow window as a view of its own ([`App::window`]).
    fn has_top_row(&self) -> bool {
        match &self.account {
            None => return false,
            Some(AccountState::NotConnected | AccountState::SigningIn { .. }) if self.settings.is_none() => {
                return false;
            }
            Some(_) => {}
        }
        let class = self.class();
        if matches!(class, SizeClass::Mini | SizeClass::Strip) {
            return false;
        }
        if self.settings.is_some() {
            return true;
        }
        let filter_full = self.filter_dialog.as_ref().is_some_and(|dialog| dialog.is_full(class));
        let list_full = self.new_list.as_ref().is_some_and(|dialog| dialog.is_full(class));
        !filter_full && !list_full
    }

    /// The window's top row (issue #459): the panel button, the settings, and what lies over the top
    /// of the window.
    fn top_row(&self, class: SizeClass) -> TopRow<Message> {
        let label = shell::sidebar_button_label(class, self.sidebar, self.drawer);
        TopRow::new(self.zoom.factor(), Message::DragWindow)
            .title(AppId::TASKS)
            .sidebar(label, Message::ToggleSidebar)
            .sidebar_at_edge(true)
            .settings(Message::ToggleSettings)
            .settings_open(self.settings.is_some())
            .cover(self.cover())
    }

    /// What lies over the top of the window, which the title band repeats: a filter list dialog,
    /// else the drawer. The narrow editor fills the window as a view of its own ([`App::window`]);
    /// signing in and the glance have neither.
    fn cover(&self) -> Cover {
        let class = self.class();
        if !self.connected() || self.is_glance() {
            return Cover::Nothing;
        }
        match &self.filter_dialog {
            Some(dialog) if dialog.is_full(class) => Cover::Filled(Surface::Panel),
            dialog => Cover::dialog(dialog.is_some()).or(Cover::drawer(class, self.drawer)),
        }
    }

    /// The surface at the top of [`App::content`], which the title band takes: the window background
    /// while signing in and for the glance before the first load ([`App::unloaded`]), else that of
    /// the layout.
    fn surface(&self) -> Surface {
        let connected = matches!(self.account, Some(AccountState::Connected { .. }));
        if !connected || (self.is_glance() && !self.loaded) { Surface::Window } else { Surface::of(self.class()) }
    }

    fn content(&self) -> Element<'_, Message> {
        match &self.account {
            None => {
                return match &self.error {
                    Some(err) => widgets::error_state(err.as_str(), Message::Tick),
                    None => widgets::loading(),
                };
            }
            // The settings take the window while they are open, also before the first account
            // (issue #410): that is where it is added.
            Some(account @ (AccountState::NotConnected | AccountState::SigningIn { .. }))
                if self.settings.is_none() =>
            {
                return self.connect.view(account, tr("Tasks"), &CONNECT_KINDS).map(Message::Connect);
            }
            Some(_) => {}
        }
        let class = self.class();
        if matches!(class, SizeClass::Mini | SizeClass::Strip) {
            // The open detail, menu and drawer stay in the state and come back with a larger window.
            return self.glance(class);
        }
        self.window(class)
    }

    /// Mini or strip: loading and the error of a first load as in every layout, then the glance at
    /// what is due (`glance.rs`).
    fn glance(&self, class: SizeClass) -> Element<'_, Message> {
        if let Some(unloaded) = self.unloaded() {
            return unloaded;
        }
        let data =
            GlanceData { todos: &self.todos, colors: self.colors(), today: self.today, error: self.error.as_deref() };
        match class {
            SizeClass::Strip => glance::strip(&data, self.content_size()),
            _ => glance::mini(&data, self.content_size()),
        }
    }

    /// Loading, or the error of the first load, while there are no tasks yet; none afterwards.
    fn unloaded(&self) -> Option<Element<'_, Message>> {
        if self.loaded {
            return None;
        }
        Some(match &self.error {
            Some(err) => widgets::error_state(err.as_str(), Message::Refresh),
            None => widgets::loading(),
        })
    }

    /// The whole window in the layout of `class`. The settings (task S.19), while they are open,
    /// take the header and the content area instead; the sidebar and its menus stay.
    fn window(&self, class: SizeClass) -> Element<'_, Message> {
        if let Some(pane) = &self.settings {
            let frame = self.settings_frame(pane, class);
            let sidebar = self.sidebar(SidebarMode::Expanded);
            let rail = (shell::sidebar_mode(class, self.sidebar) == Some(SidebarMode::Rail))
                .then(|| self.sidebar(SidebarMode::Rail));
            let window = shell::shell(class, sidebar, frame.header, frame.body, None)
                .sidebar_width(self.sidebar_room(), self.widths.side.dragging, Message::SidebarWidth)
                .rail(rail)
                .drawer(self.drawer, Message::CloseMenu)
                .overlay(frame.overlay)
                .top_row(self.top_row(class));
            return self.with_notice(window.into());
        }
        let (nav, display, property) = (Anchor::new(), Anchor::new(), Anchor::new());
        let list_menu = Anchor::new();
        // In a narrow window the filter list dialog and the form "New task list" are views of their own.
        if let Some(dialog) = self.filter_dialog.as_ref().filter(|dialog| dialog.is_full(class)) {
            return dialog.view(class, self.content_size()).map(Message::Filter);
        }
        if let Some(dialog) = self.new_list.as_ref().filter(|dialog| dialog.is_full(class)) {
            return dialog.view(class, self.content_size()).map(Message::NewList);
        }
        let sidebar = self.sidebar(SidebarMode::Expanded);
        let rail = (shell::sidebar_mode(class, self.sidebar) == Some(SidebarMode::Rail))
            .then(|| self.sidebar(SidebarMode::Rail));
        let columns = self.columns();
        let header = self.header(class, columns, [&nav, &display, &property, &list_menu]);
        let menu = self.menu.map(|menu| match menu {
            Menu::Nav => widgets::floating(&nav, Placement::Below(Align::Start), self.nav_menu(), Message::CloseMenu),
            Menu::Display => {
                widgets::floating(&display, Placement::Below(Align::End), self.display_menu(), Message::CloseMenu)
            }
            Menu::List => {
                widgets::floating(&list_menu, Placement::Below(Align::End), self.list_menu(), Message::CloseMenu)
            }
        });
        let dialog =
            self.filter_dialog.as_ref().map(|dialog| dialog.view(class, self.content_size()).map(Message::Filter));
        let dialog = dialog.or_else(|| {
            self.new_list.as_ref().map(|dialog| dialog.view(class, self.content_size()).map(Message::NewList))
        });
        // The property editors and the "…" menu of the detail.
        let editor = || self.detail.as_ref()?.layer(&property).map(|layer| layer.map(Message::Detail));
        // The properties column is part of the body ([`App::body`]), not the shell's: the detail
        // brings its own, scrolling on its own.
        let window = shell::shell(class, sidebar, header, self.body(columns, &property), None)
            .sidebar_width(self.sidebar_room(), self.widths.side.dragging, Message::SidebarWidth)
            .rail(rail)
            .drawer(self.drawer, Message::CloseMenu)
            .overlay(dialog.or(menu).or_else(editor))
            .top_row(self.top_row(class));
        self.with_notice(window.into())
    }

    /// The window's header bar, split like the columns below it: the list's head over the list
    /// (with a line at the list's edge), the detail's head over detail and properties. Narrow
    /// windows show one of the two.
    /// The anchors are those of the navigation menu, the Display menu, the detail's editors and the
    /// "…" menu of a filter list.
    fn header<'a>(&'a self, class: SizeClass, columns: Columns, anchors: [&Anchor; 4]) -> Element<'a, Message> {
        let [nav, display, property, list_menu] = anchors;
        let list_width = self.list_width();
        if columns == Columns::Detail {
            return self.detail_head(columns, property);
        }
        let list_head = self.list_head(class, list_width, [nav, display, list_menu]);
        let content = self.content_room();
        // A list that fills the panel needs no line at its edge: the panel's border is there.
        if !matches!(class, SizeClass::Wide | SizeClass::Medium) || list_width >= content - 2.0 * LINE {
            return list_head;
        }
        // The header bar pads 16 at the left; the list head keeps 12 at its right before the line. In
        // the top row the head starts after the lights, the logo and the panel button (issue #459).
        let inset = shell::head_inset(class, self.sidebar, self.zoom.factor());
        let mut split = row![
            container(list_head).width((list_width - space::l() - space::m() - inset).max(0.0)),
            Space::new().width(space::m()),
            rule::vertical(LINE).style(style::rule),
        ]
        .align_y(Alignment::Center);
        if self.detail.is_some() {
            split = split.push(Space::new().width(space::l())).push(self.detail_head(columns, property));
        }
        split.into()
    }

    /// The head of the list: the filter's icon, name and "{n} open" – in narrow windows the
    /// navigation menu ("Today ▾") after the drawer button –, then Display (its label only where the
    /// list is at least [`HEAD_LABELS_FROM`] wide) and the one primary button "New task" ("+" alone
    /// in narrow windows). A GitHub filter list takes no new tasks, so it has no "New task"; it has
    /// its "…" menu instead ("Edit filter…", "Delete list…").
    fn list_head<'a>(&'a self, class: SizeClass, width: f32, anchors: [&Anchor; 3]) -> Element<'a, Message> {
        let [nav, display, list_menu] = anchors;
        let name = self.filter_name(&self.filter);
        let icon = self.filter_mark(&self.filter);
        let new_task = Message::Switcher(Switcher::New);
        let narrow = !matches!(class, SizeClass::Wide | SizeClass::Medium);
        // Narrow, the top row's lead holds the panel button, the mark and the title (issue #601): Display
        // keeps only its icon, so the navigation menu and "+" keep their room.
        let show_display = if width >= HEAD_LABELS_FROM && !narrow {
            widgets::text_button(
                Some(Icon::ListFilter),
                tr("Display"),
                style::button::ghost,
                Some(Message::ToggleDisplay),
            )
        } else {
            widgets::icon_button(Icon::ListFilter, tr("Display"), Some(Message::ToggleDisplay))
        };
        let open = trf("{n} open", &[("n", &list::open_count(&self.todos, &self.filter, self.today))]);
        let words = self.new_task_words_fit(class, width, &name, &open);
        let new_button = if narrow || !words {
            widgets::compact_button(Icon::Plus, tr("New task"), style::button::primary, Some(new_task))
        } else {
            widgets::text_button(Some(Icon::Plus), tr("New task"), style::button::primary, Some(new_task))
        };
        let mut trailing = vec![widgets::anchored(display, show_display)];
        if self.shown_filter_list().is_none() {
            trailing.push(new_button);
        } else {
            let more = widgets::icon_button(Icon::Ellipsis, tr("List actions"), Some(Message::ToggleListMenu));
            trailing.push(widgets::anchored(list_menu, more));
        }
        if !narrow {
            // Wide and medium have the sidebar or the rail for the navigation.
            return shell::header_bar([], shell::header_title(icon, name, Some(open)), trailing);
        }
        // The top row has the panel button beside the lights (issue #459): a narrow window has no room
        // left for "{n} open" too, and the list's groups count their tasks.
        shell::header_bar([], widgets::menu_button(nav, icon, name, Message::ToggleNav), trailing)
    }

    /// Whether "New task" keeps its word in the list head `width` wide (issue #484): only while the
    /// head holds it beside the title `name`, "{n} open" (`open`) and Display – beside the detail the
    /// list is narrow, and a roomier spacing level makes the head wider. From the tokens of the level
    /// drawn; the head stands where `header` puts it, after the top row's lead, 16 from both its edges (issue
    /// #1054; beside the detail the list's part keeps 12 before its line, so 16 is the safe side there).
    fn new_task_words_fit(&self, class: SizeClass, width: f32, name: &str, open: &str) -> bool {
        let narrow = !matches!(class, SizeClass::Wide | SizeClass::Medium);
        let display_width = match width >= HEAD_LABELS_FROM && !narrow {
            true => widgets::text_button_width(true, tr("Display")),
            false => size::control_sm(),
        };
        let title_width =
            icon::SIZE + 6.0 + typo::text_width(name, typo::body_strong()) + 6.0 + typo::text_width(open, typo::body());
        let needed = title_width + display_width + widgets::text_button_width(true, tr("New task")) + 3.0 * space::s();
        let room = width - 2.0 * space::l() - shell::head_inset(class, self.sidebar, self.zoom.factor());
        room >= needed
    }

    /// How the detail lays itself out in `columns`: beside the properties column, with its
    /// properties as chips, or in place of the list.
    fn fit(columns: Columns) -> Fit {
        match columns {
            Columns::ListDetailProps => Fit::Columns,
            Columns::List | Columns::ListDetail => Fit::Chips,
            Columns::Detail => Fit::Narrow,
        }
    }

    /// The head of the detail (`detail.rs`, [`Detail::head`]) in the header bar, over the main
    /// column and the properties: the path, ↑ ↓, "…" and close; in narrow windows "‹ <filter>"
    /// back to the list. `anchor` is the one of the detail's editors and menu.
    fn detail_head<'a>(&'a self, columns: Columns, anchor: &Anchor) -> Element<'a, Message> {
        let Some(detail) = self.detail.as_ref() else { return Space::new().into() };
        detail.head(Self::fit(columns), self.filter_name(&self.filter), anchor).map(Message::Detail)
    }

    /// The detail's main column (`detail.rs`, [`Detail::main_column`]): title, notes, sub-tasks,
    /// for pull requests checks and reviews; the properties as chips under the title unless the
    /// properties column is there.
    fn detail_column<'a>(&'a self, columns: Columns, anchor: &Anchor) -> Element<'a, Message> {
        let Some(detail) = self.detail.as_ref() else { return Space::new().into() };
        detail.main_column(Self::fit(columns), palette(&self.theme()), anchor).map(Message::Detail)
    }

    /// The properties column of wide windows with [`Columns::ListDetailProps`] (`detail.rs`,
    /// [`Detail::properties_column`], [`size::props()`] wide), with the name of the account the
    /// task's list belongs to.
    fn properties_column<'a>(&'a self, anchor: &Anchor) -> Element<'a, Message> {
        let Some(detail) = self.detail.as_ref() else { return Space::new().into() };
        let account = account_of(&detail.original.collection, &self.accounts, |a| a.id.as_str());
        let shown = self.shown_accounts();
        detail.properties_column(account.map(|account| account_title(account, &shown)), anchor).map(Message::Detail)
    }

    /// The Display menu: how to group the list, how to order it (a single writable list: "Due
    /// date" or "Manual", task P.3b), "Show completed", and "Sync now" (`R`) under the time of the
    /// last sync. A GitHub filter list groups by repository or not at all; a list in manual order
    /// has no groups, so it offers none.
    fn display_menu(&self) -> Element<'_, Message> {
        use list::GroupBy;
        let grouping = self.grouping();
        let group = |mark: Icon, label: &'static str, by: GroupBy| {
            MenuItem::new(mark, label, Message::SetGroupBy(by)).current(grouping == by)
        };
        let groups = if self.shown_filter_list().is_some() {
            vec![
                group(Icon::FolderGit2, tr("Repository"), GroupBy::Repo),
                group(Icon::Minus, tr("None"), GroupBy::None),
            ]
        } else {
            vec![
                group(Icon::Calendar, tr("Due date"), GroupBy::Due),
                group(Icon::List, tr("List"), GroupBy::List),
                group(Icon::SignalHigh, tr("Priority"), GroupBy::Priority),
                group(Icon::Minus, tr("None"), GroupBy::None),
            ]
        };
        let check = Mark::Check(palette(&self.theme()).text_2, self.show_completed);
        let sync = vec![MenuItem::new(Icon::RefreshCw, tr("Sync now"), Message::Refresh).trail(Trail::Kbd("R"))];
        let synced = match self.last_sync() {
            Some(at) => MenuSection::titled(trf("Synced {when}", &[("when", &ago(at, Utc::now()))]), sync),
            None => MenuSection::new(sync),
        };
        let mut sections = Vec::new();
        if !self.manual() {
            sections.push(MenuSection::titled(tr("Group by"), groups));
        }
        if let Some(current) = self.list_order() {
            let order = |mark: Icon, label: &'static str, order: ListOrder| {
                MenuItem::new(mark, label, Message::SetListOrder(order)).current(current == order)
            };
            sections.push(MenuSection::titled(
                tr("Order"),
                vec![
                    order(Icon::CalendarClock, tr("Due date"), ListOrder::DueDate),
                    order(Icon::GripVertical, tr("Manual"), ListOrder::Manual),
                ],
            ));
        }
        sections.push(MenuSection::new(vec![MenuItem::new(
            check,
            tr("Show completed"),
            Message::ShowCompleted(!self.show_completed),
        )]));
        sections.push(synced);
        if self.shown_filter_list().is_some() {
            return widgets::menu(sections);
        }
        // Five values of one scale, equally wide (issue #596): how many tasks may ask for focus a day.
        let options = (1..=5u8).map(|n| (n.to_string(), Message::SetFocusSlots(n)));
        let active = self.focus_slots.clamp(1, 5) - 1;
        let slots =
            widgets::with_tooltip(widgets::segmented(options, active), tr("How many tasks may have focus a day"));
        widgets::menu_with(sections, tr("Focus slots"), slots)
    }

    /// The "…" menu of the filter list shown: "Edit filter…" and "Delete list…".
    fn list_menu(&self) -> Element<'_, Message> {
        let Filter::List(id) = &self.filter else { return Space::new().into() };
        let open = |open: filter::Open| Message::OpenFilterDialog(open);
        widgets::menu(vec![MenuSection::new(vec![
            MenuItem::new(Icon::SquarePen, tr("Edit filter…"), open(filter::Open::Edit(id.clone()))),
            MenuItem::new(Icon::Trash2, tr("Delete list…"), open(filter::Open::Delete(id.clone()))),
        ])])
    }

    /// When the accounts last synced: the latest of them, as the core reports it.
    fn last_sync(&self) -> Option<DateTime<Utc>> {
        self.accounts
            .iter()
            .filter_map(|account| match &account.state {
                AccountState::Connected { last_sync, .. } => *last_sync,
                _ => None,
            })
            .max()
    }

    /// The content below the header bar in `columns`: the list alone over the whole panel, the
    /// detail instead of it, or list and detail side by
    /// side with a line between them, and the properties column after another line.
    fn body(&self, columns: Columns, anchor: &Anchor) -> Element<'_, Message> {
        let width = self.list_width();
        match columns {
            Columns::Detail => self.detail_column(columns, anchor),
            // Alone the list fills the panel (issue #436), so it needs no line at its edge.
            Columns::List => self.list(),
            Columns::ListDetail => split::split(
                self.list(),
                self.detail_column(columns, anchor),
                width,
                self.widths.list_medium.dragging,
                Message::ListMediumWidth,
            ),
            Columns::ListDetailProps => {
                // The divider before the properties measures from the right edge of what the list leaves.
                let total = self.panes() - width - split::divider_width();
                let detail = split::split_end(
                    self.detail_column(columns, anchor),
                    self.properties_column(anchor),
                    self.props_room(),
                    total,
                    self.widths.props.dragging,
                    Message::PropsWidth,
                );
                split::split(self.list(), detail, width, self.widths.list.dragging, Message::ListWidth)
            }
        }
    }

    /// The quick add row, an error line if there is one, and the grouped list; loading and the
    /// error of a first load stand in for all three. A GitHub filter list takes no new tasks: in
    /// place of the quick add row it shows its hints, if it has any ([`App::filter_hints`]).
    fn list(&self) -> Element<'_, Message> {
        if let Some(unloaded) = self.unloaded() {
            return unloaded;
        }
        // A filter list takes pasted GitHub links, which are pinned (task G.6); its hints follow.
        let mut content = column![self.quick_add_row()];
        if let Some(source) = self.shown_filter_list() {
            content = content.extend(self.filter_hints(source));
        }
        if let Some(err) = &self.error {
            let line = typo::text(typo::meta(), err.clone())
                .style(|t: &Theme| text::Style { color: Some(palette(t).error_text) });
            content = content.push(container(line).padding([space::s(), space::l()]));
        }
        content.push(list::view(self.list_data())).width(Fill).height(Fill).into()
    }

    /// The hints of a filter list over its rows, quiet, one line each (32 with the line below):
    /// "Couldn't refresh from GitHub" with the reason in `text_3` when the last refresh failed
    /// (the rows are those from before), and "Showing the first 1,000 matches" when a search found
    /// more than GitHub hands out. The icon stands on the axis of the rows' leading symbols.
    fn filter_hints(&self, source: &GitHubFilter) -> Vec<Element<'_, Message>> {
        let width = self.list_width();
        let mut hints = Vec::new();
        if let Some(problem) = &source.problem {
            let title = tr("Couldn't refresh from GitHub");
            // What is left beside the icon and the title, for the reason on the same line.
            let used = 2.0 * space::l() + icon::SIZE + space::m() + typo::text_width(title, typo::meta()) + space::s();
            let reason = typo::ellipsize(problem, typo::meta(), (width - used).max(0.0));
            let line = row![
                typo::text(typo::meta(), title).style(theme::text_2).wrapping(text::Wrapping::None),
                typo::text(typo::meta(), reason).style(theme::text_3).wrapping(text::Wrapping::None),
            ]
            .spacing(space::s());
            hints.push(hint_row(list::toned(Icon::CircleAlert, icon::SIZE_SM, list::Tone::Attention), line));
        }
        if source.truncated {
            let line = typo::text(typo::meta(), tr("Showing the first 1,000 matches"))
                .style(theme::text_2)
                .wrapping(text::Wrapping::None);
            hints.push(hint_row(list::toned(Icon::ListFilter, icon::SIZE_SM, list::Tone::Text3), line));
        }
        hints
    }

    /// The quick add row: a list row (40 with its line) that is a text input underneath – no box,
    /// "+" on the axis of the rows' leading symbols, the text on the axis of their titles, the key
    /// hint "N" at the right. The icon and the hint lie over the input, so it keeps its hover and
    /// focus states (focused: `selected` with the focus ring); the hint goes away as soon as
    /// something is typed.
    fn quick_add_row(&self) -> Element<'_, Message> {
        let height = size::row() - LINE;
        let above = (height - typo::line_height(typo::body())) / 2.0;
        let placeholder = match self.shown_filter_list() {
            Some(_) => tr("Paste a GitHub link to pin…"),
            None => tr("Add a task or paste a GitHub link…"),
        };
        let input = text_input(placeholder, &self.quick_add)
            .id(QUICK_ADD)
            .on_input(Message::QuickAddChanged)
            .on_submit(Message::QuickAddSubmit)
            // Named, not Iced's default: the default font is fixed at start, a design switch would
            // not reach the field otherwise.
            .font(typo::body().font)
            .size(typo::body().size)
            .line_height(typo::body().line_height)
            .padding(Padding { top: above, bottom: above, left: quick_add_start(), right: quick_add_end() })
            .style(quick_add_style);
        let plus = icon::icon(Icon::Plus, icon::SIZE).style(|t, _| svg::Style { color: Some(palette(t).text_3) });
        let mut over =
            row![plus, Space::new().width(Fill)].align_y(Alignment::Center).height(Fill).padding([0.0, space::l()]);
        if self.quick_add.is_empty() {
            over = over.push(widgets::kbd("N"));
        }
        column![stack![input, over].height(height), rule::horizontal(LINE).style(style::rule)].into()
    }

    /// The filters with their icon and open count, then one entry per task list (ring, count).
    fn nav_entries(&self) -> (Vec<NavEntry>, Vec<NavEntry>) {
        let entry = |filter: Filter, count: bool| NavEntry {
            mark: filter_icon(&filter).map_or(Mark::Icon(Icon::ListTodo), Mark::Icon),
            label: self.filter_name(&filter),
            count: count.then(|| list::open_count(&self.todos, &filter, self.today)),
            active: filter == self.filter,
            filter,
        };
        let views = vec![entry(Filter::Today, true), entry(Filter::Planned, true), entry(Filter::All, false)];
        let lists = self
            .todo_lists()
            .into_iter()
            .map(|collection| {
                let filter = Filter::List(collection.id.clone());
                // A filter list has a symbol of its own; a task list its ring.
                let mark = match &collection.source {
                    Some(source) => Mark::Icon(filter_list_icon(source)),
                    None => Mark::Ring(collection_color(collection.color.as_deref())),
                };
                NavEntry {
                    mark,
                    label: collection.name,
                    count: Some(list::open_count(&self.todos, &filter, self.today)),
                    active: filter == self.filter,
                    filter,
                }
            })
            .collect();
        (views, lists)
    }

    /// The sidebar in `mode`: expanded (wide, drawer) or as the rail of icons (U.2).
    fn sidebar<'a>(&'a self, mode: SidebarMode) -> Element<'a, Message> {
        let (views, lists) = self.nav_entries();
        // While a row is dragged, the lists that take it report the pointer and show a ring (G.6c).
        let targets = self.dragged_targets();
        let over = self.drag.as_ref().and_then(|drag| drag.over.as_deref());
        let row = |e: NavEntry| {
            let trail = e.trail();
            let target = match &e.filter {
                Filter::List(id) if targets.contains(id) => Some(id.clone()),
                _ => None,
            };
            let item = widgets::sidebar_item_in(mode, e.mark, e.label, trail, e.active, Message::SetFilter(e.filter));
            match target {
                Some(id) => {
                    let on = over == Some(id.as_str());
                    shell::drop_target(item, on, Message::DragOver(id.clone()), Message::DragLeave(id))
                }
                None => item,
            }
        };
        let mut items: Vec<Element<'a, Message>> = views.into_iter().map(row).collect();
        let shown = self.shown_accounts();
        match shell::account_groups(&self.accounts, lists, NavEntry::list_id) {
            // One account: as it always was, a flat list under "Lists".
            Err(lists) => {
                if !lists.is_empty() {
                    items.push(widgets::sidebar_group_in(mode, tr("Lists"), None));
                    items.extend(lists.into_iter().map(row));
                }
            }
            Ok(groups) => {
                for group in groups {
                    let Some(account) = group.account else {
                        items.push(widgets::sidebar_group_in(mode, tr("Lists"), None));
                        items.extend(group.items.into_iter().map(row));
                        continue;
                    };
                    let unfolded = !self.folded.contains(&account.id);
                    let toggle = Some((unfolded, Message::ToggleAccount(account.id.clone())));
                    items.push(widgets::sidebar_group_in(mode, account_title(account, &shown), toggle));
                    // The rail has no title to unfold with, so it shows every list.
                    if unfolded || mode == SidebarMode::Rail {
                        items.extend(group.items.into_iter().map(row));
                    }
                }
            }
        }
        // One entry for every kind of new list, under all lists (task G.8).
        items.push(widgets::sidebar_item_in(
            mode,
            Icon::Plus,
            tr("New list…"),
            Trail::None,
            false,
            Message::OpenNewList,
        ));
        let mut footer = Vec::new();
        if let Some(open) = calendar_jump(torro_gui::installed::is_installed) {
            footer.push(widgets::sidebar_item_in(
                mode,
                Icon::Calendar,
                tr("Open Calendar"),
                Trail::Icon(Icon::ArrowUpRight),
                false,
                open,
            ));
        }
        // "Settings" sits in the top row's right corner (issue #459); there is no app switcher (#530).
        let head = shell::sidebar_tools(mode, true, Message::Switcher);
        shell::sidebar(head, items, footer)
    }

    /// The navigation menu of the medium and narrow layouts: the sidebar's rows as a menu.
    fn nav_menu(&self) -> Element<'_, Message> {
        let (views, lists) = self.nav_entries();
        let item = |e: NavEntry| {
            let trail = e.trail();
            MenuItem::new(e.mark, e.label, Message::SetFilter(e.filter)).trail(trail).current(e.active)
        };
        let mut sections = vec![MenuSection::new(views.into_iter().map(item).collect())];
        let shown = self.shown_accounts();
        match shell::account_groups(&self.accounts, lists, NavEntry::list_id) {
            Err(lists) => {
                if !lists.is_empty() {
                    sections.push(MenuSection::titled(tr("Lists"), lists.into_iter().map(item).collect()));
                }
            }
            // A menu has no folding: every account is a section named after it.
            Ok(groups) => sections.extend(groups.into_iter().map(|group| {
                let title =
                    group.account.map_or_else(|| tr("Lists").to_string(), |account| account_title(account, &shown));
                MenuSection::titled(title, group.items.into_iter().map(item).collect())
            })),
        }
        sections.push(MenuSection::new(vec![MenuItem::new(Icon::Plus, tr("New list…"), Message::OpenNewList)]));
        let calendar = calendar_jump(torro_gui::installed::is_installed).map(|open| {
            MenuItem::new(Icon::Calendar, tr("Open Calendar"), open).trail(Trail::Icon(Icon::ArrowUpRight))
        });
        let settings = MenuItem::new(shell::SETTINGS_ICON, tr("Settings"), Message::ToggleSettings);
        sections
            .push(MenuSection::new(calendar.into_iter().chain([settings.current(self.settings.is_some())]).collect()));
        widgets::menu(sections)
    }

    /// The task of `--task` (task E8.7b), once the first tasks are in: its list becomes the view and
    /// the task opens in the detail. Taken once ([`Launch::task`]); a uid the app does not hold
    /// (gone, or in a list this app may not see) leaves the app as it starts and says so in the log.
    fn open_start_task(&mut self) -> Task<Message> {
        let Some(uid) = self.launch.task.take() else { return Task::none() };
        let Some(index) = self.todos.iter().position(|todo| todo.uid == uid) else {
            eprintln!("{}: the task to show is not among the tasks", AppId::TASKS.binary);
            return Task::none();
        };
        self.filter = Filter::List(self.todos[index].collection.clone());
        self.close_menus();
        self.select(index)
    }

    /// Opens `todos[index]` in the detail, saving what the open detail still holds.
    fn select(&mut self, index: usize) -> Task<Message> {
        let Some(todo) = self.todos.get(index).cloned() else { return Task::none() };
        let flush = self.close_detail();
        self.selected = Some(index);
        self.cursor = Some(Key::of(&todo));
        let mut detail = Detail::new(&todo, &self.writable_lists(), &self.todos).on_day(self.today);
        detail.pinned = self.is_pinned(&todo);
        detail.issue_check = self.issue_check(&todo);
        self.detail = Some(detail);
        flush
    }

    /// Closes the detail; a draft that still waits to be saved is saved.
    fn close_detail(&mut self) -> Task<Message> {
        self.selected = None;
        match self.detail.take().and_then(|detail| detail.leave()) {
            Some(todo) => self.save(todo),
            None => Task::none(),
        }
    }

    /// Carries out what the detail asked for.
    fn detail_action(&mut self, action: detail::Action) -> Task<Message> {
        match action {
            detail::Action::None => Task::none(),
            detail::Action::Save(todo) => self.save(todo),
            detail::Action::Close => self.close_detail(),
            detail::Action::Delete(todo) => {
                self.detail = None;
                self.selected = None;
                let source = self.source.clone();
                Task::perform(
                    async move { source.delete_todo(todo).await.map_err(|e| e.to_string()) },
                    Message::Deleted,
                )
            }
            detail::Action::ToggleDone(uid) => match self.detail_index(&uid) {
                Some(index) => self.update(Message::ToggleDone(index)),
                None => Task::none(),
            },
            detail::Action::SetFocus(focus) => match self.detail.as_ref().map(|detail| Key::of(&detail.original)) {
                Some(key) => self.set_focus(key, focus),
                None => Task::none(),
            },
            detail::Action::Show(uid) => match self.detail_index(&uid) {
                Some(index) => self.select(index),
                None => Task::none(),
            },
            detail::Action::Focus(id) => iced::widget::operation::focus(id),
            detail::Action::OpenUrl(url) => {
                // Like the control centre: a browser that cannot be started is only logged.
                if let Err(err) = webbrowser::open(&url) {
                    eprintln!("cannot open the link in a browser: {err}");
                }
                Task::none()
            }
            // R.3: a new sub-task, "Copy link" and ↑ ↓ in the detail's head.
            detail::Action::Create(todo) => self.save(todo),
            detail::Action::CopyLink(url) => iced::clipboard::write(url),
            detail::Action::Unpin { collection, item } => {
                let source = self.source.clone();
                Task::perform(
                    async move { source.unpin_issue(collection, item).await.map_err(|e| e.to_string()) },
                    Message::Unpinned,
                )
            }
            detail::Action::AddLink { collection, url } => self.add_link(collection, url, None, None),
            detail::Action::OpenMail { target, message } => self.open_mail(target, message),
            detail::Action::Previous => self.step(false),
            detail::Action::Next => self.step(true),
        }
    }

    /// "Open mail" (task E8.7b): the inbox's mail window on the mail the task was made of, through
    /// the core (`apps.open_app` with the task's `mail:` link as `target`), which finds the mail and
    /// checks the right to read it. The demo has no core: it starts the inbox's demo on the mail
    /// (`torroinbox --view mail --demo --message=<id>`), when the link names one.
    fn open_mail(&mut self, target: String, message: Option<String>) -> Task<Message> {
        if self.source.is_demo() {
            let Some(message) = message else { return Task::none() };
            let mut command = std::process::Command::new(torro_gui::source::sibling(AppId::INBOX_MAIL.binary));
            command.args(["--view", "mail", "--demo"]).arg(format!("--message={message}"));
            if let Some(now) = self.launch.now {
                command.arg("--now").arg(now.format("%Y-%m-%dT%H:%M").to_string());
            }
            let started = command.spawn().map(|mut child| {
                // A thread waits for it, so it leaves no zombie.
                std::thread::spawn(move || child.wait());
            });
            if let Err(err) = started {
                eprintln!("cannot start the inbox: {err}");
            }
            return Task::none();
        }
        let source = self.source.clone();
        Task::perform(open_target(source, AppId::INBOX_MAIL.window_class, target), Message::AppOpened)
    }

    fn toggle_menu(&mut self, menu: Menu) {
        self.menu = if self.menu == Some(menu) { None } else { Some(menu) };
    }

    fn close_menus(&mut self) {
        self.menu = None;
        self.drawer = false;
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

    /// The gear, or "Settings" in the sidebar or the navigation menu: the settings take the
    /// content area, or give it back to the tasks. Nothing open in the detail is lost – it stays
    /// until a click in the sidebar shows it again ([`App::leave_settings`]).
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
    /// an unknown word leaves the first – only – section open) – a fresh [`Host`] and its first
    /// load, which goes over [`App::settings_backend`] and never over this window's own requests.
    fn open_settings(&mut self, section: Option<&str>) -> Task<Message> {
        // Settings open already leave their state in the memory first, for the new host.
        drop(self.settings.take());
        let (host, load) = Host::with_memory(
            self.settings_backend(),
            SETTINGS_SECTIONS.to_vec(),
            collections::wanted(),
            self.settings_memory.clone(),
            // Without the main application the suite\'s pages are this app\'s too (issue #408).
            !torro_gui::installed::main_app(),
        );
        // Its accounts, always, also with the main application (issue #410).
        let mut host = host.with_accounts(AppId::TASKS, &ACCOUNT_PROVIDERS, false);
        // What keys and MCP clients may do in the tasks and on GitHub (issue #531).
        host = host.with_outside(AppId::TASKS);
        // The section list as wide as it was dragged (issue #604); the demo keeps it fixed.
        if !self.source.is_demo() {
            host = host.with_widths(AppId::TASKS);
        }
        if let Some(id) = section {
            host.open(id);
        }
        self.settings = Some(SettingsPane { host });
        load.map(Message::SettingsHost)
    }

    /// The content area shows the list again: the settings step aside. A click in the sidebar
    /// that shows the list – a filter, "New list…", another app – comes through here.
    fn leave_settings(&mut self) {
        self.settings = None;
    }

    /// What the window loads again after a change behind the gear ([`Outcome::Changed`]): the
    /// appearance always, the lists and their todos only where a tick would load them too – with
    /// an account connected and with no detail open, which keeps what it holds while the settings
    /// cover it (task S.20). A glance shows no detail and must not go stale, so it always loads.
    fn settings_loads(&mut self) -> Task<Message> {
        let mut loads = vec![self.fetch_appearance()];
        if self.connected() && (self.detail.is_none() || self.is_glance()) {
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
            // "Lists" changed what the suite shows: the lists and their todos come again right
            // now, so a hidden list leaves the sidebar and the list at once instead of waiting up
            // to a minute for the next tick – under the same conditions a tick has
            // ([`App::settings_loads`]), so an open detail is not torn away.
            Outcome::Changed => self.settings_loads(),
            Outcome::Close => {
                self.settings = None;
                Task::none()
            }
            Outcome::OpenUrl(url) => {
                // Like the detail's own links: a browser that cannot be started is only logged.
                if let Err(err) = webbrowser::open(&url) {
                    eprintln!("cannot open the link in a browser: {err}");
                }
                Task::none()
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
        let body = collections::page(pane.host.data(), collections::Role::TaskList).map(Message::SettingsPage);
        pane.host.view_in(class, self.panes(), Page::new(body), Message::SettingsHost)
    }

    /// The icon of a filter in the header: the smart lists' ([`filter_icon`]), a filter list's
    /// symbol ([`filter_list_icon`]); a task list has none (its ring is in the sidebar).
    fn filter_mark(&self, filter: &Filter) -> Option<Icon> {
        match filter {
            Filter::List(id) => self.filter_source(id).map(filter_list_icon),
            other => filter_icon(other),
        }
    }

    fn filter_name(&self, filter: &Filter) -> String {
        match filter {
            Filter::Today => tr("Today").into(),
            Filter::Planned => tr("Planned").into(),
            Filter::All => tr("All").into(),
            Filter::List(id) => {
                self.collections.iter().find(|c| &c.id == id).map_or_else(|| tr("List").into(), |c| c.name.clone())
            }
        }
    }

    fn todo_lists(&self) -> Vec<Collection> {
        self.collections.iter().filter(|c| c.kind.has_todos()).cloned().collect()
    }

    /// Where quick add puts a new task: the open list when it is writable, else the first
    /// writable task list.
    fn target_list(&self) -> Option<String> {
        let writable = self.writable_lists();
        match &self.filter {
            Filter::List(id) if writable.iter().any(|c| &c.id == id) => Some(id.clone()),
            _ => writable.first().map(|c| c.id.clone()),
        }
    }

    fn writable_lists(&self) -> Vec<Collection> {
        self.todo_lists().into_iter().filter(|c| c.writable).collect()
    }

    fn connected(&self) -> bool {
        matches!(self.account, Some(AccountState::Connected { .. }))
    }

    fn fetch_account(&self) -> Task<Message> {
        let source = self.source.clone();
        Task::perform(async move { source.accounts().await.map_err(|e| e.to_string()) }, Message::AccountLoaded)
    }

    fn save(&self, todo: Todo) -> Task<Message> {
        let source = self.source.clone();
        Task::perform(async move { source.save_todo(todo).await.map_err(|e| e.to_string()) }, Message::Saved)
    }

    /// The states of `--open` that need the first tasks: a detail needs a task to open, a filter
    /// list the lists.
    fn open_launched(&mut self) -> Task<Message> {
        if std::mem::replace(&mut self.opened, true) {
            return Task::none();
        }
        let filter_lists = || self.collections.iter().filter(|c| c.source.is_some());
        let filter_list = match self.launch.open {
            Some(Open::FilterList) => filter_lists()
                .find(|c| c.source.as_ref().is_some_and(|s| s.problem.is_some()))
                .or_else(|| filter_lists().next()),
            Some(Open::Pinned | Open::MoreList) => {
                filter_lists().find(|c| c.source.as_ref().is_some_and(|s| !s.pinned.is_empty()))
            }
            Some(Open::FilterEdit | Open::FilterSearch | Open::FilterDelete) => filter_lists().next(),
            Some(Open::FilterRepo) => filter_lists().find(|c| {
                c.source.as_ref().is_some_and(|s| matches!(s.queries.as_slice(), [q] if filter::repos_of(q).len() == 1))
            }),
            _ => None,
        }
        .map(|list| list.id.clone());
        if let Some(id) = filter_list.clone() {
            self.filter = Filter::List(id);
        }
        let dialog = match (self.launch.open, filter_list) {
            (Some(Open::FilterEdit | Open::FilterRepo | Open::FilterSearch), Some(id)) => Some(filter::Open::Edit(id)),
            (Some(Open::FilterDelete), Some(id)) => Some(filter::Open::Delete(id)),
            (Some(Open::FilterNew | Open::FilterRepos), _) => {
                self.github_accounts().next().map(|a| filter::Open::New(a.id.clone()))
            }
            _ => None,
        };
        if let Some(open) = dialog {
            let opened = self.open_filter_dialog(open);
            return match self.launch.open {
                Some(Open::FilterRepos) => Task::batch([
                    opened,
                    self.update(Message::Filter(filter::Message::RepoMenu(widgets::DropdownEvent::Toggle(())))),
                ]),
                Some(Open::FilterSearch) => Task::batch([opened, operation::snap_to_end(filter::FORM_SCROLL)]),
                _ => opened,
            };
        }
        match self.launch.open {
            Some(Open::NewList) => return self.update(Message::OpenNewList),
            Some(Open::NewTaskList) => return self.open_new_task_list(None),
            Some(Open::ListCreated) => return self.open_new_task_list(Some("Reading")),
            _ => {}
        }
        if matches!(self.launch.open, Some(Open::Manual | Open::Order | Open::Drag)) {
            self.open_manual();
            return Task::none();
        }
        if self.launch.open == Some(Open::Drop) {
            self.open_drop();
            return Task::none();
        }
        let Some(open @ (Open::Detail | Open::Due | Open::PullRequest | Open::More | Open::Pinned | Open::MoreList)) =
            self.launch.open
        else {
            return Task::none();
        };
        let order = list::order(&self.list_data());
        let first = match open {
            Open::PullRequest => order.into_iter().find(|&index| is_open_pull_request(&self.todos[index])),
            Open::Pinned | Open::MoreList => order.into_iter().find(|&index| self.is_pinned(&self.todos[index])),
            _ => order.first().copied(),
        };
        let Some(first) = first else { return Task::none() };
        let select = self.select(first);
        let editor = match open {
            Open::Due => detail::Editor::Due,
            Open::More | Open::Pinned | Open::MoreList => detail::Editor::More,
            _ => return select,
        };
        let card = self.update(Message::Detail(detail::Message::Open(editor)));
        if open == Open::MoreList {
            let lists = self.update(Message::Detail(detail::Message::AddToList));
            return Task::batch([select, card, lists]);
        }
        Task::batch([select, card])
    }

    /// The connected GitHub accounts, which can have filter lists.
    fn github_accounts(&self) -> impl Iterator<Item = &PimAccount> {
        self.accounts.iter().filter(|a| a.kind == GITHUB_KIND && matches!(a.state, AccountState::Connected { .. }))
    }

    /// The accounts that the sidebar shows with a group of their own (task K.31): those that own
    /// a list, when two or more do. With one owner the list is flat and no account is shown.
    /// [`account_title`] compares hosts only among these.
    fn shown_accounts(&self) -> Vec<&PimAccount> {
        match shell::account_groups(&self.accounts, self.todo_lists(), |c| c.id.as_str()) {
            Ok(groups) => groups.iter().filter_map(|group| group.account).collect(),
            Err(_) => Vec::new(),
        }
    }

    /// Opens the dialog of a filter list (`filter.rs`) and asks for what it needs: a new list –
    /// first of the GitHub account `id`, the others as chips, the repository chosen last
    /// preselected, a back arrow to the choice of "New list…" –, or "Edit filter…" / "Delete
    /// list…" of a filter list. Unknown ids open nothing.
    fn open_filter_dialog(&mut self, open: filter::Open) -> Task<Message> {
        self.close_menus();
        let shown = self.shown_accounts();
        let owner = |id: &str| account_of(id, &self.accounts, |a| a.id.as_str());
        let list = |id: &str| self.collections.iter().find(|c| c.id == id);
        let dialog = match open {
            filter::Open::New(id) => {
                let accounts = self
                    .github_accounts()
                    .map(|a| new_list::AccountChoice {
                        id: a.id.clone(),
                        label: account_title(a, &shown),
                        detail: a.label.clone(),
                    })
                    .collect();
                let start = filter::Start { accounts, account: id, last_repo: self.last_repo.clone(), back: true };
                filter::Dialog::new_list(start)
            }
            filter::Open::Edit(id) => {
                let edit = |(list, a): (&Collection, &PimAccount)| {
                    filter::Dialog::edit(list, a.id.clone(), account_title(a, &shown))
                };
                list(&id).zip(owner(&id)).and_then(edit)
            }
            filter::Open::Delete(id) => list(&id).and_then(filter::Dialog::delete),
        };
        self.filter_dialog = dialog;
        match self.filter_dialog.as_mut() {
            Some(dialog) => dialog.load(&self.source).map(Message::Filter),
            None => Task::none(),
        }
    }

    /// Hands `message` to the open filter list dialog and acts on its outcome: a saved list is
    /// shown, a deleted one left, and after a conflict the lists are loaded again.
    fn filter_message(&mut self, message: filter::Message) -> Task<Message> {
        let Some(dialog) = self.filter_dialog.as_mut() else { return Task::none() };
        let (task, outcome) = dialog.update(message, &self.source);
        let task = task.map(Message::Filter);
        match outcome {
            filter::Outcome::Stay => task,
            filter::Outcome::Close => {
                self.filter_dialog = None;
                task
            }
            filter::Outcome::Back => {
                self.filter_dialog = None;
                self.new_list = Some(new_list::Dialog::new(self.list_offer()));
                task
            }
            filter::Outcome::Saved(id) => {
                let remember = self.filter_dialog.take().and_then(|dialog| dialog.repo_to_remember());
                let show = self.update(Message::SetFilter(Filter::List(id)));
                Task::batch([task, show, self.load(), self.remember_repo(remember)])
            }
            filter::Outcome::Deleted(id) => {
                self.filter_dialog = None;
                let shown = self.filter == Filter::List(id);
                let leave = if shown { self.update(Message::SetFilter(Filter::Today)) } else { Task::none() };
                Task::batch([task, leave, self.load()])
            }
            filter::Outcome::Reload => Task::batch([task, self.load()]),
        }
    }

    /// Keeps `repo` as the repository chosen last for a filter list, for the next new one; stores it
    /// in `ui.json` (not in the demo, which stores nothing).
    fn remember_repo(&mut self, repo: Option<String>) -> Task<Message> {
        let Some(repo) = repo else { return Task::none() };
        self.last_repo = Some(repo.clone());
        if self.source.is_demo() {
            return Task::none();
        }
        ui_state::save_last_repo_task(AppId::TASKS, repo)
    }

    /// What "New list…" can offer: the connected accounts that hold task lists (every kind but
    /// GitHub), the one of the list shown first, and whether a GitHub account is there.
    fn list_offer(&self) -> new_list::Offer {
        let connected = |a: &&PimAccount| matches!(a.state, AccountState::Connected { .. });
        let offered: Vec<_> = self.accounts.iter().filter(connected).filter(|a| a.kind != GITHUB_KIND).collect();
        let task_accounts = offered
            .iter()
            .map(|a| new_list::AccountChoice {
                id: a.id.clone(),
                label: account_title(a, &offered),
                detail: a.label.clone(),
            })
            .collect();
        let preferred = match &self.filter {
            Filter::List(id) => account_of(id, &self.accounts, |a| a.id.as_str()).map(|a| a.id.clone()),
            _ => None,
        };
        new_list::Offer { task_accounts, preferred, github: self.github_accounts().next().is_some() }
    }

    /// `--open new-task-list` and `list-created`: the form "New task list" straight away; with
    /// `name` typed into it and sent, so the answer brings the new list and its card.
    fn open_new_task_list(&mut self, name: Option<&str>) -> Task<Message> {
        self.new_list = new_list::Dialog::task_list(self.list_offer());
        let Some(name) = name else { return operation::focus(new_list::NAME_INPUT) };
        let typed = self.update(Message::NewList(new_list::Message::Name(name.into())));
        Task::batch([typed, self.update(Message::NewList(new_list::Message::Create))])
    }

    /// Hands `message` to the open "New list…" dialog and acts on its outcome: the filter list
    /// dialog takes over (first for the first GitHub account), a new task list is shown and
    /// announced.
    fn new_list_message(&mut self, message: new_list::Message) -> Task<Message> {
        let Some(dialog) = self.new_list.as_mut() else { return Task::none() };
        let (task, outcome) = dialog.update(message, &self.source);
        let task = task.map(Message::NewList);
        match outcome {
            new_list::Outcome::Stay => task,
            new_list::Outcome::Close => {
                self.new_list = None;
                task
            }
            new_list::Outcome::GithubFilter => {
                self.new_list = None;
                let Some(account) = self.github_accounts().next().map(|a| a.id.clone()) else { return task };
                Task::batch([task, self.open_filter_dialog(filter::Open::New(account))])
            }
            new_list::Outcome::Created(list) => {
                self.new_list = None;
                self.created = Some(Created { name: list.name.clone(), since: iced::time::Instant::now() });
                // In the sidebar at once; the reload brings it as the core keeps it.
                let id = list.id.clone();
                if !self.collections.iter().any(|c| c.id == id) {
                    self.collections.push(list);
                }
                let show = self.update(Message::SetFilter(Filter::List(id)));
                Task::batch([task, show, self.load()])
            }
        }
    }

    fn load(&self) -> Task<Message> {
        // The forced states: loading never ends, the error comes at once, empty has no tasks.
        match self.launch.open {
            Some(Open::Loading) => return Task::none(),
            Some(Open::Error) => return Task::done(Message::Loaded(Err(DEMO_ERROR.into()))),
            _ => {}
        }
        let empty = self.launch.open == Some(Open::Empty);
        let started = Instant::now();
        let source = self.source.clone();
        Task::perform(
            async move {
                let collections = source.collections().await.map_err(|e| e.to_string())?;
                let todos = if empty { Vec::new() } else { source.todos().await.map_err(|e| e.to_string())? };
                Ok((collections, todos))
            },
            // How long the core took to answer, with `TORRO_TIMING` (issue #206).
            move |result| {
                timing::took("load", started);
                Message::Loaded(result)
            },
        )
    }
}

/// Ticking issues of GitHub filter lists (task G.5).
impl App {
    /// Whether `todo` is an issue of a GitHub filter list, which has a check: `Some(true)` when
    /// ticking may close it, `Some(false)` when its account's token may not write issues (the check
    /// is locked); `None` for pull requests and every task outside a filter list.
    ///
    /// A link in a task list (task G.6), issue or pull request, is a task of its own: `Some(true)`,
    /// ticking it always works (it closes an issue too where the core may).
    fn issue_check(&self, todo: &Todo) -> Option<bool> {
        let github = list::github_of(todo)?;
        if self.filter_source(&todo.collection).is_none() {
            return Some(true);
        }
        (github.kind == GitHubKind::Issue).then(|| self.may_close(&todo.collection))
    }

    /// Whether the account of the filter list `id` may close issues
    /// ([`PimAccount::may_close_issues`]); an account not listed (yet) may: the core decides.
    fn may_close(&self, id: &str) -> bool {
        account_of(id, &self.accounts, |a| a.id.as_str()).is_none_or(PimAccount::may_close_issues)
    }

    /// The filter lists by id, each with [`App::may_close`], for the checks of the list.
    fn issue_lists(&self) -> HashMap<String, bool> {
        let lists = self.collections.iter().filter(|c| c.source.is_some());
        lists.map(|c| (c.id.clone(), self.may_close(&c.id))).collect()
    }

    /// Index into `todos` of the task `uid` the open detail asks for (a subtask or itself), in the
    /// detail's list first: the same issue can be in two filter lists.
    fn detail_index(&self, uid: &str) -> Option<usize> {
        let list = self.detail.as_ref().map(|detail| detail.original.collection.as_str());
        let in_list = self.todos.iter().position(|t| t.uid == uid && Some(t.collection.as_str()) == list);
        in_list.or_else(|| self.todos.iter().position(|t| t.uid == uid))
    }

    /// "Undo": the card goes, and the issue it names is to be reopened – in the version the list
    /// holds if it does (a reload may have brought a newer one), else as the core answered.
    fn undo(&mut self) -> Option<Todo> {
        let notice = self.notice.take_if(|notice| notice.added_to.is_none())?;
        let same = |t: &&Todo| t.uid == notice.todo.uid && t.collection == notice.todo.collection;
        let closed = self.todos.iter().find(same).cloned().unwrap_or(notice.todo);
        Some(Todo { completed: false, ..closed })
    }

    /// Closes (`todo.completed`) or reopens the issue `todo` of a filter list through the core's
    /// `save_todo`; the answer comes as [`Message::IssueChanged`].
    fn change_issue(&self, todo: Todo) -> Task<Message> {
        let source = self.source.clone();
        Task::perform(async move { source.save_todo(todo).await.map_err(|e| e.to_string()) }, Message::IssueChanged)
    }

    /// The core's answer to [`App::change_issue`]: the issue goes into the list at once (the reload
    /// follows) and into an open detail; after closing, "Issue closed · Undo" shows. A refusal (the
    /// token may not write issues, GitHub not reachable …) is the error line over the list.
    fn issue_changed(&mut self, result: Result<Todo, String>) -> Task<Message> {
        let saved = match result {
            Ok(saved) => saved,
            Err(err) => {
                self.notice = None;
                self.error = Some(trf("Couldn't change the issue: {error}", &[("error", &err)]));
                return Task::none();
            }
        };
        let same = |t: &Todo| t.uid == saved.uid && t.collection == saved.collection;
        let is_closed = |todo: &Todo| list::github_of(todo).is_some_and(|github| github.state != GitHubState::Open);
        // Closed already before this tick (as far as the list knew): then the tick closed nothing.
        let was_closed = self.todos.iter().find(|t| same(t)).is_some_and(is_closed);
        if let Some(shown) = self.todos.iter_mut().find(|t| same(t)) {
            *shown = saved.clone();
        }
        // Only when an issue was really closed now, as the core's answer reports it: a link to a
        // pull request, one whose issue the core could not close, and one in a list shared with
        // others (task G.6c: the core closes nothing there) are only done themselves.
        let issue = list::github_of(&saved).is_some_and(|github| github.kind == GitHubKind::Issue);
        self.notice = (saved.completed && issue && is_closed(&saved) && !was_closed).then(|| Notice {
            todo: saved.clone(),
            since: iced::time::Instant::now(),
            added_to: None,
            moved: false,
        });
        let follow_up = match self.detail.as_mut() {
            Some(detail) if same(&detail.original) => detail.stored(&saved),
            _ => detail::Action::None,
        };
        Task::batch([self.detail_action(follow_up), self.load()])
    }

    /// Adds the GitHub item `url` to the list `collection` through the core's `add_link` (task
    /// G.6): pinned in a filter list, a link task elsewhere. `due` and `priority` are what quick add
    /// gives a new task there; the answer comes as [`Message::LinkAdded`].
    fn add_link(&self, collection: String, url: String, due: Option<EventTime>, priority: Option<u8>) -> Task<Message> {
        let source = self.source.clone();
        Task::perform(async move { source.add_link(collection, url).await.map_err(|e| e.to_string()) }, move |r| {
            Message::LinkAdded(r, due, priority)
        })
    }

    /// The core's answer to [`App::add_link`]: a new link task in a task list gets the due date and
    /// priority quick add gives there (it has none of its own yet), then the list is loaded again.
    /// A refusal (no GitHub account, an item GitHub does not have …) is the error line. When the
    /// link went to another list than the one shown ("Add to list ▸", or quick add in a smart
    /// list), a card says where: "Added to {list}" (task G.6b).
    fn link_added(
        &mut self,
        result: Result<Todo, String>,
        due: Option<EventTime>,
        priority: Option<u8>,
    ) -> Task<Message> {
        let added = match result {
            Ok(added) => added,
            Err(err) => {
                self.error = Some(trf("Couldn't add the link: {error}", &[("error", &err)]));
                return Task::none();
            }
        };
        self.error = None;
        if !matches!(&self.filter, Filter::List(id) if *id == added.collection) {
            let name = self.collections.iter().find(|c| c.id == added.collection).map(|c| c.name.clone());
            let added_to = Some(name.unwrap_or_else(|| tr("List").into()));
            self.notice =
                Some(Notice { todo: added.clone(), since: iced::time::Instant::now(), added_to, moved: false });
        }
        let planned = Todo { due: added.due.or(due), priority: added.priority.or(priority), ..added.clone() };
        let writable = self.writable_lists().iter().any(|list| list.id == added.collection);
        if writable && planned != added {
            return self.save(planned);
        }
        self.load()
    }

    /// `window` with the "Issue closed" card at the bottom centre while it shows. Always the same
    /// two layers, so the window keeps its state (scroll, focus) when the card comes and goes.
    fn with_notice<'a>(&'a self, window: Element<'a, Message>) -> Element<'a, Message> {
        let card: Element<'a, Message> = match (&self.notice, &self.created) {
            (Some(Notice { added_to: Some(list), moved, .. }), _) => added_card(list, *moved),
            (Some(_), _) => notice_card(),
            (None, Some(created)) => created_card(&created.name),
            (None, None) => Space::new().into(),
        };
        let layer = container(card).width(Fill).height(Fill).center_x(Fill).align_bottom(Fill).padding(space::xl());
        stack![window, layer].width(Fill).height(Fill).into()
    }
}

/// Ordering a list by hand (task P.3b).
impl App {
    /// How the list shown is ordered: `None` where it has no order of its own (the smart lists
    /// Today, Planned and All, a GitHub filter list, a list that is read-only).
    fn list_order(&self) -> Option<ListOrder> {
        let Filter::List(id) = &self.filter else { return None };
        let writable = self.collections.iter().any(|c| &c.id == id && c.writable && c.kind.has_todos());
        (writable && self.filter_source(id).is_none()).then(|| self.list_orders.get(id).copied().unwrap_or_default())
    }

    /// The list shown is in manual order.
    fn manual(&self) -> bool {
        self.list_order() == Some(ListOrder::Manual)
    }

    /// Index into `todos` of the task `key` names, if it is loaded.
    fn key_index(&self, key: &Key) -> Option<usize> {
        self.todos.iter().position(|t| key.is(t))
    }

    /// Display › Order: orders the list shown by `order`, at once in this window, then in the suite
    /// settings (`--demo` stores nothing). Folds, the "+" group and the scroll belong to the old
    /// order. Nothing happens where the list has no order of its own.
    fn set_list_order(&mut self, order: ListOrder) -> Task<Message> {
        let (Some(_), Filter::List(id)) = (self.list_order(), &self.filter) else { return Task::none() };
        let id = id.clone();
        match order {
            ListOrder::DueDate => self.list_orders.remove(&id),
            ListOrder::Manual => self.list_orders.insert(id.clone(), order),
        };
        self.menu = None;
        self.drag = None;
        self.collapsed.clear();
        self.quick_group = None;
        self.scroll = None;
        let Source::Core(client) = &self.source else { return Task::none() };
        self.orders_saving += 1;
        let socket = client.socket.clone();
        Task::perform(save_list_order(socket, list_order_request(id, order)), Message::ListOrderSaved)
    }

    /// Asks the core for the orders of the lists. Done with the appearance on every tick, so a
    /// change in another window reaches this one within a minute. `--demo` has none to ask.
    fn fetch_list_orders(&self) -> Task<Message> {
        let Source::Core(client) = &self.source else { return Task::none() };
        Task::perform(stored_list_orders(client.socket.clone()), Message::ListOrders)
    }

    /// Alt+↑ (`up`) or Alt+↓: moves the task under the cursor one step among the tasks it is
    /// ordered with ([`list::step_target`]) in manual order, or among the tasks of its day in the
    /// view by due date (issue #596, [`list::day_step`]); nothing at the edge.
    fn move_step(&mut self, up: bool) -> Task<Message> {
        let Some(index) = self.cursor_index() else { return Task::none() };
        if self.manual() {
            return match list::step_target(&self.list_data(), index, up) {
                Some(before) => self.move_task(index, before),
                None => Task::none(),
            };
        }
        let data = self.list_data();
        if !list::plans_days(&data) {
            return Task::none();
        }
        match list::day_step(&data, index, up) {
            Some(drop) => self.plan(index, drop),
            None => Task::none(),
        }
    }

    /// The grip of `todos[index]` was pressed: it becomes the cursor row and is dragged.
    fn start_drag(&mut self, index: usize) {
        let data = self.list_data();
        let plans = list::plans_days(&data) && list::plannable_row(&data, index);
        let Some(key) = self.todos.get(index).map(Key::of).filter(|_| self.manual() || self.grips() || plans) else {
            return;
        };
        self.cursor = Some(key.clone());
        self.drag = Some(Drag { key, place: None, over: None });
    }

    /// The pointer is at `y` in the list's content: the marker goes to the nearest place the
    /// dragged task may go ([`list::drop_places`] in manual order, [`list::day_places`] by due date).
    fn drag_to(&mut self, y: f32) {
        let Some(index) = self.drag.as_ref().and_then(|drag| self.key_index(&drag.key)) else { return };
        let data = self.list_data();
        let place = if data.manual {
            list::nearest_place(&data, &list::drop_places(&data, index), y).map(|(place, _)| place)
        } else {
            list::nearest_day_place(&list::day_places(&data, index), y)
        };
        if let Some(drag) = self.drag.as_mut() {
            drag.place = place;
        }
    }

    /// The button was released: the dragged task goes where the marker stands (nothing before the
    /// pointer moved).
    fn drop_dragged(&mut self) -> Task<Message> {
        let Some(drag) = self.drag.take() else { return Task::none() };
        if let (Some(index), Some(list)) = (self.key_index(&drag.key), drag.over) {
            return self.drop_on_list(index, list);
        }
        let (Some(index), Some(place)) = (self.key_index(&drag.key), drag.place) else { return Task::none() };
        if !self.manual() {
            let drop = list::day_places(&self.list_data(), index).get(place).map(|&(_, drop)| drop);
            return match drop {
                Some(drop) => self.plan(index, drop),
                None => Task::none(),
            };
        }
        let places = list::drop_places(&self.list_data(), index);
        match places.into_iter().find(|&(at, _)| at == place) {
            Some((_, before)) => self.move_task(index, before),
            None => Task::none(),
        }
    }

    /// Puts `todos[index]` in front of `todos[before]` (to the end of its level with `None`): at
    /// once here, renumbered like the core does it ([`move_plan`]), then through the core's
    /// `tasks.move_todo` – right away, or after the moves still on their way ([`Moving`]). The
    /// cursor stays on the task and the list scrolls to keep it in view. Nothing when the task is
    /// there already or has never been stored.
    fn move_task(&mut self, index: usize, before: Option<usize>) -> Task<Message> {
        let Some(todo) = self.todos.get(index).cloned() else { return Task::none() };
        let before = before.and_then(|i| self.todos.get(i)).cloned();
        let Some(href) = todo.href.clone() else { return Task::none() };
        let plan = move_plan(&self.todos, &todo, before.as_ref()).unwrap_or_default();
        if plan.is_empty() {
            return Task::none();
        }
        let undo = self.todos.clone();
        for planned in plan {
            if let Some(shown) = self.todos.iter_mut().find(|t| t.href == planned.href) {
                shown.sort_order = planned.sort_order;
            }
        }
        self.cursor = Some(Key::of(&todo));
        let step = (href, before.and_then(|b| b.href));
        let reveal = self.reveal(index);
        if let Some(moving) = self.moving.as_mut() {
            moving.queued.push_back(step);
            return reveal;
        }
        self.moving = Some(Moving { undo, queued: VecDeque::new() });
        Task::batch([self.send_move(step), reveal])
    }

    /// Sends one move to the core with the tasks as this window holds them now (their latest
    /// etags). A task that is gone meanwhile fails the move like the core would.
    fn send_move(&self, (href, before): (String, Option<String>)) -> Task<Message> {
        let find = |href: &str| self.todos.iter().find(|t| t.href.as_deref() == Some(href)).cloned();
        let before = match before {
            Some(before) => find(&before).map(Some),
            None => Some(None),
        };
        let (Some(todo), Some(before)) = (find(&href), before) else {
            return Task::done(Message::Moved(Err(ProviderError::Other(tr("The task is gone").into()))));
        };
        let source = self.source.clone();
        Task::perform(async move { source.move_todo(todo, before).await }, Message::Moved)
    }

    /// The core's answer to a move. Written tasks keep the place this window gave them and take
    /// their new etags; the next move waiting goes out, and after the last one the list is
    /// loaded again. An error puts the list back as it was before the moves still unanswered, says
    /// what happened (a `conflict`: changed elsewhere) and reloads.
    fn moved(&mut self, result: Result<Vec<Todo>, ProviderError>) -> Task<Message> {
        let written = match result {
            Ok(written) => written,
            Err(err) => {
                if let Some(moving) = self.moving.take() {
                    self.todos = moving.undo;
                }
                let text = move_failed(&err);
                self.error = Some(text.clone());
                return self.load().chain(Task::done(Message::MoveFailed(text)));
            }
        };
        for stored in written {
            if let Some(shown) = self.todos.iter_mut().find(|t| t.href.is_some() && t.href == stored.href) {
                shown.etag = stored.etag;
            }
        }
        match self.moving.as_mut().and_then(|moving| moving.queued.pop_front()) {
            Some(next) => self.send_move(next),
            None => {
                self.moving = None;
                self.load()
            }
        }
    }

    /// `--open manual | order | drag`: the first writable task list in manual order, for pictures
    /// of it; `drag` with its first row dragged and the marker two places further down.
    fn open_manual(&mut self) {
        let Some(id) = self.writable_lists().first().map(|list| list.id.clone()) else { return };
        self.filter = Filter::List(id.clone());
        self.list_orders.insert(id, ListOrder::Manual);
        if self.launch.open != Some(Open::Drag) {
            return;
        }
        let Some(&first) = list::order(&self.list_data()).first() else { return };
        let place = list::drop_places(&self.list_data(), first).get(2).map(|&(place, _)| place);
        self.cursor = Some(Key::of(&self.todos[first]));
        self.drag = Some(Drag { key: Key::of(&self.todos[first]), place, over: None });
    }
}

/// Focus and the order of a day (issue #596).
impl App {
    /// The tasks a day is planned and focus slots are counted with: those of the lists that take
    /// changes, as the core counts them.
    fn plannable_todos(&self) -> Vec<Todo> {
        let writable: HashSet<String> = self.writable_lists().into_iter().map(|list| list.id).collect();
        self.todos.iter().filter(|t| writable.contains(&t.collection)).cloned().collect()
    }

    /// The focus of the task `key` names becomes `focus`: at once here, then through the core's
    /// `tasks.set_focus`. When it would take a slot while every one of today's is taken, "Focus is
    /// full" asks which task gives its slot up instead. Nothing for a done task or one of a list
    /// that takes no changes.
    fn set_focus(&mut self, key: Key, focus: Focus) -> Task<Message> {
        let Some(todo) = self.todos.iter().find(|t| key.is(t)).cloned() else { return Task::none() };
        let writable = self.writable_lists().iter().any(|list| list.id == todo.collection);
        if !writable || todo.completed || todo.focus == focus {
            return Task::none();
        }
        let after = Todo { focus, ..todo.clone() };
        let takes = |t: &Todo| takes_slot(t, self.today, &Local);
        if !takes(&todo)
            && takes(&after)
            && focus_taken(&self.plannable_todos(), self.today, &Local) >= self.focus_slots
        {
            self.close_menus();
            self.focus_full = Some((key, focus));
            return Task::none();
        }
        self.send_focus(todo, focus, None)
    }

    /// Shows `focus` on `todo` (and none on `release`) and asks the core to store it.
    fn send_focus(&mut self, todo: Todo, focus: Focus, release: Option<Todo>) -> Task<Message> {
        for shown in &mut self.todos {
            if shown.href.is_some() && shown.href == todo.href {
                shown.focus = focus;
            } else if release.as_ref().is_some_and(|r| r.href.is_some() && r.href == shown.href) {
                shown.focus = Focus::Normal;
            }
        }
        let source = self.source.clone();
        Task::perform(async move { source.set_focus(todo, focus, release).await }, Message::Planned)
    }

    /// "Focus is full" closed: nothing waits any more.
    fn close_focus_full(&mut self) {
        self.focus_full = None;
        self.focus_plan = None;
    }

    /// "Focus is full": `release` gives its slot up, the waiting task takes it – its new focus, or
    /// for a plan onto today (PR #625) its place there.
    fn release_focus(&mut self, release: Key) -> Task<Message> {
        let Some((key, focus)) = self.focus_full.take() else { return Task::none() };
        let plan = self.focus_plan.take();
        let find = |key: &Key| self.todos.iter().find(|t| key.is(t)).cloned();
        let (Some(todo), Some(release)) = (find(&key), find(&release)) else { return Task::none() };
        let Some((day, before)) = plan else { return self.send_focus(todo, focus, Some(release)) };
        let before = before.and_then(|key| find(&key));
        // Shown at once: the released task without focus, the waiting one in its place.
        for shown in &mut self.todos {
            if shown.href.is_some() && shown.href == release.href {
                shown.focus = Focus::Normal;
            }
        }
        if let Some(plan) = day_move_plan(&self.plannable_todos(), &todo, day, before.as_ref(), &Local) {
            self.show_plan(plan);
        }
        let source = self.source.clone();
        let freed = Todo { focus: release.focus, ..release };
        Task::perform(
            async move {
                source.set_focus(freed, Focus::Normal, None).await?;
                source.plan_todo(todo, day, before).await
            },
            Message::Planned,
        )
    }

    /// The tasks taking today's focus slots, for "Focus is full".
    fn focus_holders(&self) -> Vec<&Todo> {
        let writable: HashSet<String> = self.writable_lists().into_iter().map(|list| list.id).collect();
        self.todos.iter().filter(|t| writable.contains(&t.collection) && takes_slot(t, self.today, &Local)).collect()
    }

    /// "Focus is full" (issue #596): the task waiting for a slot, and one button per task holding
    /// one, which gives it up. `None` while nothing waits.
    fn focus_full_view(&self) -> Option<Element<'_, Message>> {
        let (key, _) = self.focus_full.as_ref()?;
        let waiting = self.todos.iter().find(|t| key.is(t))?;
        let text = trf(
            "All {n} focus slots of today are taken. Which task should give its slot to “{title}”?",
            &[("n", &self.focus_slots), ("title", &waiting.summary)],
        );
        let words = typo::text(typo::body(), text).style(theme::text_2).wrapping(text::Wrapping::WordOrGlyph);
        let holders = column(self.focus_holders().into_iter().map(|holder| {
            let label = typo::ellipsize(&holder.summary, typo::caption(), size::form_max());
            widgets::text_button(None, label, style::button::secondary, Some(Message::ReleaseFocus(Key::of(holder))))
        }))
        .spacing(space::s());
        let cancel = widgets::text_button(None, tr("Cancel"), style::button::ghost, Some(Message::CloseFocusFull));
        let buttons = row![Space::new().width(Fill), cancel].align_y(Alignment::Center);
        let card = column![typo::text(typo::title(), tr("Focus is full")), words, holders, buttons].spacing(space::l());
        Some(container(card).width(Fill).padding(layout::panel_padding()).style(style::container::popover).into())
    }

    /// Makes `todos[index]` due on `drop.day` in front of `todos[drop.before]` (behind that day's
    /// tasks without): at once here, numbered like the core ([`day_move_plan`]), then through the
    /// core's `tasks.plan_todo`. A focus task that would take a slot while all are taken stays and
    /// the error line says why. The cursor stays on the task.
    fn plan(&mut self, index: usize, drop: list::DayDrop) -> Task<Message> {
        let Some(todo) = self.todos.get(index).cloned() else { return Task::none() };
        let before = drop.before.and_then(|i| self.todos.get(i)).cloned();
        let todos = self.plannable_todos();
        let Some(plan) = day_move_plan(&todos, &todo, drop.day, before.as_ref(), &Local) else { return Task::none() };
        // The moved task by its place: it is not in the plan when only others are renumbered.
        let moved = plan.iter().find(|t| t.href == todo.href).cloned();
        let moved = moved.unwrap_or_else(|| torro_pim::source::due_on(&todo, drop.day, &Local));
        let takes = |t: &Todo| takes_slot(t, self.today, &Local);
        // Today's slots are taken: "Focus is full" asks which task gives its slot up, then plans.
        if !takes(&todo) && takes(&moved) && focus_taken(&todos, self.today, &Local) >= self.focus_slots {
            self.close_menus();
            self.focus_full = Some((Key::of(&todo), todo.focus));
            self.focus_plan = Some((drop.day, before.as_ref().map(Key::of)));
            return Task::none();
        }
        self.show_plan(plan);
        self.cursor = Some(Key::of(&todo));
        let source = self.source.clone();
        let task = Task::perform(async move { source.plan_todo(todo, drop.day, before).await }, Message::Planned);
        Task::batch([task, self.reveal(index)])
    }

    /// Shows the tasks of `plan` as they will be stored: their numbers and due dates.
    fn show_plan(&mut self, plan: Vec<Todo>) {
        for planned in plan {
            if let Some(shown) = self.todos.iter_mut().find(|t| t.href.is_some() && t.href == planned.href) {
                shown.sort_order = planned.sort_order;
                shown.due = planned.due;
            }
        }
    }

    /// T: `todos[index]` moves to tomorrow, in front of the tasks due then.
    fn plan_for_tomorrow(&mut self, index: usize) -> Task<Message> {
        let Some(tomorrow) = self.today.succ_opt() else { return Task::none() };
        let data = self.list_data();
        if !list::plannable_row(&data, index) {
            return Task::none();
        }
        // In front of the first task of tomorrow, shown or not (the filter "Today" hides them).
        let first = (0..self.todos.len())
            .filter(|&i| i != index && list::plannable_row(&data, i) && list::due_day(&self.todos[i]) == Some(tomorrow))
            .min_by(|&a, &b| torro_pim::source::day_order(&self.todos[a], &self.todos[b]));
        self.plan(index, list::DayDrop { day: tomorrow, before: first })
    }

    /// "To tomorrow" and Shift+T: today's focus plan moves to tomorrow ([`postpone_plan`]), at once
    /// here, then through the core's `tasks.postpone_focus_plan`.
    fn postpone_focus_plan(&mut self) -> Task<Message> {
        let plan = postpone_plan(&self.plannable_todos(), self.today, &Local);
        if plan.is_empty() {
            return Task::none();
        }
        self.show_plan(plan);
        let source = self.source.clone();
        Task::perform(async move { source.postpone_focus_plan().await }, Message::Planned)
    }

    /// 0–4: the priority of `todos[index]` becomes `prio`, saved like a change in the detail.
    fn set_priority(&mut self, index: usize, prio: list::Prio) -> Task<Message> {
        let Some(todo) = self.todos.get(index).cloned() else { return Task::none() };
        let writable = self.writable_lists().iter().any(|list| list.id == todo.collection);
        if !writable || list::Prio::of(todo.priority) == prio {
            return Task::none();
        }
        let changed = Todo { priority: prio.ical(), ..todo };
        if let Some(shown) = self.todos.get_mut(index) {
            shown.priority = changed.priority;
        }
        self.save(changed)
    }

    /// The core's answer to a change of focus or a plan: the list is loaded again either way; an
    /// error says what happened first (a `conflict`: changed elsewhere, or the slots were full).
    fn planned(&mut self, result: Result<Vec<Todo>, ProviderError>) -> Task<Message> {
        match result {
            Ok(_) => self.load(),
            Err(err) => {
                let text = match err {
                    ProviderError::Conflict { .. } => {
                        tr("The task changed elsewhere, or today's focus slots are taken. The list was reloaded.")
                            .to_string()
                    }
                    other => trf("Couldn't change the task: {error}", &[("error", &other)]),
                };
                self.error = Some(text.clone());
                self.load().chain(Task::done(Message::MoveFailed(text)))
            }
        }
    }

    /// Asks the core for the focus slots, with the list orders on every tick.
    fn fetch_focus_slots(&self) -> Task<Message> {
        let Source::Core(client) = &self.source else { return Task::none() };
        Task::perform(stored_focus_slots(client.socket.clone()), Message::FocusSlotsRead)
    }

    /// Display › Focus slots: a day has `slots` from now on, stored in the suite settings (`--demo`
    /// keeps it in the process).
    fn set_focus_slots(&mut self, slots: u8) -> Task<Message> {
        self.focus_slots = usize::from(slots);
        let Source::Core(client) = &self.source else { return Task::none() };
        self.slots_saving += 1;
        let request = Request::SetSetting { key: SettingKey::FocusSlots, value: serde_json::json!(slots) };
        Task::perform(save_list_order(client.socket.clone(), request), Message::FocusSlotsSaved)
    }
}

/// How many focus slots a day has, as the suite settings at the core `socket` say.
async fn stored_focus_slots(socket: std::path::PathBuf) -> Result<u8, String> {
    match torro_ipc::client::call(&socket, &Request::Settings).await {
        Ok(Response::Settings { settings }) => Ok(settings.focus_slots.get()),
        Ok(other) => Err(format!("unexpected answer: {other:?}")),
        Err(err) => Err(err.to_string()),
    }
}

/// Dragging a row onto a list of the sidebar (task G.6c).
impl App {
    /// The lists of the sidebar a task of the list `collection` may be dropped on, by id:
    ///
    /// - from a GitHub filter list every writable task list, where the item becomes a link
    ///   (`tasks.add_link`; one there already is the answer, nothing doubles);
    /// - from a writable task list the other writable lists of the same account, where the task
    ///   moves (`tasks.save_todo` with the new list). The core refuses a move to another account
    ///   (`unsupported`), so those lists are no targets; neither is any list while the accounts are
    ///   not known.
    ///
    /// Empty for every other list (read-only, unknown).
    fn drop_targets(&self, collection: &str) -> Vec<String> {
        let writable = self.writable_lists();
        if self.filter_source(collection).is_some() {
            return writable.into_iter().map(|list| list.id).collect();
        }
        if !writable.iter().any(|list| list.id == collection) {
            return Vec::new();
        }
        let account = |id: &str| account_of(id, &self.accounts, |a| a.id.as_str()).map(|a| a.id.as_str());
        let Some(own) = account(collection) else { return Vec::new() };
        writable
            .into_iter()
            .filter(|list| list.id != collection && account(&list.id) == Some(own))
            .map(|list| list.id)
            .collect()
    }

    /// The rows of the list shown have a grip to drag them onto a list of the sidebar: one list is
    /// shown and its tasks have somewhere to go ([`App::drop_targets`]). The smart lists (Today,
    /// Planned, All) have none; manual order has its own grip ([`App::manual`]).
    fn grips(&self) -> bool {
        matches!(&self.filter, Filter::List(id) if !self.drop_targets(id).is_empty())
    }

    /// The lists of the sidebar the row being dragged may be dropped on; empty without a drag.
    fn dragged_targets(&self) -> Vec<String> {
        let dragged = self.drag.as_ref().and_then(|drag| self.key_index(&drag.key));
        dragged.map(|index| self.drop_targets(&self.todos[index].collection)).unwrap_or_default()
    }

    /// The pointer came onto the list `list` of the sidebar while a row is dragged: the drop goes
    /// there, if it takes the row.
    fn drag_over(&mut self, list: String) {
        if !self.dragged_targets().contains(&list) {
            return;
        }
        if let Some(drag) = self.drag.as_mut() {
            drag.over = Some(list);
        }
    }

    /// `todos[index]` was dropped on the list `list` of the sidebar: an item of a filter list
    /// becomes a link there ([`App::add_link`], "Added to {list}"), a task moves there – out of its
    /// parent, which stays behind, as "Move to list" in the detail does it. Nothing for a list that
    /// does not take it.
    fn drop_on_list(&mut self, index: usize, list: String) -> Task<Message> {
        let Some(todo) = self.todos.get(index).cloned() else { return Task::none() };
        if !self.drop_targets(&todo.collection).contains(&list) {
            return Task::none();
        }
        if self.filter_source(&todo.collection).is_some() {
            let Some(url) = todo.link.map(|link| link.id) else { return Task::none() };
            return self.add_link(list, url, None, None);
        }
        let moved = Todo { collection: list, parent: None, ..todo };
        let source = self.source.clone();
        Task::perform(async move { source.save_todo(moved).await.map_err(|e| e.to_string()) }, Message::TaskMoved)
    }

    /// The core's answer to a move by dragging: "Moved to {list}", then as any save (the detail
    /// follows, the list is loaded again). A refusal is the error line.
    fn task_moved(&mut self, result: Result<Todo, String>) -> Task<Message> {
        match result {
            Ok(saved) => {
                let name = self.collections.iter().find(|c| c.id == saved.collection).map(|c| c.name.clone());
                let added_to = Some(name.unwrap_or_else(|| tr("List").into()));
                let since = iced::time::Instant::now();
                self.notice = Some(Notice { todo: saved.clone(), since, added_to, moved: true });
                self.update(Message::Saved(Ok(saved)))
            }
            Err(err) => {
                self.error = Some(trf("Couldn't move the task: {error}", &[("error", &err)]));
                Task::none()
            }
        }
    }

    /// `--open drop`: the first filter list with its first row dragged onto the first writable
    /// list of the sidebar, for pictures of the drop target.
    fn open_drop(&mut self) {
        let Some(id) = self.collections.iter().find(|c| c.source.is_some()).map(|c| c.id.clone()) else { return };
        self.filter = Filter::List(id);
        let Some(&first) = list::order(&self.list_data()).first() else { return };
        let over = self.drop_targets(&self.todos[first].collection).into_iter().next();
        self.cursor = Some(Key::of(&self.todos[first]));
        self.drag = Some(Drag { key: Key::of(&self.todos[first]), place: None, over });
    }
}

/// The request that stores how the list `list` is ordered (`settings.set_setting` with
/// `list_order`, task P.3a).
fn list_order_request(list: String, order: ListOrder) -> Request {
    Request::SetSetting { key: SettingKey::ListOrder, value: serde_json::json!({ "list": list, "order": order }) }
}

/// Sends `request` (from [`list_order_request`]) to the core at `socket`.
async fn save_list_order(socket: std::path::PathBuf, request: Request) -> Result<(), String> {
    match torro_ipc::client::call(&socket, &request).await {
        Ok(Response::Ok) => Ok(()),
        Ok(Response::Error { message, .. }) => Err(message),
        Ok(other) => Err(format!("unexpected answer: {other:?}")),
        Err(err) => Err(err.to_string()),
    }
}

/// How the task lists are ordered, as the suite settings at the core `socket` say.
async fn stored_list_orders(socket: std::path::PathBuf) -> Result<BTreeMap<String, ListOrder>, String> {
    match torro_ipc::client::call(&socket, &Request::Settings).await {
        Ok(Response::Settings { settings }) => Ok(settings.list_orders),
        Ok(other) => Err(format!("unexpected answer: {other:?}")),
        Err(err) => Err(err.to_string()),
    }
}

/// What the error line says when a move failed. A conflict means the list changed elsewhere (in
/// Nextcloud, another app): it is loaded again, so moving once more works.
fn move_failed(err: &ProviderError) -> String {
    match err {
        ProviderError::Conflict { .. } => {
            tr("The list changed elsewhere and was reloaded. Move the task again.").to_string()
        }
        other => trf("Couldn't move the task: {error}", &[("error", other)]),
    }
}

/// "Issue closed" with "Undo" (task G.5): one line on the menu surface with its border and shadow
/// (like the zoom badge), 36 high, the violet check of a closed issue before the words.
fn notice_card<'a>() -> Element<'a, Message> {
    let line = row![
        list::toned(Icon::CircleCheck, icon::SIZE, list::Tone::Merged),
        typo::text(typo::body(), tr("Issue closed")).wrapping(text::Wrapping::None),
        widgets::text_button(None, tr("Undo"), style::button::ghost, Some(Message::Undo)),
    ]
    .spacing(space::s())
    .align_y(Alignment::Center);
    container(line)
        .padding(Padding { top: space::xs(), right: space::xs(), bottom: space::xs(), left: space::m() })
        .style(style::container::menu)
        .into()
}

/// "Added to {list}" after a GitHub link went to a list not shown (task G.6b), or "Moved to {list}"
/// after a task was dragged onto another list (`moved`, task G.6c): the card of [`notice_card`]
/// with a check, no action. A long list name is cut with "…".
fn added_card<'a>(name: &str, moved: bool) -> Element<'a, Message> {
    let name = typo::ellipsize(name, typo::body(), size::props());
    let args: [(&str, &dyn std::fmt::Display); 1] = [("list", &name)];
    let text = if moved { trf("Moved to {list}", &args) } else { trf("Added to {list}", &args) };
    let line = row![
        list::toned(Icon::Check, icon::SIZE, list::Tone::Ok),
        typo::text(typo::body(), text).wrapping(text::Wrapping::None),
    ]
    .spacing(space::s())
    .align_y(Alignment::Center);
    container(line).padding(Padding::from([space::s(), space::m()])).style(style::container::menu).into()
}

/// "List “{name}” created" after a task list was made (task G.8): the card of [`added_card`].
fn created_card<'a>(name: &str) -> Element<'a, Message> {
    let name = typo::ellipsize(name, typo::body(), size::props());
    let line = row![
        list::toned(Icon::CircleCheck, icon::SIZE, list::Tone::Ok),
        typo::text(typo::body(), new_list::created_text(&name)).wrapping(text::Wrapping::None),
    ]
    .spacing(space::s())
    .align_y(Alignment::Center);
    container(line).padding(Padding::from([space::s(), space::m()])).style(style::container::menu).into()
}

/// A row of the sidebar and the navigation menu.
struct NavEntry {
    mark: Mark,
    label: String,
    filter: Filter,
    /// Open tasks, where the row shows a counter.
    count: Option<usize>,
    active: bool,
}

impl NavEntry {
    fn trail(&self) -> Trail {
        self.count.map_or(Trail::None, Trail::Count)
    }

    /// The collection id of a list entry (what names its account); empty for the smart lists.
    fn list_id(&self) -> &str {
        match &self.filter {
            Filter::List(id) => id,
            _ => "",
        }
    }
}

/// The icon of a filter; lists have none (they show their colour as a ring).
/// An open GitHub pull request (what `--open pr` looks for).
fn is_open_pull_request(todo: &Todo) -> bool {
    todo.link.as_ref().and_then(|link| link.github.as_ref()).is_some_and(|github| {
        github.kind == torro_pim::model::GitHubKind::PullRequest && github.state == torro_pim::model::GitHubState::Open
    })
}

/// The symbol of a GitHub filter list in the sidebar and the header. Its definition stores none,
/// so it is read from the searches: one for bugs (`label:bug`) is a bug, one about me (`@me`:
/// assigned, review requested, mentioned) a person with a check, anything else the filter symbol.
fn filter_list_icon(source: &GitHubFilter) -> Icon {
    let any = |needle: &str| source.queries.iter().any(|query| query.to_lowercase().contains(needle));
    if any("label:bug") {
        Icon::Bug
    } else if any("@me") {
        Icon::UserCheck
    } else {
        Icon::ListFilter
    }
}

/// The title of an account in the sidebar, the navigation menu, the detail and the filter dialog
/// (task K.31): its host, `cloud.example.org` for `anna@cloud.example.org`. Only when another
/// account of `shown` has the same host, the full address, so the two stay apart. A GitHub account
/// is "GitHub · login" (its label is a bare login, which has no host to show).
fn account_title(account: &PimAccount, shown: &[&PimAccount]) -> String {
    if account.kind == GITHUB_KIND {
        trf("GitHub · {login}", &[("login", &account.label)])
    } else {
        let twin = shown
            .iter()
            .any(|other| other.kind != GITHUB_KIND && other.id != account.id && other.host() == account.host());
        if twin { account.label.clone() } else { account.host().to_string() }
    }
}

/// A hint over the list ([`App::filter_hints`]): `mark` (14) centred on the axis of the rows'
/// leading symbols, `line` 12 after it, 32 high with the list's line below.
fn hint_row<'a>(mark: Element<'a, Message>, line: impl Into<Element<'a, Message>>) -> Element<'a, Message> {
    let content =
        row![container(mark).center_x(icon::SIZE), line.into()].spacing(space::m()).align_y(Alignment::Center);
    column![
        container(content).width(Fill).center_y(size::row_group() - LINE).padding([0.0, space::l()]).clip(true),
        rule::horizontal(LINE).style(style::rule),
    ]
    .into()
}

fn filter_icon(filter: &Filter) -> Option<Icon> {
    match filter {
        Filter::Today => Some(Icon::Sun),
        Filter::Planned => Some(Icon::CalendarClock),
        Filter::All => Some(Icon::Layers),
        Filter::List(_) => None,
    }
}

/// The quick add field, built on `style::text_input`: no frame at rest and on hover (it is a list
/// row, not a box), and `selected` with the focus ring while focused.
fn quick_add_style(t: &Theme, status: text_input::Status) -> text_input::Style {
    let base = style::text_input(t, status);
    match status {
        text_input::Status::Focused { .. } => {
            text_input::Style { background: Background::Color(palette(t).selected), ..base }
        }
        _ => text_input::Style { border: base.border.width(0), ..base },
    }
}

/// "Open Calendar" in the sidebar and the navigation menu, while the calendar is `installed` (issue
/// #408); `None` without it, and the entry is left out.
fn calendar_jump(installed: impl Fn(AppId) -> bool) -> Option<Message> {
    installed(AppId::CALENDAR).then_some(Message::OpenApp(AppId::CALENDAR.binary))
}

/// Asks the core to start or raise `app`. Demo data has no core, so there it does nothing.
async fn open_app(source: Source, app: &'static str) -> Result<(), String> {
    let Source::Core(client) = source else {
        return Ok(());
    };
    match torro_ipc::client::call(&client.socket, &Request::OpenApp { app: app.to_string(), target: None }).await {
        Ok(Response::Ok) => Ok(()),
        Ok(Response::Error { message, .. }) => Err(message),
        Ok(other) => Err(format!("unexpected answer: {other:?}")),
        Err(err) => Err(err.to_string()),
    }
}

/// Asks the core to open `app` on `target` (task E8.7b, `apps.open_app` with `target`): the task's
/// `mail:<address>:<Message-ID>` in the inbox's mail window. The core checks the target (and the
/// right to read the mail) and starts the window with it. Demo data has no core: nothing opens.
async fn open_target(source: Source, app: &'static str, target: String) -> Result<(), String> {
    let Source::Core(client) = source else {
        return Ok(());
    };
    let request = Request::OpenApp { app: app.to_string(), target: Some(target) };
    match torro_ipc::client::call(&client.socket, &request).await {
        Ok(Response::Ok) => Ok(()),
        Ok(Response::Error { message, .. }) => Err(message),
        Ok(other) => Err(format!("unexpected answer: {other:?}")),
        Err(err) => Err(err.to_string()),
    }
}

/// The demo's way back to a mail (task E8.7b), laid over its tasks so "From" can be seen without a
/// core (the tasks app's demo data know no mail): "Write quarterly report" was made of Jonas's
/// "Budget review for Q4" – `m:w1` in the inbox's demo, so "Open mail" opens it there – and two
/// replies came since. Every other task stays as the demo source answers it.
pub fn demo_mail_link(todo: &mut Todo, today: NaiveDate) {
    if todo.uid != "quarterly-report@torro-demo" || todo.link.is_some() {
        return;
    }
    let date = today
        .and_hms_opt(9, 42, 0)
        .and_then(|at| at.and_local_timezone(Local).earliest())
        .map_or_else(Utc::now, |at| at.with_timezone(&Utc));
    let details = torro_pim::model::MailDetails {
        message: "m:w1".into(),
        subject: "Budget review for Q4".into(),
        sender: Some("Jonas Weber".into()),
        sender_address: Some("jonas.weber@work.example.org".into()),
        date,
        new_replies: 2,
        untrusted: true,
    };
    let link = Link::mail("mail:anna@work.example.org", "budget-q4@work.example.org");
    todo.link = Some(Link { mail: Some(Box::new(details)), ..link });
}

/// The error text when the account or the tasks could not be loaded; the error state's "Retry"
/// is what the user can do about it. Like the calendar's `load_failed`.
fn load_failed(err: &str) -> String {
    trf("Tasks could not be loaded: {error}", &[("error", &err)])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn demo_app() -> App {
        App::new(Source::from_args(["--demo".to_string()]), Launch::default()).0
    }

    /// Issue #408: "Open Calendar" is there only while the calendar is installed.
    #[test]
    fn open_calendar_needs_the_calendar() {
        assert!(matches!(calendar_jump(|_| true), Some(Message::OpenApp(app)) if app == AppId::CALENDAR.binary));
        assert!(calendar_jump(|app| app != AppId::CALENDAR).is_none());
    }

    #[test]
    fn the_sidebar_collapses_in_wide_and_opens_the_drawer_elsewhere() {
        let mut app = demo_app();
        assert_eq!(app.sidebar, SidebarMode::Expanded, "expanded until ui.json says otherwise");
        let _ = app.update(Message::UiState(UiState { sidebar: SidebarMode::Rail }));
        assert_eq!(app.sidebar, SidebarMode::Rail, "the stored choice comes back");
        let _ = app.update(Message::Resized(Size::new(1600.0, 1000.0)));
        let _ = app.update(Message::ToggleSidebar);
        assert_eq!((app.sidebar, app.drawer), (SidebarMode::Expanded, false), "wide: the choice flips");
        let _ = app.update(Message::ShortcutChecked(Shortcut::Sidebar, false));
        assert_eq!(app.sidebar, SidebarMode::Rail, "[ does the same");
        let _ = app.update(Message::ShortcutChecked(Shortcut::Sidebar, true));
        assert_eq!(app.sidebar, SidebarMode::Rail, "not while typing");
        for size in [Size::new(800.0, 600.0), Size::new(420.0, 780.0)] {
            let _ = app.update(Message::Resized(size));
            let _ = app.update(Message::ToggleSidebar);
            assert!(app.drawer, "{size:?}: the panel button opens the drawer");
            let _ = app.update(Message::ShortcutChecked(Shortcut::Sidebar, false));
            assert!(!app.drawer, "{size:?}: [ closes it again");
            assert_eq!(app.sidebar, SidebarMode::Rail, "{size:?}: the wide choice stays");
        }
    }

    #[test]
    fn the_window_builds_with_rail_and_drawer_in_every_layout() {
        let mut app = demo_app();
        let _ = app.update(Message::AccountLoaded(Ok(vec![account("work")])));
        for sidebar in [SidebarMode::Expanded, SidebarMode::Rail] {
            let _ = app.update(Message::UiState(UiState { sidebar }));
            for size in [Size::new(1600.0, 1000.0), Size::new(800.0, 600.0), Size::new(420.0, 780.0)] {
                let _ = app.update(Message::Resized(size));
                let _ = app.view();
            }
        }
    }

    #[test]
    fn two_accounts_group_the_lists_but_not_the_smart_lists() {
        let mut app = launched(&["--demo"]);
        let grouped = |app: &App| {
            let (views, lists) = app.nav_entries();
            let groups = shell::account_groups(&app.accounts, lists, NavEntry::list_id);
            let names = groups.ok().map(|groups| {
                groups.iter().map(|g| g.items.iter().map(|e| e.label.clone()).collect::<Vec<_>>()).collect::<Vec<_>>()
            });
            (views.len(), names)
        };
        let _ = app.update(Message::AccountLoaded(Ok(demo_accounts())));
        let names = |names: &[&str]| names.iter().map(|n| n.to_string()).collect::<Vec<_>>();
        assert_eq!(
            grouped(&app),
            (3, Some(vec![names(&["Tasks"]), names(&["Groceries", "Family"]), names(&["Needs me", "Torro bugs"])])),
            "Today, Planned and All stay above the groups, each account has its lists"
        );
        let _ = app.update(Message::AccountLoaded(Ok(vec![account(torro_pim::demo::WORK_ACCOUNT)])));
        assert_eq!(grouped(&app).1, None, "a single account is not grouped");
    }

    /// The GitHub account of the demo.
    fn github_account() -> PimAccount {
        PimAccount { kind: GITHUB_KIND.into(), label: "mahype".into(), ..account(torro_pim::demo::GITHUB_ACCOUNT) }
    }

    /// The accounts of `--demo`: two Nextcloud accounts and the GitHub one.
    fn demo_accounts() -> Vec<PimAccount> {
        let mut accounts = two_accounts();
        accounts.push(github_account());
        accounts
    }

    #[test]
    fn filter_lists_sit_in_the_github_group_with_their_own_symbol() {
        let mut app = launched(&["--demo"]);
        let _ = app.update(Message::AccountLoaded(Ok(demo_accounts())));
        let (_, lists) = app.nav_entries();
        let marks: Vec<(String, Mark)> =
            lists.iter().filter(|e| e.list_id().starts_with("github:")).map(|e| (e.label.clone(), e.mark)).collect();
        assert_eq!(
            marks,
            [("Needs me".to_string(), Mark::Icon(Icon::UserCheck)), ("Torro bugs".to_string(), Mark::Icon(Icon::Bug))]
        );
        assert!(lists.iter().filter(|e| !e.list_id().starts_with("github:")).all(|e| matches!(e.mark, Mark::Ring(_))));
        assert_eq!(account_title(&github_account(), &[]), trf("GitHub · {login}", &[("login", &"mahype")]));
        assert_eq!(account_title(&account("nextcloud:anna@cloud"), &[]), "cloud", "others by their host");
        let _ = app.update(Message::SetFilter(Filter::List(torro_pim::demo::TORRO_BUGS.into())));
        assert_eq!(app.filter_mark(&app.filter), Some(Icon::Bug), "the header shows it too");
    }

    #[test]
    fn account_titles_are_hosts_unless_two_shown_accounts_share_one() {
        let anna = account("nextcloud:anna@cloud.example.org");
        let bob = account("nextcloud:bob@imt.example.org");
        let twin = account("nextcloud:bob@cloud.example.org");
        assert_eq!(account_title(&anna, &[&anna, &bob]), "cloud.example.org", "other hosts: the host");
        assert_eq!(account_title(&anna, &[&anna, &twin]), "nextcloud:anna@cloud.example.org", "same host: address");
        assert_eq!(account_title(&twin, &[&anna, &twin]), "nextcloud:bob@cloud.example.org", "both get the address");
        assert_eq!(account_title(&anna, &[&anna]), "cloud.example.org", "an account alone is not its own twin");
        assert_eq!(account_title(&anna, &[]), "cloud.example.org", "no group shown: the host");

        let mut app = launched(&["--demo"]);
        let _ = app.update(Message::AccountLoaded(Ok(two_accounts())));
        let work = app.accounts.iter().find(|a| a.id == torro_pim::demo::WORK_ACCOUNT).expect("a demo account");
        assert_eq!(account_title(work, &app.shown_accounts()), "work.example.org", "the demo spreads over hosts");
    }

    /// The demo app on the filter list "Torro bugs" with the accounts `accounts`, and the index of
    /// its open issue #145.
    fn on_torro_bugs(accounts: Vec<PimAccount>) -> (App, usize) {
        let mut app = launched(&["--demo"]);
        let _ = app.update(Message::AccountLoaded(Ok(accounts)));
        let _ = app.update(Message::SetFilter(Filter::List(torro_pim::demo::TORRO_BUGS.into())));
        let issue = app
            .todos
            .iter()
            .position(|t| t.collection == torro_pim::demo::TORRO_BUGS && t.uid == "github:mahype/TorroWorkplace#145");
        (app, issue.expect("the sample's open bug"))
    }

    /// `todo` saved in the demo source, as the core would answer it.
    fn stored(app: &App, todo: Todo) -> Todo {
        iced::futures::executor::block_on(app.source.save_todo(todo)).expect("the demo closes and reopens issues")
    }

    #[test]
    fn ticking_an_issue_closes_it_and_undo_reopens_it() {
        let (mut app, issue) = on_torro_bugs(demo_accounts());
        assert_eq!(app.issue_check(&app.todos[issue]), Some(true));
        assert_eq!(app.list_data().issue_lists.get(torro_pim::demo::TORRO_BUGS), Some(&true));
        let ticked = app.toggled(issue).expect("an issue can be ticked");
        assert!(ticked.completed);
        assert!(app.update(Message::ToggleDone(issue)).units() > 0, "the core is asked");

        let closed = stored(&app, ticked);
        let _ = app.update(Message::IssueChanged(Ok(closed.clone())));
        assert!(app.todos[issue].completed, "done at once, before the reload");
        let since = app.notice.as_ref().map(|notice| notice.since).expect("Issue closed · Undo");
        for size in [WIDE, MEDIUM, NARROW] {
            let _ = app.update(Message::Resized(size));
            let _ = app.view();
        }

        // The card goes by itself after a while, and not before.
        let _ = app.update(Message::NoticeTick(since + NOTICE_FOR - Duration::from_secs(1)));
        assert!(app.notice.is_some());
        let undo = app.undo().expect("Undo reopens the closed issue");
        assert!(!undo.completed && undo.uid == closed.uid && undo.etag == closed.etag);
        assert!(app.notice.is_none(), "the card goes with Undo");
        let reopened = stored(&app, undo);
        let _ = app.update(Message::IssueChanged(Ok(reopened)));
        assert!(!app.todos[issue].completed);
        assert!(app.notice.is_none(), "reopening says nothing");

        let _ = app.update(Message::IssueChanged(Ok(closed)));
        let since = app.notice.as_ref().map(|notice| notice.since).expect("closed again");
        let _ = app.update(Message::NoticeTick(since + NOTICE_FOR));
        assert!(app.notice.is_none(), "gone after {NOTICE_FOR:?}");
        assert_eq!(app.update(Message::Undo).units(), 0, "nothing left to undo");
    }

    /// `on_torro_bugs` with the open bug #145 found by "Needs me" as well, that copy first in the
    /// loaded tasks; the index of the copy in "Torro bugs".
    fn with_a_copy_in_another_list(app: &mut App, issue: usize) -> usize {
        let copy = Todo { collection: torro_pim::demo::NEEDS_ME.into(), ..app.todos[issue].clone() };
        let mut todos = app.todos.clone();
        todos.insert(0, copy);
        let _ = app.update(Message::Loaded(Ok((app.collections.clone(), todos))));
        app.todos
            .iter()
            .position(|t| t.collection == torro_pim::demo::TORRO_BUGS && t.uid == app.todos[issue + 1].uid)
            .expect("the bug in its own list")
    }

    #[test]
    fn the_same_issue_in_two_filter_lists_keeps_cursor_and_detail_on_its_own_copy() {
        let (mut app, issue) = on_torro_bugs(demo_accounts());
        let issue = with_a_copy_in_another_list(&mut app, issue);
        let own = |app: &App| app.todos[issue].collection.clone();
        assert!(issue > 0, "the other list's copy comes first");

        let _ = app.select(issue);
        assert_eq!(app.cursor_index(), Some(issue), "the cursor row is the chosen copy, not the first with its uid");
        assert_eq!(app.list_data().selected, Some(issue));
        assert_eq!(app.detail_index(&app.todos[issue].uid), Some(issue));

        // A reload keeps both on that copy.
        let todos = app.todos.clone();
        let _ = app.update(Message::Loaded(Ok((app.collections.clone(), todos))));
        assert_eq!(app.selected, Some(issue));
        assert_eq!(app.detail.as_ref().map(|d| d.original.collection.clone()), Some(own(&app)));
        assert_eq!(app.cursor_index(), Some(issue));

        // The keyboard goes up to the bug above it and back, never through the other list's copy.
        let before = app.cursor.clone();
        let _ = app.step(false);
        assert_ne!(app.cursor, before);
        assert_eq!(app.detail.as_ref().map(|d| d.original.collection.clone()), Some(own(&app)));
        let _ = app.step(true);
        assert_eq!(app.cursor, before);
        assert_eq!(app.selected, Some(issue));
    }

    #[test]
    fn a_filter_list_shows_its_items_in_the_order_of_the_search() {
        let mut app = launched(&["--demo"]);
        let id = torro_pim::demo::NEEDS_ME;
        let _ = app.update(Message::SetFilter(Filter::List(id.into())));
        // One run of rows: the groups of repositories sit apart from the order inside them.
        let _ = app.update(Message::SetGroupBy(list::GroupBy::None));
        let mut expected: Vec<&Todo> = app.todos.iter().filter(|t| t.collection == id).collect();
        expected.sort_by_key(|t| t.sort_order);
        let expected: Vec<String> = expected.into_iter().map(|t| t.uid.clone()).collect();
        assert!(expected.len() > 1, "the sample has several matches");
        assert_eq!(rows(&app), expected, "not by due date, priority and title");

        // A newer answer from the core with another order is shown as it comes.
        let mut todos = app.todos.clone();
        for todo in todos.iter_mut().filter(|t| t.collection == id) {
            todo.sort_order = todo.sort_order.map(|n| 100 - n);
        }
        let _ = app.update(Message::Loaded(Ok((app.collections.clone(), todos))));
        let reversed: Vec<String> = expected.into_iter().rev().collect();
        assert_eq!(rows(&app), reversed);
    }

    #[test]
    fn the_detail_closes_an_issue_like_the_list() {
        let (mut app, issue) = on_torro_bugs(demo_accounts());
        let _ = app.select(issue);
        assert_eq!(app.detail.as_ref().and_then(|detail| detail.issue_check), Some(true));
        let tick = app.update(Message::Detail(detail::Message::ToggleDone));
        assert!(tick.units() > 0, "the tick goes to the core");
        let closed = stored(&app, Todo { completed: true, ..app.todos[issue].clone() });
        let _ = app.update(Message::IssueChanged(Ok(closed.clone())));
        assert_eq!(app.detail.as_ref().map(|detail| detail.original.clone()), Some(closed), "the state follows");
    }

    /// Index of the task of the demo with the link id `github:mahype/TorroWorkplace#<number>` in
    /// the list "Tasks" (a link, task G.6).
    fn link_in_tasks(app: &App, number: u64) -> usize {
        let id = Link::github("mahype/TorroWorkplace", number).id;
        let link = |t: &Todo| t.link.as_ref().is_some_and(|l| l.id == id) && app.filter_source(&t.collection).is_none();
        app.todos.iter().position(link).expect("a link of the sample")
    }

    #[test]
    fn a_pasted_link_is_added_as_a_link_in_a_task_list_and_pinned_in_a_filter_list() {
        let mut app = launched(&["--demo"]);
        let _ = app.update(Message::AccountLoaded(Ok(demo_accounts())));
        let address = "https://github.com/mahype/TorroWorkplace/issues/145";
        let _ = app.update(Message::QuickAddChanged(address.into()));
        assert!(app.update(Message::QuickAddSubmit).units() > 0, "the core is asked");
        assert!(app.quick_add.is_empty() && app.error.is_none());

        // Under "Today" the new link is due today, as any task added there.
        let target = app.target_list().expect("a writable list");
        let added = iced::futures::executor::block_on(app.source.add_link(target, address.into())).expect("added");
        assert_eq!((added.summary.as_str(), added.due), ("Week view: all-day events cover the day names", None));
        let today = Some(EventTime::Date(app.today));
        assert!(app.update(Message::LinkAdded(Ok(added.clone()), today, None)).units() > 0, "saved with its day");
        // Not the list shown: a card says where it went (task G.6b), with nothing to undo.
        let name = app.collections.iter().find(|c| c.id == added.collection).map(|c| c.name.clone());
        assert!(name.is_some());
        assert_eq!(app.notice.as_ref().and_then(|notice| notice.added_to.clone()), name, "Added to {name:?}");
        let _ = app.view();
        assert_eq!(app.update(Message::Undo).units(), 0, "nothing to undo");
        // In the list shown the new row says enough.
        app.notice = None;
        let _ = app.update(Message::SetFilter(Filter::List(added.collection.clone())));
        let _ = app.update(Message::LinkAdded(Ok(added.clone()), None, None));
        assert!(app.notice.is_none());
        let _ = app.update(Message::SetFilter(Filter::Today));
        let refused = Message::LinkAdded(Err("GitHub has no such issue".into()), None, None);
        let _ = app.update(refused);
        assert!(app.error.as_deref().is_some_and(|e| e.contains("GitHub has no such issue")));

        // A filter list takes links only, and pins them.
        let _ = app.update(Message::SetFilter(Filter::List(torro_pim::demo::NEEDS_ME.into())));
        let _ = app.update(Message::QuickAddChanged("Buy oat milk".into()));
        assert_eq!(app.update(Message::QuickAddSubmit).units(), 0, "nothing to pin");
        assert_eq!(app.quick_add, "Buy oat milk", "the text stays to be corrected");
        assert!(app.error.is_some());
        let _ = app.update(Message::QuickAddChanged("mahype/TorroWorkplace#145".into()));
        assert!(app.update(Message::QuickAddSubmit).units() > 0);
        for size in [WIDE, MEDIUM, NARROW] {
            let _ = app.update(Message::Resized(size));
            let _ = app.view();
        }
    }

    #[test]
    fn a_link_has_a_check_and_says_issue_closed_only_when_its_issue_closed() {
        let mut app = launched(&["--demo"]);
        let _ = app.update(Message::AccountLoaded(Ok(demo_accounts())));
        let issue = link_in_tasks(&app, 123);
        assert_eq!(app.issue_check(&app.todos[issue]), Some(true), "never locked");
        let ticked = app.toggled(issue).expect("a link can be ticked");
        assert!(app.update(Message::ToggleDone(issue)).units() > 0, "the core is asked");
        let _ = app.update(Message::IssueChanged(Ok(stored(&app, ticked))));
        assert!(app.notice.is_some(), "Issue closed · Undo");
        let undo = app.undo().expect("Undo");
        assert!(!undo.completed);

        let pull = link_in_tasks(&app, 131);
        assert_eq!(app.issue_check(&app.todos[pull]), Some(true), "a link to a pull request is ticked too");
        let ticked = app.toggled(pull).expect("a link can be ticked");
        let _ = app.update(Message::IssueChanged(Ok(stored(&app, ticked))));
        assert!(app.todos[pull].completed && app.notice.is_none(), "a pull request is not closed: no card");
    }

    #[test]
    fn without_write_access_the_check_is_locked_and_a_refusal_is_shown() {
        let mut reader = github_account();
        reader.scopes = Some(vec!["read:org".into()]);
        let mut accounts = two_accounts();
        accounts.push(reader);
        let (mut app, issue) = on_torro_bugs(accounts);
        assert_eq!(app.issue_check(&app.todos[issue]), Some(false));
        assert_eq!(app.list_data().issue_lists.get(torro_pim::demo::TORRO_BUGS), Some(&false));
        assert!(app.toggled(issue).is_none());
        assert_eq!(app.update(Message::ToggleDone(issue)).units(), 0, "nothing goes to GitHub");
        let _ = app.view();

        // A fine-grained token says nothing about its scopes: ticking is tried, GitHub decides.
        let (mut app, issue) = on_torro_bugs(demo_accounts());
        assert!(app.toggled(issue).is_some());
        let refused = "GitHub does not let this token change the issue.";
        let _ = app.update(Message::IssueChanged(Err(refused.into())));
        assert_eq!(app.error, Some(trf("Couldn't change the issue: {error}", &[("error", &refused)])));
        assert!(app.notice.is_none() && !app.todos[issue].completed);
    }

    #[test]
    fn a_filter_list_symbol_comes_from_its_searches() {
        let source = |queries: &[&str]| GitHubFilter {
            queries: queries.iter().map(|q| q.to_string()).collect(),
            pinned: Vec::new(),
            revision: 1,
            truncated: false,
            problem: None,
        };
        assert_eq!(filter_list_icon(&source(&["is:open Label:Bug repo:a/b"])), Icon::Bug);
        assert_eq!(filter_list_icon(&source(&["is:pr", "review-requested:@me"])), Icon::UserCheck);
        assert_eq!(filter_list_icon(&source(&["org:torro is:open"])), Icon::ListFilter);
    }

    #[test]
    fn a_filter_list_groups_by_repository_and_takes_no_new_tasks() {
        use list::GroupBy;
        let mut app = launched(&["--demo"]);
        assert_eq!(app.list_data().group_by, GroupBy::Due);
        let _ = app.update(Message::SetFilter(Filter::List(torro_pim::demo::NEEDS_ME.into())));
        let data = app.list_data();
        assert_eq!((data.group_by, data.read_only), (GroupBy::Repo, true), "by repository, read-only");
        let groups: Vec<list::Group> = list::grouped(&data).into_iter().map(|(group, _)| group).collect();
        assert_eq!(groups.len(), 2, "the two repositories of the sample");
        let _ = app.update(Message::SetGroupBy(GroupBy::None));
        assert_eq!((app.list_data().group_by, app.group_by), (GroupBy::None, GroupBy::Due), "its own choice");
        let _ = app.update(Message::SetFilter(Filter::All));
        assert_eq!(app.list_data().group_by, GroupBy::Due, "the other views keep theirs");
        let _ = app.update(Message::SetFilter(Filter::List(torro_pim::demo::NEEDS_ME.into())));
        assert_eq!(app.list_data().group_by, GroupBy::None, "and the filter list keeps its own");
        // A pull request is never ticked off (G.5): Space does nothing.
        let pull = list::order(&app.list_data()).into_iter().find(|&i| is_open_pull_request(&app.todos[i]));
        let pull = pull.expect("the sample's pull request");
        assert!(app.toggled(pull).is_none());
        assert_eq!(app.update(Message::ToggleDone(pull)).units(), 0);
        for size in [WIDE, MEDIUM, NARROW] {
            let _ = app.update(Message::Resized(size));
            let _ = app.update(Message::ToggleDisplay);
            let _ = app.view();
            let _ = app.update(Message::CloseMenu);
        }
    }

    #[test]
    fn a_pinned_item_is_unpinned_through_the_source() {
        let mut app = launched(&["--demo", "--open", "pinned"]);
        assert_eq!(app.filter, Filter::List(torro_pim::demo::NEEDS_ME.into()));
        let detail = app.detail.as_ref().expect("the pinned item is open");
        assert!(detail.pinned && detail.layer(&Anchor::new()).is_some(), "with its \"…\" menu");
        assert!(app.update(Message::Detail(detail::Message::Unpin)).units() > 0, "the request goes out");
        assert_eq!(app.update(Message::Unpinned(Ok(()))).units(), 1, "then the tasks are reloaded");
        let _ = app.update(Message::Unpinned(Err("not pinned".into())));
        assert_eq!(app.error, Some(trf("Unpin failed: {error}", &[("error", &"not pinned")])));
        // An item that is not pinned has no "Unpin".
        let index = app.todos.iter().position(|t| t.collection == torro_pim::demo::TORRO_BUGS).expect("a match");
        let _ = app.update(Message::Select(index));
        assert!(!app.detail.as_ref().expect("open").pinned);
    }

    #[test]
    fn the_filter_list_state_opens_the_list_with_a_hint() {
        let app = launched(&["--demo", "--open", "filter"]);
        assert_eq!(app.filter, Filter::List(torro_pim::demo::TORRO_BUGS.into()), "the one whose refresh failed");
        let source = app.shown_filter_list().expect("a filter list");
        assert_eq!(app.filter_hints(source).len(), 1);
        let mut needs_me = launched(&["--demo"]);
        let _ = needs_me.update(Message::SetFilter(Filter::List(torro_pim::demo::NEEDS_ME.into())));
        let source = needs_me.shown_filter_list().expect("a filter list");
        assert_eq!(needs_me.filter_hints(source).len(), 1, "more than 1,000 matches");
        let _ = needs_me.list();
    }

    #[test]
    fn a_github_account_alone_is_enough_for_the_tasks_app() {
        let mut app = demo_app();
        let _ = app.update(Message::AccountLoaded(Ok(vec![github_account()])));
        assert!(app.connected(), "its filter lists are task lists");
    }

    #[test]
    fn an_account_title_folds_and_unfolds_its_lists() {
        let mut app = launched(&["--demo"]);
        let work = torro_pim::demo::WORK_ACCOUNT.to_string();
        let _ = app.update(Message::ToggleAccount(work.clone()));
        assert!(app.folded.contains(&work));
        // Folding hides rows in the sidebar only; the smart lists still count every task.
        assert_eq!(app.filter, Filter::Today);
        let _ = app.update(Message::ToggleAccount(work));
        assert!(app.folded.is_empty());
    }

    #[test]
    fn the_grouped_sidebar_and_menu_build_in_every_layout() {
        for accounts in [vec![account("work")], two_accounts()] {
            let mut app = launched(&["--demo"]);
            let _ = app.update(Message::AccountLoaded(Ok(accounts)));
            let _ = app.update(Message::ToggleAccount(torro_pim::demo::HOME_ACCOUNT.into()));
            for sidebar in [SidebarMode::Expanded, SidebarMode::Rail] {
                let _ = app.update(Message::UiState(UiState { sidebar }));
                for size in [WIDE, MEDIUM, NARROW] {
                    let _ = app.update(Message::Resized(size));
                    app.drawer = true;
                    let _ = app.view();
                    let _ = app.nav_menu();
                }
            }
        }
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

    #[test]
    fn menus_toggle_and_a_filter_closes_them() {
        let mut app = demo_app();
        let _ = app.update(Message::ToggleNav);
        assert_eq!(app.menu, Some(Menu::Nav));
        let _ = app.update(Message::ToggleNav);
        assert_eq!(app.menu, None, "a second click closes the menu");
        let _ = app.update(Message::ToggleNav);
        assert_eq!(app.menu, Some(Menu::Nav));
        // The top row's panel button opens the drawer where the sidebar is not beside the content.
        let _ = app.update(Message::Resized(MEDIUM));
        let _ = app.update(Message::ToggleSidebar);
        assert!(app.drawer && app.menu.is_none(), "the drawer replaces an open menu");
        let _ = app.update(Message::SetFilter(Filter::Planned));
        assert!(!app.drawer && app.menu.is_none());
        assert_eq!(app.filter, Filter::Planned);
    }

    #[test]
    fn escape_closes_menu_and_drawer() {
        let mut app = demo_app();
        let _ = app.update(Message::ToggleNav);
        let _ = app.update(Message::CloseMenu);
        assert_eq!(app.menu, None);
        app.drawer = true;
        let _ = app.update(Message::CloseMenu);
        assert!(!app.drawer);
    }

    #[test]
    fn opening_an_app_in_demo_needs_no_core() {
        let source = Source::from_args(["--demo".to_string()]);
        let opened = iced::futures::executor::block_on(open_app(source, AppId::CALENDAR.binary));
        assert_eq!(opened, Ok(()));
    }

    #[test]
    fn filters_have_icons_and_lists_rings() {
        assert_eq!(filter_icon(&Filter::Today), Some(Icon::Sun));
        assert_eq!(filter_icon(&Filter::List("work".into())), None);
    }

    fn task(uid: &str) -> Todo {
        Todo {
            uid: uid.into(),
            collection: "work".into(),
            href: None,
            etag: None,
            summary: uid.into(),
            due: None,
            priority: None,
            completed: false,
            parent: None,
            description: None,
            url: None,
            categories: Vec::new(),
            sort_order: None,
            link: None,
            focus: Default::default(),
        }
    }

    fn day(d: u32) -> Option<EventTime> {
        Some(EventTime::Date(NaiveDate::from_ymd_opt(2026, 10, d).expect("valid date")))
    }

    /// An app on the "All" list with, in the order the list shows them: overdue (with its subtask
    /// child), today, later, undated. Today is 11 October 2026.
    fn app_with_rows() -> App {
        let mut app = demo_app();
        app.today = NaiveDate::from_ymd_opt(2026, 10, 11).expect("valid date");
        app.filter = Filter::All;
        app.loaded = true;
        app.todos = vec![
            Todo { due: day(12), ..task("later") },
            Todo { parent: Some("overdue".into()), ..task("child") },
            task("undated"),
            Todo { due: day(11), ..task("today") },
            Todo { due: day(9), ..task("overdue") },
        ];
        app
    }

    fn press(app: &mut App, key: Shortcut) -> Task<Message> {
        app.update(Message::ShortcutChecked(key, false))
    }

    fn cursor(app: &App) -> Option<&str> {
        app.cursor.as_ref().map(|key| key.uid.as_str())
    }

    #[test]
    fn arrows_walk_the_rows_in_the_order_shown_and_stop_at_the_ends() {
        let mut app = app_with_rows();
        let mut seen = Vec::new();
        for _ in 0..5 {
            let _ = press(&mut app, Shortcut::Down);
            seen.push(cursor(&app).map(str::to_string));
        }
        let expected = ["overdue", "child", "today", "later", "undated"].map(|uid| Some(uid.to_string()));
        assert_eq!(seen, expected, "groups and subtasks in display order");
        let _ = press(&mut app, Shortcut::Down);
        assert_eq!(cursor(&app), Some("undated"), "down stops at the last row");
        for uid in ["later", "today", "child", "overdue", "overdue"] {
            let _ = press(&mut app, Shortcut::Up);
            assert_eq!(cursor(&app), Some(uid));
        }
    }

    #[test]
    fn without_a_cursor_down_takes_the_first_row_and_up_the_last() {
        let mut app = app_with_rows();
        let _ = press(&mut app, Shortcut::Up);
        assert_eq!(cursor(&app), Some("undated"));
        app.cursor = None;
        let _ = press(&mut app, Shortcut::Down);
        assert_eq!(cursor(&app), Some("overdue"));
        let mut empty = demo_app();
        let _ = press(&mut empty, Shortcut::Down);
        assert_eq!(cursor(&empty), None, "an empty list has no cursor");
    }

    #[test]
    fn the_cursor_row_is_the_highlighted_row() {
        let mut app = app_with_rows();
        assert_eq!(app.list_data().selected, None);
        let _ = press(&mut app, Shortcut::Down);
        assert_eq!(app.list_data().selected.map(|i| app.todos[i].uid.as_str()), Some("overdue"));
        let _ = app.update(Message::Select(0));
        assert_eq!(cursor(&app), Some("later"), "clicking a row moves the cursor there");
    }

    #[test]
    fn enter_opens_the_task_under_the_cursor() {
        let mut app = app_with_rows();
        let _ = press(&mut app, Shortcut::Open);
        assert!(app.detail.is_none(), "nothing to open without a cursor");
        let _ = press(&mut app, Shortcut::Down);
        let _ = press(&mut app, Shortcut::Down);
        let _ = press(&mut app, Shortcut::Open);
        assert_eq!(app.detail.as_ref().map(|d| d.original.uid.as_str()), Some("child"));
        let _ = app.update(Message::Escape);
        assert!(app.detail.is_none());
        assert_eq!(cursor(&app), Some("child"), "the cursor stays when the detail closes");
    }

    #[test]
    fn space_ticks_the_task_under_the_cursor() {
        let mut app = app_with_rows();
        assert_eq!(press(&mut app, Shortcut::Toggle).units(), 0, "nothing to tick without a cursor");
        let _ = press(&mut app, Shortcut::Down);
        assert!(press(&mut app, Shortcut::Toggle).units() > 0, "the save of the ticked task is started");
    }

    #[test]
    fn n_focuses_quick_add_and_closes_menus() {
        let mut app = app_with_rows();
        let _ = app.update(Message::ToggleDisplay);
        assert!(app.menu.is_some());
        app.menu = None;
        assert!(press(&mut app, Shortcut::New).units() > 0);
    }

    #[test]
    fn keys_do_nothing_while_typing_or_behind_a_menu() {
        let mut app = app_with_rows();
        let _ = app.update(Message::ShortcutChecked(Shortcut::Down, true));
        assert_eq!(cursor(&app), None, "a text field has the focus");
        assert_eq!(app.update(Message::ShortcutChecked(Shortcut::New, true)).units(), 0);
        let _ = app.update(Message::ToggleNav);
        let _ = press(&mut app, Shortcut::Down);
        assert_eq!(cursor(&app), None, "a menu is in front of the list");
        let _ = app.update(Message::CloseMenu);
        app.drawer = true;
        let _ = press(&mut app, Shortcut::Down);
        assert_eq!(cursor(&app), None, "so is the drawer");
    }

    #[test]
    fn only_plain_unused_keys_become_shortcuts() {
        use iced::event::Status;
        use iced::keyboard::{Event, Key, Location, Modifiers, key::Named, key::Physical};
        let press = |key: Key, modifiers: Modifiers| {
            iced::Event::Keyboard(Event::KeyPressed {
                modified_key: key.clone(),
                key,
                physical_key: Physical::Unidentified(iced::keyboard::key::NativeCode::Unidentified),
                location: Location::Standard,
                modifiers,
                text: None,
                repeat: false,
            })
        };
        let id = iced::window::Id::unique();
        let keys = [
            (Key::Named(Named::ArrowDown), Shortcut::Down),
            (Key::Named(Named::ArrowUp), Shortcut::Up),
            (Key::Named(Named::Enter), Shortcut::Open),
            (Key::Named(Named::Space), Shortcut::Toggle),
            (Key::Character("n".into()), Shortcut::New),
            (Key::Character("j".into()), Shortcut::Down),
            (Key::Character("k".into()), Shortcut::Up),
            (Key::Character("r".into()), Shortcut::Sync),
        ];
        for (key, expected) in keys {
            let got = shortcut(press(key.clone(), Modifiers::empty()), Status::Ignored, id);
            assert!(matches!(got, Some(Message::Shortcut(s)) if s == expected), "{key:?}");
            assert!(shortcut(press(key.clone(), Modifiers::empty()), Status::Captured, id).is_none(), "{key:?} taken");
            assert!(shortcut(press(key, Modifiers::CTRL), Status::Ignored, id).is_none(), "ctrl");
        }
        assert!(shortcut(press(Key::Character("x".into()), Modifiers::empty()), Status::Ignored, id).is_none());
    }

    #[test]
    fn after_a_reload_the_cursor_moves_to_the_row_that_took_the_place() {
        let mut app = app_with_rows();
        for _ in 0..3 {
            let _ = press(&mut app, Shortcut::Down);
        }
        assert_eq!(cursor(&app), Some("today"));
        // "today" is ticked off elsewhere: the next row ("later") is now third.
        let todos: Vec<Todo> = app.todos.iter().filter(|t| t.uid != "today").cloned().collect();
        let _ = app.update(Message::Loaded(Ok((Vec::new(), todos.clone()))));
        assert_eq!(cursor(&app), Some("later"));
        // Same task still there: the cursor stays.
        let _ = app.update(Message::Loaded(Ok((Vec::new(), todos))));
        assert_eq!(cursor(&app), Some("later"));
        let _ = app.update(Message::Loaded(Ok((Vec::new(), Vec::new()))));
        assert_eq!(cursor(&app), None);
        // A new filter starts without a cursor.
        let mut app = app_with_rows();
        let _ = press(&mut app, Shortcut::Down);
        let _ = app.update(Message::SetFilter(Filter::Planned));
        assert_eq!(cursor(&app), None);
    }

    #[test]
    fn the_list_scrolls_the_least_that_shows_the_cursor_row() {
        let mut app = app_with_rows();
        // Heads are 40 high and flush with the rows, rows 48 (the standard since issue #291): overdue
        // 40–88, child 88–136, then the "Today" head 136–176 and its row.
        let _ = app.update(Message::Scrolled(0.0, 100.0));
        let _ = press(&mut app, Shortcut::Down);
        let _ = press(&mut app, Shortcut::Down);
        assert_eq!(app.scroll, Some((36.0, 100.0)), "child ends at 136, so 36 scrolls it in");
        let _ = press(&mut app, Shortcut::Down);
        assert_eq!(app.scroll, Some((124.0, 100.0)), "today ends at 224");
        let _ = press(&mut app, Shortcut::Up);
        assert_eq!(app.scroll, Some((88.0, 100.0)), "child starts at 88, above the view");
        let _ = press(&mut app, Shortcut::Up);
        assert_eq!(app.scroll, Some((0.0, 100.0)), "the first row brings its group head along");
        let _ = app.update(Message::Scrolled(0.0, 400.0));
        let _ = press(&mut app, Shortcut::Down);
        assert_eq!(app.scroll, Some((0.0, 400.0)), "a row that is in view needs no scrolling");
    }

    #[test]
    fn escape_closes_the_menu_before_the_detail() {
        let mut app = demo_app();
        app.todos = vec![task("a"), task("b")];
        let _ = app.update(Message::Select(1));
        assert_eq!(app.detail.as_ref().map(|d| d.original.uid.as_str()), Some("b"));
        let _ = app.update(Message::ToggleNav);
        let _ = app.update(Message::Escape);
        assert!(app.menu.is_none() && app.detail.is_some(), "the menu goes first");
        let _ = app.update(Message::Escape);
        assert!(app.detail.is_none() && app.selected.is_none());
    }

    #[test]
    fn a_reload_keeps_the_detail_on_its_task() {
        let mut app = demo_app();
        app.todos = vec![task("a"), task("b")];
        let _ = app.update(Message::Select(1));
        let _ = app.update(Message::Loaded(Ok((Vec::new(), vec![task("b")]))));
        assert_eq!(app.selected, Some(0));
        let _ = app.update(Message::Loaded(Ok((Vec::new(), vec![task("a")]))));
        assert!(app.detail.is_none(), "a task deleted elsewhere closes the detail");
    }

    #[test]
    fn without_a_preference_the_system_appearance_is_dark() {
        assert_eq!(demo_app().theme(), theme::theme());
    }

    #[test]
    fn the_display_menu_holds_show_completed_and_closes_with_escape() {
        let mut app = demo_app();
        let _ = app.update(Message::ToggleDisplay);
        assert_eq!(app.menu, Some(Menu::Display));
        let _ = app.update(Message::ShowCompleted(true));
        assert!(app.show_completed && app.menu == Some(Menu::Display), "ticking keeps the menu open");
        let _ = app.update(Message::Escape);
        assert_eq!(app.menu, None);
        let _ = app.update(Message::ToggleDisplay);
        let _ = app.update(Message::ToggleNav);
        assert_eq!(app.menu, Some(Menu::Nav), "one menu at a time");
    }

    #[test]
    fn the_list_shows_loading_until_the_first_load() {
        let mut app = demo_app();
        assert!(!app.loaded);
        let _ = app.update(Message::Loaded(Err("offline".into())));
        assert!(!app.loaded, "a failed first load keeps the error state");
        assert_eq!(app.error, Some(load_failed("offline")));
        let _ = app.update(Message::Loaded(Ok((Vec::new(), Vec::new()))));
        assert!(app.loaded && app.error.is_none());
        let _ = app.update(Message::Loaded(Err("offline".into())));
        assert!(app.loaded, "a later error does not throw the list away");
    }

    const MINI: Size = Size::new(240.0, 160.0);
    const STRIP: Size = Size::new(1200.0, 200.0);
    const NARROW: Size = Size::new(420.0, 780.0);
    const MEDIUM: Size = Size::new(900.0, 700.0);
    const WIDE: Size = Size::new(1600.0, 1000.0);

    /// A connected account with this id, named like it.
    fn account(id: &str) -> PimAccount {
        let state = AccountState::Connected {
            server: "demo".into(),
            login_name: "demo".into(),
            last_sync: None,
            problem: None,
        };
        PimAccount { id: id.into(), label: id.into(), kind: "nextcloud".into(), state, scopes: None }
    }

    /// The accounts of `--demo`: the sample spreads over two.
    fn two_accounts() -> Vec<PimAccount> {
        vec![account(torro_pim::demo::WORK_ACCOUNT), account(torro_pim::demo::HOME_ACCOUNT)]
    }

    fn connected(app: &mut App) {
        app.account = Some(AccountState::Connected {
            server: "https://cloud.example".into(),
            login_name: "sven".into(),
            last_sync: None,
            problem: None,
        });
    }

    #[test]
    fn the_class_follows_the_window_size() {
        let mut app = demo_app();
        assert_eq!(app.class(), SizeClass::Wide, "the default window is 1100 wide");
        for (size, class, glance) in [
            (MINI, SizeClass::Mini, true),
            (Size::new(320.0, 480.0), SizeClass::Mini, true),
            (STRIP, SizeClass::Strip, true),
            (NARROW, SizeClass::Narrow, false),
            (Size::new(800.0, 600.0), SizeClass::Medium, false),
            (WIDE, SizeClass::Wide, false),
        ] {
            let _ = app.update(Message::Resized(size));
            assert_eq!((app.class(), app.is_glance()), (class, glance), "{size:?}");
        }
    }

    #[test]
    fn filter_detail_cursor_and_quick_add_survive_a_trip_through_mini_and_strip() {
        let mut app = app_with_rows();
        let _ = app.update(Message::SetFilter(Filter::Planned));
        let _ = app.update(Message::QuickAddChanged("Buy oat milk".into()));
        let _ = press(&mut app, Shortcut::Down);
        let _ = press(&mut app, Shortcut::Open);
        let open = app.detail.as_ref().map(|d| d.original.uid.clone());
        assert!(open.is_some());
        for size in [MINI, STRIP, NARROW, WIDE] {
            let _ = app.update(Message::Resized(size));
            assert_eq!(app.filter, Filter::Planned, "{size:?}");
            assert_eq!(app.quick_add, "Buy oat milk");
            assert_eq!(app.detail.as_ref().map(|d| d.original.uid.clone()), open);
            assert_eq!(app.cursor.as_ref().map(|key| key.uid.clone()), open);
            // Every size builds its view from this state.
            let _ = app.view();
        }
    }

    #[test]
    fn the_columns_follow_the_window_and_the_open_task() {
        let mut app = app_with_rows();
        connected(&mut app);
        let _ = app.update(Message::Resized(WIDE));
        let alone = content_width(SizeClass::Wide, SidebarMode::Expanded, WIDE.width) - 2.0 * LINE;
        assert_eq!((app.columns(), app.list_width()), (Columns::List, alone), "nothing open: the whole panel");
        let _ = press(&mut app, Shortcut::Down);
        let _ = press(&mut app, Shortcut::Open);
        let _ = app.update(Message::Detail(detail::Message::Open(detail::Editor::Due)));
        for (size, sidebar, expected, list) in [
            (WIDE, SidebarMode::Expanded, Columns::ListDetailProps, size::list()),
            (Size::new(1280.0, 840.0), SidebarMode::Expanded, Columns::ListDetail, size::list_medium()),
            (Size::new(1400.0, 840.0), SidebarMode::Rail, Columns::ListDetailProps, size::list()),
            (MEDIUM, SidebarMode::Rail, Columns::ListDetail, size::list_medium()),
            (NARROW, SidebarMode::Expanded, Columns::Detail, NARROW.width),
        ] {
            let _ = app.update(Message::UiState(UiState { sidebar }));
            let _ = app.update(Message::Resized(size));
            assert_eq!((app.columns(), app.list_width()), (expected, list), "{size:?} {sidebar:?}");
            // Header, list, detail, properties and the open card are built from the one state.
            let _ = app.view();
        }
        assert!(app.detail.is_some(), "a resize does not close the detail");
    }

    /// Issue #604: the stored widths come back, every divider is dragged inside its limits, a double
    /// click goes back to the default, and the window builds while a drag runs.
    #[test]
    fn sidebar_list_and_properties_are_dragged_and_come_back() {
        let mut app = app_with_rows();
        connected(&mut app);
        let _ = app.update(Message::Resized(WIDE));
        let _ = press(&mut app, Shortcut::Down);
        let _ = press(&mut app, Shortcut::Open);
        let stored = [(SIDE_KEY, 260.0), (LIST_KEY, 600.0), (PROPS_KEY, 400.0), (LIST_MEDIUM_KEY, 420.0)];
        let _ =
            app.update(Message::StoredWidths(stored.iter().map(|(key, width)| (key.to_string(), *width)).collect()));
        assert_eq!(app.columns(), Columns::ListDetailProps, "1600 less a sidebar of 260 still holds three columns");
        assert_eq!((app.sidebar_room(), app.list_width(), app.props_room()), (260.0, 600.0, 400.0));
        // A stored width does not overwrite one dragged before the file answered.
        let _ = app.update(Message::StoredWidths(HashMap::from([(PROPS_KEY.to_string(), 250.0)])));
        assert_eq!(app.props_room(), 400.0);

        let _ = app.update(Message::PropsWidth(SplitEvent::Grab));
        let _ = app.update(Message::PropsWidth(SplitEvent::Drag(5000.0)));
        let _ = app.view();
        let _ = app.update(Message::PropsWidth(SplitEvent::Release));
        assert_eq!(app.props_room(), 2.0 * size::props(), "at most twice the default");
        let rest = app.panes() - app.props_room() - split::divider_width();
        assert!(app.list_width() + split::divider_width() + split::min_pane() <= rest, "the detail keeps its least");

        let _ = app.update(Message::ListWidth(SplitEvent::Grab));
        let _ = app.update(Message::ListWidth(SplitEvent::Drag(10.0)));
        let _ = app.update(Message::ListWidth(SplitEvent::Release));
        assert_eq!(app.list_width(), 0.75 * size::list(), "at least three quarters");
        let _ = app.update(Message::ListWidth(SplitEvent::Reset));
        let _ = app.update(Message::PropsWidth(SplitEvent::Reset));
        assert_eq!((app.list_width(), app.props_room()), (size::list(), size::props()));

        // The sidebar drags only beside the content, and a wider one takes the properties away.
        let _ = app.update(Message::SidebarWidth(SplitEvent::Grab));
        let _ = app.update(Message::SidebarWidth(SplitEvent::Drag(400.0)));
        let _ = app.update(Message::SidebarWidth(SplitEvent::Release));
        assert_eq!((app.sidebar_room(), app.columns()), (400.0, Columns::ListDetail));
        assert_eq!(app.list_width(), 420.0, "the two-column list has a width of its own");
        let _ = app.view();

        // Medium: the rail is fixed, list and detail still drag.
        let _ = app.update(Message::Resized(MEDIUM));
        assert_eq!(
            (app.content_room(), app.columns()),
            (content_width(SizeClass::Medium, app.sidebar, 900.0), Columns::ListDetail)
        );
        let _ = app.update(Message::ListMediumWidth(SplitEvent::Grab));
        let _ = app.update(Message::ListMediumWidth(SplitEvent::Drag(330.0)));
        let _ = app.update(Message::ListMediumWidth(SplitEvent::Release));
        assert_eq!(app.list_width(), 330.0);
        let _ = app.view();
    }

    #[test]
    fn three_columns_need_a_content_of_1320() {
        assert_eq!(content_width(SizeClass::Wide, SidebarMode::Expanded, 1600.0), 1360.0);
        assert_eq!(content_width(SizeClass::Wide, SidebarMode::Rail, 1600.0), 1540.0);
        assert_eq!(content_width(SizeClass::Medium, SidebarMode::Expanded, 1000.0), 940.0, "medium has the rail");
        assert_eq!(content_width(SizeClass::Narrow, SidebarMode::Expanded, 480.0), 480.0);
        assert_eq!(columns(SizeClass::Wide, 1320.0, true), Columns::ListDetailProps);
        assert_eq!(columns(SizeClass::Wide, 1319.0, true), Columns::ListDetail);
        assert_eq!(columns(SizeClass::Medium, 1320.0, true), Columns::ListDetail, "medium never has three");
        // Medium windows of 600-727: the detail beside the list would be a sliver, so it replaces it
        // (364 + 300 + 3 in the standard since issue #291).
        assert_eq!(list_detail_from(), 667.0);
        assert_eq!(columns(SizeClass::Medium, list_detail_from(), true), Columns::ListDetail);
        assert_eq!(columns(SizeClass::Medium, list_detail_from() - 1.0, true), Columns::Detail);
        let medium_700 = content_width(SizeClass::Medium, SidebarMode::Rail, 700.0);
        assert_eq!(columns(SizeClass::Medium, medium_700, true), Columns::Detail, "700 wide");
        let medium_800 = content_width(SizeClass::Medium, SidebarMode::Rail, 800.0);
        assert_eq!(columns(SizeClass::Medium, medium_800, true), Columns::ListDetail, "800 wide");
        assert_eq!(columns(SizeClass::Narrow, 480.0, true), Columns::Detail);
        for class in [SizeClass::Wide, SizeClass::Medium, SizeClass::Narrow] {
            assert_eq!(columns(class, 1400.0, false), Columns::List, "{class:?}");
        }
        assert_eq!(list_width(SizeClass::Medium, Columns::List, 540.0), 538.0, "inside the border of a small panel");
        assert_eq!(list_width(SizeClass::Narrow, Columns::List, 480.0), 480.0, "narrow: the whole width");
        assert_eq!(list_width(SizeClass::Medium, Columns::List, 940.0), 938.0, "medium: the whole panel");
    }

    /// Issue #436: alone, the list takes all the width the window has – in every size class, with
    /// the sidebar expanded or as a rail, up to a half of a 32:9 monitor –, not a reading width
    /// with empty panel beside it. Header and body are built for each size.
    #[test]
    fn the_list_alone_fills_the_window_at_every_width() {
        let mut app = app_with_rows();
        connected(&mut app);
        for sidebar in [SidebarMode::Expanded, SidebarMode::Rail] {
            let _ = app.update(Message::UiState(UiState { sidebar }));
            for width in [480.0, 640.0, 800.0, 1023.0, 1280.0, 1600.0, 2400.0, 3840.0] {
                let _ = app.update(Message::Resized(Size::new(width, 900.0)));
                let class = app.class();
                let content = content_width(class, app.sidebar, width);
                let full =
                    if matches!(class, SizeClass::Wide | SizeClass::Medium) { content - 2.0 * LINE } else { content };
                assert_eq!(app.columns(), Columns::List, "{width} {sidebar:?}");
                assert_eq!(app.list_width(), full, "{width} {sidebar:?}: the list fills the panel");
                assert!(
                    app.list_width() > size::content_max() || width < 1024.0,
                    "{width}: wider than a reading width"
                );
                let _ = app.view();
            }
        }
    }

    #[test]
    fn quick_add_puts_the_task_where_the_plus_was() {
        use list::{Group, Prio};
        let today = NaiveDate::from_ymd_opt(2026, 10, 11).expect("valid date");
        let date = |d: u32| Some(EventTime::Date(NaiveDate::from_ymd_opt(2026, 10, d).expect("valid date")));
        let fields = |group: Option<Group>, filter: Filter| quick_add_fields(group.as_ref(), &filter, today);
        assert_eq!(fields(None, Filter::Today), (date(11), None, None), "under Today: due today, as before");
        assert_eq!(fields(None, Filter::All), (None, None, None));
        assert_eq!(fields(Some(Group::Overdue), Filter::All), (date(10), None, None));
        assert_eq!(fields(Some(Group::Today), Filter::All), (date(11), None, None));
        assert_eq!(fields(Some(Group::Tomorrow), Filter::Today), (date(12), None, None));
        assert_eq!(fields(Some(Group::Later), Filter::Today), (date(13), None, None));
        assert_eq!(fields(Some(Group::NoDate), Filter::Today), (None, None, None));
        assert_eq!(fields(Some(Group::List("home".into())), Filter::All), (None, None, Some("home".into())));
        assert_eq!(fields(Some(Group::Priority(Prio::Urgent)), Filter::Today), (date(11), Some(1), None));
        assert_eq!(fields(Some(Group::Priority(Prio::Low)), Filter::All), (None, Some(9), None));
    }

    #[test]
    fn group_heads_fold_add_and_regroup() {
        use list::{Group, GroupBy};
        let mut app = app_with_rows();
        let rows = list::order(&app.list_data()).len();
        let _ = app.update(Message::ToggleGroup(Group::Overdue));
        assert_eq!(list::order(&app.list_data()).len(), rows - 2, "overdue and its subtask fold away");
        let _ = app.update(Message::ToggleGroup(Group::Overdue));
        assert_eq!(list::order(&app.list_data()).len(), rows);
        assert!(app.update(Message::AddInGroup(Group::Later)).units() > 0, "the quick add row gets the focus");
        assert_eq!(app.quick_group, Some(Group::Later));
        let _ = app.update(Message::ToggleGroup(Group::Today));
        let _ = app.update(Message::ToggleDisplay);
        let _ = app.update(Message::SetGroupBy(GroupBy::Priority));
        assert_eq!(app.group_by, GroupBy::Priority);
        assert!(app.collapsed.is_empty() && app.quick_group.is_none() && app.menu.is_none(), "a fresh start");
        let _ = app.update(Message::AddInGroup(Group::Today));
        let _ = app.update(Message::SetFilter(Filter::Planned));
        assert_eq!(app.quick_group, None, "another filter forgets the group");
    }

    #[test]
    fn with_a_task_open_the_arrows_open_the_next_one() {
        let mut app = app_with_rows();
        let _ = press(&mut app, Shortcut::Down);
        let _ = press(&mut app, Shortcut::Open);
        let _ = press(&mut app, Shortcut::Down);
        assert_eq!(app.detail.as_ref().map(|d| d.original.uid.as_str()), Some("child"), "↓ opens the next row");
        let _ = app.update(Message::Detail(detail::Message::Next));
        assert_eq!(app.detail.as_ref().map(|d| d.original.uid.as_str()), Some("today"), "so does ↓ in its head");
        let _ = app.update(Message::Detail(detail::Message::Previous));
        assert_eq!(app.detail.as_ref().map(|d| d.original.uid.as_str()), Some("child"));
        assert_eq!(cursor(&app), Some("child"), "the highlighted row follows");
        let _ = app.update(Message::Escape);
        let _ = press(&mut app, Shortcut::Down);
        assert!(app.detail.is_none(), "without an open task the arrows only move the cursor");
    }

    #[test]
    fn sync_times_read_like_a_clock() {
        let now = Utc::now();
        assert_eq!(ago(now, now), tr("just now"));
        assert_eq!(ago(now - chrono::Duration::minutes(2), now), trf("{n} min ago", &[("n", &2)]));
        assert_eq!(ago(now - chrono::Duration::hours(3), now), trf("{n} h ago", &[("n", &3)]));
        assert_eq!(ago(now - chrono::Duration::days(2), now), trf("{n} d ago", &[("n", &2)]));
    }

    #[test]
    fn the_demo_builds_in_every_layout_grouping_and_theme() {
        use list::GroupBy;
        let mut app = launched(&["--demo", "--open", "detail"]);
        let _ = app.update(Message::ShowCompleted(true));
        for appearance in [Appearance::Light, Appearance::Dark] {
            let _ = app.update(Message::Appearance(Ok(appearance)));
            for group_by in [GroupBy::Due, GroupBy::List, GroupBy::Priority, GroupBy::None] {
                let _ = app.update(Message::SetGroupBy(group_by));
                for size in [WIDE, Size::new(1280.0, 840.0), MEDIUM, NARROW, MINI, Size::new(320.0, 480.0), STRIP] {
                    let _ = app.update(Message::Resized(size));
                    let _ = app.update(Message::ToggleDisplay);
                    let _ = app.view();
                    let _ = app.update(Message::CloseMenu);
                }
            }
        }
    }

    #[test]
    fn a_glance_has_no_keys_and_no_escape() {
        let mut app = app_with_rows();
        connected(&mut app);
        let _ = app.update(Message::Resized(WIDE));
        let _ = press(&mut app, Shortcut::Down);
        let _ = press(&mut app, Shortcut::Open);
        let wide = app.subscription().units();
        for size in [MINI, STRIP] {
            let _ = app.update(Message::Resized(size));
            assert_eq!(app.subscription().units(), wide - 2, "no shortcuts and no Escape at {size:?}");
        }
        let _ = app.update(Message::Resized(NARROW));
        assert_eq!(app.subscription().units(), wide);
    }

    #[test]
    fn ticking_a_task_off_in_mini_saves_it_done() {
        let mut app = app_with_rows();
        let _ = app.update(Message::Resized(MINI));
        let picks = glance::queue(&app.todos, app.today);
        let first = picks.first().expect("an open task with a due date");
        assert_eq!(app.todos[first.index].uid, "overdue", "the check on the first row ticks the overdue task");
        let todo = app.toggled(first.index).expect("the task");
        assert!(todo.completed && todo.uid == "overdue");
        assert!(!app.todos[first.index].completed, "the shown task changes only when the save comes back");
        assert!(app.update(Message::ToggleDone(first.index)).units() > 0, "the save is started");
        assert_eq!(app.update(Message::ToggleDone(99)).units(), 0, "a task that is gone does nothing");
        // And back: ticking a done task opens it again.
        app.todos[first.index].completed = true;
        assert!(app.toggled(first.index).is_some_and(|todo| !todo.completed));
    }

    #[test]
    fn a_glance_reloads_on_the_tick_even_with_an_open_detail() {
        let mut app = app_with_rows();
        connected(&mut app);
        let _ = press(&mut app, Shortcut::Down);
        let _ = press(&mut app, Shortcut::Open);
        assert!(app.detail.is_some());
        let _ = app.update(Message::Resized(WIDE));
        let wide = app.update(Message::Tick).units();
        let _ = app.update(Message::Resized(MINI));
        let mini = app.update(Message::Tick).units();
        assert!(mini > wide, "the glance has no detail to protect, so it loads as well");
    }

    fn args(words: &[&str]) -> Vec<String> {
        words.iter().map(|word| word.to_string()).collect()
    }

    /// A demo app started with these words, its account and its first tasks loaded.
    fn launched(words: &[&str]) -> App {
        let launch = Launch::parse(&args(words)).expect("valid parameters");
        let (mut app, _) = App::new(launch.source(&args(words)), launch);
        let (collections, _, todos) = torro_pim::demo::sample(app.today);
        connected(&mut app);
        let _ = app.update(Message::Loaded(Ok((collections, todos))));
        app
    }

    // Focus and the order of a day (issue #596).

    /// The demo with the tasks as its source stores them (with `href` and `etag`).
    fn focus_app() -> App {
        let mut app = launched(&["--demo"]);
        app.todos = iced::futures::executor::block_on(app.source.todos()).expect("demo tasks");
        app
    }

    fn index_of_uid(app: &App, uid: &str) -> usize {
        app.todos.iter().position(|t| t.uid == uid).expect("a demo task")
    }

    #[test]
    fn a_focus_beyond_the_slots_asks_which_task_gives_its_slot_up() {
        let mut app = focus_app();
        // The overdue tax documents hold the one slot.
        app.focus_slots = 1;
        let invoices = index_of_uid(&app, "invoices@torro-demo");
        assert_eq!(app.update(Message::CycleFocus(invoices)).units(), 0, "nothing is sent yet");
        assert!(app.focus_full.is_some() && app.focus_full_view().is_some(), "Focus is full");
        let _ = app.view();
        let _ = app.update(Message::Escape);
        assert!(app.focus_full.is_none(), "Escape closes it");

        let _ = app.update(Message::CycleFocus(invoices));
        let holder = Key::of(&app.todos[index_of_uid(&app, "tax-documents@torro-demo")]);
        assert!(app.update(Message::ReleaseFocus(holder)).units() > 0, "the core is asked");
        assert_eq!(app.todos[invoices].focus, Focus::Focus);
        assert_eq!(app.todos[index_of_uid(&app, "tax-documents@torro-demo")].focus, Focus::Normal);
        assert!(app.focus_full.is_none());

        // With room, F goes one step on at once.
        app.focus_slots = 5;
        put_cursor(&mut app, "invoices@torro-demo");
        assert!(press(&mut app, Shortcut::Focus).units() > 0);
        assert_eq!(app.todos[invoices].focus, Focus::Strong);
    }

    #[test]
    fn planning_a_focus_task_onto_a_full_today_asks_which_gives_its_slot_up() {
        let mut app = focus_app();
        app.filter = Filter::All;
        app.focus_slots = 1;
        // "Prepare vacation" (focus, due tomorrow) goes to the end of today, whose slot the tax
        // documents hold.
        let vacation = index_of_uid(&app, "prepare-vacation@torro-demo");
        let drop = list::DayDrop { day: app.today, before: None };
        assert_eq!(app.plan(vacation, drop).units(), 0, "nothing is sent yet");
        assert!(app.focus_full.is_some() && app.focus_plan.is_some(), "Focus is full");
        let holder = Key::of(&app.todos[index_of_uid(&app, "tax-documents@torro-demo")]);
        assert!(app.update(Message::ReleaseFocus(holder)).units() > 0, "freed, then planned");
        assert_eq!(list::due_day(&app.todos[vacation]), Some(app.today));
        assert_eq!(app.todos[index_of_uid(&app, "tax-documents@torro-demo")].focus, Focus::Normal);
        assert!(app.focus_full.is_none() && app.focus_plan.is_none());
    }

    #[test]
    fn t_plans_a_task_for_tomorrow_and_shift_t_moves_the_focus_plan() {
        let mut app = focus_app();
        app.filter = Filter::All;
        let tomorrow = app.today.succ_opt().expect("a day");
        put_cursor(&mut app, "invoices@torro-demo");
        assert!(press(&mut app, Shortcut::Tomorrow).units() > 0, "the core is asked");
        let invoices = &app.todos[index_of_uid(&app, "invoices@torro-demo")];
        assert_eq!(list::due_day(invoices), Some(tomorrow));
        // It stands in front of what was due tomorrow before.
        let data = app.list_data();
        let tomorrows: Vec<&str> = list::order(&data)
            .into_iter()
            .filter(|&i| list::due_day(&app.todos[i]) == Some(tomorrow) && app.todos[i].parent.is_none())
            .map(|i| app.todos[i].uid.as_str())
            .collect();
        assert_eq!(tomorrows.first(), Some(&"invoices@torro-demo"), "{tomorrows:?}");

        assert!(press(&mut app, Shortcut::PostponePlan).units() > 0);
        let taxes = &app.todos[index_of_uid(&app, "tax-documents@torro-demo")];
        assert_eq!(list::due_day(taxes), Some(tomorrow), "the overdue focus task too");
        assert_eq!(press(&mut app, Shortcut::PostponePlan).units(), 0, "nothing left today");
    }

    #[test]
    fn number_keys_set_the_priority_and_the_display_menu_the_slots() {
        let mut app = focus_app();
        put_cursor(&mut app, "bike@torro-demo");
        assert!(press(&mut app, Shortcut::Priority(list::Prio::Urgent)).units() > 0, "saved");
        assert_eq!(app.todos[index_of_uid(&app, "bike@torro-demo")].priority, Some(1));
        assert_eq!(press(&mut app, Shortcut::Priority(list::Prio::Urgent)).units(), 0, "unchanged: nothing");
        let _ = app.update(Message::ToggleDisplay);
        let _ = app.view();
        let _ = app.update(Message::SetFocusSlots(2));
        assert_eq!(app.focus_slots, 2);
        assert_eq!(app.list_data().focus_slots, 2);
    }

    #[test]
    fn alt_arrows_and_dragging_plan_the_day_in_the_view_by_due_date() {
        let mut app = focus_app();
        app.filter = Filter::All;
        let data = app.list_data();
        assert!(list::plans_days(&data));
        let invoices = index_of_uid(&app, "invoices@torro-demo");
        let places = list::day_places(&data, invoices);
        assert!(!places.is_empty(), "its own day and the heads of tomorrow and later");
        drop(data);
        let _ = app.update(Message::DragStart(invoices));
        assert!(app.drag.is_some());
        let last = list::day_places(&app.list_data(), invoices).last().map(|&(y, _)| y).expect("a place");
        let _ = app.update(Message::DragMove(last));
        assert!(app.update(Message::DragEnd).units() > 0, "planned where it was dropped");
        // Alt+↑ from the first of tomorrow goes to the end of today.
        let tomorrow = app.today.succ_opt().expect("a day");
        put_cursor(&mut app, "invoices@torro-demo");
        let _ = press(&mut app, Shortcut::Tomorrow);
        let index = index_of_uid(&app, "invoices@torro-demo");
        assert_eq!(list::due_day(&app.todos[index]), Some(tomorrow));
        assert!(press(&mut app, Shortcut::MoveUp).units() > 0);
        assert_eq!(list::due_day(&app.todos[index]), Some(app.today));
    }

    /// Issue #459: the window shows the shell with its top row – panel button and the settings in
    /// one row – in every layout with a sidebar or drawer; the glance and a dialog that
    /// fills a narrow window keep the band.
    #[test]
    fn the_window_has_the_top_row_where_it_shows_the_shell() {
        let mut app = launched(&["--demo"]);
        for size in [WIDE, MEDIUM, NARROW] {
            let _ = app.update(Message::Resized(size));
            assert!(app.has_top_row(), "{size:?}");
            let _ = app.view();
        }
        let _ = app.update(Message::Resized(Size::new(240.0, 160.0)));
        assert!(!app.has_top_row(), "a glance has no top row");
        let mut dialog = launched_with_accounts(&["--demo", "--open", "filter-new"]);
        let _ = dialog.update(Message::Resized(NARROW));
        assert!(!dialog.has_top_row(), "the narrow editor fills the window as a view of its own");
        let _ = dialog.update(Message::Resized(WIDE));
        assert!(dialog.has_top_row(), "a dialog over the wide window");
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

        let mut dialog = launched_with_accounts(&["--demo", "--open", "filter-new"]);
        dialog.drawer = true;
        for (size, cover) in [
            (Size::new(1600.0, 1000.0), Cover::Dialog),
            (Size::new(800.0, 600.0), Cover::Dialog),
            (Size::new(420.0, 780.0), Cover::Filled(Surface::Panel)),
        ] {
            let _ = dialog.update(Message::Resized(size));
            assert_eq!(dialog.cover(), cover, "{size:?}: the dialog, but not the narrow editor's own view");
        }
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
        assert_eq!(launch.now, NaiveDate::from_ymd_opt(2026, 10, 12).and_then(|day| day.and_hms_opt(10, 30, 0)));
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
    }

    /// Issue #484: "New task" keeps its word in a head that holds it and shrinks to "+" beside the
    /// detail, where the list is the medium one – in the standard as well (it ran into the detail's
    /// head before).
    #[test]
    fn new_task_shrinks_only_when_the_head_lacks_room() {
        let app = launched(&["--demo"]);
        let (name, open) = ("Today", "6 open");
        assert!(app.new_task_words_fit(SizeClass::Wide, size::list(), name, open), "the wide list holds it");
        assert!(!app.new_task_words_fit(SizeClass::Medium, size::list_medium(), name, open), "beside the detail");
        assert!(app.new_task_words_fit(SizeClass::Medium, size::content_max(), name, open), "a list alone");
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
        assert_eq!(Launch::parse(&args(&["--open", "detail"])), Err(LaunchError::NeedsDemo("--open")));
        assert_eq!(Launch::parse(&args(&["--now", "2026-10-12T10:30"])), Err(LaunchError::NeedsDemo("--now")));
        for bad in ["tomorrow", "2026-10-12", "2026-10-12 10:30", "2026-13-01T10:30"] {
            assert_eq!(Launch::parse(&args(&["--demo", "--now", bad])), Err(LaunchError::BadNow(bad.into())), "{bad}");
        }
    }

    #[test]
    fn the_menu_states_start_with_the_menu_open() {
        for (word, menu, drawer) in
            [("menu", Some(Menu::Nav), false), ("display", Some(Menu::Display), false), ("drawer", None, true)]
        {
            let app = launched(&["--demo", "--open", word]);
            assert_eq!((app.menu, app.drawer), (menu, drawer), "{word}");
        }
    }

    #[test]
    fn the_detail_states_open_the_first_task_once() {
        let detail = launched(&["--demo", "--open", "detail"]);
        let open = detail.detail.as_ref().expect("the detail is open");
        let first = list::order(&detail.list_data())[0];
        assert_eq!(open.original.uid, detail.todos[first].uid);
        assert!(open.layer(&Anchor::new()).is_none(), "no property editor");

        let pr = launched(&["--demo", "--open", "pr"]);
        let open = &pr.detail.as_ref().expect("the detail is open").original;
        assert!(is_open_pull_request(open), "{} is an open pull request", open.summary);

        let due = launched(&["--demo", "--open", "due"]);
        assert!(due.detail.as_ref().expect("the detail is open").layer(&Anchor::new()).is_some(), "the due card");
        let more = launched(&["--demo", "--open", "more"]);
        assert!(more.detail.as_ref().expect("the detail is open").layer(&Anchor::new()).is_some(), "the … menu");
        // Issue #906: "Add to list ▸" open beside the "…" menu of a pinned item.
        let lists = launched(&["--demo", "--open", "more-list"]);
        let detail = lists.detail.as_ref().expect("the detail is open");
        assert!(detail.more_lists_open(), "the lists beside the menu");
        // The keys walk the menu (review of #906): ← closes the lists, → opens them again, and the
        // list's own keys do nothing behind the menu.
        let mut keys = launched(&["--demo", "--open", "more-list"]);
        let cursor = keys.cursor.clone();
        let _ = keys.update(Message::ShortcutChecked(Shortcut::Left, false));
        assert!(!keys.detail.as_ref().expect("the detail").more_lists_open(), "← closes the lists");
        let _ = keys.update(Message::ShortcutChecked(Shortcut::Right, false));
        assert!(keys.detail.as_ref().expect("the detail").more_lists_open(), "→ opens them");
        let _ = keys.update(Message::ShortcutChecked(Shortcut::Down, false));
        assert_eq!(keys.cursor, cursor, "↓ stays in the menu");
        assert!(keys.detail.as_ref().expect("the detail").more_open());

        // Closing it does not bring it back with the next reload.
        let mut closed = launched(&["--demo", "--open", "detail"]);
        let _ = closed.update(Message::Detail(detail::Message::Close));
        let (collections, _, todos) = torro_pim::demo::sample(closed.today);
        let _ = closed.update(Message::Loaded(Ok((collections, todos))));
        assert!(closed.detail.is_none());
    }

    #[test]
    fn loading_never_ends_and_the_error_comes_at_once() {
        assert_eq!(launched(&["--demo", "--open", "loading"]).load().units(), 0, "nothing is asked for");
        let words = ["--demo", "--open", "error"];
        let launch = Launch::parse(&args(&words)).expect("valid parameters");
        let (mut error, _) = App::new(launch.source(&args(&words)), launch);
        assert_eq!(error.load().units(), 1, "the error is the answer");
        let _ = error.update(Message::Loaded(Err(DEMO_ERROR.into())));
        assert_eq!(error.error, Some(load_failed(DEMO_ERROR)));
        assert!(!error.loaded);
        assert!(launched(&["--demo"]).load().units() > 0, "an ordinary demo loads");
    }

    #[test]
    fn now_fixes_the_day_and_the_demo_data_around_it() {
        let words = ["--demo", "--now", "2026-03-04T08:15"];
        let mut app = launched(&words);
        let pinned = NaiveDate::from_ymd_opt(2026, 3, 4).expect("valid date");
        assert_eq!(app.today, pinned);
        let _ = app.update(Message::Tick);
        assert_eq!(app.today, pinned, "the clock does not run on");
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

    /// A demo app started with these words, with the demo's accounts (GitHub included) and data.
    fn launched_with_accounts(words: &[&str]) -> App {
        let launch = Launch::parse(&args(words)).expect("valid parameters");
        let (mut app, _) = App::new(launch.source(&args(words)), launch);
        let (collections, _, todos) = torro_pim::demo::sample(app.today);
        let _ = app.update(Message::AccountLoaded(Ok(demo_accounts())));
        let _ = app.update(Message::Loaded(Ok((collections, todos))));
        app
    }

    #[test]
    fn filter_list_dialogs_open_and_their_outcome_is_followed() {
        use torro_pim::demo::{NEEDS_ME, TORRO_BUGS};
        let app = launched_with_accounts(&["--demo", "--open", "filter-edit"]);
        assert!(matches!(app.filter_dialog, Some(filter::Dialog::Edit(_))));
        assert_eq!(app.filter, Filter::List(NEEDS_ME.into()), "the list is shown behind its dialog");

        let mut app = launched_with_accounts(&["--demo", "--open", "filter-delete"]);
        assert!(matches!(app.filter_dialog, Some(filter::Dialog::Delete(_))));
        let _ = app.update(Message::Escape);
        assert!(app.filter_dialog.is_none(), "Escape cancels");
        let _ = app.update(Message::OpenFilterDialog(filter::Open::Delete(NEEDS_ME.into())));
        let _ = app.update(Message::Filter(filter::Message::Deleted(Ok(()))));
        assert_eq!((app.filter_dialog.is_none(), &app.filter), (true, &Filter::Today), "the deleted list is left");

        let mut app = launched_with_accounts(&["--demo", "--open", "filter-new"]);
        assert!(matches!(app.filter_dialog, Some(filter::Dialog::Edit(_))));
        let _ = app.update(Message::Filter(filter::Message::Saved(Ok(TORRO_BUGS.into()))));
        assert_eq!((app.filter_dialog.is_none(), &app.filter), (true, &Filter::List(TORRO_BUGS.into())));

        // An id that is no filter list opens nothing.
        let _ = app.update(Message::OpenFilterDialog(filter::Open::Edit("nope".into())));
        assert!(app.filter_dialog.is_none());
        assert_eq!(app.github_accounts().count(), 1);
    }

    #[test]
    fn new_list_offers_what_the_accounts_allow() {
        use torro_pim::demo::{GITHUB_ACCOUNT, HOME_ACCOUNT, WORK_ACCOUNT};
        let mut app = launched_with_accounts(&["--demo"]);
        let offer = app.list_offer();
        let ids: Vec<&str> = offer.task_accounts.iter().map(|a| a.id.as_str()).collect();
        assert_eq!(ids, [WORK_ACCOUNT, HOME_ACCOUNT], "every connected account but GitHub's");
        assert!(offer.github);
        assert_eq!(offer.preferred, None, "Today belongs to no account");
        let home_list = app.collections.iter().find(|c| c.id.starts_with(HOME_ACCOUNT)).map(|c| c.id.clone());
        let _ = app.update(Message::SetFilter(Filter::List(home_list.expect("a list at home"))));
        assert_eq!(app.list_offer().preferred.as_deref(), Some(HOME_ACCOUNT), "the account of the list shown");
        // Only GitHub: no task lists to make.
        let _ = app.update(Message::AccountLoaded(Ok(vec![github_account()])));
        let offer = app.list_offer();
        assert!(offer.task_accounts.is_empty() && offer.github);
        assert_eq!(app.github_accounts().next().map(|a| a.id.as_str()), Some(GITHUB_ACCOUNT));
    }

    #[test]
    fn new_list_distinguishes_accounts_even_without_collections() {
        let mut app = launched_with_accounts(&["--demo"]);
        let anna = account("nextcloud:anna@cloud.example.org");
        let bob = account("nextcloud:bob@cloud.example.org");
        let other = account("nextcloud:chris@other.example.org");
        let mut offline = account("nextcloud:offline@other.example.org");
        offline.state = AccountState::NotConnected;
        app.accounts = vec![anna.clone(), bob.clone(), other.clone(), offline, github_account()];
        // One owner first, then no owners: neither case may hide a same-host account.
        let mut list = app.collections.first().cloned().expect("a demo list");
        list.id = format!("{}/tasks", anna.id);
        app.collections = vec![list];
        for empty in [false, true] {
            if empty {
                app.collections.clear();
            }
            let choices = app.list_offer().task_accounts;
            let ids: Vec<_> = choices.iter().map(|a| a.id.as_str()).collect();
            assert_eq!(ids, [anna.id.as_str(), bob.id.as_str(), other.id.as_str()]);
            let labels: Vec<_> = choices.iter().map(|a| a.label.as_str()).collect();
            assert_eq!(labels, [anna.label.as_str(), bob.label.as_str(), "other.example.org"]);
            let details: Vec<_> = choices.iter().map(|a| a.detail.as_str()).collect();
            assert_eq!(details, [anna.label.as_str(), bob.label.as_str(), other.label.as_str()]);
        }
    }

    #[test]
    fn new_list_hands_a_github_filter_list_to_its_dialog() {
        let mut app = launched_with_accounts(&["--demo", "--open", "new-list"]);
        assert!(app.new_list.is_some(), "the choice is open");
        assert!(app.filter_dialog.is_none());
        let _ = app.update(Message::NewList(new_list::Message::Pick(new_list::Kind::GithubFilter)));
        assert!(app.new_list.is_none());
        assert!(matches!(app.filter_dialog, Some(filter::Dialog::Edit(_))), "a new filter list of the GitHub account");
        // Escape closes the choice, and the keys of the list are off while it shows.
        let _ = app.update(Message::Filter(filter::Message::Cancel));
        let _ = app.update(Message::OpenNewList);
        assert!(app.new_list.is_some());
        let _ = app.update(Message::Escape);
        assert!(app.new_list.is_none(), "Escape closes it");
    }

    #[test]
    fn the_filter_dialog_goes_back_to_the_choice_and_remembers_its_repository() {
        use torro_pim::demo::{GITHUB_ACCOUNT, TORRO_BUGS};
        let design = "mahype/torro-design";
        let repos = || {
            let repos = iced::futures::executor::block_on(
                DemoSource::new(NaiveDate::default()).list_github_repos(GITHUB_ACCOUNT.into()),
            );
            Message::Filter(filter::Message::Repos(GITHUB_ACCOUNT.into(), repos.map_err(|e| e.to_string())))
        };
        let mut app = launched_with_accounts(&["--demo", "--open", "new-list"]);
        let _ = app.update(Message::NewList(new_list::Message::Pick(new_list::Kind::GithubFilter)));
        let _ = app.update(Message::Filter(filter::Message::Back));
        assert!(app.filter_dialog.is_none() && app.new_list.is_some(), "back to the choice");
        let _ = app.update(Message::NewList(new_list::Message::Pick(new_list::Kind::GithubFilter)));
        let _ = app.update(repos());
        let _ = app.update(Message::Filter(filter::Message::PickRepo(design.into())));
        let _ = app.update(Message::Filter(filter::Message::Saved(Ok(TORRO_BUGS.into()))));
        assert_eq!(app.last_repo.as_deref(), Some(design), "remembered on saving");
        // The next new list starts there.
        let _ = app.update(Message::OpenFilterDialog(filter::Open::New(GITHUB_ACCOUNT.into())));
        let _ = app.update(repos());
        assert_eq!(app.filter_dialog.as_ref().and_then(filter::Dialog::repo_to_remember).as_deref(), Some(design));
        // Escape closes the dropdown of repositories before the dialog.
        let _ = app.update(Message::Filter(filter::Message::RepoMenu(widgets::DropdownEvent::Toggle(()))));
        let _ = app.update(Message::Escape);
        assert!(app.filter_dialog.is_some());
        let _ = app.update(Message::Escape);
        assert!(app.filter_dialog.is_none());
        // The states for pictures: the open dropdown of repositories, a list of one repository.
        let app = launched_with_accounts(&["--demo", "--open", "filter-repos"]);
        assert!(matches!(app.filter_dialog, Some(filter::Dialog::Edit(_))));
        let app = launched_with_accounts(&["--demo", "--open", "filter-repo"]);
        assert_eq!(app.filter, Filter::List(TORRO_BUGS.into()));
    }

    #[test]
    fn a_new_task_list_is_shown_and_announced() {
        use torro_pim::demo::WORK_ACCOUNT;
        let mut app = launched_with_accounts(&["--demo", "--open", "new-task-list"]);
        assert!(app.new_list.as_ref().is_some_and(|dialog| dialog.is_full(SizeClass::Narrow)), "the form is open");
        for size in [WIDE, MEDIUM, NARROW] {
            let _ = app.update(Message::Resized(size));
            let _ = app.view();
        }
        // The core's answer to "Create list", as the demo gives it.
        let made = iced::futures::executor::block_on(app.source.create_task_list(
            WORK_ACCOUNT.into(),
            "Reading".into(),
            Some("#3FB984".into()),
        ))
        .expect("the demo makes task lists");
        let _ = app.update(Message::NewList(new_list::Message::Name("Reading".into())));
        let _ = app.update(Message::NewList(new_list::Message::Create));
        let _ = app.update(Message::NewList(new_list::Message::Created(Ok(made.clone()))));
        assert!(app.new_list.is_none(), "the dialog closes");
        assert_eq!(app.filter, Filter::List(made.id.clone()), "the new list is shown");
        assert!(app.collections.iter().any(|c| c.id == made.id), "in the sidebar before the reload");
        assert_eq!(app.filter_name(&app.filter), "Reading");
        let since = app.created.as_ref().map(|card| card.since).expect("List “Reading” created");
        let _ = app.view();
        let _ = app.update(Message::NoticeTick(since + NOTICE_FOR));
        assert!(app.created.is_none(), "the card goes after a while");
    }

    /// The demo on the list "Tasks" in manual order (`--open manual`).
    fn manual_app() -> App {
        let app = launched(&["--demo", "--open", "manual"]);
        assert!(app.manual(), "the first writable list, by hand");
        app
    }

    /// The uids of the rows as the list shows them.
    fn rows(app: &App) -> Vec<String> {
        list::order(&app.list_data()).into_iter().map(|i| app.todos[i].uid.clone()).collect()
    }

    /// The uids of the top-level open rows, in the order shown.
    fn top_rows(app: &App) -> Vec<String> {
        let data = app.list_data();
        let top = |&(i, depth): &(usize, usize)| (depth == 0 && !app.todos[i].completed).then_some(i);
        list::arrange(&data).iter().filter_map(top).map(|i| app.todos[i].uid.clone()).collect()
    }

    fn put_cursor(app: &mut App, uid: &str) {
        app.cursor = app.todos.iter().find(|t| t.uid == uid).map(Key::of);
        assert!(app.cursor.is_some(), "{uid} is loaded");
    }

    #[test]
    fn the_order_is_offered_for_a_single_writable_list_only() {
        let mut app = launched_with_accounts(&["--demo"]);
        assert_eq!(app.list_order(), None, "Today has no order of its own");
        for filter in [Filter::Planned, Filter::All, Filter::List(torro_pim::demo::NEEDS_ME.into())] {
            let _ = app.update(Message::SetFilter(filter.clone()));
            assert_eq!(app.list_order(), None, "{filter:?}");
            assert_eq!(app.update(Message::SetListOrder(ListOrder::Manual)).units(), 0);
            assert!(app.list_orders.is_empty(), "nothing is set for {filter:?}");
        }
        let tasks = app.writable_lists().first().map(|list| list.id.clone()).expect("a writable list");
        let _ = app.update(Message::SetFilter(Filter::List(tasks.clone())));
        assert_eq!(app.list_order(), Some(ListOrder::DueDate), "by due date until set otherwise");
        let _ = app.update(Message::ToggleDisplay);
        assert_eq!(app.update(Message::SetListOrder(ListOrder::Manual)).units(), 0, "the demo keeps it in the process");
        assert_eq!(app.list_orders.get(&tasks), Some(&ListOrder::Manual));
        assert!(app.manual() && app.menu.is_none(), "chosen, the menu closes");
        assert_eq!(list::grouped(&app.list_data()).len(), 1, "no due groups");
        let _ = app.update(Message::SetListOrder(ListOrder::DueDate));
        assert!(app.list_orders.is_empty(), "the default is not kept");
        for size in [WIDE, MEDIUM, NARROW] {
            let _ = app.update(Message::Resized(size));
            for order in [ListOrder::DueDate, ListOrder::Manual] {
                let _ = app.update(Message::SetListOrder(order));
                let _ = app.update(Message::ToggleDisplay);
                let _ = app.view();
                let _ = app.update(Message::CloseMenu);
            }
        }
    }

    #[test]
    fn the_menu_writes_the_setting_through_the_core() {
        assert_eq!(
            list_order_request("work".into(), ListOrder::Manual),
            Request::SetSetting {
                key: SettingKey::ListOrder,
                value: serde_json::json!({ "list": "work", "order": "manual" }),
            }
        );
        assert_eq!(
            list_order_request("work".into(), ListOrder::DueDate),
            Request::SetSetting {
                key: SettingKey::ListOrder,
                value: serde_json::json!({ "list": "work", "order": "due_date" }),
            }
        );
        // A core that is never asked here: the tasks are built, not run.
        let core = Source::Core(torro_ipc::pim::PimClient { socket: "no-core.sock".into() });
        let (mut app, _) = App::new(core, Launch::default());
        connected(&mut app);
        let (collections, _, todos) = torro_pim::demo::sample(app.today);
        let _ = app.update(Message::Loaded(Ok((collections, todos))));
        let tasks = app.writable_lists().first().map(|list| list.id.clone()).expect("a writable list");
        let _ = app.update(Message::SetFilter(Filter::List(tasks.clone())));
        assert_eq!(app.update(Message::SetListOrder(ListOrder::Manual)).units(), 1, "set_setting goes out");
        assert_eq!(app.orders_saving, 1);
        let _ = app.update(Message::ListOrders(Ok(BTreeMap::new())));
        assert!(app.manual(), "settings read before the change are not taken");
        let _ = app.update(Message::ListOrderSaved(Ok(())));
        let _ = app.update(Message::ListOrders(Ok(BTreeMap::from([(tasks.clone(), ListOrder::Manual)]))));
        assert!(app.manual() && app.error.is_none());
        let _ = app.update(Message::ListOrders(Ok(BTreeMap::new())));
        assert!(!app.manual(), "changed in another window: followed");
        let _ = app.update(Message::SetListOrder(ListOrder::Manual));
        assert!(app.update(Message::ListOrderSaved(Err("core is not running".into()))).units() > 0, "fetched again");
        let said = trf("Couldn't save the order: {error}", &[("error", &"core is not running")]);
        assert_eq!(app.error, Some(said));
    }

    #[test]
    fn alt_arrows_move_the_task_in_manual_order_and_stop_at_the_edges() {
        let mut app = manual_app();
        assert_eq!(press(&mut app, Shortcut::MoveDown).units(), 0, "nothing without a cursor");
        let before = top_rows(&app);
        assert!(before.len() >= 3, "the sample has tasks to order: {before:?}");
        put_cursor(&mut app, &before[0]);
        assert_eq!(press(&mut app, Shortcut::MoveUp).units(), 0, "the first stays first");
        assert_eq!(top_rows(&app), before);
        assert!(app.moving.is_none());

        assert!(press(&mut app, Shortcut::MoveDown).units() > 0, "the move goes to the core");
        let mut expected = before.clone();
        expected.swap(0, 1);
        assert_eq!(top_rows(&app), expected, "shown at once");
        assert_eq!(cursor(&app), Some(before[0].as_str()), "the cursor stays on the task");
        assert!(app.moving.as_ref().is_some_and(|moving| moving.queued.is_empty()));

        // A second move waits for the answer to the first, then goes out.
        let _ = press(&mut app, Shortcut::MoveDown);
        expected.swap(1, 2);
        assert_eq!(top_rows(&app), expected);
        assert_eq!(app.moving.as_ref().map(|moving| moving.queued.len()), Some(1));
        assert!(app.update(Message::Moved(Ok(Vec::new()))).units() > 0, "the next one is sent");
        assert!(app.moving.as_ref().is_some_and(|moving| moving.queued.is_empty()));
        assert!(app.update(Message::Moved(Ok(Vec::new()))).units() > 0, "after the last one: reload");
        assert!(app.moving.is_none());

        let last = expected.last().cloned().expect("a last row");
        put_cursor(&mut app, &last);
        assert_eq!(press(&mut app, Shortcut::MoveDown).units(), 0, "the last stays last");
        assert!(press(&mut app, Shortcut::MoveUp).units() > 0);
        let n = expected.len();
        expected.swap(n - 2, n - 1);
        assert_eq!(top_rows(&app), expected);
    }

    #[test]
    fn subtasks_move_under_their_parent_and_parents_take_them_along() {
        let mut app = manual_app();
        let shown = rows(&app);
        let parent_of = |uid: &str| app.todos.iter().find(|t| t.uid == uid).and_then(|t| t.parent.clone());
        let first_kid = shown.iter().find(|uid| parent_of(uid).is_some()).expect("the sample has subtasks");
        let parent = parent_of(first_kid).expect("a parent");
        let kids: Vec<String> = shown.iter().filter(|uid| parent_of(uid).as_ref() == Some(&parent)).cloned().collect();
        assert!(kids.len() >= 2, "a task with two subtasks or more");
        let block = |rows: &[String]| {
            let at = rows.iter().position(|uid| *uid == parent).expect("the parent is shown");
            rows[at..=at + kids.len()].to_vec()
        };
        let mut family = block(&shown);
        assert_eq!(&family[1..], &kids[..], "the subtasks follow their parent");

        put_cursor(&mut app, &kids[0]);
        assert_eq!(press(&mut app, Shortcut::MoveUp).units(), 0, "the first subtask stays under its parent");
        assert!(press(&mut app, Shortcut::MoveDown).units() > 0);
        family.swap(1, 2);
        assert_eq!(block(&rows(&app)), family, "moved among its siblings, still under the parent");
        put_cursor(&mut app, family.last().expect("a last subtask"));
        let _ = app.update(Message::Moved(Ok(Vec::new())));
        let last = rows(&app);
        assert_eq!(press(&mut app, Shortcut::MoveDown).units(), 0, "the last subtask does not leave its parent");
        assert_eq!(rows(&app), last);

        // The parent moves with its subtasks.
        put_cursor(&mut app, &parent);
        let top = top_rows(&app);
        let up = top.iter().position(|uid| *uid == parent).is_some_and(|at| at > 0);
        let _ = press(&mut app, if up { Shortcut::MoveUp } else { Shortcut::MoveDown });
        assert_eq!(block(&rows(&app)), family, "the subtasks come along");
        assert_ne!(top_rows(&app), top);
    }

    #[test]
    fn a_failed_move_goes_back_says_so_and_reloads() {
        let mut app = manual_app();
        let before = rows(&app);
        let orders: Vec<Option<i64>> = app.todos.iter().map(|t| t.sort_order).collect();
        let first = top_rows(&app)[0].clone();
        put_cursor(&mut app, &first);
        let _ = press(&mut app, Shortcut::MoveDown);
        let _ = press(&mut app, Shortcut::MoveDown);
        assert_ne!(rows(&app), before);
        let reload = app.update(Message::Moved(Err(ProviderError::Conflict { uid: String::new() })));
        assert!(reload.units() > 0, "loaded again");
        assert_eq!(rows(&app), before, "back as before the first unanswered move");
        assert_eq!(app.todos.iter().map(|t| t.sort_order).collect::<Vec<_>>(), orders);
        assert!(app.moving.is_none(), "the waiting move is dropped");
        let conflict = tr("The list changed elsewhere and was reloaded. Move the task again.");
        assert_eq!(app.error.as_deref(), Some(conflict));
        // The reload clears the error line; the message brings it back.
        let (collections, _, todos) = torro_pim::demo::sample(app.today);
        let _ = app.update(Message::Loaded(Ok((collections, todos))));
        let _ = app.update(Message::MoveFailed(conflict.into()));
        assert_eq!(app.error.as_deref(), Some(conflict));

        let _ = press(&mut app, Shortcut::MoveDown);
        let _ = app.update(Message::Moved(Err(ProviderError::Offline)));
        let said = trf("Couldn't move the task: {error}", &[("error", &ProviderError::Offline)]);
        assert_eq!(app.error, Some(said));
        assert_eq!(rows(&app), before);
    }

    #[test]
    fn a_move_reaches_the_demo_source_and_a_stale_one_is_a_conflict() {
        let mut app = manual_app();
        let top = top_rows(&app);
        let index = |app: &App, uid: &str| app.todos.iter().position(|t| t.uid == uid).expect("shown");
        let (first, second) = (app.todos[index(&app, &top[0])].clone(), app.todos[index(&app, &top[1])].clone());
        // What the core answers when the first task goes behind the second (the third is in front).
        let third = app.todos[index(&app, &top[2])].clone();
        let written = iced::futures::executor::block_on(app.source.move_todo(first.clone(), Some(third)));
        let written = written.expect("the demo moves it");
        assert!(!written.is_empty());
        let stale = iced::futures::executor::block_on(app.source.move_todo(first, Some(second)));
        assert!(matches!(stale, Err(ProviderError::Conflict { .. })), "{stale:?}");
        assert_eq!(move_failed(&ProviderError::Conflict { uid: String::new() }), app_conflict_text());
        let _ = app.update(Message::Moved(Ok(written)));
    }

    fn app_conflict_text() -> String {
        tr("The list changed elsewhere and was reloaded. Move the task again.").to_string()
    }

    #[test]
    fn a_row_is_dragged_by_its_grip_to_the_marker() {
        let mut app = manual_app();
        let top = top_rows(&app);
        let first = app.todos.iter().position(|t| t.uid == top[0]).expect("shown");
        let idle = app.subscription().units();
        let _ = app.update(Message::DragStart(first));
        assert_eq!(app.drag, Some(Drag { key: Key::of(&app.todos[first]), place: None, over: None }));
        assert_eq!(cursor(&app), Some(top[0].as_str()), "the dragged row is the cursor row");
        assert_eq!(app.subscription().units(), idle + 2, "Escape and the release listen while dragging");
        assert_eq!(app.update(Message::DragEnd).units(), 0, "released before it moved: nothing");
        assert!(app.drag.is_none());

        let _ = app.update(Message::DragStart(first));
        let places = list::drop_places(&app.list_data(), first);
        let (place, _) = places[2];
        let _ = app.update(Message::DragMove(place as f32 * size::row() + 3.0));
        assert_eq!(app.drag.as_ref().and_then(|drag| drag.place), Some(place), "the marker snaps to the place");
        for size in [WIDE, MEDIUM, NARROW] {
            let _ = app.update(Message::Resized(size));
            let _ = app.view();
        }
        assert!(app.update(Message::DragEnd).units() > 0, "dropped: the move goes out");
        let mut expected = top.clone();
        expected.swap(0, 1);
        assert_eq!(top_rows(&app), expected, "in front of the third, behind the second");

        // Escape lets go without moving.
        let _ = app.update(Message::Moved(Ok(Vec::new())));
        let now = rows(&app);
        let _ = app.update(Message::DragStart(first));
        let _ = app.update(Message::DragMove(0.0));
        let _ = app.update(Message::Escape);
        assert!(app.drag.is_none());
        assert_eq!(app.update(Message::DragEnd).units(), 0);
        assert_eq!(rows(&app), now);
    }

    #[test]
    fn the_drag_state_starts_with_the_marker_shown() {
        let app = launched(&["--demo", "--open", "drag"]);
        assert!(app.manual());
        assert!(app.drag.as_ref().is_some_and(|drag| drag.place.is_some()));
        let order = launched(&["--demo", "--open", "order"]);
        assert_eq!(order.menu, Some(Menu::Display));
        assert!(order.manual());
    }

    #[test]
    fn alt_with_the_arrows_moves_and_nothing_else() {
        use iced::event::Status;
        use iced::keyboard::{Event, Key, Location, Modifiers, key::Named, key::Physical};
        let press = |key: Key, modifiers: Modifiers| {
            iced::Event::Keyboard(Event::KeyPressed {
                modified_key: key.clone(),
                key,
                physical_key: Physical::Unidentified(iced::keyboard::key::NativeCode::Unidentified),
                location: Location::Standard,
                modifiers,
                text: None,
                repeat: false,
            })
        };
        let id = iced::window::Id::unique();
        let up = shortcut(press(Key::Named(Named::ArrowUp), Modifiers::ALT), Status::Ignored, id);
        assert!(matches!(up, Some(Message::Shortcut(Shortcut::MoveUp))));
        let down = shortcut(press(Key::Named(Named::ArrowDown), Modifiers::ALT), Status::Ignored, id);
        assert!(matches!(down, Some(Message::Shortcut(Shortcut::MoveDown))));
        assert!(shortcut(press(Key::Character("j".into()), Modifiers::ALT), Status::Ignored, id).is_none());
        let both = Modifiers::ALT | Modifiers::CTRL;
        assert!(shortcut(press(Key::Named(Named::ArrowUp), both), Status::Ignored, id).is_none());
        assert!(shortcut(press(Key::Named(Named::ArrowUp), Modifiers::ALT), Status::Captured, id).is_none());
        // Outside manual order Alt+↓ does nothing.
        let mut app = app_with_rows();
        let _ = app.update(Message::ShortcutChecked(Shortcut::Down, false));
        assert_eq!(app.update(Message::ShortcutChecked(Shortcut::MoveDown, false)).units(), 0);
    }

    // ----- Dragging onto the sidebar (task G.6c) ------------------------------------------------

    /// The id of the demo's list named `name`.
    fn list_named(app: &App, name: &str) -> String {
        app.collections.iter().find(|c| c.name == name).map(|c| c.id.clone()).expect("a list of the demo")
    }

    /// The first row of the list shown, as an index into `todos`.
    fn first_row(app: &App) -> usize {
        list::order(&app.list_data()).first().copied().expect("a row")
    }

    #[test]
    fn an_item_of_a_filter_list_dragged_onto_a_list_becomes_a_link_there() {
        let mut app = launched_with_accounts(&["--demo"]);
        let _ = app.update(Message::SetFilter(Filter::List(torro_pim::demo::NEEDS_ME.into())));
        assert!(app.grips() && app.list_data().grips, "its rows have a grip");
        let tasks = list_named(&app, "Tasks");
        let first = first_row(&app);
        let _ = app.update(Message::DragStart(first));
        // Every writable list takes it, whatever the account; filter lists do not.
        let mut targets = app.dragged_targets();
        targets.sort();
        let mut writable: Vec<String> = app.writable_lists().into_iter().map(|c| c.id).collect();
        writable.sort();
        assert_eq!(targets, writable);
        assert!(!targets.iter().any(|id| id.starts_with("github:")));

        let _ = app.update(Message::DragOver(torro_pim::demo::TORRO_BUGS.into()));
        assert_eq!(app.drag.as_ref().and_then(|drag| drag.over.clone()), None, "a filter list takes nothing");
        let _ = app.update(Message::DragOver(tasks.clone()));
        assert_eq!(app.drag.as_ref().and_then(|drag| drag.over.clone()), Some(tasks.clone()), "the target");
        for size in [WIDE, MEDIUM] {
            let _ = app.update(Message::Resized(size));
            let _ = app.view();
        }
        assert!(app.update(Message::DragEnd).units() > 0, "the core is asked to add the link");
        assert!(app.drag.is_none());

        // The core's answer: "Added to Tasks".
        let url = app.todos[first].link.as_ref().map(|link| link.id.clone()).expect("a GitHub item");
        let added = iced::futures::executor::block_on(app.source.add_link(tasks.clone(), url)).expect("added");
        assert_eq!(added.collection, tasks);
        let _ = app.update(Message::LinkAdded(Ok(added), None, None));
        assert_eq!(app.notice.as_ref().and_then(|n| n.added_to.as_deref()), Some("Tasks"));
        assert!(!app.notice.as_ref().is_some_and(|n| n.moved));
    }

    #[test]
    fn a_task_dragged_onto_another_list_of_its_account_moves_there() {
        let mut app = launched_with_accounts(&["--demo"]);
        let (groceries, family, tasks) =
            (list_named(&app, "Groceries"), list_named(&app, "Family"), list_named(&app, "Tasks"));
        let _ = app.update(Message::SetFilter(Filter::List(groceries.clone())));
        // Family is in the same account; Tasks is in the other one, the core would refuse the move.
        assert_eq!(app.drop_targets(&groceries), std::slice::from_ref(&family));
        assert!(app.grips());
        let first = first_row(&app);
        let _ = app.update(Message::DragStart(first));
        let _ = app.update(Message::DragOver(tasks.clone()));
        assert_eq!(app.drag.as_ref().and_then(|drag| drag.over.clone()), None, "no target across accounts");
        let _ = app.update(Message::DragOver(family.clone()));
        // Leaving another row afterwards (events in either order) keeps the target.
        let _ = app.update(Message::DragLeave(tasks.clone()));
        assert_eq!(app.drag.as_ref().and_then(|drag| drag.over.clone()), Some(family.clone()));
        let _ = app.update(Message::DragLeave(family.clone()));
        assert_eq!(app.drag.as_ref().and_then(|drag| drag.over.clone()), None);
        let _ = app.update(Message::DragOver(family.clone()));
        let _ = app.view();
        assert!(app.update(Message::DragEnd).units() > 0, "the core is asked to move it");

        // The core's answer: "Moved to Family", the row leaves the list with the reload.
        let moved = Todo { collection: family.clone(), parent: None, ..app.todos[first].clone() };
        let moved = stored(&app, moved);
        let _ = app.update(Message::TaskMoved(Ok(moved)));
        let notice = app.notice.as_ref().expect("a card");
        assert_eq!((notice.added_to.as_deref(), notice.moved), (Some("Family"), true));
        let _ = app.view();
        assert_eq!(app.update(Message::Undo).units(), 0, "nothing to undo");
        let _ = app.update(Message::TaskMoved(Err("The server did not answer".into())));
        assert!(app.error.as_deref().is_some_and(|e| e.contains("The server did not answer")));

        // Tasks has no other list in its account, the smart lists have no grip.
        assert!(app.drop_targets(&tasks).is_empty());
        let _ = app.update(Message::SetFilter(Filter::List(tasks)));
        assert!(!app.grips());
        // The view by due date still plans the row's day by its grip (issue #596).
        let _ = app.update(Message::DragStart(first_row(&app)));
        assert!(app.drag.is_some(), "a drag within the days");
        let _ = app.update(Message::Escape);
        let _ = app.update(Message::SetFilter(Filter::Today));
        assert!(!app.grips());
    }

    #[test]
    fn without_the_accounts_a_task_has_nowhere_to_go() {
        let app = launched(&["--demo"]);
        let groceries = list_named(&app, "Groceries");
        assert!(app.drop_targets(&groceries).is_empty(), "the account of a list is not known yet");
        assert!(!app.drop_targets(torro_pim::demo::NEEDS_ME).is_empty(), "a link may go anywhere");
    }

    #[test]
    fn the_drop_state_shows_a_filter_list_row_over_a_list() {
        let app = launched(&["--demo", "--open", "drop"]);
        assert!(app.shown_filter_list().is_some());
        let over = app.drag.as_ref().and_then(|drag| drag.over.clone()).expect("over a list");
        assert!(app.writable_lists().iter().any(|list| list.id == over));
        assert_eq!(app.list_data().drag.and_then(|(_, place)| place), None, "no marker in the list");
    }

    #[test]
    fn ticking_a_link_whose_issue_stays_open_shows_no_issue_closed_card() {
        let mut app = launched(&["--demo"]);
        let _ = app.update(Message::AccountLoaded(Ok(demo_accounts())));
        let issue = link_in_tasks(&app, 123);
        let ticked = app.toggled(issue).expect("a link can be ticked");
        // A list shared with others: the core marks the task done and leaves the issue open.
        let _ = app.update(Message::IssueChanged(Ok(Todo { etag: Some("\"2\"".into()), ..ticked.clone() })));
        assert!(app.todos[issue].completed, "the task is done");
        assert!(app.notice.is_none(), "no Issue closed · Undo");
        // Without GitHub's details in the answer, the same.
        let bare = Todo { link: ticked.link.clone().map(|link| Link { github: None, ..link }), ..ticked.clone() };
        let _ = app.update(Message::IssueChanged(Ok(bare)));
        assert!(app.notice.is_none());
    }

    #[test]
    fn an_issue_closed_before_the_tick_brings_no_card() {
        let mut app = launched(&["--demo"]);
        let _ = app.update(Message::AccountLoaded(Ok(demo_accounts())));
        let issue = link_in_tasks(&app, 123);
        let closed = stored(&app, Todo { completed: true, ..app.todos[issue].clone() });
        // The list already knew it closed (GitHub, or a tick elsewhere): this tick closed nothing.
        app.todos[issue] = Todo { completed: false, ..closed.clone() };
        let _ = app.update(Message::IssueChanged(Ok(closed)));
        assert!(app.notice.is_none());
    }

    /// Task E8.7b: `--task=<uid>` opens the task in the detail, on its list, once the tasks are in;
    /// the demo's "Write quarterly report" knows the mail it came from.
    #[test]
    fn the_start_task_opens_in_the_detail_with_its_mail() {
        let words = ["--demo", "--now", "2026-10-13T10:30"];
        let mut launch = Launch::parse(&args(&words)).expect("valid parameters");
        launch.task = Some("quarterly-report@torro-demo".into());
        let (mut app, _) = App::new(launch.source(&args(&words)), launch);
        let (collections, _, todos) = torro_pim::demo::sample(app.today);
        connected(&mut app);
        let _ = app.update(Message::Loaded(Ok((collections.clone(), todos.clone()))));
        let detail = app.detail.as_ref().expect("the task is open");
        assert_eq!(detail.original.uid, "quarterly-report@torro-demo");
        assert_eq!(app.filter, Filter::List(detail.original.collection.clone()), "on its list");
        let link = detail.original.link.as_ref().expect("the demo's mail link");
        assert_eq!(link.mail.as_ref().map(|mail| mail.message.as_str()), Some("m:w1"));
        assert!(app.launch.task.is_none(), "taken once");
        // A reload keeps the app where the person is.
        let _ = app.update(Message::Detail(detail::Message::Close));
        let _ = app.update(Message::Loaded(Ok((collections.clone(), todos.clone()))));
        assert!(app.detail.is_none());
        // An unknown uid leaves the app as it starts.
        let mut launch = Launch::parse(&args(&words)).expect("valid parameters");
        launch.task = Some("gone".into());
        let (mut app, _) = App::new(launch.source(&args(&words)), launch);
        let _ = app.update(Message::Loaded(Ok((collections, todos))));
        assert!(app.detail.is_none());
    }

    // -- Settings in the content area (task S.19) ------------------------------------------------

    /// The gear (`ToggleSettings`) opens the settings at "Lists" and closes them again; while
    /// they are open the window still builds in every layout.
    #[test]
    fn the_gear_toggles_the_settings_open_and_closed() {
        let mut app = launched(&["--demo"]);
        assert!(app.settings.is_none());
        let _ = app.update(Message::ToggleSettings);
        let pane = app.settings.as_ref().expect("the settings are open");
        assert_eq!(pane.host.current().id, "lists");
        for size in [Size::new(1100.0, 760.0), Size::new(500.0, 760.0), Size::new(360.0, 760.0)] {
            let _ = app.update(Message::Resized(size));
            let _ = app.view();
        }
        let _ = app.update(Message::ToggleSettings);
        assert!(app.settings.is_none(), "a second press closes them");
    }

    /// Issue #410: Accounts stands behind the gear; a button of the start without an account opens
    /// Accounts with the add-account dialog of its kind, and the window draws the settings before
    /// the first account too.
    #[test]
    fn a_button_of_the_start_adds_its_account_in_the_app() {
        let launch = Launch::parse(&args(&["--demo", "--settings", "accounts"])).expect("Accounts is a word");
        assert_eq!(launch.settings.as_deref(), Some("accounts"));
        let mut app = launched(&["--demo"]);
        let _ = app.update(Message::Connect(connect::Message::Add("github".into())));
        let pane = app.settings.as_ref().expect("the settings are open");
        assert_eq!(pane.host.current().id, "accounts");
        app.account = Some(AccountState::NotConnected);
        for size in [Size::new(1100.0, 760.0), Size::new(360.0, 760.0)] {
            let _ = app.update(Message::Resized(size));
            let _ = app.view();
        }
        app.settings = None;
        let _ = app.view();
    }

    /// `--settings lists` opens the window with the settings already open; an unknown word is
    /// refused with the valid ones, and `--settings` needs no `--demo`.
    #[test]
    fn settings_opens_at_the_word_s_section() {
        let app = launched(&["--demo", "--settings", "lists"]);
        let pane = app.settings.as_ref().expect("the settings are open");
        assert_eq!(pane.host.current().id, "lists");
        let err = Launch::parse(&args(&["--settings", "bogus"])).expect_err("unknown section");
        assert!(matches!(err, LaunchError::UnknownValue { flag: "--settings", .. }), "{err:?}");
        assert_eq!(Launch::parse(&args(&["--settings"])), Err(LaunchError::MissingValue("--settings")));
        assert!(Launch::parse(&args(&["--settings", "lists"])).is_ok(), "no --demo needed");
    }

    /// A click in the sidebar that shows the list again (a filter, "New list…") closes the
    /// settings first; folding an account does not.
    #[test]
    fn a_sidebar_click_leaves_the_settings_the_rest_does_not() {
        let mut app = launched(&["--demo"]);
        let _ = app.update(Message::ToggleSettings);
        assert!(app.settings.is_some());
        let _ = app.update(Message::SetFilter(Filter::All));
        assert!(app.settings.is_none(), "a filter in the sidebar shows the list");

        let _ = app.update(Message::ToggleSettings);
        let _ = app.update(Message::ToggleAccount("work".into()));
        assert!(app.settings.is_some(), "folding an account does not leave the settings");
    }

    /// Escape closes a menu or the drawer first, then the settings, and only then the detail.
    #[test]
    fn escape_closes_the_settings_before_the_detail() {
        let mut app = launched(&["--demo"]);
        let _ = app.update(Message::Select(0));
        assert!(app.detail.is_some());
        let _ = app.update(Message::ToggleSettings);
        let _ = app.update(Message::ToggleNav);
        let _ = app.update(Message::Escape);
        assert!(app.menu.is_none() && app.settings.is_some(), "the menu first");
        let _ = app.update(Message::Escape);
        assert!(app.settings.is_none() && app.detail.is_some(), "the settings, the detail stays");
    }

    /// A dialog behind the open settings is out of sight ([`App::window`] draws none while they
    /// cover the content area), so no key reaches it: Escape closes the settings, which is what
    /// can be seen, and the dialog's own keys (1 and 2 of the choice) are off. The dialog comes
    /// back with what it held. Found in the review of #210; the calendar has the same order
    /// (commit 44ee2e2).
    #[test]
    fn no_key_reaches_a_dialog_behind_the_settings() {
        // The core has answered what is installed, so the settings add no look-again tick (#419).
        torro_gui::installed::start_demo();
        let mut app = launched_with_accounts(&["--demo", "--open", "new-list"]);
        assert!(app.new_list.is_some(), "the choice is open");
        let with_choice = app.subscription().units();
        let _ = app.update(Message::ToggleSettings);
        assert!(
            app.settings.is_some() && app.new_list.is_some(),
            "the settings cover the choice, they do not close it"
        );
        assert!(app.subscription().units() < with_choice, "the keys 1 and 2 of the choice are off");
        let _ = app.update(Message::Escape);
        assert!(app.settings.is_none(), "the key acts on what is on screen");
        assert!(app.new_list.is_some(), "and the choice is back");
        let _ = app.update(Message::Escape);
        assert!(app.new_list.is_none(), "the next one closes it");

        // The same for the dialog of a filter list, whose Escape goes through the dialog.
        let mut app = launched_with_accounts(&["--demo", "--open", "filter-new"]);
        assert!(app.filter_dialog.is_some(), "the dialog is open");
        let _ = app.update(Message::ToggleSettings);
        let _ = app.update(Message::Escape);
        assert!(app.settings.is_none() && app.filter_dialog.is_some(), "the settings first, the dialog stays");
        let _ = app.update(Message::Escape);
        assert!(app.filter_dialog.is_none(), "the next one closes it");
    }

    /// A change behind the gear reaches the list at once: when the host reports it stored
    /// ([`Outcome::Changed`]), the window asks for its lists and todos again instead of waiting up
    /// to a minute for the next tick. A change that failed loads nothing.
    #[test]
    fn a_change_in_the_settings_loads_the_lists_again() {
        let mut app = launched(&["--demo"]);
        let _ = app.update(Message::ToggleSettings);
        let fresh = Box::new(Ok(torro_settings_ui::Data::default()));
        let task =
            app.update(Message::SettingsHost(torro_settings_ui::host::Message::Sent { changed: true, result: fresh }));
        assert!(task.units() > 0, "the lists and the appearance are on their way again");
        let failed = Box::new(Err("not connected".to_string()));
        let task =
            app.update(Message::SettingsHost(torro_settings_ui::host::Message::Sent { changed: true, result: failed }));
        assert_eq!(task.units(), 0, "nothing changed, so there is nothing to load");
    }

    /// The loads after a change are the ones a tick does, under the same conditions (found in the
    /// second review of #210). An open detail keeps what it holds while the settings cover it
    /// (task S.20); loading on top of it would drop it – hiding the list of the open task made it
    /// vanish, because a reload without the task in the list clears the detail.
    #[test]
    fn a_change_in_the_settings_leaves_an_open_detail_alone() {
        let mut app = launched(&["--demo"]);
        let _ = app.update(Message::Select(0));
        let _ = app.update(Message::ToggleSettings);
        assert!(app.detail.is_some() && app.settings.is_some(), "the detail is behind the settings");

        let with_detail = app.settings_loads().units();
        app.detail = None;
        let without = app.settings_loads().units();
        assert!(with_detail < without, "the todos wait for the detail: {with_detail} against {without}");
        assert!(with_detail > 0, "the appearance comes either way");

        // What the condition spares the detail: a load whose list no longer holds the open task
        // takes the detail with it.
        let _ = app.update(Message::Select(0));
        assert!(app.detail.is_some());
        let _ = app.update(Message::Loaded(Ok((app.collections.clone(), Vec::new()))));
        assert!(app.detail.is_none(), "a reload without the task closes the detail");
    }

    /// The switch of a list sends exactly `settings.set_collection_shown`; the library's own
    /// tests check the rest of "Calendars" and "Lists".
    #[test]
    fn settings_dispatch_sends_the_switch() {
        let action: torro_settings_ui::Action<()> =
            collections::update(collections::Message::Shown { collection: "a/home".into(), shown: true });
        assert_eq!(
            action,
            torro_settings_ui::Action::send(Request::SetCollectionShown { collection: "a/home".into(), shown: true })
        );
    }
}
