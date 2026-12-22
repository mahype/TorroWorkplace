//! `torroworkplace ui`: the control centre – one place for everything that concerns the
//! whole **suite**: accounts, the keys of programs (API), the MCP clients and their rights, the
//! built-in tools and the MCP servers the suite connects to (section MCP servers, task MA.7),
//! approvals, workspaces, how everything
//! looks, and the general settings. What one app or window shows is set in that window, behind
//! its gear (task S.21): the control centre no longer has pages for the apps, the assistant or
//! the Notification Hub. Concept: `docs/settings.md`, tasks: `docs/tasks/steuerzentrale.md`.
//!
//! A separate Iced process (app id `torro-workplace`) that talks to the daemon over the
//! socket, like the apps do. The shell here owns navigation and the data; each section is a
//! module with the same shape:
//!
//! ```text
//! pub struct State            page-local UI state (Default)
//! pub enum Message            what the page's widgets report
//! pub fn update(&mut State, Message, &Data) -> Action
//! pub fn view<'a>(&'a State, &'a Data) -> Element<'a, Message>
//! pub fn header<'a>(&'a State, &'a Data, SizeClass) -> Header<'a, Message>   (optional)
//! pub fn overlay<'a>(&'a State, &'a Data) -> Option<Element<'a, Message>>      (optional)
//! ```
//!
//! `overlay` is the page's dialog while one is open, built with [`dialog`] or [`confirm`]: the
//! shell lays it over the whole window (sidebar and header included), not just the page area.
//!
//! Pages never talk to the daemon themselves: they return an [`Action`], the shell sends the
//! request and reloads [`Data`].
//!
//! The window is the Linear frame of the suite (`torro_gui::shell`, design skill section 0):
//! wide windows show the sidebar with the sections, "General" at its foot; medium and narrow ones
//! put the sections into a menu at the top left ("Accounts ▾") and the sidebar into a drawer, the
//! same way the calendar and the tasks app do. In wide windows the sidebar collapses to a rail of
//! icons (U.2: panel button or `[`, remembered in `ui.json`); medium windows always show that rail,
//! and the panel button opens the drawer. On macOS the panel button sits in the band right of the
//! traffic lights (U.10), elsewhere at the sidebar's top. No search, no "New" and no settings button
//! (issue #803): the control centre has nothing to search, adds accounts under Accounts and is itself
//! the settings of the suite; "Control centre" is its name in the top row, the window title and the
//! tray. The page sits under a 44-high header bar with
//! its title and actions, flush beside the sidebar and as wide as the content area (issue #464: its
//! rows, lists and columns adapt to the width instead of a cap leaving the sides empty).
//!
//! Mini and strip tiles have no window frame: [`glance`] shows the status instead (design skill,
//! section 6).
//!
//! The pages are settings pages: `widgets::group`s of rows built with [`setting_row`] (design
//! skill, section 5), rows that open a page through [`pressable`] with a [`chevron`].
//!
//! The app catalog ([`apps`], issue #411) stands on Overview below its parts since issue #803: what
//! is installed, what is new and what is missing; "Update all" sits in Overview's header. Its jobs run in a small window of their own, `torroworkplace ui --app-job=…`
//! ([`app_job`]), which this window starts once the core answered with the job.
//!
//! One control centre per person (issue #279, [`torro_gui::instance`]): a second `torroworkplace ui`
//! brings the running window to the front and ends. A start with a target – a page (`--section`), the
//! setup (`--setup`, `--setup-if-open`, `--step`) –, the template dialog (`--template`) and the demo
//! open a window of their own as before ([`instance_of`]), since the running one cannot be told to
//! switch its page.
//!
//! `TORRO_TIMING=1` writes when the window first draws, when the first data came, how long each
//! load took and every `update` or `view` that takes a frame or longer ([`torro_core::timing`],
//! issue #206), measured by [`timed_update`] and [`timed_view`].

mod accounts;
mod agent_wizard;
mod api;
// The window of an app job (issue #411): installing, updating, uninstalling step by step.
mod app_job;
// The app catalog (issue #411).
mod approvals;
mod apps;
// MCP servers (task MA.7): the built-in tools, the catalog of MCP servers and one's own.
mod connections;
mod general;
mod glance;
mod launch;
mod mcp;
mod overview;
mod setup;
// The dialog of a workspace template (task WS.6): over the window and as a window of its own.
mod template_form;
mod workspaces;

use std::collections::HashMap;
use std::time::{Duration, Instant};

use iced::theme::Mode;
use iced::widget::text::Wrapping;
use iced::widget::{column, container, responsive, row, rule, scrollable, stack, svg};
use iced::{Alignment, Element, Fill, Length, Padding, Size, Subscription, Task, Theme};
use torro_core::AppId;
use torro_core::design::{Part, Selection};
use torro_core::i18n::tr;
use torro_core::settings::{Settings, SetupState};
use torro_core::timing;
use torro_gui::design::{self, Chosen, Follow, Forced};
use torro_gui::icon::{self, Icon};
use torro_gui::layout::{self, SizeClass};
use torro_gui::shell::{self, Cover, SidebarMode, Surface, TitleButtons, TopRow};
use torro_gui::shots::{RunError, Shots};
use torro_gui::split::{self, Limits, Split, SplitEvent};
use torro_gui::theme::{self, Appearance, palette, size, space};
use torro_gui::ui_state::{self, UiState};
use torro_gui::widgets::{self, Align, Anchor, MenuItem, MenuSection, Placement, Trail};
use torro_gui::zoom::{self, Zoom};
use torro_gui::{style, typo};
use torro_inbox::SourceInfo;
use torro_ipc::{AccountInfo, AppInfo, ApprovalInfo, ClientInfo, Request, Response, Status, client};
use torro_pim::Collection;
use torro_setups::TemplateSummary;

pub use launch::{ClientTarget, Launch, Open};
// The add-account dialog and the sign-ins live with the account pages in the settings library
// (issue #410); the setup uses them too.
use accounts::{connect, wizard};

/// The sections in sidebar order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Section {
    /// The state of the suite and, below it, the app catalog (issue #411, since issue #803 no section of
    /// its own): every app of the suite with its version, installing, updating and uninstalling, and its
    /// switch. `--section apps` opens it too.
    Overview,
    Accounts,
    Ai,
    /// "API clients": programs that use Torro Workplace with a key, and the keys with their rights
    /// (task S.35).
    Api,
    /// Agents and apps that use Torro Workplace through MCP: the command, the clients
    /// with their rights and their hooks (task S.35). `--section agents` opens it too.
    Mcp,
    /// What the suite runs for its clients beyond its own commands: the built-in tools (moved here
    /// from the assistant), the catalog of MCP servers and one's own (task MA.7).
    Connections,
    /// What agents wait for and what was decided (task A.8).
    Approvals,
    Workspaces,
    /// Light or dark, the design pack and the zoom of all apps (task S.14). Opened directly with
    /// `torroworkplace ui --section appearance`.
    Appearance,
    /// What loads from other providers in Chat and Mail, for the whole suite (issue #672,
    /// [`torro_settings_ui::privacy`]). `--section privacy`.
    Privacy,
    General,
}

impl Section {
    pub const ALL: [Section; 11] = [
        Section::Overview,
        Section::Accounts,
        Section::Ai,
        Section::Api,
        Section::Mcp,
        Section::Connections,
        Section::Approvals,
        Section::Workspaces,
        Section::Appearance,
        Section::Privacy,
        Section::General,
    ];

    /// The sections at the top of the sidebar; [`Section::General`] sits at its foot, where Linear
    /// keeps "Settings".
    fn nav() -> impl Iterator<Item = Section> {
        Section::ALL.into_iter().filter(|&section| section != Section::General)
    }

    pub fn label(self) -> &'static str {
        match self {
            Section::Overview => tr("Overview"),
            Section::Accounts => tr("Accounts"),
            Section::Ai => tr("AI"),
            Section::Api => tr("API clients"),
            // Who uses the suite through MCP (its clients), and the MCP servers the suite uses itself;
            // the words of `--section` stay `mcp` and `connections`, so calls keep working.
            Section::Mcp => tr("MCP clients"),
            Section::Connections => tr("MCP servers"),
            Section::Approvals => tr("Approvals"),
            Section::Workspaces => tr("Workspaces"),
            Section::Appearance => tr("Appearance"),
            Section::Privacy => tr("Privacy"),
            Section::General => tr("General"),
        }
    }

    /// The icon in the sidebar, the section menu and the header title.
    fn icon(self) -> Icon {
        match self {
            Section::Overview => Icon::LayoutGrid,
            Section::Accounts => Icon::Cloud,
            Section::Ai => Icon::Sparkles,
            // Code: programs that call Torro Workplace.
            Section::Api => Icon::Code,
            // A link: clients connected to Torro Workplace. Not the sparkles, which stand for AI in
            // the suite, nor a robot, which it has not.
            Section::Mcp => Icon::Link,
            // A screen: what runs for the suite on this computer – its own tools and the MCP servers it
            // starts. Its outline (a screen on a stand) stands apart from the clients' link and from the
            // grid of Overview next to them in the rail; the suite has no server or plug icon.
            Section::Connections => Icon::Monitor,
            // A person who confirms: the agent asks, the person decides.
            Section::Approvals => Icon::UserCheck,
            Section::Workspaces => Icon::Layers,
            // Light and dark: the suite has no palette icon; the sun stands for how it looks.
            Section::Appearance => Icon::Sun,
            // An eye struck through: what others may not see of the person.
            Section::Privacy => Icon::EyeOff,
            // The settings of the suite: the sliders, as every app's settings button (issue #459).
            Section::General => shell::SETTINGS_ICON,
        }
    }

    /// The word for `--section`.
    pub fn arg(self) -> &'static str {
        match self {
            Section::Overview => "overview",
            Section::Accounts => "accounts",
            Section::Ai => "ai",
            Section::Api => "api",
            Section::Mcp => "mcp",
            Section::Connections => "connections",
            Section::Approvals => "approvals",
            Section::Workspaces => "workspaces",
            Section::Appearance => "appearance",
            Section::Privacy => torro_settings_ui::suite::PRIVACY,
            Section::General => "general",
        }
    }

    /// `--section accounts` and friends, and the words of the pages that moved: `inbox` (task S.21)
    /// now means General, `agents` (task S.35) MCP; `apps`, General from task S.21 on and the app
    /// catalog since issue #411, is Overview since issue #803, where the catalog stands now. Programs
    /// out there keep working; `assistant` and `bot:<id>` are read apart ([`Launch::parse`]), since they bring the
    /// assistant's window to the front.
    pub fn from_arg(arg: &str) -> Option<Section> {
        match arg {
            "inbox" => Some(Section::General),
            "agents" => Some(Section::Mcp),
            "apps" => Some(Section::Overview),
            arg => Section::ALL.into_iter().find(|section| section.arg() == arg),
        }
    }
}

/// Everything the pages show, loaded from the daemon.
#[derive(Debug, Clone, Default)]
pub struct Data {
    pub status: Option<Status>,
    pub accounts: Vec<AccountInfo>,
    pub templates: Vec<TemplateSummary>,
    pub settings: Settings,
    /// The suite's apps as the core reports them; `None` until the first answer.
    pub apps: Option<Vec<AppInfo>>,
    /// The approvals of the last day (`approvals.list_approvals`), open and decided, newest first.
    pub approvals: Vec<ApprovalInfo>,
    /// Every client with its rights (`clients.list_clients`), never with keys: API shows the keys
    /// of programs, MCP the MCP clients and their hooks.
    pub clients: Vec<ClientInfo>,
    /// Every calendar (`calendar.list_calendars`; the app key sees hidden ones too), for the
    /// selections of a client's rights.
    pub calendars: Vec<Collection>,
    /// Every task list, GitHub filter lists included (`tasks.list_lists`), for the selections of a
    /// client's rights.
    pub task_lists: Vec<Collection>,
    /// Every address book, the hidden ones too (`contacts.list_address_books`), for the selections of
    /// a client's rights and the count on an account's page.
    pub address_books: Vec<torro_contacts::AddressBook>,
    /// The inbox sources with entries or muted (`inbox.list_sources`), for the selections of a
    /// client's rights.
    pub sources: Vec<SourceInfo>,
    /// The assistant's own tools (`tools.list_tools`, task WZ.7), for the selections of a client's
    /// rights; none from a core without tools.
    pub tools: Vec<torro_ipc::tools::ToolInfo>,
    /// The engines the assistant answers with (`assistant.list_engines`), for the AI account a new
    /// chat starts with in the first-run setup (issue #131). What a new chat starts with outside
    /// the setup is set in the assistant's own window (task S.17).
    pub engines: Vec<torro_ipc::assistant::Engine>,
    /// Decision models available during the first-run AI step, paired with their AI account.
    pub ai_models: Vec<(String, torro_core::ai::AiModel)>,
    /// AI accounts whose models were checked, including accounts with no suitable model.
    pub ai_models_from: Vec<String>,
    /// The screens the window manager has (`workspaces.list_screens`, task WS.6), for Workspaces and
    /// where a template loads at login; empty without a window manager.
    pub screens: Vec<torro_ipc::ScreenInfo>,
    /// The MCP servers installed (`extensions.list_extensions`, task MA.7), or why they could not be
    /// listed: MCP servers shows that in its group.
    pub extensions: connections::Listing<torro_ipc::extensions::ExtensionInfo>,
    /// The core's built-in catalog of MCP servers (`extensions.list_catalog`), with what each needs
    /// that is missing on this computer, or why it could not be listed.
    pub catalog: connections::Listing<torro_ipc::extensions::CatalogEntry>,
    /// The web search providers (`tools.list_search_providers`, task WEB.7) for MCP servers' built-in tools, in
    /// the order the core asks them; only loaded while that section is open, since listing them asks the system
    /// keychain whether their keys are stored.
    pub search_providers: Vec<torro_ipc::web::SearchProviderInfo>,
    /// The preview providers per kind of file (`extensions.list_preview_providers`, issue #791) for MCP servers ›
    /// File previews, or why they could not be listed; only loaded while that section is open, like the search
    /// providers.
    pub previews: connections::previews::Previews,
    /// The app catalog (`apps.list_catalog`, issue #411) and the job that runs, loaded apart from
    /// the rest ([`load_app_catalog`]): the core reads what is installed for it each time.
    pub app_catalog: apps::Loaded,
    /// How much map data this device keeps (`settings.maps_status`, issue #355); asked only while
    /// General is open, since it counts the tiles on disk.
    pub maps_status: Option<torro_ipc::MapsStatus>,
    /// Why the last load failed (daemon not running, …).
    pub error: Option<String>,
}

/// What a page wants the shell to do.
#[derive(Debug, Clone)]
pub enum Action {
    None,
    /// Send this request to the daemon, then reload.
    Send(Request),
    /// A client wizard request: route only to its originating instance and request, not `Sent`.
    AskWizard(agent_wizard::Asked, Request),
    /// Send this request for the page Workspaces (issue #243) and hand the answer back to that page
    /// only, with what it was for ([`workspaces::Asked`]), so it never takes the answer to another of
    /// its requests for this one. The answer comes as the core gave it: a refusal stays a
    /// `Response::Error` with its code, so the template dialog can tell `busy` from `not-found`
    /// ([`template_form::refusal`]). Then reload, as for [`Action::Send`].
    Ask(workspaces::Asked, Request),
    /// Send this request for MCP servers' search providers and hand the answer
    /// to the one that asked only ([`connections::checked`]): the check of a new SearXNG
    /// address (task WEB.7), so the refusal of another request that runs beside it is never shown as the check's
    /// reason. Then reload, as for [`Action::Send`].
    CheckAddress(Request),
    /// Send these requests to the daemon, then reload: for the one place where a change is two
    /// requests (the setup's mail source, task S.21). They are independent of each other, so they
    /// go at once.
    SendAll(Vec<Request>),
    /// Open a web page in the browser.
    OpenUrl(String),
    /// Jump to another section.
    Select(Section),
    /// Zoom every window of the suite one step (Appearance › Zoom). Goes through the window's own
    /// zoom, so it applies at once and, with `--demo`, stays in the process.
    Zoom(zoom::Step),
    /// Give the keyboard focus to the text field with this id (the search field of the font's dropdown
    /// as it opens, issue #299; the first field marked wrong in the form of a server of one's own,
    /// #302).
    Focus(iced::widget::Id),
    /// Scroll the page until the container with this id stands 16 below the header bar (issue #1054, "Go to
    /// {type}" of the file previews). Nothing happens when it is not on the page.
    ScrollTo(iced::widget::Id),
    /// Put this text on the clipboard (a new key, task A.6).
    Copy(String),
    /// Find, connect or disconnect a coding agent's MCP entry or hooks (task A.7), or read the
    /// hook notes, on a blocking thread; the outcome goes to MCP. The demo answers it itself and
    /// touches nothing.
    Setup(crate::client_setup::Job),
    /// List the designs, fonts and colour schemes (`settings.list_designs`, `list_fonts`,
    /// `list_color_schemes`) for Appearance, each part read from its folder for its sample
    /// ([`suite::Entry`]). The demo lists its samples ([`suite::demo_looks`]).
    ListLooks,
    /// Draw with the design, font or colour scheme of this id (Appearance, task L.23): this window
    /// at once, then saved (`settings.set_setting design | font | color_scheme`), which the other
    /// windows follow within two seconds. The other two parts stay. The demo only draws, with its
    /// sample.
    Choose(Part, String),
    /// Open the folder of a part in the system's file manager, created first with its examples if it
    /// is missing ([`suite::folder`]). A local action without a request (`docs/api.md`, footnote
    /// 9). The demo opens nothing.
    OpenFolder(Part),
    /// Open the first-run setup at its first step (task W.9): "Continue setup" on the overview,
    /// "Run setup again" under General.
    OpenSetup,
    /// Open the system's chooser for the PDF tool's folder or a template's logo (MCP servers,
    /// task MA.7) and hand what was chosen back as [`connections::Message::Picked`]. The demo opens
    /// nothing.
    Pick(connections::Chooser),
    /// Load everything again now, as the timer does: "Retry" in a group whose list failed.
    Reload,
    /// Send this request for MCP servers (task MA.8) and hand the answer back to that section
    /// only, with what it was for ([`connections::Asked`]), as the core gave it: a refusal stays a
    /// `Response::Error` with its code, so the install dialog and a server's page show their
    /// outcome themselves ([`connections::answered`]). Then reload, as for [`Action::Send`]. The
    /// demo answers from [`launch::demo_answer`].
    AskConnections(connections::Asked, Request),
    /// Send these requests for the AI section's group "Models" (issue #325, task MW.8) and hand each
    /// answer back to it only, with what it was for ([`accounts::Asked`], [`accounts::ai_answered`]), as
    /// the core gave it: a refusal stays a `Response::Error`, so a step of "Use suggestion" that fails
    /// stops its chain instead of becoming the notice. They go at once; after an answer that may have
    /// changed the settings ([`accounts::Asked::changes`]) the shell reloads. The demo answers from
    /// [`launch::demo_answer`].
    AskAi(Vec<(accounts::Asked, Request)>),
    /// "Retry" of the failing sign-in of the mail account with this id (issue #1030): send
    /// `accounts.retry_mail_sign_in` and hand the answer, as the core gave it, back to
    /// [`accounts::retried`] only ([`Message::SignInRetried`]), then reload; the button turns until that
    /// load is here ([`Message::RetryListed`]). The demo answers from
    /// [`launch::demo_answer`].
    RetrySignIn(String),
    /// Ask the core to check GitHub for new releases (`apps.check_updates`, issue #411) and hand the
    /// catalog it answers with to the app catalog on Overview ([`apps::checked`]). The demo answers with its own.
    CheckApps,
    /// Start an app job (`apps.install_app`, `apps.update_apps`) and open its window once the core
    /// answered with it ([`apps::started`]); a refusal is the notice in words for people. The demo
    /// starts nothing.
    StartAppJob(Request),
    /// Open the window of an app job (`torroworkplace ui --app-job=…`, [`app_job::open`]): a local
    /// start of this program, which sends the requests itself. The demo opens nothing.
    AppWindow(app_job::Target),
    /// Show where an app lies in the system's file manager ([`apps::reveal`]): a local action without
    /// a request, as [`Action::OpenFolder`]. The demo opens nothing.
    Reveal(AppId, Option<String>),
}

/// What a page puts into the header bar next to the section title. A page module builds it in an
/// optional `pub fn header<'a>(&'a State, &'a Data, SizeClass) -> Header<'a, Message>`; pages
/// without one get [`Header::default`] (just the title).
pub struct Header<'a, M> {
    /// A page below the section that is open now (one account's detail): its name follows the
    /// section title ("Accounts › cloud.example.org", only the name in medium and narrow) and a
    /// back button in front of it sends the message. `None` on the section's own page.
    pub sub_page: Option<(String, M)>,
    /// The page's actions at the right of the bar, left to right; at most one primary button
    /// ("Add account"). Text buttons from `torro_gui::widgets::text_button`; in the narrow and
    /// mini layouts icon-only ones (`widgets::compact_button`) so the section menu keeps its room.
    pub actions: Vec<Element<'a, M>>,
}

impl<M> Default for Header<'_, M> {
    fn default() -> Self {
        Self { sub_page: None, actions: Vec::new() }
    }
}

impl<'a, M: 'a> Header<'a, M> {
    /// The same header with the page's messages wrapped in the shell's (`Message::Accounts`).
    fn map<N: 'a>(self, wrap: fn(M) -> N) -> Header<'a, N> {
        Header {
            sub_page: self.sub_page.map(|(name, back)| (name, wrap(back))),
            actions: self.actions.into_iter().map(|action| action.map(wrap)).collect(),
        }
    }
}

/// The open menu of the window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Menu {
    /// The section menu in the header of the medium and narrow layouts.
    Nav,
}

pub struct Ui {
    /// The start parameters: `--demo` keeps the window off the socket for good, `--appearance`
    /// beats the stored appearance.
    launch: Launch,
    section: Section,
    /// The menu that is open, if any.
    menu: Option<Menu>,
    /// Medium and narrow: the sidebar drawer is open.
    drawer: bool,
    /// The sidebar the user chose for the wide layout, kept in `ui.json`.
    sidebar: SidebarMode,
    /// The width the person dragged the expanded sidebar to (issue #604), kept in `ui.json`.
    side: Split,
    /// The window size, for the size class in `update` (the panel button and `[` act on the stored
    /// choice only in the wide layout). `view` lays out with the size `responsive` hands over.
    size: Size,
    /// The core has answered at least once (successfully or not); until then the page shows the
    /// loading state instead of empty lists.
    loaded: bool,
    /// Until the core answered at the start ([`Message::CoreReady`], issue #206): the timer waits too,
    /// so it cannot show an error for a core that is still starting.
    waiting: bool,
    /// The desktop's light/dark preference, for the appearance "System".
    system_mode: Mode,
    /// The stored appearance. Kept apart from `data` so a core that does not answer for a moment
    /// (an empty `Data`) does not flip the colours.
    appearance: Appearance,
    /// The suite-wide zoom (Ctrl + Plus / Minus / 0 and Appearance › Zoom), the factor of the whole
    /// window. `data.settings.zoom` follows it, so the Appearance page shows the level the window
    /// uses, also while a change is being saved.
    zoom: Zoom,
    /// Follows the design, font and colour scheme of `data.settings` (tasks L.3, L.23): the page
    /// reloads the settings, so the look comes with them instead of a request of its own.
    design: Follow,
    /// The parts chosen on the Appearance page while their saving is on its way (tasks L.4, L.23),
    /// laid over every reload like `--design` is: a reload that left before the save still carries
    /// the old one; it must not switch back. A part leaves once a reload carries it.
    pending_look: Forced,
    data: Data,
    /// The last failed request, kept across reloads until the next success or section change.
    notice: Option<String>,
    overview: overview::State,
    accounts: accounts::State,
    workspaces: workspaces::State,
    api: api::State,
    mcp: mcp::State,
    connections: connections::State,
    approvals: approvals::State,
    general: general::State,
    apps: apps::State,
    /// When the app catalog last came ([`Message::AppCatalog`]): asked for again after
    /// [`CATALOG_ON_OVERVIEW`] while Overview shows it, else after [`CATALOG_EVERY`].
    catalog_at: Option<Instant>,
    /// The stored map data is to be asked for with the next reload (issue #355): when General opens and
    /// after "Clear", not with every tick, since the core counts the tiles on disk for it.
    maps_due: std::cell::Cell<bool>,
    /// What loads the pages' data from the core ([`load`]): a test puts one here that answers without a
    /// core, so the way a reload's answer goes can be followed through `update` ([`Message::RetryListed`]).
    loader: fn(bool, bool, Option<MailDeciderCache>) -> Task<Message>,
    /// The first-run setup while it is open (task W.4): it takes the window instead of the
    /// sections.
    setup: Option<setup::State>,
    /// What `--section assistant` or `--section bot:<id>` still waits for: the assistant's window
    /// comes to the front ([`ClientTarget::request`]) once the core answers ([`Message::CoreReady`]),
    /// which starts it. The demo sends nothing, so it never waits.
    target: Option<ClientTarget>,
}

#[derive(Debug, Clone)]
pub enum Message {
    WizardNavigate(agent_wizard::Navigation),
    /// The free top row (or the band of a window without it) was pressed: drag the window (see
    /// [`shell::TopRow`], [`shell::titlebar`]).
    DragWindow,
    /// Another `torroworkplace ui` asked for this window (issue #279, [`torro_gui::instance`]): bring
    /// it to the front.
    Raise,
    /// The core answered at the start, or did not within `CORE_START_WAIT` (issue #206): the first
    /// load follows either way.
    CoreReady,
    Select(Section),
    /// Open or close a menu.
    ToggleMenu(Menu),
    /// Close the open menu and the drawer (a click next to them).
    CloseMenu,
    /// Open or close the sidebar drawer (medium and narrow).
    ToggleDrawer,
    /// The panel button at the top of the sidebar, or `[`: collapses or expands the sidebar (wide),
    /// opens or closes the drawer (medium, narrow).
    ToggleSidebar,
    /// The view state stored in `ui.json`, loaded at start.
    UiState(UiState),
    /// The handle at the edge of the expanded sidebar (issue #604).
    SidebarWidth(SplitEvent),
    /// The widths stored in `ui.json`, loaded at start: the sidebar's and the providers' column's.
    StoredWidths(HashMap<String, f32>),
    /// The window has this size (at start and after every resize).
    Resized(Size),
    Loaded(Box<Data>),
    Sent(Result<Response, String>),
    WizardAnswered(agent_wizard::Asked, Result<Response, String>),
    /// The answer to an [`Action::Ask`], with what it was for; `Err` only when no answer came.
    Answered(workspaces::Asked, Result<Response, String>),
    /// The answer to an [`Action::AskConnections`], with what it was for; `Err` only when no answer
    /// came.
    ConnectionsAnswered(connections::Asked, Result<Response, String>),
    /// The answer to one request of an [`Action::AskAi`], with what it was for; `Err` only when no answer
    /// came.
    AiAnswered(accounts::Asked, Result<Response, String>),
    /// The answer to an [`Action::RetrySignIn`] of the mail account with this id; `Err` only when no answer
    /// came.
    SignInRetried(String, Result<Response, String>),
    /// The data of the load started after the answer to "Retry" (issue #1030): it ends the turning of the
    /// button ([`accounts::retry_listed`]), then goes on as [`Message::Loaded`]. A load started before the
    /// answer does not know the try's outcome, so its data leaves the button turning.
    RetryListed(Box<Data>),
    /// The catalog of MCP servers (`extensions.list_catalog`), asked for only while the section MCP servers is
    /// open ([`Ui::reload`]): the core looks for programs on disk for it each time.
    Catalog(connections::Listing<torro_ipc::extensions::CatalogEntry>),
    /// The answer to an [`Action::CheckAddress`], as [`Message::Sent`] has it.
    Checked(Result<Response, String>),
    /// The desktop's light/dark preference (once at start, then whenever it changes).
    SystemMode(Mode),
    /// Reload everything (every few seconds, and "Retry" when the core does not answer).
    Tick,
    /// The zoom keys, the stored zoom and its badge.
    Zoom(zoom::Message),
    /// The fonts of a new font are loaded.
    Design(design::Message),
    /// The designs, fonts and colour schemes for Appearance ([`Action::ListLooks`]).
    Looks(Box<suite::Lists>),
    /// Escape: close the open menu, or else whatever dialog the current page has open.
    Escape,
    /// Enter outside a text field: the setup's primary button.
    Enter,
    /// The first-run setup.
    Setup(setup::Message),
    Overview(overview::Message),
    Accounts(accounts::Message),
    Workspaces(workspaces::Message),
    Api(api::Message),
    Mcp(mcp::Message),
    Connections(connections::Message),
    Approvals(approvals::Message),
    General(general::Message),
    /// Settings › Privacy (issue #672): one change, sent at once.
    Privacy(torro_settings_ui::privacy::Message),
    Apps(apps::Message),
    /// The app catalog and its running job ([`load_app_catalog`]).
    AppCatalog(Box<apps::Loaded>),
    /// The answer to `apps.check_updates` ([`Action::CheckApps`]).
    AppsChecked(Result<Response, String>),
    /// The answer to the request that starts an app job ([`Action::StartAppJob`]), as the core gave it.
    AppJobStarted(Result<Response, String>),
}

/// Runs the control centre with the start parameters of `torroworkplace ui` ([`Launch::parse`]).
/// Demo mode does not start the core either. `--template=<id>` runs only that template's dialog in
/// a window of its own ([`template_form::run`]). With `shots` the window's pictures instead
/// ([`torro_gui::shots::run`]).
pub fn run(launch: Launch, shots: Option<&Shots>) -> Result<(), RunError> {
    if launch.template.is_some() {
        return template_form::run(launch, shots);
    }
    // The window of an app job (issue #411), also its demo states.
    if launch.app_job.is_some() || launch.open.is_some_and(Open::is_app_job) {
        return app_job::run(launch, shots);
    }
    // Before the core is started: a second start only brings the first window to the front.
    if let Some(app) = instance_of(&launch)
        && torro_gui::instance::claim(app) == torro_gui::instance::Claim::Shown
    {
        return Ok(());
    }
    let socket = torro_ipc::socket_path().filter(|_| !launch.demo);
    if let Some(socket) = &socket {
        torro_gui::source::ensure_core(socket);
    }
    // Before the settings load the fonts: the first frame is drawn with the chosen design.
    design::start(socket.as_deref(), &launch.forced());
    let application = iced::application(move || Ui::new(launch.clone()), timed_update, timed_view)
        .settings(torro_gui::settings())
        .title(|ui: &Ui| {
            let page = if ui.setup.is_some() { tr("Setup") } else { ui.section.label() };
            format!("{} · {page}", tr("Control centre"))
        })
        .theme(Ui::theme)
        .scale_factor(|ui: &Ui| ui.zoom.factor())
        .subscription(Ui::subscription)
        .window(torro_gui::window(AppId::WORKPLACE));
    torro_gui::shots::run(application, shots)
}

/// The kind of window whose single instance this start is ([`torro_gui::instance::claim`], issue
/// #279): the control centre's for a plain `torroworkplace ui`. `None` for a start with a target, which
/// opens a window of its own, since the instance channel only knows `show` and a running control centre
/// would stay on its page: a page (`--section accounts`, also `assistant` and `bot:<id>`), the setup
/// (`--setup`, `--setup-if-open`, `--step`), the template dialog (`--template`); and for the demo, which
/// the visual checks start next to the real window. `--section overview` asks for the page a plain
/// start shows and counts as plain; `--section apps` opens a window of its own on Overview, as the
/// section Apps did before issue #803.
fn instance_of(launch: &Launch) -> Option<AppId> {
    let target = launch.section != Section::Overview
        || launch.catalog
        || launch.client.is_some()
        || launch.setup.is_some()
        || launch.setup_if_open
        || launch.template.is_some()
        || launch.app_job.is_some();
    (!target && !launch.demo).then_some(AppId::WORKPLACE)
}

/// [`Ui::update`], timed: the first data without error marks "first data", a slow update is
/// written.
fn timed_update(ui: &mut Ui, message: Message) -> Task<Message> {
    if matches!(&message, Message::Loaded(data) if data.error.is_none()) {
        timing::once("first data");
    }
    let started = Instant::now();
    let task = ui.update(message);
    timing::slow("update", started);
    task
}

/// [`Ui::view`], timed: the first call marks "first frame", a slow one is written.
fn timed_view(ui: &Ui) -> Element<'_, Message> {
    let started = Instant::now();
    let element = ui.view();
    timing::once("first frame");
    timing::slow("view", started);
    element
}

impl Ui {
    fn new(launch: Launch) -> (Ui, Task<Message>) {
        let (open, demo) = (launch.open, launch.demo);
        let mut ui = Ui {
            section: launch.section,
            launch,
            menu: None,
            drawer: false,
            sidebar: SidebarMode::default(),
            side: Split::default(),
            size: torro_gui::window(AppId::WORKPLACE).size,
            loaded: false,
            // The demo and a start without home directory load at once, nothing to wait for.
            waiting: !demo && torro_ipc::socket_path().is_some(),
            system_mode: Mode::None,
            appearance: Appearance::System,
            // The demo keeps the zoom in the process, like everything else it changes.
            zoom: Zoom::new(torro_ipc::socket_path().filter(|_| !demo)),
            // Fed by the reloads, so it asks the core nothing itself.
            design: Follow::new(None),
            pending_look: Forced::default(),
            data: Data::default(),
            notice: None,
            overview: overview::State::default(),
            accounts: accounts::State::default(),
            workspaces: workspaces::State::default(),
            api: api::State::default(),
            mcp: mcp::State::default(),
            connections: connections::State::default(),
            approvals: approvals::State::default(),
            general: general::State::default(),
            apps: apps::State::default(),
            catalog_at: None,
            // The first reload asks if the window opens on General (`ui --section general`).
            maps_due: std::cell::Cell::new(true),
            loader: load,
            setup: None,
            target: None,
        };
        if demo {
            // No service to ask: the sample data is there from the first frame.
            ui.data = launch::demo_data();
            ui.appearance = ui.data.settings.appearance;
            // The check marks of Appearance at the parts `--design`, `--font`, `--color-scheme` draw with.
            let forced = ui.launch.forced().over(Chosen::of(&ui.data.settings));
            let settings = &mut ui.data.settings;
            (settings.design, settings.font, settings.color_scheme) = (forced.design, forced.font, forced.color_scheme);
            ui.loaded = true;
        }
        if let Some(step) = ui.launch.setup.filter(|_| !ui.launch.setup_if_open || demo) {
            // The demo knows its settings at once; `--setup-if-open` without it waits for them.
            let open = !ui.launch.setup_if_open || ui.data.settings.setup.state != SetupState::Done;
            if open {
                ui.setup = Some(setup::State::new(step, &ui.data.settings));
            }
        }
        let jump = match open {
            Some(open) => ui.open(open),
            None => Task::none(),
        };
        // `--section assistant` and `--section bot:<id>` bring the assistant's window to the front
        // once the core answers (task S.35); the demo starts nothing.
        ui.target = ui.launch.client.clone().filter(|_| !demo);
        // A start on the Appearance page lists the parts, as opening it does.
        // So does a start on the setup's point Appearance (issue #326).
        let on_looks = ui.section == Section::Appearance
            || ui.setup.as_ref().is_some_and(|setup| setup.step() == setup::Step::Appearance);
        let designs = match on_looks && suite::unlisted(&ui.general.suite) {
            true => ui.perform(Action::ListLooks),
            false => Task::none(),
        };
        // The demo's start on Accounts asks for TorroMail's accounts as opening it does, its start
        // on MCP reads the hook notes; with a service the first load does (it waits for the core).
        let import = match demo && ui.section == Section::Accounts && accounts::unlisted(&ui.accounts) {
            true => {
                let ask = accounts::act(accounts::opened(&mut ui.accounts));
                ui.perform(ask)
            }
            false => Task::none(),
        };
        let hooks = match demo && ui.section == Section::Mcp && ui.mcp.notes.is_none() {
            true => ui.perform(mcp::opened()),
            false => Task::none(),
        };
        // The demo's start on AI asks for the suggestion and the models as choosing it does (task MW.8).
        let slots = match demo && ui.section == Section::Ai {
            true => {
                let ask = accounts::act(accounts::ai_shown(&mut ui.accounts, &ui.data));
                ui.perform(ask)
            }
            false => Task::none(),
        };
        // The size, and the traffic lights onto the title band's line (U.11).
        let size = Task::batch([
            iced::window::latest().and_then(iced::window::size).map(Message::Resized),
            torro_gui::place_traffic_lights(),
        ]);
        let task = Task::batch([
            ui.first_load(),
            ui.zoom.fetch().map(Message::Zoom),
            iced::system::theme().map(Message::SystemMode),
            ui_state::load_task(AppId::WORKPLACE).map(Message::UiState),
            // The demo reads no widths of the user's: its pictures stay the same.
            if ui.launch.demo {
                Task::none()
            } else {
                ui_state::load_splits_task(AppId::WORKPLACE).map(Message::StoredWidths)
            },
            size,
            designs,
            import,
            hooks,
            slots,
            jump,
        ]);
        (ui, task)
    }

    /// Goes to the state `--open` asks for, the way a click would: through the pages' messages. Their tasks are
    /// dropped, so a picture shows no focus or request of a message; only the jump of "Go to" comes back, which the
    /// state is about (issue #1054).
    fn open(&mut self, open: Open) -> Task<Message> {
        let first_account = accounts::listed(&self.data.accounts).next().map(|account| account.id.clone());
        let first_template = self.data.templates.first().map(|template| template.id.clone());
        let messages = match open {
            Open::Menu => {
                self.menu = Some(Menu::Nav);
                vec![]
            }
            Open::Drawer => {
                self.drawer = true;
                vec![]
            }
            Open::AccountsEmpty => {
                self.data.accounts.clear();
                vec![Message::Select(Section::Accounts)]
            }
            Open::AccountsAi => {
                vec![Message::Select(Section::Ai)]
            }
            Open::WizardNextcloud => vec![
                Message::Select(Section::Accounts),
                Message::Accounts(accounts::Message::Add(wizard::Provider::Nextcloud)),
            ],
            Open::WizardGithub | Open::WizardToken => {
                let mut messages = vec![
                    Message::Select(Section::Accounts),
                    Message::Accounts(accounts::Message::Add(wizard::Provider::GitHub)),
                ];
                if open == Open::WizardToken {
                    messages.push(Message::Accounts(accounts::Message::Wizard(wizard::Message::PasteToken)));
                }
                messages
            }
            // The dialog opens where the demo state starts (task S.30): at a group's "Add" or at
            // "Import from TorroMail…".
            Open::WizardMail(demo) | Open::WizardAi(demo) => {
                if matches!(demo, wizard::Demo::AiCloud(_)) {
                    self.data.settings.ai_slots = Default::default();
                    self.data.settings.ai_assignments.clear();
                }
                let start = match demo.start() {
                    wizard::Start::At(provider) => accounts::Message::Add(provider),
                    wizard::Start::TorroMail => accounts::Message::ImportTorroMail,
                };
                let section = if matches!(open, Open::WizardAi(_)) { Section::Ai } else { Section::Accounts };
                let mut messages = vec![Message::Select(section), Message::Accounts(start)];
                messages.extend(
                    wizard::demo_messages(demo)
                        .into_iter()
                        .map(|message| Message::Accounts(accounts::Message::Wizard(message))),
                );
                messages
            }
            Open::ChangePassword => {
                let caldav = accounts::listed(&self.data.accounts).find(|account| account.kind == "caldav");
                let mut messages = vec![Message::Select(Section::Accounts)];
                if let Some(account) = caldav {
                    messages.push(Message::Accounts(accounts::Message::Open(account.id.clone())));
                    messages.push(Message::Accounts(accounts::Message::ChangePassword));
                }
                messages
            }
            Open::AiDetail => {
                let ai =
                    accounts::listed(&self.data.accounts).find(|account| account.id == accounts::demo::DEMO_NETWORK);
                let mut messages = vec![Message::Select(Section::Ai)];
                messages.extend(ai.map(|account| Message::Accounts(accounts::Message::Open(account.id.clone()))));
                messages
            }
            Open::GithubDetail => {
                let github = accounts::listed(&self.data.accounts).find(|account| account.kind == "github");
                let mut messages = vec![Message::Select(Section::Accounts)];
                messages.extend(github.map(|account| Message::Accounts(accounts::Message::Open(account.id.clone()))));
                messages
            }
            Open::NtfyDetail | Open::NtfyTopic | Open::NtfyLogin => {
                let ntfy = accounts::listed(&self.data.accounts).find(|account| account.kind == "ntfy");
                let mut messages = vec![Message::Select(Section::Accounts)];
                if let Some(account) = ntfy {
                    messages.push(Message::Accounts(accounts::Message::Open(account.id.clone())));
                    match open {
                        Open::NtfyTopic => messages.push(Message::Accounts(accounts::Message::EditTopic(0))),
                        Open::NtfyLogin => messages.push(Message::Accounts(accounts::Message::ChangeLogin)),
                        _ => {}
                    }
                }
                messages
            }
            Open::MailDetailRefused | Open::MailDetailUnreadable | Open::MailSignInAgain => {
                // Issue #1030: the second demo mail account fails to sign in instead of not reaching its server.
                let kind = match open {
                    Open::MailDetailUnreadable => torro_ipc::SignInKind::Unreadable,
                    _ => torro_ipc::SignInKind::Refused,
                };
                accounts::demo::fail_work_sign_in(&mut self.data.accounts, kind);
                let mail = accounts::listed(&self.data.accounts).filter(|account| account.kind == "mail").nth(1);
                let mut messages = vec![Message::Select(Section::Accounts)];
                if let Some(account) = mail {
                    messages.push(Message::Accounts(accounts::Message::Open(account.id.clone())));
                    if open == Open::MailSignInAgain {
                        messages.push(Message::Accounts(accounts::Message::SignInAgain));
                    }
                }
                messages
            }
            Open::MailDetail | Open::MailDetailProblem | Open::MailPassword | Open::MailServers => {
                // The first demo mail account is the healthy one with calendars, the second the
                // one with a problem.
                let nth = usize::from(open == Open::MailDetailProblem);
                let mail = accounts::listed(&self.data.accounts).filter(|account| account.kind == "mail").nth(nth);
                let mut messages = vec![Message::Select(Section::Accounts)];
                if let Some(account) = mail {
                    messages.push(Message::Accounts(accounts::Message::Open(account.id.clone())));
                    match open {
                        Open::MailPassword => messages.push(Message::Accounts(accounts::Message::ChangePassword)),
                        Open::MailServers => messages.push(Message::Accounts(accounts::Message::ChangeServers)),
                        _ => {}
                    }
                }
                messages
            }
            Open::AccountDetail | Open::Remove => {
                let mut messages = vec![Message::Select(Section::Accounts)];
                messages.extend(first_account.map(|id| Message::Accounts(accounts::Message::Open(id))));
                if open == Open::Remove {
                    messages.push(Message::Accounts(accounts::Message::AskRemove));
                }
                messages
            }
            Open::DeleteTemplate => {
                let mut messages = vec![Message::Select(Section::Workspaces)];
                messages.extend(first_template.map(|id| Message::Workspaces(workspaces::Message::AskDelete(id))));
                messages
            }
            // The template without a key, with the key of another one chosen: the hint that it moves.
            Open::EditTemplate => {
                let free = self.data.templates.iter().find(|template| template.shortcut.is_none());
                let taken = self.data.templates.iter().find_map(|template| template.shortcut);
                let mut messages = vec![Message::Select(Section::Workspaces)];
                if let Some(template) = free {
                    messages.push(Message::Workspaces(workspaces::Message::Edit(template.id.clone())));
                    let key = workspaces::Message::Form(template_form::Message::Key(taken));
                    messages.push(Message::Workspaces(key));
                }
                messages
            }
            // "Save workspace…": the demo answers with a saved sample, which opens the dialog.
            Open::SaveTemplate => {
                vec![Message::Select(Section::Workspaces), Message::Workspaces(workspaces::Message::SaveWorkspace)]
            }
            Open::WorkspacesUnsupported => {
                if let Some(status) = self.data.status.as_mut() {
                    status.backend = "unsupported".into();
                    status.wm_version = None;
                    status.shortcuts = None;
                    status.workspace = None;
                }
                self.data.screens.clear();
                vec![Message::Select(Section::Workspaces)]
            }
            // The demo's sample approvals gone, so the page shows its empty state.
            Open::ApprovalsEmpty => {
                self.data.approvals.clear();
                vec![Message::Select(Section::Approvals)]
            }
            Open::ApiEmpty => {
                self.data.clients.retain(|client| api::Home::of(client) != Some(api::Home::Api));
                vec![Message::Select(Section::Api)]
            }
            Open::ApiDetail | Open::ApiConnection | Open::ApiNewKey | Open::ApiRevoke => {
                let script = self.data.clients.iter().find(|client| client.kind == "script").map(|c| c.id.clone());
                let page = |message| Message::Api(api::Message::Page(message));
                let mut messages = vec![Message::Select(Section::Api)];
                messages.extend(script.map(|id| page(api::PageMessage::Open(id))));
                // Under the dialogs the tab with their buttons (issue #687).
                if matches!(open, Open::ApiConnection | Open::ApiNewKey | Open::ApiRevoke) {
                    messages.push(page(api::Tab::Connection.select()));
                }
                match open {
                    Open::ApiNewKey => messages.push(page(api::PageMessage::NewKey)),
                    Open::ApiRevoke => messages.push(page(api::PageMessage::AskRemove)),
                    _ => {}
                }
                messages
            }
            // "Create key" with the name typed, or with the key of the new script shown once.
            Open::CreateKey | Open::CreateKeyDone => {
                let wizard = |message| Message::Api(api::Message::Wizard(message));
                let mut messages = vec![
                    Message::Select(Section::Api),
                    Message::Api(api::Message::Create),
                    wizard(agent_wizard::Message::Name("nightly-backup".into())),
                ];
                if open == Open::CreateKeyDone {
                    messages.push(wizard(agent_wizard::Message::Connect));
                }
                messages
            }
            Open::McpEmpty => {
                self.data.clients.retain(|client| api::Home::of(client) != Some(api::Home::Mcp));
                self.data.clients.retain(|client| client.kind != torro_ipc::api::HOOK_CLIENT);
                vec![Message::Select(Section::Mcp)]
            }
            // Without Claude Code its hook client has no agent any more.
            Open::McpOrphans => {
                self.data.clients.retain(|client| client.id != launch::DEMO_CLAUDE);
                vec![Message::Select(Section::Mcp)]
            }
            Open::McpDetail
            | Open::McpSelections
            | Open::McpTools
            | Open::McpHooks
            | Open::McpNewKey
            | Open::McpDisconnect
            | Open::McpBots => {
                let kind = if open == Open::McpHooks { "claude-code" } else { "codex" };
                let client = self.data.clients.iter_mut().find(|client| client.kind == kind).map(|client| {
                    match open {
                        // The rights editor's commands too (task S.33): one switched off. And the
                        // MCP servers (task MA.10): "Time" read, one of its tools switched off.
                        Open::McpDetail | Open::McpSelections | Open::McpTools => {
                            client.rights.denied.insert("calendar.list_reminders".into());
                            client.rights.extensions.insert("time".into(), torro_ipc::api::Level::Read);
                            client.rights.denied.insert(torro_ipc::extensions::denied_name("time", "convert_time"));
                        }
                        // An agent that may use bots and read the assistant's conversations: both
                        // warnings.
                        Open::McpBots => {
                            let on = |level| torro_ipc::api::AreaRights { level, admin: false };
                            client.rights.areas.insert(torro_ipc::api::Area::Bots, on(torro_ipc::api::Level::Write));
                            let read = on(torro_ipc::api::Level::Read);
                            client.rights.areas.insert(torro_ipc::api::Area::Assistant, read);
                        }
                        _ => {}
                    }
                    client.id.clone()
                });
                let page = |message| Message::Mcp(mcp::Message::Page(message));
                let mut messages = vec![Message::Select(Section::Mcp)];
                messages.extend(client.map(|id| page(api::PageMessage::Open(id))));
                // The tab of each state (issue #687): the hub, the key and "Disconnect…" are on Connection.
                let shown = match open {
                    Open::McpSelections => Some(api::Tab::Selections),
                    Open::McpTools => Some(api::Tab::Tools),
                    Open::McpHooks | Open::McpNewKey | Open::McpDisconnect => Some(api::Tab::Connection),
                    _ => None,
                };
                messages.extend(shown.map(|shown| page(shown.select())));
                match open {
                    Open::McpNewKey => messages.push(page(api::PageMessage::NewKey)),
                    Open::McpDisconnect => messages.push(page(api::PageMessage::AskRemove)),
                    Open::McpDetail | Open::McpSelections | Open::McpTools => {
                        let calendar = torro_settings_ui::rights::Message::Expand(torro_ipc::api::Area::Calendar);
                        messages.push(page(api::PageMessage::Rights(calendar)));
                        let time = torro_settings_ui::rights::Message::ExpandServer("time".into());
                        messages.push(page(api::PageMessage::Rights(time)));
                    }
                    _ => {}
                }
                messages
            }
            // The steps of "Connect client", with the demo's detection: Claude Code to connect, or
            // another MCP client named "my-editor" whose key and command are shown.
            Open::ConnectClient
            | Open::ConnectClientRights
            | Open::ConnectClientDone
            | Open::ConnectClientOther
            | Open::ConnectOpenCode
            | Open::ConnectOpenCodeDone
            | Open::ConnectOpenWebui
            | Open::ConnectOpenWebuiKeyboard => {
                use agent_wizard::{Choice, Message as Step};
                let wizard = |message| Message::Mcp(mcp::Message::Wizard(message));
                let mut messages = vec![Message::Select(Section::Mcp), Message::Mcp(mcp::Message::Connect)];
                match open {
                    Open::ConnectOpenCode | Open::ConnectOpenCodeDone => {
                        messages.push(wizard(Step::Choose(Choice::Agent(crate::client_setup::Target::OpenCode))))
                    }
                    Open::ConnectOpenWebui | Open::ConnectOpenWebuiKeyboard => {
                        messages.push(wizard(Step::Choose(Choice::Agent(crate::client_setup::Target::OpenWebui))))
                    }
                    Open::ConnectClientRights | Open::ConnectClientDone => {
                        let claude = Choice::Agent(crate::client_setup::Target::ClaudeCode);
                        messages.push(wizard(Step::Choose(claude)));
                    }
                    Open::ConnectClientOther => {
                        messages.push(wizard(Step::Choose(Choice::Other)));
                        messages.push(wizard(Step::Name("my-editor".into())));
                    }
                    _ => {}
                }
                if matches!(
                    open,
                    Open::ConnectClientDone
                        | Open::ConnectClientOther
                        | Open::ConnectOpenCodeDone
                        | Open::ConnectOpenWebui
                        | Open::ConnectOpenWebuiKeyboard
                ) {
                    messages.push(wizard(Step::Connect));
                }
                if open == Open::ConnectOpenWebuiKeyboard {
                    messages.extend((0..4).map(|_| wizard(Step::Navigate(agent_wizard::Navigation::Next))));
                }
                messages
            }
            // The PDF tool on with a folder and a logo, servers of the catalog and one's own.
            Open::Connections => {
                launch::demo_connections(&mut self.data);
                vec![Message::Select(Section::Connections)]
            }
            // The same on a tab chosen (issue #548): Built-in or Your servers.
            Open::ConnectionsBuiltIn | Open::ConnectionsOwn => {
                launch::demo_connections(&mut self.data);
                let tab = if open == Open::ConnectionsBuiltIn { 0 } else { 2 };
                vec![Message::Select(Section::Connections), Message::Connections(connections::Message::Tab(tab))]
            }
            // The page "File previews" (issue #791): as it is, with its dialog after a wrong "Add", with "Add provider…"
            // of `.acproj` open, or after its list failed.
            Open::FilePreviews
            | Open::FilePreviewsAdd
            | Open::FilePreviewsAddValid
            | Open::FilePreviewsAddHint
            | Open::FilePreviewsAddDuplicate
            | Open::FilePreviewsAddDropped
            | Open::FilePreviewsGoTo
            | Open::FilePreviewsMenu
            | Open::FilePreviewsStates
            | Open::FilePreviewsRemoved
            | Open::FilePreviewsRemovedKind
            | Open::FilePreviewsError => {
                use connections::previews::{Menu, Message as Previews};
                launch::demo_connections(&mut self.data);
                if open == Open::FilePreviewsError {
                    let why = connections::previews::Why::Silent(String::new());
                    self.data.previews = connections::previews::Previews::Failed(why);
                }
                // A picture of the page shows only its head, so these states keep the kinds they are about: a kind
                // removed stands below every kind still listed, and the rows a person must understand (a provider
                // gone, one switched off, a kind without one, `*` with its footer) sit in `.acproj` and `.heic`
                // (the designer's review of #791, rounds 1 and 2).
                let keep: &[&str] = match open {
                    Open::FilePreviewsRemovedKind => &["image/png", "*"],
                    Open::FilePreviewsStates | Open::FilePreviewsMenu => &[".acproj", ".heic", "*"],
                    _ => &[],
                };
                if !keep.is_empty()
                    && let connections::previews::Previews::Listed { kinds, .. } = &mut self.data.previews
                {
                    kinds.retain(|entry| keep.contains(&entry.kind.as_str()));
                }
                let page = |message| Message::Connections(connections::Message::Previews(message));
                let mut messages = vec![
                    Message::Select(Section::Connections),
                    Message::Connections(connections::Message::FilePreviews),
                ];
                match open {
                    // "Add" on an empty field: the field says what it wants.
                    Open::FilePreviewsAdd => messages.extend([page(Previews::OpenAdd), page(Previews::SubmitAdd)]),
                    // A kind written out, ready to be entered.
                    Open::FilePreviewsAddValid => {
                        messages.extend([page(Previews::OpenAdd), page(Previews::KindText("image/heic".into()))]);
                    }
                    // Issue #1054: the live hint with the note on `.heic` and the foot's sentence, "Go to" under a kind
                    // listed already, a provider dropped by a new kind, and the ring after "Go to".
                    Open::FilePreviewsAddHint => messages.extend([
                        page(Previews::OpenAdd),
                        page(Previews::KindText("Image/HEIC".into())),
                        page(Previews::Provider("nextcloud".into())),
                    ]),
                    Open::FilePreviewsAddDuplicate => messages.extend([
                        page(Previews::OpenAdd),
                        page(Previews::KindText("ACPROJ".into())),
                        page(Previews::SubmitAdd),
                    ]),
                    Open::FilePreviewsAddDropped => messages.extend([
                        page(Previews::OpenAdd),
                        page(Previews::KindText("image/webp".into())),
                        page(Previews::Provider("core".into())),
                        page(Previews::KindText("image/tiff".into())),
                    ]),
                    Open::FilePreviewsGoTo => messages.push(page(Previews::GoTo(".heic".into()))),
                    Open::FilePreviewsMenu => {
                        let toggle = widgets::DropdownEvent::Toggle(Menu::Add(".acproj".into()));
                        messages.push(page(Previews::Menus(toggle)));
                    }
                    // The demo answers a change itself ([`Self::demo_keep`]), so what was removed stands as a row
                    // with "Undo" (the designer's review of #791). It is removed from the first group, since a
                    // picture of the page shows only its head.
                    Open::FilePreviewsRemoved => {
                        messages.push(page(Previews::Remove("image/png".into(), "nextcloud".into())));
                    }
                    Open::FilePreviewsRemovedKind => messages.push(page(Previews::RemoveKind("image/png".into()))),
                    _ => {}
                }
                messages
            }
            // The same, on the page of the tool `web`'s search providers.
            Open::SearchProviders => {
                launch::demo_connections(&mut self.data);
                vec![Message::Select(Section::Connections), Message::Connections(connections::Message::SearchProviders)]
            }
            // The same, on the page of the terminal (issue #754), switched on with two entries for good.
            Open::Terminal => {
                launch::demo_connections(&mut self.data);
                let terminal = &mut self.data.settings.tools.terminal;
                terminal.enabled = true;
                terminal.mode = torro_core::settings::TerminalMode::Dangerous;
                terminal.always = vec![
                    torro_core::settings::TerminalAlways::Pattern { key: "recursive delete".into() },
                    torro_core::settings::TerminalAlways::Command {
                        command: "cargo test --workspace".into(),
                        folder: "/home/anna/Projects/torro".into(),
                    },
                ];
                vec![Message::Select(Section::Connections), Message::Connections(connections::Message::Terminal)]
            }
            // The same page as the terminal starts: off, nothing allowed for good.
            Open::TerminalEmpty => {
                launch::demo_connections(&mut self.data);
                vec![Message::Select(Section::Connections), Message::Connections(connections::Message::Terminal)]
            }
            // No server installed, the PDF tool as it starts, the assistant without it.
            Open::ConnectionsEmpty => {
                launch::demo_connections_empty(&mut self.data);
                vec![Message::Select(Section::Connections)]
            }
            // GitHub's install dialog (task MA.8), its server taken out first; with a token typed and
            // "Install" pressed, the tools it reported.
            Open::CatalogInstall | Open::CatalogInstallTools => {
                launch::demo_uninstalled(&mut self.data);
                let step = |message| Message::Connections(message);
                let mut messages =
                    vec![Message::Select(Section::Connections), step(connections::Message::Install("github".into()))];
                if open == Open::CatalogInstallTools {
                    let token = torro_ipc::Secret::new("github_pat_demo");
                    let name = "GITHUB_PERSONAL_ACCESS_TOKEN".to_string();
                    messages.push(step(connections::Message::TypeSecret(name, token)));
                    messages.push(step(connections::Message::SubmitInstall));
                }
                messages
            }
            // A server's page (task MA.8): "Time" running or with a changed tool, "GitHub" stopped
            // after errors.
            Open::ExtensionDetail
            | Open::ExtensionReview
            | Open::ExtensionCrashed
            | Open::ExtensionLongName
            | Open::ExtensionFolder
            | Open::ExtensionUnbounded
            | Open::ExtensionUnusable => {
                if open == Open::ExtensionReview {
                    launch::demo_review(&mut self.data);
                }
                // The ArtCraft apps (issue #303) choose among the allowed folders of `connections`.
                if matches!(open, Open::ExtensionFolder | Open::ExtensionUnbounded | Open::ExtensionUnusable) {
                    launch::demo_connections(&mut self.data);
                }
                if open == Open::ExtensionUnusable {
                    launch::demo_unusable(&mut self.data);
                }
                if open == Open::ExtensionLongName {
                    launch::demo_long_name(&mut self.data);
                }
                let id = match open {
                    Open::ExtensionCrashed => "github",
                    Open::ExtensionFolder | Open::ExtensionUnusable => "wordcraft",
                    Open::ExtensionUnbounded => "gridcraft",
                    _ => "time",
                };
                vec![Message::Select(Section::Connections), Message::Connections(connections::Message::Open(id.into()))]
            }
            // A server of one's own (task MA.9): the form filled in from a pasted block, the field
            // with a block of two servers, or the choice among them.
            Open::CustomServer | Open::CustomServerPaste | Open::CustomServerChoose => {
                use connections::Message as Step;
                let block = if open == Open::CustomServer { launch::DEMO_PASTE_ONE } else { launch::DEMO_PASTE_TWO };
                let mut messages = vec![
                    Message::Select(Section::Connections),
                    Message::Connections(Step::AddServer),
                    Message::Connections(Step::OpenPaste),
                    Message::Connections(Step::PasteText(connections::Typed::paste(block))),
                ];
                if open != Open::CustomServerPaste {
                    messages.push(Message::Connections(Step::FillFromPaste));
                }
                messages
            }
            Open::AiSetup(scenario) => {
                self.data.settings.ai_slots = Default::default();
                self.data.settings.ai_assignments.clear();
                self.data.ai_models_from =
                    self.data.accounts.iter().filter(|a| a.kind == "ai").map(|a| a.id.clone()).collect();
                let mut state = setup::State::new(setup::Step::Ai, &self.data.settings);
                accounts::ai_setup::demo(&mut state.ai_setup, scenario, &self.data);
                self.setup = Some(state);
                vec![]
            }
            Open::Setup(step) => {
                // The summary shows an ArtCraft app set up (issue #303).
                if matches!(step, setup::Step::Documents | setup::Step::Done) {
                    launch::demo_documents(&mut self.data);
                }
                self.setup = Some(setup::State::new(step, &self.data.settings));
                vec![]
            }
            // The mail path at its password, as the dialog's demo leads there (issue #326).
            Open::SetupMailPassword => {
                self.setup = Some(setup::State::new(setup::Step::Mail, &self.data.settings));
                wizard::demo_messages(wizard::Demo::Password)
                    .into_iter()
                    .map(|message| Message::Setup(setup::Message::Mail(message)))
                    .collect()
            }
            // The point AI with the demo's suggestion (issue #326): nothing chosen yet, or (`ai-keep`) the
            // models chosen before, which the page keeps; the pages Chat and Sorting with the demo's models.
            Open::SetupAi(page, keep) => {
                if !keep {
                    self.data.settings.ai_slots = Default::default();
                    self.data.settings.ai_assignments.clear();
                }
                self.data.ai_models = launch::demo_ai_models();
                self.data.ai_models_from =
                    self.data.accounts.iter().filter(|a| a.kind == "ai").map(|a| a.id.clone()).collect();
                let mut state = setup::State::new(setup::Step::Ai, &self.data.settings).on_ai_page(page);
                accounts::ai_setup::demo(&mut state.ai_setup, "suggestion", &self.data);
                self.setup = Some(state);
                vec![]
            }
            // Without the demo's Nextcloud accounts the point asks for an address; waiting, the core
            // reports a sign-in with its link (nothing is sent, the demo drops the request).
            Open::SetupNextcloudAddress | Open::SetupNextcloudWaiting => {
                self.data.accounts.retain(|account| account.kind != "nextcloud");
                self.setup = Some(setup::State::new(setup::Step::Cloud, &self.data.settings));
                let mut messages = vec![];
                if open == Open::SetupNextcloudWaiting {
                    self.data.accounts.push(launch::demo_signing_in());
                    messages.push(Message::Setup(setup::Message::ServerChanged("cloud.example.org".into())));
                    messages.push(Message::Setup(setup::Message::Next));
                }
                messages
            }
            // The demo's designs, fonts and colour schemes, one of each broken; the check mark at the
            // design `--design` draws with, else at the standard.
            // The app catalog (issue #411); the states of the job's window run in their own window
            // ([`run`]) and only choose the section here.
            Open::Apps | Open::AppsInstall | Open::AppsInstalled | Open::AppsUninstall | Open::AppsSelfUpdate => {
                vec![Message::Select(Section::Overview)]
            }
            Open::AppsMenu => vec![
                Message::Select(Section::Overview),
                Message::Apps(apps::Message::ToggleMenu(AppId::CALENDAR.window_class.into())),
            ],
            Open::AppsInstalling => {
                let job = apps::demo_job(false);
                if let apps::Catalog::Listed(catalog) = &mut self.data.app_catalog.catalog {
                    catalog.job = Some(job.id.clone());
                }
                self.data.app_catalog.job = Some(job);
                vec![Message::Select(Section::Overview)]
            }
            // The main application came from a package manager (decision 1): every app shows its command.
            Open::AppsManaged => {
                if let apps::Catalog::Listed(catalog) = &mut self.data.app_catalog.catalog {
                    apps::demo_managed(catalog);
                }
                vec![Message::Select(Section::Overview)]
            }
            // The main application's update waits: its question card over the cards.
            Open::AppsMainUpdate => {
                if let apps::Catalog::Listed(catalog) = &mut self.data.app_catalog.catalog {
                    catalog.main.installed = Some("0.1.0".into());
                    catalog.main.state = torro_ipc::CatalogState::Update;
                }
                vec![Message::Select(Section::Overview)]
            }
            Open::AppsEmpty => {
                if let apps::Catalog::Listed(catalog) = &mut self.data.app_catalog.catalog {
                    catalog.apps.clear();
                }
                vec![Message::Select(Section::Overview)]
            }
            Open::AppsNoMatch => {
                vec![Message::Select(Section::Overview), Message::Apps(apps::Message::Query("Photoshop".into()))]
            }
            Open::AppsError => {
                self.data.app_catalog = apps::Loaded {
                    catalog: apps::Catalog::Failed("the core refused apps.list_catalog".into()),
                    job: None,
                };
                vec![Message::Select(Section::Overview)]
            }
            Open::AppsOffline => {
                if let apps::Catalog::Listed(catalog) = &mut self.data.app_catalog.catalog {
                    catalog.error = Some("offline".into());
                    catalog.checked = Some(chrono::Utc::now() - chrono::Duration::days(3));
                }
                vec![Message::Select(Section::Overview)]
            }
            Open::Design | Open::DesignSchemes | Open::DesignSwitched | Open::DesignFonts | Open::DesignFontsSearch => {
                self.data.settings.design =
                    self.launch.design.clone().unwrap_or_else(|| torro_core::design::STANDARD_ID.into());
                let mut messages = vec![Message::Select(Section::Appearance)];
                match open {
                    Open::DesignSchemes => {
                        messages.push(Message::General(general::Message::Suite(suite::Message::ToggleSchemes)))
                    }
                    Open::DesignFonts => {
                        messages.push(Message::General(general::Message::Suite(suite::Message::ToggleFonts)))
                    }
                    Open::DesignFontsSearch => {
                        messages.push(Message::General(general::Message::Suite(suite::Message::ToggleFonts)));
                        messages
                            .push(Message::General(general::Message::Suite(suite::Message::FontQuery("mo".into()))));
                    }
                    Open::DesignSwitched => {
                        messages.push(Message::General(general::Message::Suite(suite::Message::Choose(
                            Part::Design,
                            "dense".into(),
                        ))));
                    }
                    _ => {}
                }
                messages
            }
        };
        for message in messages {
            let _ = self.update(message);
        }
        match open {
            Open::FilePreviewsGoTo => self.perform(Action::ScrollTo(connections::previews::group_id(".heic"))),
            _ => Task::none(),
        }
    }

    /// Loads everything from the service; the demo has none and keeps its sample data. The catalog of
    /// MCP servers only while their section or the setup's step Documents (issue #303) is open: the core
    /// looks for programs on disk for it.
    fn reload(&self) -> Task<Message> {
        let ai_cache = self
            .setup
            .as_ref()
            .filter(|setup| setup.step() == setup::Step::Ai)
            .map(|_| (self.data.ai_models_from.clone(), self.data.ai_models.clone()));
        let maps = self.section == Section::General && self.maps_due.replace(false);
        let rest = match (self.launch.demo, self.section) {
            (true, _) => Task::none(),
            (false, _) if self.on_documents() => Task::batch([(self.loader)(true, maps, None), load_catalog()]),
            // MCP servers shows the web search providers among the built-in tools (task MA.7 with WEB.6).
            (false, Section::Connections) => Task::batch([(self.loader)(true, maps, ai_cache), load_catalog()]),
            (false, _) => (self.loader)(false, maps, ai_cache),
        };
        Task::batch([rest, self.reload_app_catalog()])
    }

    /// The app catalog with every reload while a job runs or the last load failed, else every few
    /// seconds while Overview shows it and once a minute elsewhere: the core reads what is installed
    /// for it each time (issue #411, #803).
    fn reload_app_catalog(&self) -> Task<Message> {
        let every = if self.section == Section::Overview { CATALOG_ON_OVERVIEW } else { CATALOG_EVERY };
        let due = apps::job_runs(&self.data)
            // A failed catalog is asked for again with every tick only where it is shown, so an offline
            // core is not asked every three seconds on every page.
            || (self.section == Section::Overview && matches!(self.data.app_catalog.catalog, apps::Catalog::Failed(_)))
            || self.catalog_at.is_none_or(|at| at.elapsed() >= every);
        if self.launch.demo || !due {
            return Task::none();
        }
        load_app_catalog()
    }

    /// Whether the setup shows its step Documents, which lists the ArtCraft apps of the catalog.
    fn on_documents(&self) -> bool {
        self.setup.as_ref().is_some_and(|setup| setup.step() == setup::Step::Documents)
    }

    /// The first [`Ui::reload`], after the core answers: one started just now does not listen yet
    /// (issue #206).
    fn first_load(&self) -> Task<Message> {
        match torro_ipc::socket_path().filter(|_| !self.launch.demo) {
            Some(socket) => Task::perform(
                async move { torro_gui::source::wait_for_core(&socket, torro_gui::source::CORE_START_WAIT).await },
                |_| Message::CoreReady,
            ),
            None => self.reload(),
        }
    }

    /// The Iced theme: the appearance of `--appearance`, else the stored one (the page reloads it
    /// with every `Data`), with "System" following the desktop.
    fn theme(&self) -> Theme {
        theme::for_appearance(self.launch.appearance.unwrap_or(self.appearance), self.system_mode)
    }

    fn subscription(&self) -> Subscription<Message> {
        // Faster while an account is being set up, so the page follows the browser sign-in.
        // And while an app job runs, so its card follows it (issue #411).
        let busy =
            self.accounts.busy() || self.setup.as_ref().is_some_and(setup::State::busy) || apps::job_runs(&self.data);
        let every = if busy { Duration::from_secs(1) } else { Duration::from_secs(3) };
        let mut all = vec![
            torro_gui::theme::system_mode_changes().map(Message::SystemMode),
            iced::event::listen_with(keys),
            iced::window::resize_events().map(|(_, size)| Message::Resized(size)),
            self.zoom.subscription().map(Message::Zoom),
            // Tick only while a change of a client's rights waits to be saved.
            api::subscription(&self.api).map(Message::Api),
            mcp::subscription(&self.mcp).map(Message::Mcp),
            // Every second while a model downloads (task MW.8).
            accounts::subscription(&self.accounts).map(Message::Accounts),
            // A second start of the control centre brings this window to the front (issue #279).
            torro_gui::instance::subscription().map(|()| Message::Raise),
        ];
        if let Some(setup) = self.setup.as_ref().filter(|s| s.ai_running()) {
            all.push(
                accounts::ai_setup::subscription(&setup.ai_setup)
                    .map(|message| Message::Setup(setup::Message::AiSetup(message))),
            );
        }
        // The demo has nothing to reload.
        if !self.launch.demo && !self.waiting {
            all.push(iced::time::every(every).map(|_| Message::Tick));
        }
        // A drag ends wherever the button is released (`split::release`); only while one runs.
        if self.side.dragging {
            all.push(split::release().map(|()| Message::SidebarWidth(SplitEvent::Release)));
        }
        if self.accounts.providers_width.dragging {
            all.push(split::release().map(|()| Message::Accounts(accounts::Message::Providers(SplitEvent::Release))));
        }
        Subscription::batch(all)
    }

    fn update(&mut self, message: Message) -> Task<Message> {
        let action = match message {
            Message::DragWindow => return torro_gui::drag_window(),
            Message::Raise => return torro_gui::instance::bring_to_front(),
            Message::CoreReady => {
                self.waiting = false;
                // `--section assistant`: the core starts the assistant's window or brings it up.
                let open = self.target.take().map_or_else(Task::none, |target| send(target.request()));
                // A start on Overview checks GitHub as opening it does (issue #411).
                let check = match self.section == Section::Overview {
                    true => {
                        let ask = apps::opened(&mut self.apps);
                        self.perform(ask)
                    }
                    false => Task::none(),
                };
                return Task::batch([self.reload(), open, check]);
            }
            // The open section again, from the sidebar or the menu, with a page open below it: back up to
            // the section's own page (issue #264), the menus closed.
            Message::Select(section) if section == self.section && self.page_back().is_some() => {
                self.close_menus();
                return self.page_back().map_or_else(Task::none, |back| self.update(back));
            }
            Message::Select(section) => {
                self.select(section);
                self.notice = None;
                match section {
                    // The parts may have changed in their folders since the page was last open.
                    Section::Appearance => Action::ListLooks,
                    // Whether TorroMail has an account to import (task S.30).
                    Section::Accounts => accounts::act(accounts::opened(&mut self.accounts)),
                    // The suggestion, the downloads and the models for the slots (task MW.8).
                    Section::Ai => accounts::act(accounts::ai_shown(&mut self.accounts, &self.data)),
                    // Which agent each hook client reports for (task S.35).
                    Section::Mcp => mcp::opened(),
                    // The catalog is asked for only while the section is open (task MA.8), the stored map
                    // data likewise (issue #355).
                    Section::Connections => Action::Reload,
                    Section::General => {
                        self.maps_due.set(true);
                        Action::Reload
                    }
                    // What is new on GitHub (issue #411, decision 2): the catalog stands on Overview.
                    Section::Overview => apps::opened(&mut self.apps),
                    _ => Action::None,
                }
            }
            Message::ToggleMenu(menu) => {
                self.menu = if self.menu == Some(menu) { None } else { Some(menu) };
                Action::None
            }
            Message::CloseMenu => {
                self.close_menus();
                Action::None
            }
            Message::ToggleDrawer => {
                self.drawer = !self.drawer;
                self.menu = None;
                Action::None
            }
            Message::ToggleSidebar => {
                if !shell::has_sidebar(layout::of(self.size)) {
                    return self.update(Message::ToggleDrawer);
                }
                self.close_menus();
                self.sidebar = self.sidebar.toggled();
                // The demo stores nothing.
                if self.launch.demo {
                    return Task::none();
                }
                return ui_state::save_task(AppId::WORKPLACE, UiState { sidebar: self.sidebar });
            }
            Message::UiState(state) => {
                self.sidebar = state.sidebar;
                Action::None
            }
            Message::SidebarWidth(event) => {
                // The demo stores nothing.
                if self.side.update(event, self.sidebar_limits()) && !self.launch.demo {
                    return ui_state::save_split_task(AppId::WORKPLACE, SIDE_KEY.to_owned(), self.side.chosen);
                }
                Action::None
            }
            Message::StoredWidths(stored) => {
                self.side.restore(stored.get(SIDE_KEY).copied());
                self.accounts.providers_width.restore(stored.get(accounts::PROVIDERS_KEY).copied());
                Action::None
            }
            Message::Resized(size) => {
                self.size = size;
                Action::None
            }
            Message::Loaded(data) => {
                // A reload that did not reach the core keeps what the pages show: the lists stay, and
                // why it failed stands as a line over them (issue #396). Only a window that never
                // reached it says so over the whole page ([`Ui::body`]).
                if data.status.is_none() && data.error.is_some() && self.data.status.is_some() {
                    self.data.error = data.error;
                    return Task::none();
                }
                // `--setup-if-open` (task W.9; since issue #410 for callers from outside, no app sends it): the setup, at the app's step,
                // as long as it is not done; decided once, with the first settings that came.
                let first = !self.loaded;
                // The catalog comes apart from the rest ([`Message::Catalog`]): a reload keeps it.
                let catalog = std::mem::take(&mut self.data.catalog);
                let app_catalog = std::mem::take(&mut self.data.app_catalog);
                // The stored map data is asked for only now and then ([`Ui::maps_due`]): a reload keeps it.
                let maps_status = self.data.maps_status;
                self.data = *data;
                self.data.maps_status = self.data.maps_status.or(maps_status);
                self.data.catalog = catalog;
                self.data.app_catalog = app_catalog;
                let mut providers = Task::none();
                if first && self.launch.setup_if_open && !self.launch.demo && self.data.error.is_none() {
                    let step = self.launch.setup.unwrap_or(setup::Step::Welcome);
                    if self.data.settings.setup.state != SetupState::Done {
                        self.setup = Some(setup::State::new(step, &self.data.settings));
                        // Loaded before the setup was open, without what only the setup loads (the models of
                        // the AI accounts on its point AI): once more now.
                        providers = self.reload();
                    }
                }
                self.loaded = true;
                if self.data.error.is_none() {
                    self.appearance = self.data.settings.appearance;
                }
                self.data.settings.zoom = self.zoom.level();
                // A choice being saved stays drawn until a reload carries it.
                settle(&mut self.pending_look, &mut self.data.settings, self.data.error.is_none());
                // `--design`, `--font` and `--color-scheme` of the demo win over the stored ones, like
                // `--appearance`; each part is read only when its id changed (task L.23).
                let design = match self.data.error.is_none() {
                    true => self.design.follow(self.launch.forced().over(Chosen::of(&self.data.settings))),
                    false => None,
                };
                api::loaded(&mut self.api);
                // The hook switch takes the hooks out once the reload no longer lists their client.
                let unhook = mcp::loaded(&mut self.mcp, &self.data);
                connections::loaded(&mut self.connections, &self.data);
                // The components that are off, for every window of this process (task W.2).
                if self.data.error.is_none() {
                    torro_gui::components::set_off(&self.data.settings.components_off);
                }
                if let Some(setup) = self.setup.as_mut() {
                    if self.data.error.is_none() {
                        setup.loaded(&self.data.settings);
                    }
                    // The setup follows a Nextcloud sign-in through the reloaded accounts.
                    setup::observe(setup, &self.data);
                }
                // The add-account dialog follows the sign-in through the reloaded accounts.
                if let Some(wizard) = self.accounts.wizard.as_mut() {
                    wizard::observe(wizard, &self.data);
                }
                // A window that starts on Accounts asks for TorroMail's accounts once the core
                // answers, as choosing the page does (task S.30); one on MCP reads the hook notes.
                let unlisted = accounts::unlisted(&self.accounts);
                let ready = self.data.error.is_none();
                let import = match unlisted && self.section == Section::Accounts && ready {
                    true => {
                        let ask = accounts::act(accounts::opened(&mut self.accounts));
                        self.perform(ask)
                    }
                    false => Task::none(),
                };
                let hooks = match self.section == Section::Mcp && self.mcp.notes.is_none() && ready {
                    true => self.perform(mcp::opened()),
                    false => Task::none(),
                };
                // The AI section asks for what its group "Models" lacks once the core answers, and for
                // the models of an AI account that came with this reload (task MW.8).
                let slots = match self.section == Section::Ai && ready {
                    true => {
                        let ask = accounts::act(accounts::ai_shown(&mut self.accounts, &self.data));
                        self.perform(ask)
                    }
                    false => Task::none(),
                };
                // No canvas keeps a cache: the next frame draws with the new design, the task
                // loads its fonts.
                let design = design.map_or_else(Task::none, |task| task.map(Message::Design));
                let unhook = unhook.map_or_else(Task::none, |action| self.perform(action));
                return Task::batch([import, hooks, slots, design, unhook, providers]);
            }
            Message::WizardAnswered(asked, result) => {
                let next = agent_wizard::accept(&mut self.mcp.wizard, asked, &result)
                    .or_else(|| agent_wizard::accept(&mut self.api.wizard, asked, &result));
                return match next {
                    Some(next) => Task::batch([self.perform(next), self.reload()]),
                    None => Task::none(),
                };
            }
            Message::Sent(result) => {
                // The add-account dialog and the setup show the outcome of their own requests themselves.
                let in_setup = self.setup.as_mut().is_some_and(|setup| setup::answered(setup, &result));
                let in_dialog = in_setup || accounts::answered(&mut self.accounts, &result);
                approvals::answered(&mut self.approvals);
                // "Clear" of the stored map data answered, done or refused: the reload asks for the
                // numbers as they are now (issue #355); a tick before the answer does not.
                if general::answered(&mut self.general) {
                    self.maps_due.set(true);
                }
                // "Create key", "Connect client" and the hook switch show their errors themselves,
                // and may go on with a job. Each section takes only its own answers.
                let next = [mcp::answered(&mut self.mcp, &result), api::answered(&mut self.api, &result)];
                // A refused part (the core checks it too) goes back to the stored one with the next
                // reload; the notice says why.
                if result.is_err() {
                    self.pending_look = Forced::default();
                }
                self.notice = if in_dialog || next.iter().any(Option::is_some) { None } else { result.err() };
                let mut tasks: Vec<Task<Message>> =
                    next.into_iter().flatten().map(|action| self.perform(action)).collect();
                tasks.push(self.reload());
                return Task::batch(tasks);
            }
            // Only the address check of MCP servers' search providers gets this answer; a refusal shows under
            // its field.
            Message::Checked(result) => {
                let shown = connections::checked(&mut self.connections, &result);
                self.notice = if shown { None } else { result.err() };
                return self.reload();
            }
            // Only the page that asked gets the answer: the template dialog shows its errors itself,
            // the `Saved` of "Save workspace…" opens it; every other refusal is the notice.
            Message::Answered(asked, result) => {
                let next = workspaces::answered(&mut self.workspaces, asked, &result, &self.data);
                self.notice = match next {
                    Some(_) => None,
                    None if asked == workspaces::Asked::Other => template_refused(&result),
                    None => refused(&result),
                };
                let mut tasks: Vec<Task<Message>> = next.into_iter().map(|action| self.perform(action)).collect();
                tasks.push(self.reload());
                return Task::batch(tasks);
            }
            Message::ConnectionsAnswered(asked, result) => {
                let next = connections::answered(&mut self.connections, asked, &result);
                return Task::batch([self.perform(next), self.reload()]);
            }
            // Only the group "Models" gets these: it shows a refusal under its slot itself.
            Message::AiAnswered(asked, result) => {
                // A model turned on or put into a slot by the setup: its lists of models load afresh, so the
                // cache is dropped before the reload takes it.
                if let accounts::Asked::Setup { owner, .. } = asked
                    && asked.changes()
                    && self.setup.as_ref().is_some_and(|setup| accounts::ai_setup::owns(&setup.ai_setup, owner))
                {
                    self.data.ai_models_from.clear();
                }
                let reload = if asked.changes() { self.reload() } else { Task::none() };
                if let accounts::Asked::Setup { owner, run, .. } = asked
                    && let Some(setup) = self.setup.as_mut()
                    && accounts::ai_setup::owns(&setup.ai_setup, owner)
                {
                    let action = accounts::ai_setup::answered(&mut setup.ai_setup, owner, run, &result);
                    return Task::batch([self.perform(accounts::act(action)), reload]);
                }
                let next = accounts::act(accounts::ai_answered(&mut self.accounts, asked, &result));
                return Task::batch([self.perform(next), reload]);
            }
            // Only the account's page gets it: a refusal it shows in the account's line of times needs no
            // notice, any other one is the notice.
            Message::SignInRetried(id, result) => {
                self.notice = accounts::retried(&mut self.accounts, &id, &result);
                // The demo loads nothing: what it answered is all there is.
                if self.launch.demo {
                    accounts::retry_listed(&mut self.accounts);
                    return self.reload();
                }
                return self.reload().map(|message| match message {
                    Message::Loaded(data) => Message::RetryListed(data),
                    other => other,
                });
            }
            Message::RetryListed(data) => {
                accounts::retry_listed(&mut self.accounts);
                return self.update(Message::Loaded(data));
            }
            Message::Catalog(catalog) => {
                self.data.catalog = catalog;
                Action::None
            }
            Message::AppCatalog(loaded) => {
                self.catalog_at = Some(Instant::now());
                // A reload that did not reach the core keeps the catalog the page shows.
                let failed = matches!(loaded.catalog, apps::Catalog::Failed(_));
                if !(failed && self.data.app_catalog.catalog.listed().is_some()) {
                    self.data.app_catalog = *loaded;
                }
                Action::None
            }
            Message::AppsChecked(result) => {
                apps::checked(&mut self.apps, &mut self.data.app_catalog, &result);
                Action::None
            }
            Message::AppJobStarted(result) => match apps::started(&result) {
                Ok(job) => {
                    self.notice = None;
                    let target = app_job::Target::Follow(job.id.clone());
                    self.data.app_catalog.job = Some(job);
                    // The card follows the job from the next reload on.
                    return Task::batch([self.perform(Action::AppWindow(target)), self.reload()]);
                }
                Err(why) => {
                    self.notice = Some(why);
                    Action::None
                }
            },
            Message::SystemMode(mode) => {
                self.system_mode = mode;
                Action::None
            }
            // The zoom is asked for apart from `Data`, so a reload from before a zoom change does
            // not bring back the old level (`zoom::Message::Stored`).
            Message::Tick => return Task::batch([self.reload(), self.zoom.fetch().map(Message::Zoom)]),
            Message::Zoom(message) => return self.zoom(message),
            Message::Design(message) => {
                return self.design.update(message).unwrap_or_else(Task::none).map(Message::Design);
            }
            Message::Looks(lists) => {
                // The font tiles write "Aa 09" in their font, so those fonts are loaded once.
                let fonts = lists
                    .fonts
                    .iter()
                    .flatten()
                    .filter_map(|entry| entry.part.as_deref())
                    .map(|font| design::load_fonts(font).map(Message::Design))
                    .collect::<Vec<_>>();
                suite::listed(&mut self.general.suite, *lists);
                return Task::batch(fonts);
            }
            Message::Escape => {
                if self.menu.is_some() || self.drawer {
                    self.close_menus();
                    return Task::none();
                }
                if let Some(setup) = &self.setup {
                    // The dropdowns of the point Appearance are Settings › Appearance's.
                    if setup.step() == setup::Step::Appearance
                        && let Some(close) = suite::escape(&self.general.suite)
                    {
                        return self.update(Message::General(general::Message::Suite(close)));
                    }
                    return match setup::escape(setup) {
                        Some(message) => self.update(Message::Setup(message)),
                        None => Task::none(),
                    };
                }
                let page = match self.section {
                    Section::Accounts | Section::Ai => accounts::escape(&self.accounts).map(Message::Accounts),
                    Section::Workspaces => workspaces::escape(&self.workspaces).map(Message::Workspaces),
                    Section::Api => api::escape(&self.api).map(Message::Api),
                    Section::Mcp => mcp::escape(&self.mcp).map(Message::Mcp),
                    Section::Connections => connections::escape(&self.connections).map(Message::Connections),
                    Section::Overview => apps::escape(&self.apps).map(Message::Apps),
                    Section::Appearance => {
                        suite::escape(&self.general.suite).map(|close| Message::General(general::Message::Suite(close)))
                    }
                    _ => None,
                };
                return match page {
                    Some(message) => self.update(message),
                    None => Task::none(),
                };
            }
            Message::WizardNavigate(navigation) => {
                let message = agent_wizard::Message::Navigate(navigation);
                if self.section == Section::Mcp && self.mcp.wizard.is_some() {
                    return self.update(Message::Mcp(mcp::Message::Wizard(message)));
                }
                if self.section == Section::Api && self.api.wizard.is_some() {
                    return self.update(Message::Api(api::Message::Wizard(message)));
                }
                Action::None
            }
            Message::Enter => {
                if (self.section == Section::Mcp && self.mcp.wizard.is_some())
                    || (self.section == Section::Api && self.api.wizard.is_some())
                {
                    return self.update(Message::WizardNavigate(agent_wizard::Navigation::Activate));
                }
                let looks_open = self.setup.as_ref().is_some_and(|setup| setup.step() == setup::Step::Appearance)
                    && suite::escape(&self.general.suite).is_some();
                match self.setup.as_ref().is_some_and(|setup| !setup.dialog_open())
                    && self.menu.is_none()
                    && !looks_open
                {
                    true => return self.update(Message::Setup(setup::Message::Next)),
                    false => Action::None,
                }
            }
            // A choice on the point Appearance is the same as on Settings › Appearance (issue #326).
            Message::Setup(setup::Message::Suite(m)) => {
                return self.update(Message::General(general::Message::Suite(m)));
            }
            Message::Setup(m) => {
                let Some(state) = self.setup.as_mut() else { return Task::none() };
                let before = state.step();
                let outcome = setup::update(state, m, &self.data);
                let after = state.step();
                // Leaving the point Appearance closes its dropdowns, which belong to Settings › Appearance too.
                if before == setup::Step::Appearance && after != before {
                    suite::leave(&mut self.general.suite);
                }
                // Entering the point Appearance lists the designs, fonts and colour schemes, as opening
                // Settings › Appearance does.
                let looks =
                    match before != after && after == setup::Step::Appearance && suite::unlisted(&self.general.suite) {
                        true => self.perform(Action::ListLooks),
                        false => Task::none(),
                    };
                let action = match outcome {
                    // Entering the step Documents asks for the catalog at once (issue #303).
                    setup::Outcome::Stay(action)
                        if before != setup::Step::Documents && self.on_documents() && !self.launch.demo =>
                    {
                        return Task::batch([self.perform(action), load_catalog(), looks]);
                    }
                    setup::Outcome::Stay(action) => action,
                    // Finished or put off: the window goes on as the control centre.
                    setup::Outcome::Close(action) => {
                        self.setup = None;
                        suite::leave(&mut self.general.suite);
                        self.select(Section::Overview);
                        action
                    }
                    // Finished on the way into a section ("Open Settings", "Connect an agent…").
                    // The section opens as a click on it does (Appearance lists its parts, MCP servers reads the
                    // hooks' notes).
                    setup::Outcome::CloseTo(action, section) => {
                        self.setup = None;
                        let sent = self.perform(action);
                        return Task::batch([sent, self.update(Message::Select(section)), looks]);
                    }
                };
                return Task::batch([self.perform(action), looks]);
            }
            // Open an attention row in its account's section.
            Message::Overview(overview::Message::OpenAccounts(id)) => {
                let ai = self.data.accounts.iter().any(|account| account.id == id && account.kind == "ai");
                accounts::show_provider_of(&mut self.accounts, &self.data, &id);
                if ai { Action::Select(Section::Ai) } else { Action::Select(Section::Accounts) }
            }
            Message::Overview(m) => overview::update(&mut self.overview, m, &self.data),
            Message::Accounts(accounts::Message::Providers(event)) => {
                let content = self.content_room();
                if accounts::drag_providers(&mut self.accounts, event, content) && !self.launch.demo {
                    let width = self.accounts.providers_width.chosen;
                    return ui_state::save_split_task(AppId::WORKPLACE, accounts::PROVIDERS_KEY.to_owned(), width);
                }
                Action::None
            }
            Message::Accounts(m) => {
                // Another account from the sidebar or the menu, or the way up (issue #475): the menus close.
                if matches!(m, accounts::Message::Open(_) | accounts::Message::Back) {
                    self.close_menus();
                }
                accounts::act(accounts::update(&mut self.accounts, m, &self.data))
            }
            Message::Workspaces(m) => workspaces::update(&mut self.workspaces, m, &self.data),
            Message::Api(m) => api::update(&mut self.api, m, &self.data),
            Message::Mcp(m) => mcp::update(&mut self.mcp, m, &self.data),
            Message::Connections(m) => connections::update(&mut self.connections, m, &self.data),
            Message::Approvals(m) => approvals::update(&mut self.approvals, m, &self.data),
            Message::General(m) => general::update(&mut self.general, m, &self.data),
            Message::Privacy(m) => Action::Send(torro_settings_ui::privacy::update(m)),
            Message::Apps(m) => apps::update(&mut self.apps, m, &self.data),
        };
        self.perform(action)
    }

    /// Shows `section`; a choice from the menu or the drawer also closes them.
    fn select(&mut self, section: Section) {
        if matches!(self.section, Section::Accounts | Section::Ai) {
            accounts::leave(&mut self.accounts);
        }
        if self.section == Section::Connections && section != Section::Connections {
            connections::leave(&mut self.connections);
        }
        suite::leave(&mut self.general.suite);
        self.section = section;
        self.close_menus();
    }

    fn close_menus(&mut self) {
        self.menu = None;
        self.drawer = false;
    }

    /// The step between the section and the page open below it in the header's path ("MCP servers › Built-in ›
    /// File previews", issue #1054), with what pressing it sends; `None` where the page lies right below the
    /// section. Asked of the page as its header is, so the pages that have no such step stay as they are.
    fn page_parent(&self) -> Option<(String, Message)> {
        match self.section {
            Section::Connections => {
                connections::parent(&self.connections).map(|(name, back)| (name, Message::Connections(back)))
            }
            _ => None,
        }
    }

    /// The way up from the page open below the section, as the header's arrow sends it; `None` on the
    /// section's own page.
    fn page_back(&self) -> Option<Message> {
        self.page_header(layout::of(self.size)).sub_page.map(|(_, back)| back)
    }

    /// What is open below the section and beside it (issue #475), as the sidebar and the section
    /// menu show it under the section: every account under Accounts or AI while one is open, each
    /// with what opens it, the open one with `None`. Empty on every other page.
    fn children(&self) -> Vec<(Icon, String, Option<Message>)> {
        match self.section {
            Section::Accounts | Section::Ai => accounts::siblings(&self.accounts, &self.data)
                .into_iter()
                .map(|(mark, name, open)| (mark, name, open.map(Message::Accounts)))
                .collect(),
            _ => Vec::new(),
        }
    }

    /// The demo stores nothing, yet a web search provider switched in the setup shows as switched in the demo's
    /// list (issue #305): the setup's "Continue" waits until the list carries a switch, and in the demo no reload
    /// ever brings one. A model put in a slot (task MW.8) stays in it the same way, with the permission of
    /// *Sorting* following it as the core sets it, and so does a change of Settings › Privacy (issue #672) and of the
    /// preview providers (issue #791, as the core would apply it). Every other request leaves the demo's data as it is.
    fn demo_keep(&mut self, request: &Request) {
        if let Some(Ok(previews)) = launch::demo_previews_after(request, &self.data) {
            self.data.previews = previews;
            return;
        }
        if let Request::SetAiSlot { slot, engine, model, effort } = request {
            let chosen = engine.clone().map(|engine| torro_core::ai::SlotModel {
                engine,
                model: model.clone(),
                effort: *effort,
            });
            match slot {
                torro_core::ai::AiSlot::Chat => self.data.settings.ai_slots.chat = chosen,
                torro_core::ai::AiSlot::Decide => self.data.settings.ai_slots.decide = chosen,
            }
            return;
        }
        // Settings › Privacy (issue #672) follows a click in the demo too, so its segments can be tried.
        if let Request::SetSetting { key, value } = request {
            let privacy = &mut self.data.settings.privacy;
            match key {
                torro_ipc::SettingKey::PrivacyContent => {
                    if let Ok(level) = serde_json::from_value(value.clone()) {
                        privacy.content = level;
                    }
                }
                torro_ipc::SettingKey::PrivacyProvider => {
                    if let Ok(change) = torro_core::privacy::ProviderChange::from_value(value) {
                        privacy.change_provider(change);
                    }
                }
                _ => {}
            }
        }
        let Request::SetSetting { key: torro_ipc::SettingKey::SearchProvider, value } = request else { return };
        let Ok(switch) = serde_json::from_value::<torro_core::settings::SearchProviderSwitch>(value.clone()) else {
            return;
        };
        if let Some(info) = self.data.search_providers.iter_mut().find(|info| info.id == switch.provider) {
            info.enabled = switch.enabled;
        }
        if let Some(setup) = self.setup.as_mut() {
            setup::observe(setup, &self.data);
        }
    }

    fn perform(&mut self, action: Action) -> Task<Message> {
        match action {
            Action::None => Task::none(),
            // The demo is closed off: no request reaches the service, no page opens and nothing
            // reaches the clipboard, so nothing is stored and nothing starts. A few requests get a
            // sample answer from the process itself (a client's activity, a new key), so their
            // states can be shown; so do the jobs, the hook notes from the demo's own.
            Action::Send(request) if self.launch.demo => {
                self.demo_keep(&request);
                match launch::demo_answer(&request, &self.data) {
                    Some(response) => self.update(Message::Sent(Ok(response))),
                    None => Task::none(),
                }
            }
            Action::OpenUrl(_) | Action::Copy(_) if self.launch.demo => Task::none(),
            Action::Setup(job) if self.launch.demo => {
                let outcome = match job {
                    crate::client_setup::Job::HookNotes => {
                        crate::client_setup::Outcome::HookNotes(Ok(launch::demo_hook_notes()))
                    }
                    job => crate::client_setup::demo(&job),
                };
                self.update(Message::Mcp(mcp::Message::Setup(outcome)))
            }
            Action::Send(request) => send(request),
            Action::AskWizard(asked, request) if self.launch.demo => {
                self.demo_keep(&request);
                match launch::demo_answer(&request, &self.data) {
                    Some(response) => self.update(Message::WizardAnswered(asked, Ok(response))),
                    None => Task::none(),
                }
            }
            Action::AskWizard(asked, request) => {
                Task::perform(answer(request), move |result| Message::WizardAnswered(asked, result))
            }
            Action::Ask(asked, request) if self.launch.demo => match launch::demo_answer(&request, &self.data) {
                Some(response) => self.update(Message::Answered(asked, Ok(response))),
                None => Task::none(),
            },
            Action::Ask(asked, request) => ask(request, move |result| Message::Answered(asked, result)),
            // The answer first, from the demo's data as it was; then the demo keeps the change (a preview provider).
            Action::AskConnections(asked, request) if self.launch.demo => {
                let answer = launch::demo_answer(&request, &self.data);
                self.demo_keep(&request);
                match answer {
                    Some(response) => self.update(Message::ConnectionsAnswered(asked, Ok(response))),
                    None => Task::none(),
                }
            }
            Action::AskConnections(asked, request) => {
                ask(request, move |result| Message::ConnectionsAnswered(asked, result))
            }
            Action::AskAi(asks) if self.launch.demo => {
                let mut tasks = Vec::new();
                for (asked, request) in asks {
                    self.demo_keep(&request);
                    if let Some(response) = launch::demo_answer(&request, &self.data) {
                        tasks.push(self.update(Message::AiAnswered(asked, Ok(response))));
                    }
                }
                Task::batch(tasks)
            }
            Action::AskAi(asks) => Task::batch(
                asks.into_iter()
                    .map(|(asked, request)| ask(request, move |result| Message::AiAnswered(asked.clone(), result))),
            ),
            Action::RetrySignIn(id) if self.launch.demo => {
                let request = accounts::retry_request(&id);
                self.demo_keep(&request);
                match launch::demo_answer(&request, &self.data) {
                    Some(response) => self.update(Message::SignInRetried(id, Ok(response))),
                    None => Task::none(),
                }
            }
            Action::RetrySignIn(id) => {
                ask(accounts::retry_request(&id), move |result| Message::SignInRetried(id.clone(), result))
            }
            Action::CheckAddress(request) if self.launch.demo => match launch::demo_answer(&request, &self.data) {
                Some(response) => self.update(Message::Checked(Ok(response))),
                None => Task::none(),
            },
            Action::CheckAddress(request) => Task::perform(answer(request), Message::Checked),
            Action::SendAll(requests) if self.launch.demo => {
                requests.iter().for_each(|request| self.demo_keep(request));
                let answers: Vec<Response> =
                    requests.iter().filter_map(|request| launch::demo_answer(request, &self.data)).collect();
                let tasks: Vec<Task<Message>> =
                    answers.into_iter().map(|response| self.update(Message::Sent(Ok(response)))).collect();
                Task::batch(tasks)
            }
            Action::SendAll(requests) => Task::batch(requests.into_iter().map(send)),
            Action::OpenUrl(url) => {
                if let Err(err) = webbrowser::open(&url) {
                    self.data.error = Some(err.to_string());
                }
                Task::none()
            }
            Action::Select(section) => {
                self.select(section);
                if section == Section::Appearance {
                    return self.perform(Action::ListLooks);
                }
                Task::none()
            }
            Action::ListLooks if self.launch.demo => self.update(Message::Looks(Box::new(suite::demo_looks()))),
            Action::ListLooks => Task::perform(list_looks(), |lists| Message::Looks(Box::new(lists))),
            Action::Choose(part, id) => self.choose(part, id),
            Action::OpenFolder(_) if self.launch.demo => Task::none(),
            Action::OpenFolder(part) => {
                if let Err(problem) = open_folder(part) {
                    self.notice = Some(problem);
                }
                Task::none()
            }
            Action::Zoom(step) => self.zoom(zoom::Message::Step(step)),
            Action::OpenSetup => {
                self.close_menus();
                self.setup = Some(setup::State::new(setup::Step::Welcome, &self.data.settings));
                // The setup's data includes the search providers, loaded only while it is open.
                self.reload()
            }
            Action::Copy(text) => iced::clipboard::write(text),
            Action::Focus(id) => iced::widget::operation::focus(id),
            Action::ScrollTo(id) => widgets::scroll_to_widget(page_scroll(), id, space::l()),
            Action::Setup(job) => {
                Task::perform(crate::client_setup::perform(job), |outcome| Message::Mcp(mcp::Message::Setup(outcome)))
            }
            Action::Pick(_) if self.launch.demo => Task::none(),
            Action::Pick(chooser) => Task::perform(connections::pick(chooser), move |path| {
                Message::Connections(connections::Message::Picked(chooser, path))
            }),
            Action::Reload => self.reload(),
            // The demo answers with its catalog as it is, so the footer stops saying "Checking…".
            Action::CheckApps if self.launch.demo => {
                let catalog = self.data.app_catalog.catalog.listed().cloned();
                let answer = catalog.map(|catalog| Response::AppCatalog { catalog }).ok_or_else(String::new);
                self.update(Message::AppsChecked(answer))
            }
            Action::CheckApps => Task::perform(
                async {
                    let socket = torro_ipc::socket_path().ok_or_else(|| tr("No home directory").to_string())?;
                    client::call(&socket, &Request::CheckAppUpdates).await.map_err(|err| err.to_string())
                },
                Message::AppsChecked,
            ),
            Action::StartAppJob(_) | Action::AppWindow(_) | Action::Reveal(..) if self.launch.demo => Task::none(),
            Action::StartAppJob(request) => ask(request, Message::AppJobStarted),
            Action::AppWindow(target) => {
                if let Err(problem) = app_job::open(&target) {
                    self.notice = Some(problem);
                }
                Task::none()
            }
            Action::Reveal(app, path) => {
                if let Err(problem) = apps::reveal(app, path.as_deref()) {
                    self.notice = Some(problem);
                }
                Task::none()
            }
        }
    }

    /// Draws this window with the design, font or colour scheme `id` (`part`) at once and saves the
    /// choice; the other two parts stay, and the other windows follow the setting (`design::Follow`).
    /// Only a new font loads font files. The demo saves nothing and draws its sample from memory,
    /// since it has no folder.
    fn choose(&mut self, part: Part, id: String) -> Task<Message> {
        *chosen_id(&mut self.data.settings, part) = id.clone();
        let fonts = match self.launch.demo {
            true => self.show_sample(part, &id),
            false => {
                *pending_id(&mut self.pending_look, part) = Some(id.clone());
                self.design.follow(Chosen::of(&self.data.settings))
            }
        };
        let fonts = fonts.unwrap_or_else(Task::none).map(Message::Design);
        if self.launch.demo {
            return fonts;
        }
        Task::batch([fonts, send(save_request(part, &id))])
    }

    /// The demo's [`Ui::choose`]: draws the sample `id` of `part` as the page listed it, with the
    /// other two parts as they are. `None` when it is not listed as usable or is drawn already.
    fn show_sample(&self, part: Part, id: &str) -> Option<Task<design::Message>> {
        let mut look = Selection {
            design: (*design::active()).clone(),
            font: (*torro_gui::font::active()).clone(),
            scheme: (*torro_gui::scheme::active()).clone(),
        };
        match part {
            Part::Design => look.design = (*suite::design_of(&self.general.suite, id)?).clone(),
            Part::Font => look.font = (*suite::font_of(&self.general.suite, id)?).clone(),
            Part::ColorScheme => look.scheme = (*suite::scheme_of(&self.general.suite, id)?).clone(),
        }
        design::show(look)
    }

    /// Hands `message` to the window's zoom. The window keeps its pixels, so the size kept for
    /// `update` changes with the zoom; the Appearance page shows the new level.
    fn zoom(&mut self, message: zoom::Message) -> Task<Message> {
        let before = self.zoom.factor();
        let task = self.zoom.update(message).map(Message::Zoom);
        self.data.settings.zoom = self.zoom.level();
        if self.zoom.factor() == before {
            return task;
        }
        // At once by arithmetic, then exactly from the window.
        self.size = zoom::rescale(self.size, before, self.zoom.factor());
        let size = iced::window::latest().and_then(iced::window::size).map(Message::Resized);
        Task::batch([task, size])
    }

    /// The window in the layout of its real size: `responsive` hands over the size Iced laid out,
    /// so the first frame already fits the tile (no assumed start width).
    /// The zoom badge lies over everything.
    fn view(&self) -> Element<'_, Message> {
        let window = responsive(move |size| match layout::of(size) {
            // Tiles too small for a window show the status as a glance, without any chrome.
            SizeClass::Mini => glance::mini(&self.data, self.loaded, size),
            SizeClass::Strip => glance::strip(&self.data, self.loaded, size),
            class => self.window(class),
        });
        let content = self.zoom.view(window);
        // The shell brings its top row (issue #459); the glances and the setup keep the band.
        if self.has_top_row() {
            return widgets::ctrl_guard(content);
        }
        // The glances lie on the panel even while loading, so the layout alone decides the band.
        let surface = Surface::of(layout::of(self.size));
        let (cover, buttons) = (self.cover(), TitleButtons::none());
        widgets::ctrl_guard(shell::titlebar(content, self.zoom.factor(), surface, cover, buttons, Message::DragWindow))
    }

    /// Whether the window is the shell with its top row: not as a glance, and not during the setup,
    /// which keeps its list of steps and has no settings to go to.
    fn has_top_row(&self) -> bool {
        !matches!(layout::of(self.size), SizeClass::Mini | SizeClass::Strip) && self.setup.is_none()
    }

    /// Whether the top row names the app. A narrow window gives a page below the section that room (issue #1054, the
    /// designer's review of #791), a medium one where the page's name needs it ([`Ui::squeeze`]); the drawer still
    /// names the app.
    fn shows_app_title(&self, class: SizeClass) -> bool {
        match class {
            _ if self.drawer => true,
            SizeClass::Narrow => self.page_back().is_none(),
            SizeClass::Medium => self.squeeze(class).titled,
            _ => true,
        }
    }

    /// How a medium header on a page below the section makes room for the page's name once the section's menu and the
    /// step between have given theirs (issue #1054, the designer's round 1 of #1063): first the top row leaves out
    /// the app's title, then the page's actions show their icons alone. Every other header keeps both.
    fn squeeze(&self, class: SizeClass) -> Squeeze {
        let header = self.page_header(class);
        let Some((name, _)) = header.sub_page.filter(|_| class == SizeClass::Medium) else {
            return Squeeze::ROOMY;
        };
        let count = header.actions.len() as f32;
        // The bar: the arrow, the path, the gap that pushes the actions right, the actions; a gap between each two.
        let room = |titled: bool, actions: f32| {
            let bar = shell::header_room(class, self.sidebar, self.zoom.factor(), self.size.width, titled, false);
            bar - size::control_sm() - (2.0 + count) * space::s() - actions
        };
        let words = self.page_actions_width(class);
        squeeze(
            medium_page_width(&name),
            room(true, words),
            room(false, words),
            room(false, count * size::control_sm()),
        )
    }

    /// How wide the actions of the page below the section are in the header of `class`: only the file previews have
    /// any (`every_action_of_a_page_below_a_section_is_measured` keeps it so).
    fn page_actions_width(&self, class: SizeClass) -> f32 {
        match self.section {
            Section::Connections => connections::header_actions_width(&self.connections, &self.data, class),
            _ => 0.0,
        }
    }

    /// The window's top row (issue #459): the panel button and what lies over the top of the window.
    /// No settings button (issue #803): this window is the settings of the suite, and "General" stands
    /// at the sidebar's foot.
    fn top_row(&self, class: SizeClass) -> TopRow<Message> {
        let label = shell::sidebar_button_label(class, self.sidebar, self.drawer);
        let top = TopRow::new(self.zoom.factor(), Message::DragWindow);
        let top = match self.shows_app_title(class) {
            true => top.title(AppId::WORKPLACE),
            false => top,
        };
        top.sidebar(label, Message::ToggleSidebar).sidebar_at_edge(true).cover(self.cover())
    }

    /// What lies over the top of the window, which the top row repeats: the page's dialog, else
    /// the drawer. A glance has neither.
    fn cover(&self) -> Cover {
        let class = layout::of(self.size);
        if matches!(class, SizeClass::Mini | SizeClass::Strip) {
            return Cover::Nothing;
        }
        let dialog = match &self.setup {
            Some(setup) => setup.dialog_open(),
            None => self.page_overlay().is_some() && !self.page_menu_open(),
        };
        Cover::dialog(dialog).or(Cover::drawer(class, self.drawer))
    }

    fn window(&self, class: SizeClass) -> Element<'_, Message> {
        if let Some(setup) = &self.setup {
            return self.setup_window(setup, class);
        }
        let nav = Anchor::new();
        let layer = self.menu.map(|menu| match menu {
            Menu::Nav => widgets::floating(&nav, Placement::Below(Align::Start), self.nav_menu(), Message::CloseMenu),
        });
        // The page's dialog lies under an open menu: the menu still works above it.
        let layer = match (self.page_overlay(), layer) {
            (Some(dialog), Some(menu)) => Some(stack![dialog, menu].into()),
            (dialog, menu) => dialog.or(menu),
        };
        let rail = (shell::sidebar_mode(class, self.sidebar) == Some(SidebarMode::Rail))
            .then(|| self.sidebar(SidebarMode::Rail));
        shell::shell(class, self.sidebar(SidebarMode::Expanded), self.header(class, &nav), self.body(class), None)
            .sidebar_width(self.sidebar_room(), self.side.dragging, Message::SidebarWidth)
            .rail(rail)
            .drawer(self.drawer, Message::CloseMenu)
            .overlay(layer)
            .top_row(self.top_row(class))
            .into()
    }

    /// The first-run setup in the window's frame (issue #326): no sidebar, the header with the stepper over
    /// a line, and the step's page over its footer; its dialog, question or dropdown over all of it.
    fn setup_window<'a>(&'a self, setup: &'a setup::State, class: SizeClass) -> Element<'a, Message> {
        let wrap = |element: Element<'a, setup::Message>| element.map(Message::Setup);
        let body = match self.loaded {
            true => wrap(setup::body(setup, &self.data, &self.general.suite, class)),
            false => widgets::loading(),
        };
        let head = container(wrap(setup::header(setup, class)))
            .width(Fill)
            .center_y(size::header())
            .padding(page_margin(class).top(0).bottom(0));
        // Narrow, how far the walk stands is a line across the window under the header (issue #326).
        let line: Element<'a, Message> = match class {
            SizeClass::Narrow => {
                let (done, all) = setup::progress(setup);
                widgets::progress_line(done, all)
            }
            _ => rule::horizontal(1).style(style::rule).into(),
        };
        let frame = container(column![head, line, body]).width(Fill).height(Fill).style(style::container::panel_flush);
        match setup::overlay(setup, &self.data, &self.general.suite) {
            Some(layer) => stack![frame, wrap(layer)].into(),
            None => frame.into(),
        }
    }

    /// The count after a section in the sidebar and the menu: accounts, templates and the
    /// approvals that wait for the person.
    fn trail(&self, section: Section) -> Trail {
        let count = match section {
            Section::Accounts => accounts::listed(&self.data.accounts).filter(|account| account.kind != "ai").count(),
            Section::Ai => accounts::listed(&self.data.accounts).filter(|account| account.kind == "ai").count(),
            Section::Workspaces => self.data.templates.len(),
            Section::Api => api::listed(&self.data, api::Home::Api).count(),
            Section::Mcp => api::listed(&self.data, api::Home::Mcp).count(),
            Section::Connections => connections::count(&self.data),
            Section::Approvals => approvals::pending(&self.data.approvals).count(),
            // Overview has only its dot for waiting updates (issue #803): a count there would read as its
            // problems; "Update all (n)" counts them.
            _ => 0,
        };
        if count > 0 { Trail::Count(count) } else { Trail::None }
    }

    /// The sidebar in `mode`: the sections, and "General" with the version at the foot. The rail (U.2)
    /// has no room for the version line. The panel button lies in the top row (issue #459). No search
    /// and no "New" at the top (issue #803): the control centre has nothing to search, and accounts are
    /// added under Accounts.
    fn sidebar(&self, mode: SidebarMode) -> Element<'_, Message> {
        // The sidebar may draw in a theme of its own (a design pack's sidebar colours).
        let palette = palette(&theme::sidebar_theme(&self.theme()));
        // The expanded sidebar lists what is open below the section under it (issue #475); the section
        // is then not the active row, and a click on it leads back up ([`Message::Select`]).
        let children = if mode == SidebarMode::Expanded { self.children() } else { Vec::new() };
        let item = |section: Section| -> Vec<Element<'_, Message>> {
            let open = section == self.section;
            let below = open && !children.is_empty();
            let row = widgets::sidebar_item_in(
                mode,
                self.mark(section, &palette),
                section.label(),
                self.trail(section),
                open && !below,
                Message::Select(section),
            );
            if !below {
                return vec![row];
            }
            let rows = children.iter().cloned().map(|(mark, name, press)| {
                let active = press.is_none();
                widgets::sidebar_child(mark, name, Trail::None, active, press.unwrap_or(Message::CloseMenu))
            });
            vec![row, widgets::sidebar_branch_quiet(rows.collect())]
        };
        let version = format!("Torro Workplace · {} {}", tr("Version"), env!("CARGO_PKG_VERSION"));
        let version = container(typo::text(typo::meta(), version).style(theme::text_3).wrapping(Wrapping::None))
            .center_y(size::row_sidebar())
            .padding(style::ITEM_PADDING)
            .clip(true);
        // "General" at the foot, where Linear keeps "Settings": the top row has no settings button here.
        let general = Section::General;
        let mut footer = vec![widgets::sidebar_item_in(
            mode,
            self.mark(general, &palette),
            general.label(),
            Trail::None,
            self.section == general,
            Message::Select(general),
        )];
        if mode == SidebarMode::Expanded {
            footer.push(version.into());
        }
        shell::sidebar(iced::widget::space(), Section::nav().flat_map(item).collect(), footer)
    }

    /// What stands in front of a section in the sidebar and the section menu: its icon, for MCP
    /// connections with a dot in a status colour while a server needs the person (task MA.8,
    /// [`connections::alert`]): the dot is a shape, so the state does not rest on colour alone, and
    /// the icon stays the section's own (issue #248). The text colours: the status colours are too
    /// light for a small dot on light surfaces.
    fn mark(&self, section: Section, palette: &theme::Palette) -> widgets::Mark {
        match (section, connections::alert(&self.data)) {
            (Section::Connections, Some(widgets::Status::Error)) => {
                widgets::Mark::Badged(section.icon(), palette.error_text)
            }
            (Section::Connections, Some(_)) => widgets::Mark::Badged(section.icon(), palette.attention_text),
            // Updates wait, the main application's too (issue #411): the dot as for an account that
            // needs the person; the count beside it is that of "Update all".
            (Section::Overview, _) if apps::waiting(&self.data) => {
                widgets::Mark::Badged(section.icon(), palette.attention_text)
            }
            _ => widgets::Mark::Icon(section.icon()),
        }
    }

    /// The section menu of the medium and narrow layouts: the sidebar's sections, "General" in a
    /// part of its own as at the sidebar's foot.
    fn nav_menu(&self) -> Element<'_, Message> {
        let palette = palette(&self.theme());
        // What is open below the section follows it as nested entries (issue #475), as in the sidebar.
        let children = self.children();
        let entry = |section: Section| -> Vec<MenuItem<'_, Message>> {
            let open = section == self.section;
            let below = open && !children.is_empty();
            let item = MenuItem::new(self.mark(section, &palette), section.label(), Message::Select(section))
                .trail(self.trail(section))
                .current(open && !below);
            if !below {
                return vec![item];
            }
            let nested = children.iter().cloned().map(|(mark, name, press)| {
                let open = press.is_none();
                MenuItem::new(mark, name, press.unwrap_or(Message::CloseMenu)).current(open).nested()
            });
            std::iter::once(item).chain(nested).collect()
        };
        widgets::menu(vec![
            MenuSection::new(Section::nav().flat_map(entry).collect()),
            MenuSection::new(entry(Section::General)),
        ])
    }

    /// What the current page adds to the header bar.
    fn page_header(&self, class: SizeClass) -> Header<'_, Message> {
        match self.section {
            Section::Accounts | Section::Ai => {
                accounts::header(&self.accounts, &self.data, class).map(Message::Accounts)
            }
            Section::Api => api::header(&self.api, &self.data, class).map(Message::Api),
            Section::Mcp => mcp::header(&self.mcp, &self.data, class).map(Message::Mcp),
            Section::Connections => connections::header(&self.connections, &self.data, class).map(Message::Connections),
            Section::Workspaces => workspaces::header(&self.workspaces, &self.data, class).map(Message::Workspaces),
            Section::Overview => apps::header(&self.apps, &self.data, class).map(Message::Apps),
            _ => Header::default(),
        }
    }

    /// Whether the page's overlay is one of its menus, not a dialog: a menu dims nothing (design
    /// review of #554).
    fn page_menu_open(&self) -> bool {
        match self.section {
            Section::Accounts | Section::Ai => accounts::menu_open(&self.accounts),
            Section::Connections => connections::menu_open(&self.connections),
            _ => false,
        }
    }

    /// The dialog the current page has open, laid over the whole window.
    fn page_overlay(&self) -> Option<Element<'_, Message>> {
        match self.section {
            Section::Accounts | Section::Ai => {
                accounts::overlay(&self.accounts, &self.data).map(|e| e.map(Message::Accounts))
            }
            Section::Workspaces => workspaces::overlay(&self.workspaces, &self.data, layout::of(self.size))
                .map(|e| e.map(Message::Workspaces)),
            Section::Api => api::overlay(&self.api, &self.data).map(|e| e.map(Message::Api)),
            Section::Mcp => mcp::overlay(&self.mcp, &self.data).map(|e| e.map(Message::Mcp)),
            Section::Connections => connections::overlay(&self.connections, &self.data, layout::of(self.size))
                .map(|e| e.map(Message::Connections)),
            Section::Appearance => general::overlay(&self.general, &self.data).map(|e| e.map(Message::General)),
            Section::Overview => apps::overlay(&self.apps, &self.data).map(|e| e.map(Message::Apps)),
            _ => None,
        }
    }

    /// The header in the top row: the title (wide) or the section menu (medium, narrow; the panel
    /// button that opens the drawer lies in the top row, issue #459); on a page below the section a
    /// back button and its name; the page's actions right.
    fn header(&self, class: SizeClass, nav: &Anchor) -> Element<'_, Message> {
        let Header { sub_page, actions } = self.page_header(class);
        let squeeze = self.squeeze(class);
        // The narrow header's actions are icons: the page gives them so for that class.
        let actions = if squeeze.icons { self.page_header(SizeClass::Narrow).actions } else { actions };
        let parent = self.page_parent();
        let section = self.section;
        let zoom = self.zoom.factor();
        let menu = Message::ToggleMenu(Menu::Nav);
        let form = head_form(class, sub_page.is_some());
        let (leading, title): (Vec<Element<'_, Message>>, Element<'_, Message>) = match (form, sub_page) {
            (HeadForm::Path, Some((name, back))) => {
                let arrow = widgets::icon_button(Icon::ChevronLeft, tr("Back"), Some(back.clone()));
                (vec![arrow], crumb(section, parent, name, back))
            }
            // Only the section's name may be cut, never the page's (issue #1054): the menu takes what the steps
            // after it leave.
            (HeadForm::MenuThenPage, Some((name, back))) => {
                let arrow = widgets::icon_button(Icon::ChevronLeft, tr("Back"), Some(back));
                let nav = nav.clone();
                let title = responsive(move |room| {
                    // Once the top row gave its title the section's menu and the step stay away: they gave first.
                    if squeeze != Squeeze::ROOMY {
                        return page_name(name.clone(), room.width, zoom);
                    }
                    // The step between goes only when even the section's icon would not fit.
                    let parent = parent.clone().filter(|(step, _)| medium_path_fits(step, &name, room.width));
                    let label = section.label().to_string();
                    // The menu takes what the steps after it leave, at most its whole name: set here, since the
                    // header measures the steps anyway.
                    let rest = medium_path_rest(parent.as_ref().map(|(step, _)| step.as_str()), &name);
                    // Its whole name, or where that does not fit its icon and chevron alone ([`widgets::path_menu_fit`]).
                    let free = (room.width - rest).max(0.0);
                    let width = match free >= widgets::path_menu_width(true, &label) {
                        true => widgets::path_menu_width(true, &label),
                        false => widgets::path_menu_icon_width(),
                    };
                    let mut title = row![];
                    // Where not even its icon fits, the menu goes too: the arrow leads back, the page keeps its name.
                    if free >= width {
                        let fit = widgets::path_menu_fit(&nav, Some(section.icon()), label, menu.clone());
                        title = title.push(container(fit).width(width)).push(path_chevron());
                    }
                    if let Some((step, up)) = parent {
                        title = title.push(widgets::path_step(step, Some(up))).push(path_chevron());
                    }
                    // Without the menu there is no step between either ([`medium_path_fits`]): the name has it all.
                    let left = match free >= width {
                        true => (room.width - (rest - medium_page_width(&name)) - width).max(0.0),
                        false => room.width,
                    };
                    title
                        .push(page_name(name.clone(), left, zoom))
                        .spacing(space::xs())
                        .align_y(Alignment::Center)
                        .into()
                })
                .height(Length::Shrink);
                // Nearly all of the header's free room, as a path's last step takes it ([`widgets::path_here`]).
                (vec![arrow], container(title).width(Length::FillPortion(1000)).into())
            }
            // Narrow: the page alone, without the section's icon, so its name keeps its room (issue #1054).
            (HeadForm::MenuOfPage, Some((name, back))) => {
                let arrow = widgets::icon_button(Icon::ChevronLeft, tr("Back"), Some(back));
                (vec![arrow], widgets::path_menu_here_at(nav, None, name, menu, zoom))
            }
            // How many apps are installed and wait for an update stands at the catalog's title on Overview
            // (issue #803), not beside the page's title.
            (HeadForm::Title, _) => (vec![], shell::header_title(Some(section.icon()), section.label(), None)),
            (_, _) => (vec![], widgets::menu_button(nav, Some(section.icon()), section.label(), menu)),
        };
        shell::header_bar(leading, title, actions)
    }

    /// The width of the content beside the sidebar or rail ([`shell::content_width`]), less the
    /// sidebar as wide as it was dragged (issue #604): what the pages measure against.
    fn content_room(&self) -> f32 {
        let class = layout::of(self.size);
        let content = shell::content_width(class, self.sidebar, self.size.width);
        match shell::sidebar_mode(class, self.sidebar) {
            Some(SidebarMode::Expanded) => (content + size::sidebar() - self.sidebar_room()).max(0.0),
            _ => content,
        }
    }

    /// What the edge of the expanded sidebar moves in: the page keeps room for the providers' column
    /// and a column beside it.
    fn sidebar_limits(&self) -> Limits {
        shell::sidebar_limits(self.size.width, size::sidebar() + split::divider_width() + split::min_pane())
    }

    /// The width of the expanded sidebar now: dragged or `size::sidebar()`.
    fn sidebar_room(&self) -> f32 {
        self.side.width(self.sidebar_limits())
    }

    /// The page: loading until the core answered, the error state when it does not answer (the
    /// overview shows that itself), else the section's view under the notices – as wide as the
    /// content area (issue #464), scrolling inside the margin of the size class. Accounts' list has its
    /// providers in a column at the left edge beside it (task S.37), which does not scroll with it.
    fn body(&self, class: SizeClass) -> Element<'_, Message> {
        if !self.loaded {
            return widgets::loading();
        }
        let unreachable = self.data.status.is_none() && self.data.error.is_some();
        if unreachable && self.section != Section::Overview {
            return widgets::error_state(
                tr("Torro Workplace isn't responding. It may still be starting."),
                Message::Tick,
            );
        }
        let theme = self.theme();
        let palette = palette(&theme);
        let page: Element<'_, Message> = match self.section {
            // The state of the suite, and the app catalog below it (issue #803).
            Section::Overview => {
                // The cards' grid takes the room inside the page's margin (issue #411).
                let margin = page_margin(class);
                let room = self.content_room() - margin.left - margin.right;
                let catalog = column![
                    apps::title(&self.apps, &self.data, class).map(Message::Apps),
                    apps::view(&self.apps, &self.data, class, room).map(Message::Apps),
                ]
                .spacing(layout::item_gap());
                column![overview::view(&self.overview, &self.data).map(Message::Overview), catalog]
                    .spacing(layout::section_gap())
                    .into()
            }
            Section::Accounts => accounts::view(&self.accounts, &self.data, class, &palette).map(Message::Accounts),
            Section::Ai => accounts::ai_view(&self.accounts, &self.data, class).map(Message::Accounts),
            Section::Workspaces => workspaces::view(&self.workspaces, &self.data, class).map(Message::Workspaces),
            Section::Api => api::view(&self.api, &self.data).map(Message::Api),
            Section::Mcp => mcp::view(&self.mcp, &self.data).map(Message::Mcp),
            Section::Connections => connections::view(&self.connections, &self.data, class).map(Message::Connections),
            Section::Approvals => approvals::view(&self.approvals, &self.data).map(Message::Approvals),
            Section::Appearance => general::appearance(&self.general, &self.data).map(Message::General),
            Section::Privacy => torro_settings_ui::privacy::view(&self.data.settings).map(Message::Privacy),
            Section::General => general::view(&self.general, &self.data).map(Message::General),
        };
        let notices = [&self.notice, &self.data.error].into_iter().flatten().map(|problem| notice(problem.clone()));
        let page = column(notices).push(page).spacing(space::l());
        let content = self.content_room();
        let providers = match self.section {
            Section::Accounts => accounts::provider_column(&self.accounts, &self.data, class, content, &palette),
            _ => None,
        };
        // Flush with the sidebar (or the providers' column) and as wide as the content (issue #464):
        // the page starts at the margin (24), where the ink of the header's first symbol starts (16
        // padding, 6 around the symbol, 2 inside the icon), and never floats to the middle.
        let page = container(page.width(Fill)).width(Fill).padding(page_margin(class));
        let page = scrollable(page)
            .id(page_scroll())
            .direction(scrollable::Direction::Vertical(style::scrollbar()))
            .style(style::scrollable)
            .height(Fill);
        // With names the column has a divider the person drags (issue #604); the rail of icons keeps its line.
        match (providers, accounts::provider_divider(&self.accounts, &self.data, class, content)) {
            (Some(providers), Some((width, dragging))) => {
                split::split(providers.map(Message::Accounts), page, width, dragging, |event| {
                    Message::Accounts(accounts::Message::Providers(event))
                })
            }
            (Some(providers), None) => {
                row![providers.map(Message::Accounts), rule::vertical(size::HAIRLINE).style(style::rule), page].into()
            }
            (None, _) => page.into(),
        }
    }
}

/// The key in `ui.json` of the expanded sidebar's width (issue #604).
const SIDE_KEY: &str = "sidebar";

/// The margin around a page: the design's page padding (24 in the standard), in a narrow window 16,
/// in a tile 12 (design skill, section 6).
fn page_margin(class: SizeClass) -> Padding {
    match class {
        SizeClass::Wide | SizeClass::Medium => layout::page_padding(),
        SizeClass::Narrow => Padding::new(space::l()),
        SizeClass::Mini | SizeClass::Strip => Padding::new(space::m()),
    }
}

/// What the header shows of the section ([`Ui::header`]): the title or the path where the sidebar
/// stands (wide), else the section's menu – on a page below the section too (issue #473), so its
/// navigation never leaves the header.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum HeadForm {
    /// Wide, the section's own page: its icon and name.
    Title,
    /// Wide, a page below the section: "‹ Accounts › an account", the section pressable.
    Path,
    /// Medium and narrow, the section's own page: "[☁ Accounts ▾]".
    Menu,
    /// Medium, a page below the section: "‹ [☁ Accounts ▾] › an account".
    MenuThenPage,
    /// Narrow, a page below the section: "‹ [an account ▾]", without the section's icon (issue #1054).
    MenuOfPage,
}

/// The [`HeadForm`] of a window of `class`, on a page below the section while `sub_page`.
fn head_form(class: SizeClass, sub_page: bool) -> HeadForm {
    match (shell::has_sidebar(class), class, sub_page) {
        (true, _, false) => HeadForm::Title,
        (true, _, true) => HeadForm::Path,
        (false, _, false) => HeadForm::Menu,
        (false, SizeClass::Medium, true) => HeadForm::MenuThenPage,
        (false, _, true) => HeadForm::MenuOfPage,
    }
}

/// The chevron between two steps of a path, in `text_3`.
fn path_chevron<'a>() -> Element<'a, Message> {
    icon::icon(Icon::ChevronRight, icon::SIZE_SM)
        .style(|t: &Theme, _| svg::Style { color: Some(palette(t).text_3) })
        .into()
}

/// "Accounts › cloud.example.org": the section in `text_3`, pressable, leading `back` up to its own
/// page (issue #264); the page below it in `BODY_STRONG`. A `parent` step stands between them ("MCP servers ›
/// Built-in › File previews", issue #1054), pressable as well.
fn crumb<'a>(section: Section, parent: Option<(String, Message)>, name: String, back: Message) -> Element<'a, Message> {
    let mut path = row![widgets::path_step(section.label(), Some(back)), path_chevron()];
    if let Some((step, up)) = parent {
        path = path.push(widgets::path_step(step, Some(up))).push(path_chevron());
    }
    path.push(widgets::path_here(name)).spacing(space::xs()).align_y(Alignment::Center).into()
}

/// Whether a medium path with the step `parent` between section and page leaves the section's menu room for its
/// icon and chevron in `room` (issue #1054). Else the step goes, as the arrow and the page's name lead back as well.
fn medium_path_fits(parent: &str, page: &str, room: f32) -> bool {
    widgets::path_menu_icon_width() + medium_path_rest(Some(parent), page) <= room
}

/// The width of a medium path after the section's menu: its chevrons, the step `parent` when there is one, the
/// page's name ([`page_name`]) and the gaps between them.
fn medium_path_rest(parent: Option<&str>, page: &str) -> f32 {
    let step = |words: &str, level| typo::text_width(words, level) + 2.0 * space::xs();
    let page = medium_page_width(page);
    match parent {
        Some(parent) => 2.0 * icon::SIZE_SM + 4.0 * space::xs() + step(parent, typo::body()).ceil() + page,
        None => icon::SIZE_SM + 2.0 * space::xs() + page,
    }
}

/// The width of the page's name as the last step of a medium path ([`page_name`]): its words and the room of a path
/// step at its sides.
fn medium_page_width(page: &str) -> f32 {
    (typo::text_width(page, typo::body_strong()) + 2.0 * space::xs()).ceil()
}

/// The page's name as the last step of a medium path: whole, in `BODY_STRONG`, with the room of a path step at
/// its sides (issue #1054: the section's menu before it, the step between, the top row's title and the actions'
/// words give way first). Where `room` cannot hold it even so it breaks on two lines, cut only at the end of the
/// second with the whole as tooltip (the designer's round 1 of #1063); at a `zoom` whose top row is too low for two lines
/// it is cut on one ([`widgets::head_name`]).
fn page_name<'a>(name: String, room: f32, zoom: f32) -> Element<'a, Message> {
    let lines = widgets::head_name(&name, typo::body_strong(), (room - 2.0 * space::xs()).max(0.0), zoom);
    let cut = lines.concat().replace(' ', "") != name.replace(' ', "");
    let words = container(widgets::head_lines(lines, typo::body_strong(), theme::text)).padding([0.0, space::xs()]);
    match cut {
        true => widgets::with_tooltip(words, name),
        false => words.into(),
    }
}

/// What a medium header gives up for the page's name beyond its path ([`Ui::squeeze`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Squeeze {
    /// The top row names the app.
    titled: bool,
    /// The page's actions show their icons alone.
    icons: bool,
}

impl Squeeze {
    /// Nothing given up.
    const ROOMY: Squeeze = Squeeze { titled: true, icons: false };
}

/// What a page's name `needed` wide makes the header give up, in order (issue #1054, the designer's round 1 of #1063):
/// nothing while it fits `titled` (the room beside the top row's title and the actions' words), then the title while
/// it fits `untitled`, then the actions' words too (`icons`, the room it has then); after that it breaks on two lines
/// ([`page_name`]).
fn squeeze(needed: f32, titled: f32, untitled: f32, icons: f32) -> Squeeze {
    match () {
        _ if needed <= titled => Squeeze::ROOMY,
        _ if needed <= untitled || untitled >= icons => Squeeze { titled: false, icons: false },
        _ => Squeeze { titled: false, icons: true },
    }
}

/// The id of the page's scrollable, which [`Action::ScrollTo`] scrolls.
fn page_scroll() -> iced::widget::Id {
    iced::widget::Id::from("torroworkplace-page")
}

// ----- Building blocks of the pages -----------------------------------------------------------
//
// The rows a settings page is built from live in `torro-settings-ui` (task S.16), so the pages of
// the apps and of the control centre look and behave the same; the control centre uses only these,
// never the library's host.
pub(crate) use torro_settings_ui::parts::{
    chevron, confirm, dialog, field, notice, one_line, pressable, row_frame, setting_row, stacking_row, switch,
};

/// Up to four `choices` side by side (the rule of choices, issue #554), `chosen` marked: a
/// [`torro_gui::widgets::segmented`] whose segments are the choices' names. A stored value that is
/// none of them (set through the API) marks no segment.
pub(crate) fn segments<'a, T: Copy + PartialEq + std::fmt::Display, M: Clone + 'a>(
    choices: &[T],
    chosen: T,
    on_pick: impl Fn(T) -> M,
) -> Element<'a, M> {
    let active = choices.iter().position(|choice| *choice == chosen).unwrap_or(usize::MAX);
    torro_gui::widgets::segmented(choices.iter().map(|choice| (choice.to_string(), on_pick(*choice))), active)
}

/// How wide [`segments`] of `choices` are: for [`stacking_row`], which puts them under the row's
/// name where they do not fit beside it (design review of #554).
pub(crate) fn segments_width<T: std::fmt::Display>(choices: &[T]) -> f32 {
    let words: Vec<String> = choices.iter().map(ToString::to_string).collect();
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    torro_gui::widgets::segmented_width(&words)
}
use torro_settings_ui::suite;

/// Escape, wherever the focus is (a text input keeps it to itself otherwise), and `[` for the
/// sidebar when no text field took it.
fn keys(event: iced::Event, status: iced::event::Status, _window: iced::window::Id) -> Option<Message> {
    let iced::Event::Keyboard(iced::keyboard::Event::KeyPressed { key, modifiers, .. }) = event else { return None };
    match key {
        iced::keyboard::Key::Named(iced::keyboard::key::Named::Tab) if !modifiers.command() && !modifiers.alt() => {
            Some(Message::WizardNavigate(if modifiers.shift() {
                agent_wizard::Navigation::Previous
            } else {
                agent_wizard::Navigation::Next
            }))
        }
        iced::keyboard::Key::Named(iced::keyboard::key::Named::ArrowDown) if status == iced::event::Status::Ignored => {
            Some(Message::WizardNavigate(agent_wizard::Navigation::Next))
        }
        iced::keyboard::Key::Named(iced::keyboard::key::Named::ArrowUp) if status == iced::event::Status::Ignored => {
            Some(Message::WizardNavigate(agent_wizard::Navigation::Previous))
        }
        iced::keyboard::Key::Named(iced::keyboard::key::Named::Escape) => Some(Message::Escape),
        iced::keyboard::Key::Named(iced::keyboard::key::Named::Enter) if status == iced::event::Status::Ignored => {
            Some(Message::Enter)
        }
        key if status == iced::event::Status::Ignored && shell::is_sidebar_key(&key, modifiers) => {
            Some(Message::ToggleSidebar)
        }
        _ => None,
    }
}

/// The account ids behind a cached list of models suitable for mail categorization.
type MailDeciderCache = (Vec<String>, Vec<(String, torro_core::ai::AiModel)>);

/// Loads everything the pages show; the search providers only `with_providers` (MCP servers is open),
/// the stored map data only `with_maps` (General is open).
fn load(with_providers: bool, with_maps: bool, ai_cache: Option<MailDeciderCache>) -> Task<Message> {
    // How long the core took to answer, with `TORRO_TIMING` (issue #206).
    let started = Instant::now();
    Task::perform(
        async move {
            let Some(socket) = torro_ipc::socket_path() else {
                return Data { error: Some(tr("No home directory").into()), ..Data::default() };
            };
            let mut data = Data::default();
            match client::call(&socket, &Request::Status).await {
                Ok(Response::Status(status)) => data.status = Some(status),
                Ok(other) => data.error = Some(format!("{other:?}")),
                Err(err) => {
                    data.error = Some(err.to_string());
                    return data;
                }
            }
            if let Ok(Response::Accounts { accounts }) = client::call(&socket, &Request::Accounts).await {
                data.accounts = accounts;
            }
            if let Ok(Response::Templates { templates }) = client::call(&socket, &Request::ListTemplates).await {
                data.templates = templates;
            }
            // `unsupported` without a window manager: no screens then.
            if let Ok(Response::Screens { screens }) = client::call(&socket, &Request::ListScreens).await {
                data.screens = screens;
            }
            if let Ok(Response::Settings { settings }) = client::call(&socket, &Request::Settings).await {
                data.settings = settings;
            }
            if let Ok(Response::Apps { apps, .. }) = client::call(&socket, &Request::ListApps).await {
                data.apps = Some(apps);
            }
            if let Ok(Response::Approvals { approvals }) = client::call(&socket, &Request::ListApprovals).await {
                data.approvals = approvals;
            }
            if let Ok(Response::Clients { clients }) = client::call(&socket, &Request::ListClients).await {
                data.clients = clients;
            }
            if let Ok(Response::Collections { collections }) =
                client::call(&socket, &Request::CalendarCollections).await
            {
                data.calendars = collections;
            }
            if let Ok(Response::Collections { collections }) = client::call(&socket, &Request::TaskCollections).await {
                data.task_lists = collections;
            }
            if let Ok(Response::AddressBooks { books }) =
                client::call(&socket, &Request::ListAddressBooks { account: None }).await
            {
                data.address_books = books;
            }
            if let Ok(Response::Sources { sources }) = client::call(&socket, &Request::ListSources).await {
                data.sources = sources;
            }
            if let Ok(Response::Tools { tools }) = client::call(&socket, &Request::ListTools).await {
                data.tools = tools;
            }
            // The setup's AI step offers them as what a new chat starts with (issue #131).
            if let Ok(Response::Engines { engines }) = client::call(&socket, &Request::ListEngines).await {
                data.engines = engines;
            }
            if let Some((from, cached)) = ai_cache {
                let accounts: Vec<String> = data
                    .accounts
                    .iter()
                    .filter(|account| account.kind == "ai")
                    .map(|account| account.id.clone())
                    .collect();
                if from == accounts {
                    data.ai_models = cached;
                } else {
                    for account in &accounts {
                        if let Ok(Response::AiModels { models, .. }) =
                            client::call(&socket, &Request::AiModels { account: account.clone(), all: true }).await
                        {
                            data.ai_models.extend(
                                models
                                    .into_iter()
                                    // Decision models for Sorting, models with tools for Chat (issue #326).
                                    .filter(|model| {
                                        model.enabled && (model.decision == Some(true) || model.tools == Some(true))
                                    })
                                    .map(|model| (account.clone(), model)),
                            );
                        }
                    }
                }
                data.ai_models_from = accounts;
            }
            // MCP servers (task MA.7): a failure is shown in its group, not over the page.
            let servers = listing(&socket, Request::ListExtensions, |answer| match answer {
                Response::Extensions { extensions } => Ok(extensions),
                other => Err(other),
            });
            data.extensions = connections::Listing::from_result(servers.await);
            // MCP servers' built-in tools (task WEB.6).
            if with_providers
                && let Ok(Response::SearchProviders { providers }) =
                    client::call(&socket, &Request::ListSearchProviders).await
            {
                data.search_providers = providers;
            }
            // MCP servers › File previews (issue #791): a failure is shown on its page, with "Retry".
            if with_providers {
                // Not through `listing`: this page tells a service that stayed silent from one that answered
                // and refused (review of #791, round 3).
                let answer = client::call(&socket, &Request::ListPreviewProviders).await;
                data.previews = connections::previews::Previews::from_answer(answer.map_err(|err| err.to_string()));
            }
            if with_maps && let Ok(Response::MapsStatus { status }) = client::call(&socket, &Request::MapsStatus).await
            {
                data.maps_status = Some(status);
            }
            data
        },
        move |data| {
            timing::took("load", started);
            Message::Loaded(Box::new(data))
        },
    )
}

/// How often the app catalog is asked for while Overview does not show it (issue #411), for the
/// sidebar's count of updates.
const CATALOG_EVERY: Duration = Duration::from_secs(60);

/// How often the app catalog is asked for while Overview shows it (issue #803): soon enough that a
/// job this window did not start (an uninstall from its own window, one from MCP) shows on the cards,
/// yet not with every tick of the page a control centre starts and stays on.
const CATALOG_ON_OVERVIEW: Duration = Duration::from_secs(10);

/// Loads the app catalog (`apps.list_catalog`, issue #411) and, while a job runs, how far it is
/// (`apps.app_job`), apart from [`load`]: [`Ui::reload_app_catalog`] says when.
fn load_app_catalog() -> Task<Message> {
    Task::perform(
        async {
            let Some(socket) = torro_ipc::socket_path() else {
                return apps::Loaded { catalog: apps::Catalog::Failed(tr("No home directory").into()), job: None };
            };
            let catalog = listing(&socket, Request::ListAppCatalog, |answer| match answer {
                Response::AppCatalog { catalog } => Ok(catalog),
                other => Err(other),
            });
            let catalog = match catalog.await {
                Ok(catalog) => catalog,
                Err(problem) => return apps::Loaded { catalog: apps::Catalog::Failed(problem), job: None },
            };
            let job = match &catalog.job {
                Some(id) => match client::call(&socket, &Request::AppJob { id: id.clone() }).await {
                    Ok(Response::AppJob { job }) => Some(job),
                    _ => None,
                },
                None => None,
            };
            apps::Loaded { catalog: apps::Catalog::Listed(Box::new(catalog)), job }
        },
        |loaded| Message::AppCatalog(Box::new(loaded)),
    )
}

/// Loads the catalog of MCP servers (task MA.8), apart from [`load`]: [`Ui::reload`] asks for it only
/// while MCP servers is open. A failure is shown in its group.
fn load_catalog() -> Task<Message> {
    Task::perform(
        async {
            let Some(socket) = torro_ipc::socket_path() else {
                return connections::Listing::Failed(tr("No home directory").into());
            };
            let catalog = listing(&socket, Request::ListCatalog, |answer| match answer {
                Response::Catalog { entries } => Ok(entries),
                other => Err(other),
            });
            connections::Listing::from_result(catalog.await)
        },
        Message::Catalog,
    )
}

/// Lists the designs, fonts and colour schemes (`settings.list_designs`, `list_fonts`,
/// `list_color_schemes`, each on its own: one that fails leaves the others) and reads each entry the
/// core listed as usable from its folder for its sample, the way the windows read the part they
/// draw with (task L.23: each part apart, no longer the three of one id together).
async fn list_looks() -> suite::Lists {
    let Some(socket) = torro_ipc::socket_path() else {
        return suite::Lists::failed(tr("No home directory").to_string());
    };
    let designs = listing(&socket, Request::ListDesigns, |answer| match answer {
        Response::Designs { designs } => Ok(designs),
        other => Err(other),
    });
    let fonts = listing(&socket, Request::ListFonts, |answer| match answer {
        Response::Fonts { fonts } => Ok(fonts),
        other => Err(other),
    });
    let schemes = listing(&socket, Request::ListColorSchemes, |answer| match answer {
        Response::ColorSchemes { color_schemes } => Ok(color_schemes),
        other => Err(other),
    });
    let (designs, fonts, schemes) = tokio::join!(designs, fonts, schemes);
    // Fonts are opened to check them: off the window's thread.
    let read = move || suite::Lists::read(designs, fonts, schemes);
    tokio::task::spawn_blocking(read).await.unwrap_or_else(|err| suite::Lists::failed(err.to_string()))
}

/// Asks the core `request` and takes the list out of its answer with `pick`, which hands back any
/// other answer; an error answer, another answer or no answer becomes the text to show.
async fn listing<T>(
    socket: &std::path::Path,
    request: Request,
    pick: impl FnOnce(Response) -> Result<T, Response>,
) -> Result<T, String> {
    match client::call(socket, &request).await {
        Ok(Response::Error { message, .. }) => Err(message),
        Ok(answer) => pick(answer).map_err(|other| format!("unexpected answer: {other:?}")),
        Err(err) => Err(err.to_string()),
    }
}

/// The id `settings` name for `part`.
fn chosen_id(settings: &mut Settings, part: Part) -> &mut String {
    match part {
        Part::Design => &mut settings.design,
        Part::Font => &mut settings.font,
        Part::ColorScheme => &mut settings.color_scheme,
    }
}

/// The place of `part` among the parts whose saving is on its way.
fn pending_id(pending: &mut Forced, part: Part) -> &mut Option<String> {
    match part {
        Part::Design => &mut pending.design,
        Part::Font => &mut pending.font,
        Part::ColorScheme => &mut pending.color_scheme,
    }
}

/// The request that saves the choice of `id` for `part` (Appearance): `settings.set_setting` with the
/// part's key and the id. The core sets what a design suggests with it (task L.33).
fn save_request(part: Part, id: &str) -> Request {
    Request::SetSetting { key: setting_key(part), value: serde_json::json!(id) }
}

/// The setting that chooses `part` (`settings.set_setting`).
fn setting_key(part: Part) -> torro_ipc::SettingKey {
    match part {
        Part::Design => torro_ipc::SettingKey::Design,
        Part::Font => torro_ipc::SettingKey::Font,
        Part::ColorScheme => torro_ipc::SettingKey::ColorScheme,
    }
}

/// Lays the parts chosen here whose saving is on its way (`pending`) over the reloaded `settings`,
/// and lets go of each one a `fresh` reload (one without error) carries: from then on the stored
/// setting is the choice.
fn settle(pending: &mut Forced, settings: &mut Settings, fresh: bool) {
    for part in [Part::Design, Part::Font, Part::ColorScheme] {
        let waiting = pending_id(pending, part);
        let Some(id) = waiting.take() else { continue };
        let stored = chosen_id(settings, part);
        if !(fresh && *stored == id) {
            stored.clone_from(&id);
            *waiting = Some(id);
        }
    }
}

/// Puts the examples of all three folders in place, as the core's first start does
/// (`designs::install_examples`), then creates the folder of `part` if it is missing and opens it with
/// the system's file manager ([`suite::reveal_folder`]). Returns what went wrong, for the notice above
/// the page.
fn open_folder(part: Part) -> Result<(), String> {
    crate::designs::install_examples();
    suite::reveal_folder(part)
}

/// Sends one request and reports the answer; errors come back as text.
fn send(request: Request) -> Task<Message> {
    Task::perform(answer(request), Message::Sent)
}

/// The daemon's answer to `request`: a refusal as `Err` with its message, as is no answer.
async fn answer(request: Request) -> Result<Response, String> {
    let socket = torro_ipc::socket_path().ok_or_else(|| tr("No home directory").to_string())?;
    match client::call(&socket, &request).await {
        Ok(Response::Error { message, .. }) => Err(message),
        Ok(response) => Ok(response),
        Err(err) => Err(err.to_string()),
    }
}

/// Sends one request for the page that will match its answer ([`Action::Ask`],
/// [`Action::AskConnections`]) and hands the answer to `answered`. The core's answer comes back as
/// it is, a refusal with its code; `Err` only when no answer came.
fn ask(request: Request, answered: impl FnOnce(Result<Response, String>) -> Message + Send + 'static) -> Task<Message> {
    Task::perform(
        async move {
            let socket = torro_ipc::socket_path().ok_or_else(|| tr("No home directory").to_string())?;
            client::call(&socket, &request).await.map_err(|err| err.to_string())
        },
        answered,
    )
}

/// What a refused or failed answer says, for the notice; `None` for an answer that went through.
fn refused(result: &Result<Response, String>) -> Option<String> {
    match result {
        Ok(Response::Error { message, .. }) => Some(message.clone()),
        Ok(_) => None,
        Err(message) => Some(message.clone()),
    }
}

/// What a refused or failed answer to a plain request of the page Workspaces says
/// ([`workspaces::Asked::Other`]: Load, Update, Delete, the modifiers), for the notice: `busy` and
/// `not-found` as the template dialog says them ([`template_form::refusal_words`]), every other code
/// and no answer in one general sentence. The core's own text is English for the log: it goes to
/// stderr only. `None` for an answer that went through.
fn template_refused(result: &Result<Response, String>) -> Option<String> {
    let (code, detail) = match result {
        Ok(Response::Error { code, message }) => (Some(code.as_str()), message),
        Ok(_) => return None,
        Err(detail) => (None, detail),
    };
    eprintln!("torroworkplace: a request of the page Workspaces failed ({}): {detail}", code.unwrap_or("no answer"));
    Some(
        code.and_then(template_form::refusal_words)
            .unwrap_or_else(|| tr("Something went wrong. Try again."))
            .to_string(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ui(section: Section) -> Ui {
        Ui::new(Launch { section, ..Launch::default() }).0
    }

    /// A control centre started with `torroworkplace ui <words>`.
    fn started(words: &[&str]) -> Ui {
        let args: Vec<String> = words.iter().map(|word| word.to_string()).collect();
        Ui::new(Launch::parse(&args).expect("valid parameters")).0
    }

    /// Issue #672: `--section privacy` opens Settings › Privacy with its eye struck through, before General;
    /// the demo lists its providers, and every change is one `settings.set_setting` of the privacy keys, which
    /// the demo follows without storing anything.
    #[test]
    fn privacy_opens_with_its_section_word_and_sends_its_settings() {
        use torro_core::privacy::{ForeignContent, ProviderChoice};
        use torro_settings_ui::privacy;

        let mut demo = started(&["--demo", "--section", "privacy"]);
        assert_eq!(demo.section, Section::Privacy);
        assert_eq!((Section::Privacy.label(), Section::Privacy.icon()), (tr("Privacy"), Icon::EyeOff));
        let at = |section| Section::ALL.iter().position(|each| *each == section);
        assert_eq!(at(Section::Privacy).map(|privacy| privacy + 1), at(Section::General), "right before General");
        assert_eq!(demo.data.settings.privacy, privacy::demo(), "the demo has providers to show");
        for class in [SizeClass::Narrow, SizeClass::Medium, SizeClass::Wide] {
            let _ = demo.window(class);
        }
        let _ = demo.update(Message::Privacy(privacy::Message::Content(ForeignContent::Never)));
        assert_eq!(demo.data.settings.privacy.content, ForeignContent::Never);
        let _ =
            demo.update(Message::Privacy(privacy::Message::Provider("youtube".into(), Some(ProviderChoice::Blocked))));
        assert_eq!(demo.data.settings.privacy.providers.get("youtube"), Some(&ProviderChoice::Blocked));
        let _ = demo.update(Message::Privacy(privacy::Message::Provider("youtube".into(), None)));
        assert!(!demo.data.settings.privacy.providers.contains_key("youtube"), "forgotten");
    }

    /// Issues #264, #473, #475: on an account's page the sidebar and the menu list every account
    /// beside it; the open section again leads back up to the list, another account opens its page,
    /// and either closes the menu.
    #[test]
    fn an_accounts_page_keeps_the_sections_navigation() {
        let mut ui = started(&["--demo", "--open", "account-detail"]);
        let open = ui.accounts.selected.clone().expect("an account is open");
        let children = ui.children();
        assert!(children.len() > 1, "the accounts beside it");
        assert!(children.iter().filter(|(_, _, press)| press.is_none()).count() == 1, "the open one marked");
        // Issue #473: the section's menu stays in the header of medium and narrow windows.
        assert!(ui.page_back().is_some(), "a page below the section");
        let forms: Vec<HeadForm> =
            [SizeClass::Wide, SizeClass::Medium, SizeClass::Narrow].map(|class| head_form(class, true)).to_vec();
        assert_eq!(forms, [HeadForm::Path, HeadForm::MenuThenPage, HeadForm::MenuOfPage]);
        assert_eq!(head_form(SizeClass::Narrow, false), HeadForm::Menu);
        assert_eq!(head_form(SizeClass::Wide, false), HeadForm::Title);
        for class in [SizeClass::Wide, SizeClass::Medium, SizeClass::Narrow] {
            let _ = ui.header(class, &Anchor::new());
        }
        let _ = (ui.sidebar(SidebarMode::Expanded), ui.nav_menu());
        // Another account from the menu: its page, the menu closed.
        let other = children.iter().find_map(|(_, _, press)| press.clone()).expect("another account");
        ui.menu = Some(Menu::Nav);
        let _ = ui.update(other);
        assert!(ui.menu.is_none(), "the menu closes");
        assert!(ui.accounts.selected.as_ref().is_some_and(|id| *id != open), "the other account is open");
        // The open section again: back to the list, the menu closed.
        ui.menu = Some(Menu::Nav);
        let _ = ui.update(Message::Select(Section::Accounts));
        assert!(ui.menu.is_none() && ui.accounts.selected.is_none(), "up to the list");
        assert_eq!(ui.section, Section::Accounts);
        assert!(ui.children().is_empty(), "the list has no children");
    }

    /// Issue #279: the control centre itself is one per person. A start with a target (a page, the
    /// setup), the template dialog and the demo open a window of their own: a running control centre
    /// would only come to the front and stay on its page.
    #[test]
    fn only_the_control_centre_itself_is_a_single_instance() {
        let of = |words: &[&str]| {
            let args: Vec<String> = words.iter().map(|word| word.to_string()).collect();
            instance_of(&Launch::parse(&args).expect("valid parameters"))
        };
        assert_eq!(of(&[]), Some(AppId::WORKPLACE));
        assert_eq!(of(&["--section", "overview"]), Some(AppId::WORKPLACE), "the page a plain start shows");
        for exception in [
            &["--section", "accounts"][..],
            &["--section", "workspaces"],
            // The catalog's word opens a window of its own on Overview, as the section Apps did (issue #803).
            &["--section", "apps"],
            &["--section", "assistant"],
            &["--setup"],
            &["--setup", "--step", "calendar"],
            &["--section", "accounts", "--setup-if-open", "--step", "calendar"],
            &["--demo"],
            &["--template=deep-work"],
            &["--template", "deep-work", "--saved"],
        ] {
            assert_eq!(of(exception), None, "{exception:?}");
        }
    }

    /// Issue #326: every demo state of the setup opens it, the pages of the point AI on their point.
    #[test]
    fn every_demo_state_of_the_setup_opens_it() {
        for (name, _) in Open::ALL.iter().filter(|(name, _)| name.starts_with("setup")) {
            let mut ui = started(&["--demo", "--open", name]);
            assert!(ui.setup.is_some(), "{name}");
            // Each draws in every size class, from the narrow window to the wide one.
            for size in [Size::new(1600.0, 1000.0), Size::new(800.0, 600.0), Size::new(480.0, 900.0)] {
                let _ = ui.update(Message::Resized(size));
                let _ = ui.view();
            }
        }
        let ui = started(&["--demo", "--open", "setup-ai-chat"]);
        assert_eq!(ui.setup.as_ref().map(setup::State::step), Some(setup::Step::Ai));
    }

    /// Issue #459: the window shows the shell with its top row – panel button and "General" in one
    /// row – in every layout with a sidebar or drawer; the glance and the setup keep the band.
    #[test]
    fn the_window_has_the_top_row_where_it_shows_the_shell() {
        let mut ui = started(&["--demo"]);
        for size in [Size::new(1600.0, 1000.0), Size::new(800.0, 600.0), Size::new(420.0, 780.0)] {
            let _ = ui.update(Message::Resized(size));
            assert!(ui.has_top_row(), "{size:?}");
            let _ = ui.view();
        }
        let _ = ui.update(Message::Resized(Size::new(240.0, 160.0)));
        assert!(!ui.has_top_row(), "a glance has no top row");
        let _ = ui.view();
        let mut setup = started(&["--demo", "--open", "setup-ai"]);
        for size in [Size::new(1600.0, 1000.0), Size::new(420.0, 780.0)] {
            let _ = setup.update(Message::Resized(size));
            assert!(!setup.has_top_row(), "{size:?}: the setup keeps its band");
            let _ = setup.view();
        }
    }

    /// Issue #1054: a page of the tab "Built-in" names that tab between the section and itself, and a narrow window
    /// leaves the app's name out of the top row on such a page, so the page's name keeps its room.
    #[test]
    fn a_built_in_page_names_its_tab_and_a_narrow_one_drops_the_app_title() {
        let mut ui = started(&["--demo", "--open", "file-previews"]);
        assert_eq!(ui.page_parent().map(|(name, _)| name), Some(tr("Built-in").to_string()));
        for (size, title) in [
            (Size::new(1600.0, 1000.0), true),
            (Size::new(800.0, 600.0), true),
            (Size::new(480.0, 900.0), false),
            (Size::new(390.0, 844.0), false),
        ] {
            let _ = ui.update(Message::Resized(size));
            assert_eq!(ui.shows_app_title(layout::of(size)), title, "{size:?}");
            let _ = ui.view();
        }
        // The drawer over a narrow page names the app again.
        ui.drawer = true;
        assert!(ui.shows_app_title(SizeClass::Narrow), "the drawer");
        let list = started(&["--demo", "--open", "connections"]);
        assert!(list.page_parent().is_none(), "the section's own page");
        assert!(list.shows_app_title(SizeClass::Narrow));
    }

    /// A page's name gives way last (issue #1054, the designer's round 1 of #1063): after the section's menu and the
    /// step between, the top row's title, then the actions' words; only then it breaks on two lines.
    #[test]
    fn squeeze_gives_up_the_title_then_the_actions_words() {
        assert_eq!(squeeze(100.0, 120.0, 250.0, 300.0), Squeeze::ROOMY);
        assert_eq!(squeeze(200.0, 120.0, 250.0, 300.0), Squeeze { titled: false, icons: false });
        assert_eq!(squeeze(280.0, 120.0, 250.0, 300.0), Squeeze { titled: false, icons: true });
        assert_eq!(squeeze(400.0, 120.0, 250.0, 300.0), Squeeze { titled: false, icons: true }, "then two lines");
        // A page without actions has no words to give: the room stays the untitled one.
        assert_eq!(squeeze(400.0, 120.0, 250.0, 250.0), Squeeze { titled: false, icons: false });
    }

    /// A long name of a page below the section at 800 and 390 (issue #1054, the designer's round 1 of #1063): not
    /// cut while the top row has room left – that leaves the app's title out, then the name breaks on two lines.
    #[test]
    fn a_long_page_name_takes_the_title_s_room_then_two_lines() {
        let _switching = switching();
        let mut ui = started(&["--demo", "--open", "extension-long-name"]);
        let name = launch::DEMO_LONG_NAME;
        assert_eq!(ui.page_header(SizeClass::Medium).sub_page.map(|(page, _)| page).as_deref(), Some(name));
        let _ = ui.update(Message::Resized(Size::new(800.0, 600.0)));
        assert_eq!(ui.squeeze(SizeClass::Medium), Squeeze { titled: false, icons: false }, "no actions to give");
        assert!(!ui.shows_app_title(SizeClass::Medium));
        let untitled = shell::header_room(SizeClass::Medium, ui.sidebar, 1.0, 800.0, false, false)
            - size::control_sm()
            - 2.0 * space::s();
        assert!(medium_page_width(name) > untitled, "so it breaks on two lines");
        let lines = typo::two_lines(name, typo::body_strong(), untitled - 2.0 * space::xs());
        assert_eq!(lines.len(), 2, "{lines:?}");
        let _ = ui.view();
        let _ = ui.update(Message::Resized(Size::new(390.0, 844.0)));
        assert!(!ui.shows_app_title(SizeClass::Narrow));
        assert_eq!(typo::two_lines(name, typo::body(), widgets::PATH_MENU_ROOM).len(), 2, "the menu's two lines");
        let _ = ui.view();
        // A short name keeps everything: the file previews at 800 and 1000.
        let mut previews = started(&["--demo", "--open", "file-previews"]);
        for width in [800.0, 1000.0] {
            let _ = previews.update(Message::Resized(Size::new(width, 600.0)));
            assert_eq!(previews.squeeze(SizeClass::Medium), Squeeze::ROOMY, "{width}");
        }
    }

    /// The header makes room by the actions of a page below the section ([`Ui::squeeze`]): it measures every one.
    #[test]
    fn every_action_of_a_page_below_a_section_is_measured() {
        let _switching = switching();
        for (name, _) in launch::Open::ALL {
            let ui = started(&["--demo", "--open", name]);
            let header = ui.page_header(SizeClass::Medium);
            if header.sub_page.is_some() && !header.actions.is_empty() {
                assert!(ui.page_actions_width(SizeClass::Medium) > 0.0, "{name}");
            }
        }
        // `design-switched` chose Dense, which the whole process would draw with.
        design::show(torro_core::design::Selection::standard());
    }

    /// The step between section and page stays while the section's icon still fits before it (issue #1054).
    #[test]
    fn the_step_between_goes_when_the_section_s_icon_would_not_fit() {
        let _switching = switching();
        let (step, page) = ("Built-in", "File previews");
        let needed = widgets::path_menu_icon_width() + medium_path_rest(Some(step), page);
        assert!(medium_path_fits(step, page, needed));
        assert!(!medium_path_fits(step, page, needed - 1.0));
        assert!(medium_path_rest(None, page) < medium_path_rest(Some(step), page), "the step takes room");
        assert!(medium_path_rest(None, page) > medium_page_width(page), "and so does the chevron");
    }

    /// The medium header laid out (the review of #1063): a name that fits the room `squeeze` measured stands whole on
    /// one line – also in the last points, where the section's menu and the
    /// step between are gone and must not be counted any more.
    #[test]
    fn a_medium_page_name_keeps_its_line_up_to_the_room_measured() {
        let _switching = switching();
        let _one = one_simulator();
        let mut ui = started(&["--demo", "--open", "extension-long-name"]);
        let size = Size::new(800.0, 600.0);
        let _ = ui.update(Message::Resized(size));
        let titled = shell::header_room(SizeClass::Medium, ui.sidebar, 1.0, size.width, true, false)
            - size::control_sm()
            - 2.0 * space::s();
        let mut one_line = 0;
        for letters in 1..80 {
            let name = "n".repeat(letters);
            let connections::Listing::Entries(servers) = &mut ui.data.extensions else { panic!("the demo's servers") };
            servers.iter_mut().filter(|server| server.id == "time").for_each(|server| server.name = name.clone());
            let needed = medium_page_width(&name);
            if needed > titled {
                break;
            }
            assert_eq!(ui.squeeze(SizeClass::Medium), Squeeze::ROOMY, "{letters}");
            let mut sim =
                iced_test::Simulator::with_size(iced::Settings::default(), size, ui.window(SizeClass::Medium));
            assert!(sim.find(name.as_str()).is_ok(), "{letters}: whole on one line");
            one_line += 1;
        }
        assert!(one_line > 20, "up to the room measured: {one_line}");
    }

    /// The file previews are the one page below a section with a button in its header: laid out at 800, the button is
    /// no wider than the header measured it ([`Ui::page_actions_width`]), and the page's name ends before it, as wide
    /// as it wants to be (the review of #1063).
    #[test]
    fn the_file_previews_name_ends_before_the_header_s_button() {
        let _switching = switching();
        let _one = one_simulator();
        let mut ui = started(&["--demo", "--open", "file-previews"]);
        let (name, add) = (tr("File previews"), tr("Add file type…"));
        let whole = typo::text(typo::body_strong(), name);
        let whole: Element<'_, Message> = whole.wrapping(iced::widget::text::Wrapping::None).into();
        let mut alone = iced_test::Simulator::with_size(iced::Settings::default(), Size::new(600.0, 40.0), whole);
        let whole = alone.find(name).expect("the name alone").bounds().width;
        for width in [800.0, 900.0, 1000.0] {
            let size = Size::new(width, 600.0);
            let _ = ui.update(Message::Resized(size));
            assert_eq!(layout::of(size), SizeClass::Medium);
            // The header alone, as wide as its bar: nothing of the page carries the same words.
            let bar = shell::header_room(SizeClass::Medium, ui.sidebar, 1.0, width, true, false);
            let nav = Anchor::new();
            let header = container(ui.header(SizeClass::Medium, &nav)).width(bar);
            let mut sim = iced_test::Simulator::with_size(iced::Settings::default(), Size::new(bar, 40.0), header);
            let button = sim.find(add).expect("the button's words").bounds();
            let shown = sim.find(name).expect("the page's name on one line").bounds();
            // The button's words and what stands around them: padding, icon and gap.
            let laid_out = button.width + widgets::text_button_width(true, "");
            assert!(laid_out <= ui.page_actions_width(SizeClass::Medium), "{width}: measured too narrow, {laid_out}");
            assert!(shown.width >= whole - 0.5, "{width}: whole, {shown:?} of {whole}");
            let start = button.x + button.width + style::button_padding().right - laid_out;
            assert!(shown.x + shown.width <= start, "{width}: {shown:?} runs under the button at {start}");
        }
    }

    /// "Go to {type}" finds the page's scrollable and the kind's group by their ids (the review of #1063).
    #[test]
    fn the_file_previews_carry_the_ids_the_jump_looks_for() {
        use iced_test::selector::id;
        let _switching = switching();
        let _one = one_simulator();
        let ui = started(&["--demo", "--open", "file-previews"]);
        let size = Size::new(1600.0, 1000.0);
        let mut sim = iced_test::Simulator::with_size(iced::Settings::default(), size, ui.window(SizeClass::Wide));
        assert!(sim.find(id(page_scroll())).is_ok(), "the page");
        for kind in [".acproj", ".heic"] {
            assert!(sim.find(id(connections::previews::group_id(kind))).is_ok(), "{kind}");
        }
    }

    /// The top row (issue #459), like the band before it, repeats what lies over the window.
    #[test]
    fn the_title_band_repeats_what_lies_over_the_window() {
        let mut ui = started(&["--demo"]);
        let _ = ui.update(Message::Resized(Size::new(800.0, 600.0)));
        assert!(ui.has_top_row(), "the row that repeats it");
        assert_eq!(ui.cover(), Cover::Nothing);
        ui.drawer = true;
        assert_eq!(ui.cover(), Cover::Drawer, "the drawer over a medium window");
        let _ = ui.update(Message::Resized(Size::new(240.0, 160.0)));
        assert_eq!(ui.cover(), Cover::Nothing, "a glance shows no drawer");

        let mut remove = started(&["--demo", "--open", "remove"]);
        remove.drawer = true;
        for size in [Size::new(1600.0, 1000.0), Size::new(800.0, 600.0), Size::new(420.0, 780.0)] {
            let _ = remove.update(Message::Resized(size));
            assert_eq!(remove.cover(), Cover::Dialog, "{size:?}: the dialog dims the whole window");
            assert!(remove.has_top_row(), "{size:?}: the dialog lies over the top row");
            let _ = remove.view();
        }
    }

    /// Issue #604: the sidebar and the providers' column of Accounts are dragged inside their limits,
    /// come back from `ui.json`, and the page measures with the dragged sidebar.
    #[test]
    fn the_sidebar_and_the_providers_column_are_dragged() {
        let mut ui = started(&["--demo"]);
        let _ = ui.update(Message::Resized(Size::new(1600.0, 1000.0)));
        let stored = HashMap::from([(SIDE_KEY.to_string(), 300.0), (accounts::PROVIDERS_KEY.to_string(), 320.0)]);
        let _ = ui.update(Message::StoredWidths(stored));
        assert_eq!(ui.sidebar_room(), 300.0);
        assert_eq!(ui.content_room(), 1600.0 - 300.0 - layout::inset());
        let _ = ui.update(Message::SidebarWidth(SplitEvent::Grab));
        let _ = ui.update(Message::SidebarWidth(SplitEvent::Drag(9999.0)));
        let _ = ui.view();
        let _ = ui.update(Message::SidebarWidth(SplitEvent::Release));
        assert_eq!(ui.sidebar_room(), 2.0 * size::sidebar(), "at most twice the default");
        let _ = ui.update(Message::Select(Section::Accounts));
        let content = ui.content_room();
        let divider = accounts::provider_divider(&ui.accounts, &ui.data, SizeClass::Wide, content);
        assert_eq!(divider, Some((320.0, false)), "the stored width of the providers' column");
        let providers = |event| Message::Accounts(accounts::Message::Providers(event));
        let _ = ui.update(providers(SplitEvent::Grab));
        let _ = ui.update(providers(SplitEvent::Drag(10.0)));
        let _ = ui.view();
        let _ = ui.update(providers(SplitEvent::Release));
        assert_eq!(ui.accounts.providers_width.width(accounts::provider_limits(content)), 0.75 * size::sidebar());
    }

    #[test]
    fn the_sidebar_collapses_in_wide_and_opens_the_drawer_elsewhere() {
        let mut ui = started(&["--demo"]);
        assert_eq!(ui.sidebar, SidebarMode::Expanded, "expanded until ui.json says otherwise");
        let _ = ui.update(Message::UiState(UiState { sidebar: SidebarMode::Rail }));
        let _ = ui.update(Message::Resized(Size::new(1440.0, 900.0)));
        let _ = ui.update(Message::ToggleSidebar);
        assert_eq!((ui.sidebar, ui.drawer), (SidebarMode::Expanded, false), "wide: the choice flips");
        for size in [Size::new(800.0, 600.0), Size::new(420.0, 780.0)] {
            let _ = ui.update(Message::Resized(size));
            let _ = ui.update(Message::ToggleSidebar);
            assert!(ui.drawer, "{size:?}: the panel button opens the drawer");
            let _ = ui.update(Message::ToggleSidebar);
            assert!(!ui.drawer, "{size:?}: and closes it");
            assert_eq!(ui.sidebar, SidebarMode::Expanded, "{size:?}: the wide choice stays");
        }
    }

    #[test]
    fn the_bracket_toggles_the_sidebar_unless_a_field_took_it() {
        use iced::keyboard::{Event, Key, Location, Modifiers, key::Physical};
        let press = || {
            iced::Event::Keyboard(Event::KeyPressed {
                key: Key::Character("[".into()),
                modified_key: Key::Character("[".into()),
                physical_key: Physical::Unidentified(iced::keyboard::key::NativeCode::Unidentified),
                location: Location::Standard,
                modifiers: Modifiers::empty(),
                text: Some("[".into()),
                repeat: false,
            })
        };
        let id = iced::window::Id::unique();
        assert!(matches!(keys(press(), iced::event::Status::Ignored, id), Some(Message::ToggleSidebar)));
        assert!(keys(press(), iced::event::Status::Captured, id).is_none(), "typed into a text field");
    }

    #[test]
    fn the_window_builds_with_the_rail_in_every_layout() {
        let mut ui = started(&["--demo"]);
        for sidebar in [SidebarMode::Expanded, SidebarMode::Rail] {
            let _ = ui.update(Message::UiState(UiState { sidebar }));
            for class in [SizeClass::Narrow, SizeClass::Medium, SizeClass::Wide] {
                let _ = ui.window(class);
            }
        }
    }

    fn loaded(appearance: Appearance, error: Option<&str>) -> Message {
        let settings = Settings { appearance, ..Settings::default() };
        Message::Loaded(Box::new(Data { settings, error: error.map(String::from), ..Data::default() }))
    }

    #[test]
    fn theme_follows_the_stored_appearance() {
        let _switching = switching();
        let mut ui = ui(Section::Overview);
        let _ = ui.update(Message::SystemMode(Mode::Light));
        assert_eq!(ui.theme(), theme::light(), "System follows the desktop");
        let _ = ui.update(loaded(Appearance::Dark, None));
        assert_eq!(ui.theme(), theme::theme());
        let _ = ui.update(loaded(Appearance::Light, None));
        let _ = ui.update(Message::SystemMode(Mode::Dark));
        assert_eq!(ui.theme(), theme::light(), "an explicit choice ignores the desktop");
    }

    /// Held by every test that can switch the process's appearance – a reload without an error, a
    /// choice, a sample of the demo. `Follow::new` holds the appearance active when the window is built,
    /// and a reload beside it switches back to that, so a test that checks what was drawn would see
    /// another test's colours (issue #318). Held as well by the tests that compare tokens read at
    /// different moments, which a switch in between would set apart.
    static SWITCHING: std::sync::Mutex<()> = std::sync::Mutex::new(());

    /// Takes `SWITCHING`; a test that failed while holding it leaves nothing to clean up.
    pub(super) fn switching() -> std::sync::MutexGuard<'static, ()> {
        SWITCHING.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// The design comes with the settings (task L.3): the window draws with the spacing level from the
    /// next frame, an unreachable core changes nothing, and `--design` of the demo wins.
    #[test]
    fn the_stored_design_is_drawn_and_the_demo_parameter_wins() {
        let _switching = switching();
        let with_design = |id: &str, error: Option<&str>| {
            let settings = Settings { design: id.into(), ..Settings::default() };
            Message::Loaded(Box::new(Data { settings, error: error.map(String::from), ..Data::default() }))
        };
        let mut ui = ui(Section::General);
        ui.design = Follow::new(None).in_folders(design::Folders::default());
        // Only the design changes, so there is no font to load (task L.21).
        let _ = ui.update(with_design("dense", None));
        assert_eq!(design::active().id, "dense");
        let _ = ui.update(with_design("torro", Some("core is not running")));
        assert_eq!(design::active().id, "dense", "an empty answer keeps the design");
        let _ = ui.update(with_design("torro", None));
        assert!(design::active().is_standard());

        let mut demo = started(&["--demo", "--design", "torro"]);
        demo.design = Follow::new(None).in_folders(design::Folders::default());
        let _ = demo.update(with_design("dense", None));
        assert!(design::active().is_standard(), "the parameter beats the stored design");
    }

    /// Appearance (tasks L.4, L.23, L.37, issue #484): opening the page lists the parts; the demo has
    /// the three spacing levels and its samples, a broken font and colour scheme and a colour scheme
    /// that is only dark, with the standard drawn.
    #[test]
    fn the_design_state_lists_the_demo_parts() {
        // `--design` and `--font` below set what the process draws with.
        let _switching = switching();
        let demo = started(&["--demo", "--open", "design"]);
        assert_eq!(demo.section, Section::Appearance);
        let usable =
            |ids: [&'static str; 5], of: &dyn Fn(&str) -> bool| ids.into_iter().filter(|id| of(id)).collect::<Vec<_>>();
        let designs = usable(["torro", "comfort", "dense", "console", "harbor"], &|id| {
            suite::design_of(&demo.general.suite, id).is_some()
        });
        assert_eq!(designs, ["torro", "comfort", "dense"], "the three levels, no old design");
        let fonts = usable(["torro", "tabular", "brush", "gone", "plex"], &|id| {
            suite::font_of(&demo.general.suite, id).is_some()
        });
        assert_eq!(fonts, ["torro", "tabular"]);
        let schemes = usable(["torro", "harbor", "paper", "midnight", "neon"], &|id| {
            suite::scheme_of(&demo.general.suite, id).is_some()
        });
        assert_eq!(schemes, ["torro", "harbor", "paper", "midnight"]);
        assert!(suite::scheme_of(&demo.general.suite, "midnight").is_some_and(|scheme| scheme.dark_only));
        assert_eq!(demo.data.settings.design, "torro", "the standard is drawn");
        assert!(demo.page_overlay().is_none(), "the dropdown is closed");
        let _ = demo.view();

        let schemes = started(&["--demo", "--open", "design-schemes"]);
        assert!(schemes.page_overlay().is_some(), "the colour scheme's dropdown is open");
        let _ = schemes.view();
        // Issue #299: the font's dropdown, open and with a search typed.
        for open in ["design-fonts", "design-fonts-search"] {
            let fonts = started(&["--demo", "--open", open]);
            assert!(fonts.page_overlay().is_some(), "{open}: the font's dropdown is open");
            let _ = fonts.view();
        }

        let parts = started(&["--demo", "--open", "design", "--design", "torro", "--font", "torro"]);
        assert_eq!((parts.data.settings.design.as_str(), parts.data.settings.font.as_str()), ("torro", "torro"));

        let mut real = ui(Section::Overview);
        assert!(suite::unlisted(&real.general.suite));
        assert!(real.update(Message::Select(Section::Appearance)).units() > 0, "opening the page asks the core");
        // General no longer shows the looks, but asks for the stored map data (issue #355).
        assert!(real.update(Message::Select(Section::General)).units() > 0, "General asks for the map data");
        assert!(real.update(Message::Select(Section::Workspaces)).units() == 0, "other pages do not");
        assert!(real.update(Message::Select(Section::Accounts)).units() > 0, "Accounts asks for TorroMail's accounts");
    }

    /// Review fix of issue #243: an answer the page Workspaces asked for goes only to it. A refusal of
    /// one of its plain requests is the notice; one of the dialog's stays in the dialog; a success
    /// clears the notice. Answers for other pages (`Sent`) no longer reach the dialog.
    #[test]
    fn workspaces_answers_go_to_the_request_that_asked() {
        let mut ui = ui(Section::Workspaces);
        let busy = || Ok(Response::Error { code: "busy".into(), message: "another save or load is running".into() });
        let _ = ui.update(Message::Answered(workspaces::Asked::Other, busy()));
        assert_eq!(ui.notice.as_deref(), Some(tr("A template is being loaded or saved. Try again in a moment.")));
        let _ = ui.update(Message::Answered(workspaces::Asked::Other, Ok(Response::Ok)));
        assert!(ui.notice.is_none());

        let mut demo = started(&["--demo", "--open", "save-template"]);
        assert!(demo.page_overlay().is_some(), "the dialog in the mode Save");
        // Another page's answer (an `Ok` like the delete's) does not close it.
        let _ = demo.update(Message::Sent(Ok(Response::Ok)));
        assert!(demo.page_overlay().is_some());
        let _ = demo.update(Message::Answered(workspaces::Asked::Other, Ok(Response::Ok)));
        assert!(demo.page_overlay().is_some());
    }

    /// Second review fix: a refusal of a plain request of the page Workspaces is the notice in words for
    /// people, `busy` and `not-found` as the template dialog says them, any other code and no answer in
    /// the general sentence; the core's English text never shows.
    #[test]
    fn workspaces_refusals_are_translated() {
        let refusal = |code: &str| Ok(Response::Error { code: code.into(), message: "core text".into() });
        let mut ui = ui(Section::Workspaces);
        let cases = [
            (refusal("busy"), tr("A template is being loaded or saved. Try again in a moment.")),
            (refusal("not-found"), tr("This template no longer exists. It may have been deleted.")),
            (refusal("unsupported"), tr("Something went wrong. Try again.")),
            (Err("connection refused".to_string()), tr("Something went wrong. Try again.")),
        ];
        for (answer, words) in cases {
            let _ = ui.update(Message::Answered(workspaces::Asked::Other, answer));
            assert_eq!(ui.notice.as_deref(), Some(words));
        }
    }

    /// A design chosen on the Appearance page is drawn in this window at once and saved; a reload that
    /// left before the save does not switch back, a refusal does.
    #[test]
    fn a_chosen_design_is_drawn_at_once_and_saved() {
        let _switching = switching();
        let with_design = |id: &str| {
            let settings = Settings { design: id.into(), ..Settings::default() };
            Message::Loaded(Box::new(Data { settings, ..Data::default() }))
        };
        let mut ui = ui(Section::General);
        ui.design = Follow::new(None).in_folders(design::Folders::default());

        let task =
            ui.update(Message::General(general::Message::Suite(suite::Message::Choose(Part::Design, "dense".into()))));
        assert_eq!(design::active().id, "dense", "drawn at once, before the core answers");
        assert!(task.units() >= 1, "the request that saves it; a level loads no font");
        assert_eq!(ui.data.settings.design, "dense", "the segment moves at once");

        let _ = ui.update(with_design("torro"));
        assert_eq!(design::active().id, "dense", "a reload from before the save does not switch back");
        assert_eq!(ui.data.settings.design, "dense");
        let _ = ui.update(with_design("dense"));
        assert_eq!(ui.pending_look, Forced::default(), "saved");

        let _ =
            ui.update(Message::General(general::Message::Suite(suite::Message::Choose(Part::Design, "torro".into()))));
        assert!(design::active().is_standard());
        let _ = ui.update(Message::Sent(Err("the core refused it".into())));
        let _ = ui.update(with_design("dense"));
        assert_eq!(design::active().id, "dense", "a refused choice gives way to the stored one");
        assert_eq!(ui.notice.as_deref(), Some("the core refused it"));

        design::set(torro_core::design::Design::standard());
    }

    /// Task L.23: a font or a colour scheme chosen on the Appearance page is drawn at once and saved
    /// with its own key, the other parts stay; a reload follows all three settings, and one from
    /// before the save does not switch back. Only the font loads files.
    #[test]
    fn a_chosen_font_and_colour_scheme_are_drawn_at_once_and_saved() {
        let _switching = switching();
        let root = tempfile::tempdir().expect("temp dir");
        // The standard's values under ids of their own, so the tests beside see the same tokens.
        let write = |folder: &str, id: &str, file: &str| {
            std::fs::create_dir_all(root.path().join(folder).join(id)).expect("folder");
            let toml = "format = 1\n[about]\nname = \"Torro\"\nversion = \"1.0.0\"\n";
            std::fs::write(root.path().join(folder).join(id).join(file), toml).expect("toml");
        };
        let font = format!("font-{}", std::process::id());
        write("fonts", &font, "font.toml");
        write("color-schemes", "calm", "color-scheme.toml");
        let folders = design::Folders {
            fonts: Some(root.path().join("fonts")),
            color_schemes: Some(root.path().join("color-schemes")),
        };
        let reloaded = |font: &str, scheme: &str| {
            let settings = Settings { font: font.into(), color_scheme: scheme.into(), ..Settings::default() };
            Message::Loaded(Box::new(Data { settings, ..Data::default() }))
        };
        let mut ui = ui(Section::Appearance);
        ui.design = Follow::new(None).in_folders(folders);

        let task = ui.update(Message::General(general::Message::Suite(suite::Message::Choose(
            Part::ColorScheme,
            "calm".into(),
        ))));
        assert_eq!(torro_gui::scheme::active().id, "calm", "drawn at once");
        assert!(design::active().is_standard() && torro_gui::font::active().is_standard(), "the others stay");
        assert_eq!(task.units(), 1, "only the request that saves it: a colour scheme loads nothing");
        assert_eq!(ui.data.settings.color_scheme, "calm");

        let task =
            ui.update(Message::General(general::Message::Suite(suite::Message::Choose(Part::Font, font.clone()))));
        assert_eq!(torro_gui::font::active().id, font);
        assert!(task.units() > 1, "the save and the font's files");
        assert_eq!(torro_gui::scheme::active().id, "calm", "the colour scheme stays");

        let _ = ui.update(reloaded("torro", "torro"));
        assert_eq!(Chosen::active(), Chosen { font: font.clone(), color_scheme: "calm".into(), ..Chosen::standard() });
        assert_eq!((ui.data.settings.font.as_str(), ui.data.settings.color_scheme.as_str()), (font.as_str(), "calm"));
        let _ = ui.update(reloaded(&font, "calm"));
        assert_eq!(ui.pending_look, Forced::default(), "both saved");

        // Another window chose: the reload brings it, each part from its folder.
        let _ = ui.update(reloaded("torro", "torro"));
        assert_eq!(Chosen::active(), Chosen::standard(), "a reload follows font and colour scheme too");
        let _ = ui.update(reloaded("torro", "calm"));
        assert_eq!(torro_gui::scheme::active().id, "calm");

        design::show(torro_core::design::Selection::standard());
    }

    /// The parts on their way are laid over a reload until one carries them; a reload with an error
    /// keeps them all.
    #[test]
    fn pending_parts_stay_until_a_reload_carries_them() {
        let mut pending = Forced { design: Some("paper".into()), font: Some("plex".into()), color_scheme: None };
        // Every reload brings settings of its own.
        let reload = || Settings { design: "paper".into(), color_scheme: "nord".into(), ..Settings::default() };
        let mut failed = Settings::default();
        settle(&mut pending, &mut failed, false);
        assert_eq!(pending.design.as_deref(), Some("paper"), "an answer with an error carries nothing");
        assert_eq!((failed.design.as_str(), failed.font.as_str()), ("paper", "plex"), "and shows the choices");
        let mut settings = reload();
        settle(&mut pending, &mut settings, true);
        assert_eq!(pending, Forced { font: Some("plex".into()), ..Forced::default() }, "the design is saved");
        assert_eq!((settings.font.as_str(), settings.color_scheme.as_str()), ("plex", "nord"));
        let mut stored = Settings { font: "plex".into(), ..Settings::default() };
        settle(&mut pending, &mut stored, true);
        assert!(pending.is_empty());
        assert_eq!(setting_key(Part::Font), torro_ipc::SettingKey::Font);
        assert_eq!(setting_key(Part::ColorScheme), torro_ipc::SettingKey::ColorScheme);
    }

    /// The demo has no folder and no core: a choice draws its sample from memory and sends
    /// nothing.
    #[test]
    fn the_demo_draws_a_chosen_sample_and_saves_nothing() {
        let _switching = switching();
        let mut demo = started(&["--demo", "--open", "design"]);
        demo.data.settings.design = "dense".into();
        let _ = demo
            .update(Message::General(general::Message::Suite(suite::Message::Choose(Part::Design, "torro".into()))));
        assert_eq!(demo.data.settings.design, "torro");
        assert!(design::active().is_standard());
        // A font, not a colour scheme: the tests beside compare themes, which a font leaves alone.
        let _ = demo
            .update(Message::General(general::Message::Suite(suite::Message::Choose(Part::Font, "tabular".into()))));
        assert_eq!(torro_gui::font::active().id, "tabular", "drawn from memory");
        assert!(demo.pending_look.is_empty(), "nothing is saved, so nothing waits");
        let _ =
            demo.update(Message::General(general::Message::Suite(suite::Message::Choose(Part::Font, "brush".into()))));
        assert_eq!(torro_gui::font::active().id, "tabular", "a broken sample has nothing to draw with");
        assert_eq!(demo.data.settings.font, "brush", "the check mark falls back to the standard (drawn)");
        let _ =
            demo.update(Message::General(general::Message::Suite(suite::Message::Choose(Part::Font, "torro".into()))));
        assert!(torro_gui::font::active().is_standard());
        let _ = demo.update(Message::General(general::Message::Suite(suite::Message::OpenFolder(Part::Font))));
        assert_eq!(demo.notice, None, "the demo opens nothing");
    }

    /// Task L.37, issue #484: choosing on the Appearance page saves with `settings.set_setting` and the
    /// part's key; a spacing level sets nothing else, so the mail view stays when the reload that
    /// carries it comes – a reload from before the save does not count.
    #[test]
    fn a_chosen_design_is_saved_with_its_key_and_nothing_else() {
        let _switching = switching();
        for (part, key) in [
            (Part::Design, torro_ipc::SettingKey::Design),
            (Part::Font, torro_ipc::SettingKey::Font),
            (Part::ColorScheme, torro_ipc::SettingKey::ColorScheme),
        ] {
            let request = save_request(part, "dense");
            assert!(
                matches!(&request, Request::SetSetting { key: sent, value } if *sent == key && value == "dense"),
                "{request:?}"
            );
        }

        let mut ui = ui(Section::Appearance);
        let _ = ui.update(Message::Looks(Box::new(suite::demo_looks())));
        let reloaded = |design: &str| {
            let settings = Settings { design: design.into(), ..Settings::default() };
            Message::Loaded(Box::new(Data { settings, ..Data::default() }))
        };
        let _ = ui.update(reloaded("torro"));
        let task =
            ui.update(Message::General(general::Message::Suite(suite::Message::Choose(Part::Design, "dense".into()))));
        assert!(task.units() >= 1, "the request that saves it");
        let _ = ui.update(reloaded("torro"));
        assert_eq!(ui.pending_look.design.as_deref(), Some("dense"), "a reload from before the save");
        let _ = ui.update(reloaded("dense"));
        assert!(ui.pending_look.is_empty(), "saved");
        assert_eq!(ui.data.settings.mail_view, Settings::default().mail_view, "the mail view stays");

        design::show(torro_core::design::Selection::standard());
    }

    /// Issue #484: `--open design-switched` chooses Dense in the demo: drawn at once, and nothing else
    /// switches with it – font and mail view stay.
    #[test]
    fn the_demo_switches_only_the_spacing_level() {
        let _switching = switching();
        let demo = started(&["--demo", "--open", "design-switched"]);
        assert_eq!(demo.data.settings.design, "dense");
        assert_eq!(demo.data.settings.mail_view, Settings::default().mail_view);
        assert_eq!(demo.data.settings.font, Settings::default().font);
        assert_eq!(design::active().id, "dense", "drawn at once");
        let _ = demo.view();
        design::show(torro_core::design::Selection::standard());
    }

    #[test]
    fn an_unreachable_core_keeps_the_colours() {
        let _switching = switching();
        let mut ui = ui(Section::Overview);
        let _ = ui.update(loaded(Appearance::Light, None));
        let _ = ui.update(loaded(Appearance::System, Some("core is not running")));
        assert_eq!(ui.theme(), theme::light());
    }

    #[test]
    fn the_page_loads_until_the_core_answers() {
        let mut ui = ui(Section::Accounts);
        assert!(!ui.loaded);
        let _ = ui.update(loaded(Appearance::System, Some("core is not running")));
        assert!(ui.loaded, "a failed answer ends the loading state too");
    }

    /// Task W.9: `--setup-if-open` (once an app's "Open Settings") opens the setup at its step while the setup is not done,
    /// else the section; the overview and General open it at its first step.
    #[test]
    fn the_setup_opens_from_an_app_only_while_it_is_not_done() {
        let _switching = switching();
        let pending = started(&["--section", "accounts", "--setup-if-open", "--step", "calendar"]);
        assert!(pending.setup.is_none(), "without the demo it waits for the settings");
        let mut ui = pending;
        let mut data = launch::demo_data();
        data.status = Some(Status {
            version: String::new(),
            backend: "hyprland".into(),
            workspace: None,
            templates: 0,
            busy: false,
            wm_version: None,
            shortcuts: None,
        });
        let _ = ui.update(Message::Loaded(Box::new(data.clone())));
        assert!(ui.setup.is_some(), "the setup is pending");

        let mut done = started(&["--section", "accounts", "--setup-if-open", "--step", "calendar"]);
        data.settings.setup = torro_core::settings::Setup { state: SetupState::Done, version: 1 };
        let _ = done.update(Message::Loaded(Box::new(data)));
        assert!(done.setup.is_none() && done.section == Section::Accounts, "done: the accounts page");

        let mut overview = started(&["--demo"]);
        let _ = overview.update(Message::Overview(overview::Message::OpenSetup));
        assert!(overview.setup.is_some());
        let mut general = started(&["--demo", "--section", "general"]);
        let _ = general.update(Message::General(general::Message::RunSetup));
        assert!(general.setup.is_some());
    }

    /// Issue #396: a reload that does not reach the core keeps every list and shows why as a line;
    /// only a window that never reached it says so over the whole page.
    #[test]
    fn a_failed_reload_keeps_the_lists() {
        let mut ui = ui(Section::Accounts);
        let mut data = launch::demo_data();
        data.status = Some(Status {
            version: String::new(),
            backend: "hyprland".into(),
            workspace: None,
            templates: 0,
            busy: false,
            wm_version: None,
            shortcuts: None,
        });
        let _ = ui.update(Message::Loaded(Box::new(data.clone())));
        assert!(!ui.data.accounts.is_empty(), "the demo has accounts");
        let failed = Data { error: Some("connection refused".into()), ..Data::default() };
        let _ = ui.update(Message::Loaded(Box::new(failed)));
        assert_eq!(ui.data.accounts, data.accounts, "the lists stay");
        assert!(ui.data.status.is_some() && ui.data.error.as_deref() == Some("connection refused"));
        let _ = ui.view();
        let _ = ui.update(Message::Loaded(Box::new(data)));
        assert!(ui.data.error.is_none(), "the next answer takes the line away");
    }

    /// The messages `task` gives, as the runtime hands them to `update`.
    fn messages(task: Task<Message>) -> Vec<Message> {
        use iced::futures::StreamExt as _;
        let Some(stream) = iced_test::runtime::task::into_stream(task) else { return Vec::new() };
        let actions = iced::futures::executor::block_on(stream.collect::<Vec<_>>());
        actions
            .into_iter()
            .filter_map(|action| match action {
                iced_test::runtime::Action::Output(message) => Some(message),
                _ => None,
            })
            .collect()
    }

    /// Issue #1030: "Retry" of a mail account turns until the load started after the core's answer is here;
    /// a load started before it ends nothing, so a quick second click starts no second sign-in. The answer's
    /// own reload is followed through `update`, with a loader that needs no core. The demo, which loads
    /// nothing, ends it with the answer.
    #[test]
    fn retry_turns_until_the_load_after_its_answer() {
        const WORK: &str = "mail:anna@work.example.net";
        let refused = || Ok(Response::Error { code: "auth".into(), message: "Password was refused".into() });
        let mut ui = ui(Section::Accounts);
        // Its list holds one account only, to tell it from the ones loaded before.
        ui.loader = |_, _, _| {
            let mut listed = launch::demo_data();
            listed.accounts.truncate(1);
            Task::done(Message::Loaded(Box::new(listed)))
        };
        // The app catalog is not due: the reload asks nothing but the stand-in.
        ui.catalog_at = Some(Instant::now());
        let data = launch::demo_data();
        let _ = ui.update(Message::Loaded(Box::new(data.clone())));
        ui.accounts.retrying = Some(WORK.into());
        let reload = messages(ui.update(Message::SignInRetried(WORK.into(), refused())));
        assert_eq!(ui.accounts.retrying.as_deref(), Some(WORK), "turns on after the answer");
        let _ = ui.update(Message::Loaded(Box::new(data.clone())));
        assert_eq!(ui.accounts.retrying.as_deref(), Some(WORK), "a load started before the answer");
        assert!(!reload.is_empty(), "the answer reloads");
        for message in reload {
            let _ = ui.update(message);
        }
        assert_eq!(ui.accounts.retrying, None, "the load after the answer");
        assert_eq!(ui.data.accounts.len(), 1, "and goes on as a load");

        let mut demo = started(&["--demo", "--section", "accounts"]);
        demo.accounts.retrying = Some(WORK.into());
        let _ = demo.update(Message::SignInRetried(WORK.into(), refused()));
        assert_eq!(demo.accounts.retrying, None);
    }

    #[test]
    fn choosing_a_section_closes_menu_and_drawer() {
        let mut ui = ui(Section::Overview);
        let _ = ui.update(Message::ToggleDrawer);
        let _ = ui.update(Message::ToggleMenu(Menu::Nav));
        assert_eq!(ui.menu, Some(Menu::Nav));
        let _ = ui.update(Message::Select(Section::Workspaces));
        assert_eq!(ui.section, Section::Workspaces);
        assert_eq!((ui.menu, ui.drawer), (None, false));
        let _ = ui.update(Message::ToggleMenu(Menu::Nav));
        let _ = ui.update(Message::ToggleMenu(Menu::Nav));
        assert_eq!(ui.menu, None, "the trigger closes its own menu");
    }

    #[test]
    fn escape_closes_the_menu_before_the_dialog_below_it() {
        let mut ui = ui(Section::Overview);
        let _ = ui.update(Message::Select(Section::Accounts));
        assert_eq!(ui.section, Section::Accounts);
        let _ = ui.update(Message::Accounts(accounts::Message::Add(wizard::Provider::Nextcloud)));
        assert!(ui.accounts.wizard.is_some());
        ui.menu = Some(Menu::Nav);
        let _ = ui.update(Message::Escape);
        assert_eq!(ui.menu, None);
        assert!(ui.accounts.wizard.is_some(), "the dialog stays for the next Escape");
        let _ = ui.update(Message::Escape);
        assert!(ui.accounts.wizard.is_none());
    }

    /// One `iced_test::Simulator` at a time: several in parallel threads crash the test process
    /// (as in `torro_gui::shell`'s tests).
    pub(super) fn one_simulator() -> std::sync::MutexGuard<'static, ()> {
        static ONE: std::sync::Mutex<()> = std::sync::Mutex::new(());
        ONE.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Issue #803: "General" stands at the sidebar's foot, expanded and as a rail, since the top row
    /// has no settings button here.
    #[test]
    fn general_stands_at_the_foot_of_the_sidebar_and_of_the_rail() {
        let _one = one_simulator();
        let ui = started(&["--demo"]);
        let height = 900.0;
        let mut expanded = iced_test::Simulator::with_size(
            iced::Settings::default(),
            Size::new(size::sidebar(), height),
            ui.sidebar(SidebarMode::Expanded),
        );
        assert!(expanded.click(tr("General")).is_ok(), "the row with its name");
        assert!(expanded.into_messages().any(|m| matches!(m, Message::Select(Section::General))));
        // The rail shows only icons: the lowest row that answers is General's.
        let mut rail = iced_test::Simulator::with_size(
            iced::Settings::default(),
            Size::new(shell::rail(), height),
            ui.sidebar(SidebarMode::Rail),
        );
        let mut lowest = None;
        for y in (0..height as u32).step_by(4) {
            rail.point_at(iced::Point::new(shell::rail() / 2.0, y as f32));
            rail.simulate(iced_test::simulator::click());
        }
        for message in rail.into_messages() {
            if let Message::Select(section) = message {
                lowest = Some(section);
            }
        }
        assert_eq!(lowest, Some(Section::General));
    }

    /// Issue #803: the control centre's top row has no settings button – the window is the settings –
    /// and its sidebar no search and no "New": nothing at the top right or at the top of the sidebar
    /// leads to General or to Accounts.
    #[test]
    fn the_control_centre_has_no_settings_button_and_no_sidebar_tools() {
        let _one = one_simulator();
        let mut ui = started(&["--demo"]);
        let size = Size::new(1600.0, 1000.0);
        ui.size = size;
        let mut sim = iced_test::Simulator::with_size(iced::Settings::default(), size, ui.window(SizeClass::Wide));
        // The top right corner, where the settings button stood (issue #530).
        for x in (0..96).step_by(4) {
            for y in (0..48).step_by(4) {
                sim.point_at(iced::Point::new(size.width - x as f32, y as f32));
                sim.simulate(iced_test::simulator::click());
            }
        }
        let messages: Vec<Message> = sim.into_messages().collect();
        assert!(!messages.iter().any(|m| matches!(m, Message::Select(Section::General))), "no settings button");
        // Above the first section, where search and "New" stood.
        let mut sidebar = iced_test::Simulator::with_size(
            iced::Settings::default(),
            Size::new(size::sidebar(), 900.0),
            ui.sidebar(SidebarMode::Expanded),
        );
        let first = sidebar.find(tr("Overview")).expect("the first section").bounds();
        for x in (0..size::sidebar() as u32).step_by(4) {
            for y in (0..first.y as u32).step_by(4) {
                sidebar.point_at(iced::Point::new(x as f32, y as f32));
                sidebar.simulate(iced_test::simulator::click());
            }
        }
        assert!(sidebar.find(tr("New")).is_err(), "no \"New\"");
        // Over the text of the first row a click still lands on that row, never on anything else.
        assert!(
            sidebar.into_messages().all(|m| matches!(m, Message::Select(Section::Overview))),
            "no tools over the sections"
        );
    }

    #[test]
    fn sections_have_distinct_icons() {
        for (i, a) in Section::ALL.iter().enumerate() {
            for b in &Section::ALL[i + 1..] {
                assert_ne!(a.icon(), b.icon(), "{a:?} and {b:?}");
            }
        }
        assert!(Section::nav().all(|section| section != Section::General), "General sits at the foot");
        assert!(Section::nav().any(|section| section == Section::Appearance), "Appearance is in plain sight");
        assert_eq!(Section::from_arg("appearance"), Some(Section::Appearance));
    }

    #[test]
    fn page_margin_follows_the_size_class() {
        let _switching = switching();
        assert_eq!(page_margin(SizeClass::Wide), layout::page_padding());
        assert_eq!(page_margin(SizeClass::Medium), Padding::new(space::xl()), "24 in the standard design");
        assert_eq!(page_margin(SizeClass::Narrow), Padding::new(space::l()));
        assert_eq!(page_margin(SizeClass::Mini), Padding::new(space::m()));
    }

    #[test]
    fn the_window_builds_in_every_class_and_state() {
        let _switching = switching();
        let mut ui = ui(Section::Accounts);
        for class in [SizeClass::Mini, SizeClass::Strip, SizeClass::Narrow, SizeClass::Medium, SizeClass::Wide] {
            let _ = ui.window(class);
        }
        let _ = ui.update(loaded(Appearance::System, None));
        let _ = ui.update(Message::ToggleMenu(Menu::Nav));
        for class in [SizeClass::Narrow, SizeClass::Medium, SizeClass::Wide] {
            let _ = ui.window(class);
        }
        let _ = ui.update(Message::Accounts(accounts::Message::Add(wizard::Provider::Mail)));
        for class in [SizeClass::Narrow, SizeClass::Medium, SizeClass::Wide] {
            let _ = ui.window(class);
        }
    }

    #[test]
    fn page_dialogs_lie_over_the_whole_window() {
        let mut ui = ui(Section::Accounts);
        assert!(ui.page_overlay().is_none());
        let _ = ui.update(Message::Accounts(accounts::Message::Add(wizard::Provider::Mail)));
        assert!(ui.page_overlay().is_some(), "the add-account dialog is a window layer");
        let _ = ui.update(Message::Select(Section::Overview));
        assert!(ui.page_overlay().is_none(), "another section shows no dialog of the accounts page");
    }

    #[test]
    fn the_approvals_section_counts_the_open_ones_and_decides_through_the_core() {
        let mut demo = started(&["--demo", "--section", "approvals"]);
        assert_eq!(demo.section, Section::Approvals);
        let open = demo.data.approvals.iter().filter(|approval| approval.state.is_pending()).count();
        assert!(open > 0 && open < demo.data.approvals.len());
        assert_eq!(demo.trail(Section::Approvals), Trail::Count(open), "decided ones are not counted");
        for class in [SizeClass::Narrow, SizeClass::Medium, SizeClass::Wide] {
            let _ = demo.window(class);
        }

        let id = demo.data.approvals[0].id.clone();
        let action = approvals::update(
            &mut demo.approvals,
            approvals::Message::Decide { id: id.clone(), allow: false },
            &demo.data,
        );
        assert!(
            matches!(action, Action::Send(Request::DecideApproval { id: ref sent, allow: false, .. }) if *sent == id)
        );
        assert_eq!(ui(Section::Approvals).perform(action).units(), 1, "outside the demo it is a request");

        let empty = started(&["--demo", "--open", "approvals-empty"]);
        assert_eq!((empty.section, empty.data.approvals.len()), (Section::Approvals, 0));
        assert_eq!(empty.trail(Section::Approvals), Trail::None);
    }

    /// Task S.35: API lists the keys of programs, MCP the MCP clients; neither shows the assistant,
    /// a bot or a hook client. Their demo states open the pages and dialogs a click would.
    #[test]
    fn api_and_mcp_list_their_clients_and_open_their_pages() {
        use torro_ipc::api::{ASSISTANT_CLIENT, BOT_CLIENT, HOOK_CLIENT};
        let demo = started(&["--demo", "--section", "api"]);
        assert_eq!(demo.section, Section::Api);
        let kinds = |home| api::listed(&demo.data, home).map(|client| client.kind.as_str()).collect::<Vec<_>>();
        assert_eq!(kinds(api::Home::Api), ["script"]);
        assert_eq!(kinds(api::Home::Mcp), ["claude-code", "codex"]);
        for kind in [ASSISTANT_CLIENT, BOT_CLIENT, HOOK_CLIENT] {
            assert!(demo.data.clients.iter().any(|client| client.kind == kind), "the demo has a {kind}");
        }
        assert_eq!(demo.trail(Section::Api), Trail::Count(1));
        assert_eq!(demo.trail(Section::Mcp), Trail::Count(2));
        for class in [SizeClass::Narrow, SizeClass::Medium, SizeClass::Wide] {
            let _ = demo.window(class);
        }

        let key = started(&["--demo", "--open", "api-detail"]);
        assert_eq!((key.section, key.api.page.selected.as_deref()), (Section::Api, Some("e8a07b35")));
        assert!(key.page_header(SizeClass::Wide).sub_page.is_some() && key.page_overlay().is_none());
        let codex = started(&["--demo", "--open", "mcp-detail"]);
        assert_eq!((codex.section, codex.mcp.page.selected.as_deref()), (Section::Mcp, Some("7b2e4f10")));
        let hooks = started(&["--demo", "--open", "mcp-hooks"]);
        assert_eq!(hooks.mcp.page.selected.as_deref(), Some(launch::DEMO_CLAUDE));
        assert!(hooks.mcp.notes.is_some(), "opening MCP read the hook notes");
        let claude = hooks.data.clients.iter().find(|client| client.id == launch::DEMO_CLAUDE).expect("Claude Code");
        let hook = mcp::hook_of(claude, &hooks.data, hooks.mcp.notes.as_deref()).map(|hook| hook.id.as_str());
        assert_eq!(hook, Some(launch::DEMO_HOOKS));

        for state in ["api-new-key", "mcp-new-key", "api-revoke", "mcp-disconnect"] {
            let mut ui = started(&["--demo", "--open", state]);
            assert!(ui.page_overlay().is_some(), "{state}: the dialog is open");
            let _ = ui.update(Message::Escape);
            assert!(ui.page_overlay().is_none(), "{state}: Escape closes it");
        }
        let orphans = started(&["--demo", "--open", "mcp-orphans"]);
        assert_eq!(mcp::orphans(&orphans.data, orphans.mcp.notes.as_deref()).count(), 1, "Hooks without an agent");
        for (state, section) in [("api-empty", Section::Api), ("mcp-empty", Section::Mcp)] {
            let empty = started(&["--demo", "--open", state]);
            assert_eq!((empty.section, empty.trail(section)), (section, Trail::None), "{state}");
        }
    }

    /// Task S.35: "Create key" and "Connect client" run through the demo without touching
    /// anything; outside it detection is a job of its own.
    #[test]
    fn create_key_and_connect_client_run_through_the_demo() {
        let states = [
            ("create-key", Section::Api),
            ("create-key-done", Section::Api),
            ("connect-client", Section::Mcp),
            ("connect-client-rights", Section::Mcp),
            ("connect-client-done", Section::Mcp),
            ("connect-client-other", Section::Mcp),
            ("connect-opencode", Section::Mcp),
            ("connect-opencode-done", Section::Mcp),
            ("connect-open-webui", Section::Mcp),
            ("connect-open-webui-keyboard", Section::Mcp),
        ];
        for (state, section) in states {
            let mut ui = started(&["--demo", "--open", state]);
            assert_eq!(ui.section, section, "{state}");
            assert!(ui.page_overlay().is_some(), "{state}: the dialog is open");
            assert_eq!(ui.data.clients.len(), launch::demo_data().clients.len(), "{state}: the demo changes nothing");
            let _ = ui.update(Message::Escape);
            assert!(ui.api.wizard.is_none() && ui.mcp.wizard.is_none(), "{state}: Escape closes it");
        }
        let mut real = ui(Section::Mcp);
        let detect = real.update(Message::Mcp(mcp::Message::Connect));
        assert_eq!(detect.units(), 1, "outside the demo detection is a job of its own");
        assert_eq!(real.update(Message::Api(api::Message::Create)).units(), 0, "Create key detects nothing");
    }

    #[test]
    fn client_requests_go_to_the_core_outside_the_demo() {
        let mut real = ui(Section::Mcp);
        let id = "3fa9c1d2".to_string();
        let open = Message::Mcp(mcp::Message::Page(api::PageMessage::Open(id.clone())));
        assert_eq!(real.update(open).units(), 1, "clients.activity");
        assert_eq!(real.update(Message::Select(Section::Mcp)).units(), 1, "opening MCP reads the hook notes");
        assert_eq!(real.perform(Action::Copy("torro_x".into())).units(), 1, "the clipboard");
        let mut demo = started(&["--demo"]);
        assert_eq!(demo.perform(Action::Copy("torro_x".into())).units(), 0, "the demo leaves the clipboard alone");
        let opened = demo.update(Message::Mcp(mcp::Message::Page(api::PageMessage::Open(id))));
        assert_eq!(opened.units(), 0);
        assert_eq!(demo.data.clients.len(), launch::demo_data().clients.len(), "the demo changes nothing");
    }

    /// Tasks S.34 and S.35: `--section assistant` and `--section bot:<id>` no longer open a page –
    /// what the assistant and its bots may use is set in its window – but bring that window to the
    /// front once the core answers; the demo starts nothing.
    #[test]
    fn the_assistant_s_words_bring_its_window_to_the_front() {
        for word in ["assistant", "bot:b0000001"] {
            let mut ui = started(&["--section", word]);
            assert_eq!(ui.section, Section::Overview, "{word}");
            assert!(ui.target.is_some(), "{word}: waits for the core");
            // The app catalog comes with the first load, for the sidebar's count (issue #411), and the start
            // on Overview checks for updates, since the catalog stands there (issue #803).
            assert_eq!(
                ui.update(Message::CoreReady).units(),
                4,
                "{word}: the load, the catalog, apps.open_app and apps.check_updates"
            );
            assert!(ui.target.is_none(), "{word}: once");
            let demo = started(&["--demo", "--section", word]);
            assert!(demo.target.is_none(), "{word}: the demo starts nothing");
        }
        assert_eq!(Section::from_arg("agents"), Some(Section::Mcp), "the old word leads to MCP");
    }

    #[test]
    fn sections_are_named_by_their_argument() {
        for section in Section::ALL {
            assert_eq!(Section::from_arg(section.arg()), Some(section));
        }
        assert_eq!(Section::from_arg("mail"), None);
    }

    /// Task MA.7: `--section connections` opens MCP servers – the word the assistant's Tools hands
    /// to the control centre –, and its demo states show the PDF tool set up or no server at all.
    #[test]
    fn mcp_connections_open_by_their_word_and_their_demo_states() {
        assert_eq!(Section::Connections.arg(), torro_settings_ui::assistant::tools::CONTROL_CENTRE_SECTION);
        let page = started(&["--demo", "--section", "connections"]);
        assert_eq!((page.section, page.launch.client.clone()), (Section::Connections, None));
        assert_eq!(instance_of(&page.launch), None, "a start with a page opens a window of its own");
        let full = started(&["--demo", "--open", "connections"]);
        assert_eq!(full.section, Section::Connections);
        assert!(full.data.settings.tools.pdf.folder.is_some() && !full.data.tools.is_empty());
        assert_eq!(full.trail(Section::Connections), Trail::Count(connections::count(&full.data)));
        // Issue #548: the list opens on the tab of the demo's GitHub, which stopped after errors; the
        // two other tabs open as states of their own.
        assert_eq!(connections::list_tab(&full.connections, &full.data), connections::ListTab::Catalog);
        for (name, tab) in
            [("connections-builtin", connections::ListTab::BuiltIn), ("connections-own", connections::ListTab::Own)]
        {
            let ui = started(&["--demo", "--open", name]);
            assert_eq!(ui.section, Section::Connections, "{name}");
            assert_eq!(connections::list_tab(&ui.connections, &ui.data), tab, "{name}");
        }
        let mut empty = started(&["--demo", "--open", "connections-empty"]);
        assert_eq!((empty.section, empty.trail(Section::Connections)), (Section::Connections, Trail::None));
        // The demo opens no chooser and sends nothing; "Templates" opens the page below the list,
        // with its name in the header and Escape back.
        let choose = Message::Connections(connections::Message::Choose(connections::Chooser::Folder));
        assert_eq!(empty.update(choose).units(), 0);
        let _ = empty.update(Message::Connections(connections::Message::Templates));
        assert!(empty.page_header(SizeClass::Wide).sub_page.is_some());
        let _ = empty.update(Message::Escape);
        assert_eq!(empty.connections.page, connections::Page::List);
        for class in [SizeClass::Narrow, SizeClass::Medium, SizeClass::Wide] {
            let _ = empty.window(class);
        }
    }

    /// Task MA.8: the demo states open the install dialog over the window, at its form or at the
    /// tools the server reported, and a server's page with its output read; the section's row is
    /// marked while a server needs the person, the others are not; a reload keeps the catalog, which
    /// is asked for apart.
    #[test]
    fn the_install_dialog_and_a_server_s_page_open_as_demo_states() {
        let _switching = switching();
        let form = started(&["--demo", "--open", "catalog-install"]);
        assert_eq!(form.section, Section::Connections);
        assert!(form.page_overlay().is_some() && matches!(form.cover(), Cover::Dialog));
        let tools = started(&["--demo", "--open", "catalog-install-tools"]);
        assert!(tools.page_overlay().is_some(), "the dialog at the tools the demo reported");
        for (name, id) in [
            ("extension-detail", "time"),
            ("extension-review", "time"),
            ("extension-crashed", "github"),
            ("extension-folder", "wordcraft"),
            ("extension-unbounded", "gridcraft"),
            ("extension-unusable", "wordcraft"),
        ] {
            let ui = started(&["--demo", "--open", name]);
            assert_eq!(ui.connections.page, connections::Page::Server(id.into()), "{name}");
            assert!(ui.page_header(SizeClass::Wide).sub_page.is_some() && ui.page_overlay().is_none(), "{name}");
        }
        let unusable = started(&["--demo", "--open", "extension-unusable"]);
        let word = connections::server_of(&unusable.data, "wordcraft").expect("WordCraft");
        assert!(word.folder_unusable && word.folder.is_some(), "issue #303: chosen, but not usable now");
        let review = started(&["--demo", "--open", "extension-review"]);
        let time = connections::server_of(&review.data, "time").expect("Time");
        assert_eq!(time.status, torro_ipc::extensions::Status::Review);

        let mut ui = started(&["--demo", "--open", "connections"]);
        let palette = palette(&ui.theme());
        let icon = Section::Connections.icon();
        assert_eq!(ui.mark(Section::Connections, &palette), widgets::Mark::Badged(icon, palette.error_text));
        assert_eq!(ui.mark(Section::Mcp, &palette), widgets::Mark::Icon(Section::Mcp.icon()));
        ui.data.extensions = connections::Listing::Entries(Vec::new());
        assert_eq!(ui.mark(Section::Connections, &palette), widgets::Mark::Icon(icon));

        let catalog = ui.data.catalog.clone();
        assert!(!catalog.entries().is_empty());
        let _ = ui.update(Message::Loaded(Box::default()));
        assert_eq!(ui.data.catalog, catalog, "a reload without the catalog keeps it");
        let _ = ui.update(Message::Catalog(connections::Listing::Failed("unsupported".into())));
        assert_eq!(ui.data.catalog, connections::Listing::Failed("unsupported".into()));
    }

    /// Task MA.9: the demo states of a server of one's own open its dialog over the window – the form
    /// filled in from a pasted block, the field with a block, the choice of its servers – and the list
    /// has "Add server…" in its header.
    #[test]
    fn the_form_of_one_s_own_server_opens_as_demo_states() {
        for name in ["custom-server", "custom-server-paste", "custom-server-choose"] {
            let ui = started(&["--demo", "--open", name]);
            assert_eq!(ui.section, Section::Connections, "{name}");
            assert!(ui.page_overlay().is_some() && matches!(ui.cover(), Cover::Dialog), "{name}");
            assert_eq!(ui.page_header(SizeClass::Wide).actions.len(), 1, "{name}");
            assert!(connections::escape(&ui.connections).is_some(), "{name}");
        }
    }

    /// Issue #791: the page "File previews" opens below Built-in with the demo's list, its dialog on an empty and on a
    /// written field, its menu, what was removed with "Undo" and its failed list; a change in the demo follows as the
    /// core would apply it, Escape goes back.
    #[test]
    fn the_file_previews_open_as_demo_states_and_follow_a_change() {
        use connections::previews::{Message as Previews, Previews as Listed};
        let mut ui = started(&["--demo", "--open", "file-previews"]);
        assert_eq!((ui.section, &ui.connections.page), (Section::Connections, &connections::Page::FilePreviews));
        {
            let header = ui.page_header(SizeClass::Wide);
            assert!(header.sub_page.is_some() && header.actions.len() == 1, "the path and Add file type…");
        }
        assert!(ui.data.previews.kind(".heic").is_some_and(|entry| entry.providers.is_empty()));
        let acproj = ui.data.previews.kind(".acproj").expect("the demo's .acproj");
        assert!(acproj.providers.iter().any(|provider| provider.id == "ext:artcraft" && provider.missing));
        let _ = ui.update(Message::Connections(connections::Message::Previews(Previews::Remove(
            "image/png".into(),
            "nextcloud".into(),
        ))));
        let png = ui.data.previews.kind("image/png").expect("PNG");
        assert_eq!(png.providers.len(), 1, "the demo keeps the change");
        let _ = ui.update(Message::Escape);
        assert_eq!(ui.connections.page, connections::Page::List);

        for state in ["file-previews-add", "file-previews-add-valid"] {
            let add = started(&["--demo", "--open", state]);
            assert!(add.page_overlay().is_some() && matches!(add.cover(), Cover::Dialog), "{state}");
        }
        let menu = started(&["--demo", "--open", "file-previews-menu"]);
        assert!(menu.page_overlay().is_some() && menu.page_menu_open(), "a menu dims nothing");
        assert!(menu.data.previews.kind("image/png").is_none(), "the menu's list is short, so its menu is in frame");

        // One picture with every row a person must understand (the designer's review, round 2).
        let states = started(&["--demo", "--open", "file-previews-states"]);
        let acproj = states.data.previews.kind(".acproj").expect("the demo's .acproj");
        assert!(acproj.providers.iter().any(|provider| provider.missing && !provider.off), "one is gone");
        assert!(acproj.providers.iter().any(|provider| provider.off), "one is switched off");
        assert!(states.data.previews.kind(".heic").is_some_and(|entry| entry.providers.is_empty()), "one has none");
        assert!(states.data.previews.kind("*").is_some(), "and `*` carries the page's footer");

        // What was removed stands as a row with "Undo" until the page is left (the designer's review).
        let gone = started(&["--demo", "--open", "file-previews-removed"]);
        let png = gone.data.previews.kind("image/png").expect("still there");
        assert!(!png.providers.iter().any(|provider| provider.id == "nextcloud"), "Nextcloud is off the list");
        let kind = started(&["--demo", "--open", "file-previews-removed-kind"]);
        assert!(kind.data.previews.kind("image/png").is_none(), "the whole kind is off the list");

        let failed = started(&["--demo", "--open", "file-previews-error"]);
        assert!(matches!(failed.data.previews, Listed::Failed(_)));
    }

    /// The sidebar is the suite's own list – Overview, Accounts, AI, API, MCP,
    /// Approvals, Workspaces, Appearance, Privacy (issue #672), with General at its foot. Apps, Assistant, the
    /// Notification Hub and the old section of agents and scripts are gone from it; their words lead to the sections that
    /// took them over.
    #[test]
    fn the_sidebar_keeps_only_the_sections_of_the_suite() {
        let words: Vec<&str> = Section::ALL.iter().map(|section| section.arg()).collect();
        assert_eq!(
            words,
            [
                "overview",
                "accounts",
                "ai",
                "api",
                "mcp",
                "connections",
                "approvals",
                "workspaces",
                "appearance",
                "privacy",
                "general"
            ]
        );
        assert_eq!(Section::ALL.len(), 11, "Apps went into Overview (issue #803), Privacy before General (#672)");
        assert_eq!(Section::Connections.label(), tr("MCP servers"));
        assert_eq!(Section::Mcp.label(), tr("MCP clients"));
        let labels: Vec<&str> = Section::ALL.iter().map(|section| section.label()).collect();
        assert!(labels.contains(&tr("API clients")) && labels.contains(&tr("MCP clients")));
        let nav: Vec<Section> = Section::nav().collect();
        assert!(!nav.contains(&Section::General), "General sits at the foot");
        assert_eq!(nav.len(), Section::ALL.len() - 1);
        assert_eq!(Section::from_arg("apps"), Some(Section::Overview), "the app catalog is on Overview (issue #803)");
        assert_eq!(Section::from_arg("inbox"), Some(Section::General));
        assert_eq!(Section::from_arg("ai"), Some(Section::Ai));

        // Every section draws, with the sidebar, the rail and the section menu.
        let mut demo = started(&["--demo"]);
        for section in Section::ALL {
            let _ = demo.update(Message::Select(section));
            assert_eq!(demo.section, section);
            for class in [SizeClass::Narrow, SizeClass::Medium, SizeClass::Wide] {
                let _ = demo.window(class);
            }
        }
        let _ = demo.update(Message::ToggleMenu(Menu::Nav));
        let _ = demo.nav_menu();
    }

    #[test]
    fn the_demo_starts_loaded_with_its_sample_data() {
        let ui = started(&["--demo"]);
        assert!(ui.loaded && ui.data.error.is_none());
        assert!(!ui.data.accounts.is_empty() && !ui.data.templates.is_empty() && ui.data.apps.is_some());
        assert!(!started(&[]).loaded, "without --demo the page waits for the core");
        // Issue #411: the word leads to the app catalog again, on Overview since issue #803.
        let apps = started(&["--demo", "--section", "apps"]);
        assert_eq!(apps.section, Section::Overview);
        assert!(apps.data.app_catalog.catalog.listed().is_some(), "the demo's catalog");
    }

    /// Issue #411: the app catalog checks GitHub when it opens, counts its updates in the sidebar
    /// with the dot of a section that needs the person, and its states of `--open` go where a click
    /// would; a refused job is the notice in words for people. Since issue #803 all of it is Overview's.
    #[test]
    fn the_app_catalog_opens_checks_and_counts() {
        let _switching = switching();
        let mut ui = started(&["--demo", "--open", "apps"]);
        assert_eq!(ui.section, Section::Overview);
        assert_eq!(ui.trail(Section::Overview), Trail::None, "only the dot (issue #803)");
        let palette = palette(&ui.theme());
        assert!(matches!(ui.mark(Section::Overview, &palette), widgets::Mark::Badged(Icon::LayoutGrid, _)));
        let menu = started(&["--demo", "--open", "apps-menu"]);
        assert!(menu.page_overlay().is_some(), "the menu of the Calendar's card");
        let installing = started(&["--demo", "--open", "apps-installing"]);
        assert!(apps::job_runs(&installing.data));
        let offline = started(&["--demo", "--open", "apps-offline"]);
        let catalog = offline.data.app_catalog.catalog.listed().expect("listed");
        assert_eq!(catalog.error.as_deref(), Some("offline"));
        let managed = started(&["--demo", "--open", "apps-managed"]);
        let catalog = managed.data.app_catalog.catalog.listed().expect("listed");
        assert!(catalog.apps.iter().all(|app| app.managed.is_some()));
        for size in [Size::new(1600.0, 1000.0), Size::new(800.0, 600.0), Size::new(420.0, 780.0)] {
            let _ = ui.update(Message::Resized(size));
            let _ = ui.view();
        }
        let refused = Ok(Response::Error { code: "busy".into(), message: "an app job runs".into() });
        let _ = ui.update(Message::AppJobStarted(refused));
        assert_eq!(ui.notice.as_deref(), Some(apps::refusal("busy")));
    }

    #[test]
    fn the_open_states_go_where_a_click_would() {
        let wizard = started(&["--demo", "--open", "wizard-nextcloud"]);
        assert_eq!(wizard.section, Section::Accounts);
        assert!(wizard.accounts.wizard.is_some() && wizard.page_overlay().is_some());
        // Task S.30: opening Accounts asked the demo's TorroMail, whose Posteo account is new.
        assert!(wizard.accounts.torromail.as_ref().is_some_and(|accounts| !accounts.is_empty()));
        let empty = started(&["--demo", "--open", "accounts-empty"]);
        assert_eq!((empty.section, empty.data.accounts.len()), (Section::Accounts, 0));
        assert!(empty.page_overlay().is_none());
        let ai = started(&["--demo", "--open", "accounts-ai"]);
        assert_eq!(ai.section, Section::Ai);
        assert_eq!(ai.trail(Section::Ai), Trail::Count(2));
        let mut wizard_ai = started(&["--demo", "--open", "wizard-ai"]);
        assert!(wizard_ai.accounts.wizard.is_some());
        let _ = wizard_ai.update(Message::Select(Section::Accounts));
        assert!(wizard_ai.accounts.wizard.is_none(), "the AI dialog does not follow into Accounts");
        // "Open accounts" of an attention row opens the list at that account's provider (#244).
        let mut overview = started(&["--demo", "--open", "account-detail"]);
        let ntfy = accounts::listed(&overview.data.accounts).find(|account| account.kind == "ntfy").expect("ntfy");
        let id = ntfy.id.clone();
        let _ = overview.update(Message::Overview(overview::Message::OpenAccounts(id)));
        assert_eq!(overview.section, Section::Accounts);
        assert_eq!((overview.accounts.provider.as_deref(), overview.accounts.selected.as_ref()), (Some("ntfy"), None));
        let ai_id = accounts::listed(&overview.data.accounts)
            .find(|account| account.kind == "ai")
            .expect("AI account")
            .id
            .clone();
        let _ = overview.update(Message::Overview(overview::Message::OpenAccounts(ai_id)));
        assert_eq!(overview.section, Section::Ai);
        let start = started(&["--demo", "--section", "accounts"]);
        assert!(start.accounts.torromail.is_some(), "a start on Accounts asks too");
        for state in ["wizard-torromail", "wizard-torromail-failed", "wizard-torromail-done"] {
            let import = started(&["--demo", "--open", state]);
            assert!(import.accounts.wizard.is_some() && import.page_overlay().is_some(), "{state}");
        }

        let first = wizard.data.accounts[0].id.clone();
        let detail = started(&["--demo", "--open", "account-detail", "--section", "general"]);
        assert_eq!((detail.section, detail.accounts.selected.as_ref()), (Section::Accounts, Some(&first)));
        assert!(!detail.accounts.confirm_remove && detail.page_overlay().is_none());

        for state in ["wizard-ways", "wizard-token"] {
            let github = started(&["--demo", "--open", state]);
            assert!(github.accounts.busy() || github.page_overlay().is_some(), "{state}: the dialog is open");
        }
        for state in [
            "wizard-mail",
            "wizard-mail-found",
            "wizard-mail-unsupported",
            "wizard-mail-none",
            "wizard-mail-password",
            "wizard-mail-refused",
            "wizard-mail-services",
            "wizard-mail-done",
            "wizard-ai",
            "wizard-ai-openrouter",
            "wizard-ai-refused",
            "wizard-ai-server",
            "wizard-ai-done",
            "wizard-ai-cloud-selection",
            "wizard-ai-cloud-menu",
            "wizard-ai-cloud-form",
            "wizard-ai-cloud-running",
            "wizard-ai-cloud-error",
            "wizard-ai-cloud-empty",
            "wizard-ai-cloud-connected",
        ] {
            let mail = started(&["--demo", "--open", state]);
            let expected = if state.starts_with("wizard-ai") { Section::Ai } else { Section::Accounts };
            assert_eq!(mail.section, expected, "{state}");
            assert!(mail.accounts.wizard.is_some() && mail.page_overlay().is_some(), "{state}: the dialog is open");
        }
        let password = started(&["--demo", "--open", "change-password"]);
        assert_eq!(password.accounts.selected.as_deref(), Some("caldav:anna@posteo.de@posteo.de"));
        assert!(password.accounts.password.is_some() && password.page_overlay().is_some());
        // Its models come with the page (task S.31), from the demo's own answer.
        let ai = started(&["--demo", "--open", "account-detail-ai"]);
        assert_eq!(ai.section, Section::Ai);
        assert_eq!(ai.accounts.selected.as_deref(), Some(accounts::demo::DEMO_NETWORK));
        assert!(ai.accounts.models.contains_key(accounts::demo::DEMO_NETWORK) && !ai.accounts.models_page.loading);
        let section = started(&["--demo", "--section", "ai"]);
        assert!(section.accounts.slots.recommendation.is_some(), "a start on AI asks as choosing it does");
        let github = started(&["--demo", "--open", "scopes-detail"]);
        assert_eq!(github.accounts.selected.as_deref(), Some("github:anna-dev"));
        for state in ["ntfy-detail", "ntfy-topic", "ntfy-login"] {
            let ntfy = started(&["--demo", "--open", state]);
            assert_eq!(ntfy.accounts.selected.as_deref(), Some("ntfy:push.example.org"), "{state}");
            assert_eq!(ntfy.accounts.topic.is_some(), state == "ntfy-topic", "{state}: the topic dialog");
            assert_eq!(ntfy.accounts.login.is_some(), state == "ntfy-login", "{state}: the login dialog");
        }

        let remove = started(&["--demo", "--open", "remove"]);
        assert_eq!(remove.accounts.selected.as_ref(), Some(&first));
        assert!(remove.accounts.confirm_remove && remove.page_overlay().is_some());

        let delete = started(&["--demo", "--open", "delete-template"]);
        assert_eq!(delete.section, Section::Workspaces);
        assert!(matches!(workspaces::escape(&delete.workspaces), Some(workspaces::Message::CancelDelete)));
        assert!(delete.page_overlay().is_some());

        // Task WS.6: the template dialog with a key that moves, after "Save workspace…", and the
        // page without a window manager.
        let edit = started(&["--demo", "--open", "edit-template"]);
        assert_eq!(edit.section, Section::Workspaces);
        let cancel = workspaces::Message::Form(template_form::Message::Cancel);
        assert!(
            matches!(workspaces::escape(&edit.workspaces), Some(ref m) if format!("{m:?}") == format!("{cancel:?}"))
        );
        assert!(edit.page_overlay().is_some(), "the dialog lies over the window");
        let mut save = started(&["--demo", "--open", "save-template"]);
        assert!(save.page_overlay().is_some(), "the demo's save opens the dialog in the mode Save");
        let _ = save.update(Message::Escape);
        assert!(save.page_overlay().is_none(), "Escape cancels it; the demo deletes nothing");
        let unsupported = started(&["--demo", "--open", "workspaces-unsupported"]);
        assert_eq!(unsupported.data.status.as_ref().map(|s| s.backend.as_str()), Some("unsupported"));
        assert!(unsupported.data.screens.is_empty());

        let menu = started(&["--demo", "--open", "menu", "--section", "workspaces"]);
        assert_eq!((menu.section, menu.menu, menu.drawer), (Section::Workspaces, Some(Menu::Nav), false));
        let drawer = started(&["--demo", "--open", "drawer"]);
        assert_eq!((drawer.menu, drawer.drawer), (None, true));
    }

    #[test]
    fn every_open_state_builds_in_every_class() {
        // `design-switched` chooses Dense, which the whole process draws with.
        let _switching = switching();
        for (name, _) in launch::Open::ALL {
            let ui = started(&["--demo", "--open", name]);
            for class in [SizeClass::Mini, SizeClass::Strip, SizeClass::Narrow, SizeClass::Medium, SizeClass::Wide] {
                let _ = ui.window(class);
            }
        }
        design::show(torro_core::design::Selection::standard());
    }

    #[test]
    fn the_demo_sends_no_request_to_a_socket_and_stores_nothing() {
        let mut demo = started(&["--demo"]);
        let sync = || Action::Send(Request::Sync);
        assert_eq!(demo.perform(sync()).units(), 0);
        assert_eq!(demo.perform(Action::OpenUrl("https://example.org".into())).units(), 0);
        assert_eq!(demo.update(Message::Tick).units(), 0, "no reload from a service");
        assert_eq!(demo.update(Message::Sent(Ok(Response::Ok))).units(), 0);
        let accounts = demo.data.accounts.len();
        // What the pages and the shell do on their own account.
        let messages = [
            Message::Apps(apps::Message::Open("torro-tasks".into())),
            Message::Apps(apps::Message::Install("torro-assistant".into())),
            Message::Apps(apps::Message::UpdateAll),
            Message::Apps(apps::Message::Uninstall("torro-tasks".into())),
            Message::Apps(apps::Message::Reveal("torro-tasks".into())),
            Message::Apps(apps::Message::Switch(torro_core::settings::Component::Mail, false)),
            Message::General(general::Message::Component(torro_core::settings::Component::Mail, false)),
            Message::Accounts(accounts::Message::SyncNow),
            Message::Accounts(accounts::Message::OpenApp("torro-calendar")),
            Message::Accounts(accounts::Message::Open(demo.data.accounts[0].id.clone())),
            Message::Accounts(accounts::Message::AskRemove),
            Message::Accounts(accounts::Message::Remove),
            Message::Workspaces(workspaces::Message::Load(demo.data.templates[0].id.clone())),
            Message::Workspaces(workspaces::Message::AskDelete(demo.data.templates[0].id.clone())),
            Message::Workspaces(workspaces::Message::ConfirmDelete),
            Message::Approvals(approvals::Message::Decide { id: demo.data.approvals[0].id.clone(), allow: true }),
        ];
        for message in messages {
            let text = format!("{message:?}");
            assert_eq!(demo.update(message).units(), 0, "{text}");
        }
        assert_eq!(demo.data.accounts.len(), accounts, "removing an account in the demo changes nothing");
        assert!(demo.data.settings.component_on(torro_core::settings::Component::Mail), "nor does a switch");
        // Without --demo the same action is a request.
        assert_eq!(ui(Section::Overview).perform(sync()).units(), 1);
        assert_eq!(ui(Section::Overview).update(Message::Tick).units(), 3, "the reload, the app catalog and the zoom");
        // Once the catalog came, the next tick waits: on Overview a few seconds, elsewhere a minute (issue
        // #411, #803).
        for section in [Section::Overview, Section::Accounts] {
            let mut later = ui(section);
            let _ = later.update(Message::AppCatalog(Box::new(apps::Loaded {
                catalog: apps::Catalog::Listed(Box::new(apps::demo_catalog(chrono::Utc::now()))),
                job: None,
            })));
            assert_eq!(later.update(Message::Tick).units(), 2, "{section:?}: the reload and the zoom");
            later.catalog_at = Instant::now().checked_sub(CATALOG_ON_OVERVIEW);
            let expected = if section == Section::Overview { 3 } else { 2 };
            assert_eq!(later.update(Message::Tick).units(), expected, "{section:?}: after a few seconds");
        }
        // A failed load is asked for again with the next tick on Overview, where it shows, and
        // elsewhere only after a minute, so an offline core is not asked every few seconds.
        for (section, expected) in [(Section::Overview, 3), (Section::Accounts, 2)] {
            let mut failed = ui(section);
            let _ = failed.update(Message::AppCatalog(Box::new(apps::Loaded {
                catalog: apps::Catalog::Failed("no answer".into()),
                job: None,
            })));
            assert_eq!(failed.update(Message::Tick).units(), expected, "{section:?}: a failed catalog");
        }
    }

    #[test]
    fn the_demo_does_not_listen_to_a_clock_and_the_appearance_parameter_wins() {
        let _switching = switching();
        let (demo, mut real) = (started(&["--demo"]), ui(Section::Overview));
        // Issue #206: the reload tick waits for the core's first answer, so a starting core shows no error.
        assert_eq!(demo.subscription().units(), real.subscription().units(), "no reload tick while waiting");
        let _ = real.update(Message::CoreReady);
        assert_eq!(demo.subscription().units() + 1, real.subscription().units(), "no reload tick in the demo");

        let mut light = started(&["--demo", "--appearance", "light"]);
        let _ = light.update(Message::SystemMode(Mode::Dark));
        assert_eq!(light.theme(), theme::light());
        let _ = light.update(loaded(Appearance::Dark, None));
        assert_eq!(light.theme(), theme::light(), "a reload of the stored appearance does not beat the parameter");
        assert_eq!(light.appearance, Appearance::Dark);
        let mut dark = started(&["--appearance", "dark"]);
        let _ = dark.update(Message::SystemMode(Mode::Light));
        assert_eq!(dark.theme(), theme::theme());
    }

    #[test]
    fn the_general_zoom_buttons_zoom_this_window_and_the_page_shows_it() {
        use torro_gui::zoom::Step;
        let _switching = switching();
        let mut demo = started(&["--demo", "--section", "general"]);
        let _ = demo.update(Message::Resized(Size::new(1440.0, 900.0)));
        for _ in 0..3 {
            let _ = demo.update(Message::General(general::Message::Suite(suite::Message::Zoom(Step::In))));
        }
        assert_eq!(demo.zoom.factor(), 1.5);
        assert_eq!(demo.data.settings.zoom.percent(), 150, "the page shows the level");
        assert_eq!(layout::of(demo.size), SizeClass::Medium, "1440 at 150 % is 960 wide");
        // A reload keeps the level of the window, not the one the reload brought.
        let _ = demo.update(loaded(Appearance::System, None));
        assert_eq!(demo.data.settings.zoom.percent(), 150);
        let _ = demo.update(Message::Zoom(zoom::Message::Step(Step::Reset)));
        assert_eq!((demo.zoom.factor(), layout::of(demo.size)), (1.0, SizeClass::Wide));
    }
}
