//! The [`Backend`] of `--demo`: sample data from memory, never a socket.
//!
//! Every app can be started with `--demo` for a look at its settings (design skill, section 9).
//! A window started that way must not change anything real – `torro_ipc::client` reads the app
//! key, so a demo on the socket would really switch rights and settings. The apps therefore hand
//! the [`crate::Host`] this backend instead of their own, and nothing in this library knows the
//! socket at all.
//!
//! Like the control centre's `--demo`, the demo keeps nothing: a change is answered as done and
//! the next load shows the sample data again. It does remember what it was asked to send, which
//! is what the tests of the sections check ([`Demo::sent`]).

use std::sync::Mutex;

use chrono::{Duration, TimeZone, Utc};
use torro_core::ai::AiModel;
use torro_core::i18n::tr;
use torro_core::settings::{AssistantDefault, CalendarReminders, Reminders, Settings, ToolId, Tools};
use torro_core::theme::Appearance;
use torro_inbox::item::SourceNotice;
use torro_inbox::item::{Facet, FacetKey};
use torro_inbox::{Lane, Rule, RuleEffect, SourceInfo, SourceRef};
use torro_ipc::api::{
    ASSISTANT_CLIENT, Access, Area, AreaRights, BOT_CLIENT, Level, Rights, RightsTemplate, SCRIPT_CLIENT, Selection,
};
use torro_ipc::assistant::{Engine, EngineKind, LETTER_AVATAR, Note, Profile, Skill};
use torro_ipc::bots::BotSummary;
use torro_ipc::extensions::{ExtensionInfo, ExtensionTool, ServerSpec, Source, Status, ToolState};
use torro_ipc::inbox::{
    CategoryClearAccount, CategoryClearJob, CategoryClearPreview, CategoryClearProgress, CategoryJob,
    CategoryJobAccount, CategoryJobControl, CategoryJobPreview, CategoryJobScope, CategoryJobState,
};
use torro_ipc::mail::{
    MailAccountStats, MailCacheAction, MailCacheEstimate, MailCacheJob, MailCacheJobState, MailCacheMode,
    MailCachePolicy, MailFolderStats, MailFolderSteps, MailFolderSync, MailFolderSyncState, MailMonthCount, MailQuota,
    MailSyncLastRun, MailSyncPhase, MailSyncRun, MailSyncStatus, MailSyncTrigger,
};
use torro_ipc::tools::ToolInfo;
use torro_ipc::{
    AccountInfo, ClientInfo, FolderChoice, MailView, NtfyTopicView, NtfyView, OpenRoleView, Request, Response,
    RuleHits, ServiceState, VoiceMissing, VoicePart, VoiceProgram, VoiceState, VoiceStatus,
};
use torro_mail::{Endpoint, Folder, MailFormat, MailSettings, Notify, Role, Security};
use torro_pim::{AccountState, Collection, CollectionKind};

use crate::{Answer, Backend};

/// The calendar the sample reminders single out (task S.19): "Work" of the first account, shown
/// with "Full screen" instead of the default "Notification".
const WORK_CALENDAR: &str = "nextcloud:anna@cloud.example.org/work";

/// The calendar the sample settings hide (task S.19): "Shared" of the second account, so
/// "Calendars" shows a switch turned off.
const SHARED_CALENDAR: &str = "nextcloud:anna@work.example.net/shared";

/// The sample mail account (task S.20), for the mail window's "Accounts" and the inbox's
/// "Sources".
const MAIL_ADDRESS: &str = "anna@mailbox.org";

/// One folder of the sample mail account ([`Demo::mail_stats`]): `index` is full, partial or
/// unverified, unavailable and awaiting; `originals` is count and bytes.
struct DemoFolder {
    id: &'static str,
    name: &'static str,
    role: Option<Role>,
    total: u32,
    unread: u32,
    bodies: u64,
    index: [u64; 4],
    oldest: Option<chrono::DateTime<Utc>>,
    server_bytes: u64,
    originals: (u64, u64),
}

/// Six years of the sample account's mail, November 2020 to October 2026, a month at a time:
/// together its 24,813 messages, of which the newest 11,000 are readable offline.
fn demo_months() -> Vec<MailMonthCount> {
    const MESSAGES: u64 = 24_813;
    const OFFLINE: u64 = 11_000;
    let mut months: Vec<MailMonthCount> = (0..72u32)
        .map(|at| {
            // Months counted from January 2020; November 2020 is the tenth.
            let index = 10 + at;
            MailMonthCount {
                year: 2020 + (index / 12) as i32,
                month: index % 12 + 1,
                messages: 300 + u64::from(at * 37 % 90),
                cached_bodies: 0,
            }
        })
        .collect();
    let counted: u64 = months.iter().map(|month| month.messages).sum();
    if let Some(last) = months.last_mut() {
        last.messages = (last.messages + MESSAGES).saturating_sub(counted);
    }
    let mut offline = OFFLINE;
    for month in months.iter_mut().rev() {
        month.cached_bodies = month.messages.min(offline);
        offline -= month.cached_bodies;
    }
    months
}

/// Sample data for the sections, answered from memory.
#[derive(Debug, Default)]
pub struct Demo {
    workflow_demo: Mutex<crate::mail::automation::DemoState>,
    settings: Settings,
    sent: Mutex<Vec<Request>>,
    category_job: Mutex<Option<CategoryJob>>,
    category_clear_job: Mutex<Option<CategoryClearJob>>,
    /// The voice models as Download, Cancel and Remove left them (issue #762).
    voice_models: Mutex<Vec<torro_ipc::VoiceModel>>,
    cache_policy: Mutex<Option<MailCachePolicy>>,
    cache_job: Mutex<Option<MailCacheJob>>,
    /// The sample catalogue once a category was moved (`inbox.move_category`, issue #481), for the
    /// demo's lifetime; `None`: as the suite brings it, with the sample edits.
    catalogue: Mutex<Option<Vec<torro_mail::CategoryDef>>>,
    /// Why the sample mail account does not sync ([`Demo::with_mail_problem`]); `None` normally.
    mail_problem: Option<String>,
    /// The calendar and GitHub accounts are those of the apps' own sample ([`Demo::with_pim_sample`]).
    pim_sample: bool,
}

impl Demo {
    /// A saved LAN sorting choice (#359): the Mail AI page says that a server on another device reads
    /// the mail rather than imply that it is local. Demo data only.
    pub fn with_network_sorting() -> Demo {
        let mut demo = Demo::new();
        demo.settings.ai_slots.decide = Some(AssistantDefault {
            engine: crate::accounts::demo::DEMO_NETWORK.into(),
            model: Some("nimble:latest".into()),
            effort: None,
        });
        demo
    }

    /// The sample demo whose mail account does not sync, for `problem` (task DS.6: the open question
    /// of a sync problem on the account's page, `torroinbox --open account-question`).
    pub fn with_mail_problem(problem: impl Into<String>) -> Demo {
        Demo { mail_problem: Some(problem.into()), ..Demo::new() }
    }

    /// A demo with the sample settings: dark, so the first look shows the suite's own look.
    pub fn new() -> Demo {
        let mut reminders = Reminders::default();
        // The PDF tool's folder and templates are set in the control centre since task MA.7.
        let tools = Tools::default();
        reminders.calendars.insert(WORK_CALENDAR.into(), CalendarReminders::FullScreen);
        let settings = Settings {
            appearance: Appearance::Dark,
            // An AI account with one of its models: the load's second round then really asks
            // `ai.list_models`, and the Model and Effort groups of General have rows to show.
            ai_slots: torro_core::ai::AiSlots {
                chat: Some(AssistantDefault {
                    engine: "ai:ollama@localhost:11434".into(),
                    model: Some("qwen3:8b".into()),
                    effort: None,
                }),
                // Sorting mail with the local deciding model as the slot Sorting (issue #325), not as an
                // exception of `inbox.categorize`.
                decide: Some(AssistantDefault {
                    engine: "ai:ollama@localhost:11434".into(),
                    model: Some("nimble".into()),
                    effort: None,
                }),
            },
            // So "Calendars" (task S.19) shows a hidden calendar too, with its switch off.
            hidden_collections: vec![SHARED_CALENDAR.into()],
            reminders,
            tools,
            // Issue #672: a few providers decided on, so Privacy shows its list.
            privacy: crate::privacy::demo(),
            ..Settings::default()
        };
        Demo {
            workflow_demo: Mutex::new(crate::mail::automation::DemoState::default()),
            settings,
            sent: Mutex::new(Vec::new()),
            category_job: Mutex::new(None),
            category_clear_job: Mutex::new(None),
            voice_models: Mutex::new(voice_models()),
            cache_policy: Mutex::new(None),
            cache_job: Mutex::new(None),
            catalogue: Mutex::new(None),
            mail_problem: None,
            pim_sample: false,
        }
    }

    /// The demo of the settings in the calendar and the tasks app (issue #544): their calendar and
    /// GitHub accounts are the ones their sidebar shows (`torro_pim::demo`), with the calendars and
    /// lists the sample has there – a picture of the settings must not show other accounts than the
    /// window around it. "Work" of the sample reminds with "Full screen" and the travel planner reads
    /// its "Work" and "Family"; nothing is hidden. Mail, ntfy and AI stay as in [`Demo::new`].
    pub fn with_pim_sample() -> Demo {
        let mut demo = Demo { pim_sample: true, ..Demo::new() };
        demo.settings.hidden_collections.clear();
        demo.settings.reminders.calendars.clear();
        if let Some(work) = pim_id("Work") {
            demo.settings.reminders.calendars.insert(work, CalendarReminders::FullScreen);
        }
        demo
    }

    /// The sample settings it answers `settings.settings` with.
    pub fn settings(&self) -> &Settings {
        &self.settings
    }

    /// The assistant's client, so the sections show the assistant as on, with one command switched
    /// off, so the rights editor shows what that looks like (task S.33), and reading the MCP server
    /// "Time" with one of its tools switched off (task MA.10, [`Demo::extensions`]); and the clients of the
    /// sample bots ([`Demo::bots`]): the travel planner reads two calendars, so Access has a bot to
    /// open (task S.34), the release helper only the tools and servers every bot starts with (issue
    /// #666); and a script's key and two MCP clients for
    /// API and MCP of an app (issue #531). The demo only pretends to switch or change them.
    fn clients(&self) -> Vec<ClientInfo> {
        let created = Utc.with_ymd_and_hms(2026, 10, 1, 9, 0, 0).single().unwrap_or_else(Utc::now);
        let client = |id: &str, name: &str, kind: &str, rights: Rights| ClientInfo {
            id: id.into(),
            name: name.into(),
            kind: kind.into(),
            created,
            last_used: None,
            rights,
            agent: None,
        };
        let mut travel = Rights::none().opened();
        travel.areas.insert(Area::Calendar, AreaRights { level: Level::Read, admin: false });
        travel.calendars = match self.pim_sample {
            true => Selection::Only(["Work", "Family"].into_iter().filter_map(pim_id).collect()),
            false => Selection::Only(vec![WORK_CALENDAR.into(), "nextcloud:anna@cloud.example.org/family".into()]),
        };
        let mut backup = Rights::none();
        backup.areas.insert(Area::Calendar, AreaRights { level: Level::Read, admin: false });
        backup.calendars = travel.calendars.clone();
        vec![
            client(
                "a51c3e88",
                "Assistant",
                ASSISTANT_CLIENT,
                Rights {
                    denied: ["calendar.list_reminders".to_string(), "ext.time.convert_time".to_string()].into(),
                    extensions: [("time".to_string(), Level::Read)].into(),
                    address_books: Selection::Only(vec![crate::accounts::demo::DEMO_BOOK.into()]),
                    ..Rights::assistant()
                },
            ),
            client("c0000001", tr("Travel planner"), BOT_CLIENT, travel),
            client("c0000002", tr("Release helper"), BOT_CLIENT, Rights::none().opened()),
            // For Settings › API and MCP of an app (issue #531): a script's key that reads two
            // calendars, an MCP client that writes in every app, one that may do nothing yet.
            client("d0000001", "backup-script", SCRIPT_CLIENT, backup),
            client("d0000002", "Claude Code", "claude-code", RightsTemplate::ReadAndWrite.rights()),
            client("d0000003", "Codex", "codex", Rights::none()),
        ]
    }

    /// Two accounts with calendars and task lists, for "Calendars" (task S.19) and "Lists" to
    /// group by: a Nextcloud account with a calendar, a family calendar and a personal list, and
    /// a second one with a calendar the sample settings hide ([`SHARED_CALENDAR`]). The Shared
    /// calendar is read-only, so a row shows what "Read-only" looks like. The second cannot reach
    /// its server. Then GitHub, the mail provider's CalDAV account, two mail accounts, ntfy and the
    /// AI accounts: the same suite as the control centre's demo (issue #410), with Ollama besides.
    ///
    /// Built as the structs they are, not parsed from JSON: a sample that cannot be read would
    /// have to be unwrapped, and the workspace allows no `expect` outside tests.
    ///
    /// Synced a few minutes ago, as the control centre's sample accounts are (`accounts::demo`):
    /// Settings › Accounts of an app shows the same "Last synced" as the control centre. With
    /// [`Demo::with_pim_sample`] the calendar and GitHub accounts are the apps' own, synced just now
    /// as their sidebar has them.
    fn accounts(&self) -> Vec<AccountInfo> {
        let synced = Some(Utc::now() - chrono::Duration::minutes(4));
        let connected = |server: &str, login: &str| AccountState::Connected {
            server: server.to_string(),
            login_name: login.to_string(),
            last_sync: synced,
            problem: None,
        };
        let account =
            |id: &str, kind: &str, label: &str, state: AccountState, collections: Vec<Collection>| AccountInfo {
                id: id.to_string(),
                kind: kind.to_string(),
                label: label.to_string(),
                state,
                collections,
                scopes: None,
                mail: None,
                ntfy: None,
                services: None,
            };
        let collection = |id: &str, name: &str, kind: CollectionKind, color: Option<&str>, writable: bool| Collection {
            id: id.to_string(),
            name: name.to_string(),
            kind,
            color: color.map(str::to_string),
            writable,
            source: None,
        };
        let mut accounts = vec![
            account(
                "nextcloud:anna@cloud.example.org",
                "nextcloud",
                "anna@cloud.example.org",
                connected("https://cloud.example.org", "anna"),
                vec![
                    collection(WORK_CALENDAR, "Work", CollectionKind::Events, Some("#3B6EF0"), true),
                    collection(
                        "nextcloud:anna@cloud.example.org/family",
                        "Family",
                        CollectionKind::Events,
                        Some("#1F9D68"),
                        true,
                    ),
                    collection(
                        "nextcloud:anna@cloud.example.org/personal",
                        "Personal",
                        CollectionKind::Todos,
                        None,
                        true,
                    ),
                ],
            ),
            // The second Nextcloud cannot reach its server, as in the control centre's demo (issue
            // #410: the same sample accounts in every window).
            account(
                "nextcloud:anna@work.example.net",
                "nextcloud",
                "anna@work.example.net",
                AccountState::Connected {
                    server: "https://work.example.net".into(),
                    login_name: "anna".into(),
                    last_sync: Some(Utc::now() - chrono::Duration::days(2)),
                    problem: Some(tr("The server did not answer").into()),
                },
                vec![collection(SHARED_CALENDAR, "Shared", CollectionKind::Events, Some("#B06F12"), false)],
            ),
            // The accounts the inbox's "Sources" shows (task S.20): GitHub, an ntfy server and a
            // mail account, the last one also the mail window's "Accounts".
            account("github:anna-dev", "github", "anna-dev", connected("https://github.com", "anna-dev"), Vec::new()),
        ];
        // The control centre's other sample accounts (`accounts::demo`): the mail provider's
        // calendars, the work mail account and the AI in the cloud, so both show the same suite.
        let suite = crate::accounts::demo::demo_data().accounts;
        let of = |id: &str| suite.iter().find(|account| account.id == id).cloned();
        accounts.extend(of("caldav:anna@posteo.de@posteo.de"));
        accounts.push(self.mail_account());
        accounts.extend(of("mail:anna@work.example.net"));
        accounts.push(self.ntfy_account());
        accounts.extend(of(crate::accounts::demo::DEMO_OPENROUTER));
        // #359: a saved, explicitly enabled LAN model must be shown as elsewhere in Mail too.
        accounts.extend(of(crate::accounts::demo::DEMO_NETWORK));
        // The local AI, so the mail window's "Categorization" has a model to offer.
        accounts.push(account(
            "ai:ollama@localhost:11434",
            "ai",
            "Ollama",
            connected("http://localhost:11434", ""),
            Vec::new(),
        ));
        if !self.pim_sample {
            return accounts;
        }
        // The apps' own sample first, in place of the calendar and GitHub accounts above.
        let mut sample = pim_accounts();
        sample.extend(
            accounts.into_iter().filter(|account| !matches!(account.kind.as_str(), "nextcloud" | "caldav" | "github")),
        );
        sample
    }

    /// The calendars (`events`) or the task lists of the sample accounts the suite shows, as
    /// `calendar.list_calendars` and `tasks.list_lists` answer: without the hidden ones
    /// ([`SHARED_CALENDAR`]). What the rights editor offers to choose from (task S.33).
    fn collections(&self, events: bool) -> Vec<Collection> {
        self.accounts()
            .into_iter()
            .flat_map(|account| account.collections)
            .filter(|collection| if events { collection.kind.has_events() } else { collection.kind.has_todos() })
            .filter(|collection| !self.settings.hidden_collections.contains(&collection.id))
            .collect()
    }

    /// The sample ntfy account: one server with two topics, whose subscriptions are on the account's
    /// page under Accounts – "Sources" only mutes the whole server.
    fn ntfy_account(&self) -> AccountInfo {
        let topic = |label: &str| NtfyTopicView { label: label.to_string(), topic: None };
        AccountInfo {
            id: "ntfy:push.example.org".into(),
            kind: "ntfy".into(),
            label: "anna@push.example.org".into(),
            state: AccountState::Connected {
                server: "https://push.example.org".into(),
                login_name: "anna".into(),
                last_sync: Some(Utc::now() - chrono::Duration::minutes(1)),
                problem: None,
            },
            collections: Vec::new(),
            scopes: None,
            mail: None,
            ntfy: Some(NtfyView {
                server: "https://push.example.org".into(),
                topics: vec![topic("Backups"), topic("CI builds"), topic("Home server")],
                user: Some("anna".into()),
                login: true,
            }),
            services: None,
        }
    }

    /// The sample mail account: a sender name, a signature, formatted mail and one folder role the
    /// server left open, so the mail window's "Accounts" has every row to show (task S.20).
    fn mail_account(&self) -> AccountInfo {
        let endpoint = |host: &str, port: u16| Endpoint { host: host.to_string(), port, security: Security::Tls };
        let folder = |name: &str, path: &str| FolderChoice { name: name.to_string(), path: path.to_string() };
        let settings = MailSettings {
            signature: Some("Kind regards\nAnna".into()),
            notify: Notify::ForMeOnly,
            format: MailFormat::Html,
            ..MailSettings::default()
        };
        AccountInfo {
            id: format!("mail:{MAIL_ADDRESS}"),
            kind: "mail".into(),
            label: MAIL_ADDRESS.into(),
            state: AccountState::Connected {
                server: "imap.mailbox.org".into(),
                login_name: MAIL_ADDRESS.into(),
                last_sync: Some(Utc::now() - chrono::Duration::minutes(2)),
                problem: None,
            },
            collections: Vec::new(),
            scopes: None,
            mail: Some(MailView {
                address: MAIL_ADDRESS.into(),
                sender_name: "Anna Example".into(),
                imap: endpoint("imap.mailbox.org", 993),
                smtp: endpoint("smtp.mailbox.org", 465),
                caldav: None,
                settings,
                open_roles: vec![OpenRoleView {
                    role: Role::Archive,
                    candidates: vec![folder("Archive", "INBOX.Archive"), folder("All Mail", "INBOX.All")],
                }],
                mail: ServiceState {
                    last_sync: Some(Utc::now() - chrono::Duration::minutes(2)),
                    problem: self.mail_problem.clone(),
                    ..Default::default()
                },
                calendars: None,
                trusted_certificates: Vec::new(),
            }),
            ntfy: None,
            services: None,
        }
    }

    /// Plausible sample numbers for the account inventory; no real mailbox is read in demo mode.
    /// Four folders (DS.1), so the account page has a table and "other folders"; the folders, the
    /// months and the originals add up to the account's numbers, the folder sizes to the quota.
    fn mail_stats(&self) -> Vec<MailAccountStats> {
        let account = format!("mail:{MAIL_ADDRESS}");
        let date = |year, month, day| Utc.with_ymd_and_hms(year, month, day, 9, 14, 0).single();
        let newest = Utc.with_ymd_and_hms(2026, 10, 21, 5, 57, 0).single();
        let months = demo_months();
        let oldest_cached_body = months
            .iter()
            .find(|month| month.cached_bodies > 0)
            .and_then(|month| date(month.year, month.month, if month.cached_bodies < month.messages { 15 } else { 1 }));
        let folder = |sample: DemoFolder| MailFolderStats {
            folder: Folder {
                id: sample.id.into(),
                account: account.clone(),
                name: sample.name.into(),
                path: sample.name.into(),
                role: sample.role,
                unread: sample.unread,
                total: sample.total,
            },
            read: u64::from(sample.total - sample.unread),
            oldest_known: sample.oldest,
            newest_known: newest,
            cached_bodies: sample.bodies,
            indexed_full: sample.index[0],
            indexed_partial_or_unverified: sample.index[1],
            text_unavailable: sample.index[2],
            awaiting_index: sample.index[3],
            server_bytes: Some(sample.server_bytes),
            originals: sample.originals.0,
            original_bytes: sample.originals.1,
        };
        let folders = vec![
            folder(DemoFolder {
                id: "f:demo-inbox",
                name: "Inbox",
                role: Some(Role::Inbox),
                total: 12_000,
                unread: 880,
                bodies: 8_000,
                index: [10_000, 1_500, 100, 400],
                oldest: date(2023, 2, 1),
                server_bytes: 1_524_000_000,
                originals: (2_400, 300_000_000),
            }),
            folder(DemoFolder {
                id: "f:demo-archive",
                name: "Archive",
                role: Some(Role::Archive),
                total: 10_513,
                unread: 348,
                bodies: 2_400,
                index: [9_000, 1_100, 150, 263],
                oldest: date(2020, 11, 3),
                server_bytes: 837_000_000,
                originals: (600, 80_000_000),
            }),
            folder(DemoFolder {
                id: "f:demo-sent",
                name: "Sent",
                role: Some(Role::Sent),
                total: 2_100,
                unread: 0,
                bodies: 600,
                index: [1_900, 150, 30, 20],
                oldest: date(2021, 3, 9),
                server_bytes: 150_000_000,
                originals: (200, 30_000_000),
            }),
            folder(DemoFolder {
                id: "f:demo-junk",
                name: "Junk",
                role: Some(Role::Junk),
                total: 200,
                unread: 20,
                bodies: 0,
                index: [100, 50, 20, 30],
                oldest: date(2026, 9, 1),
                server_bytes: 23_000_000,
                originals: (0, 0),
            }),
        ];
        vec![MailAccountStats {
            account: account.clone(),
            folders,
            messages: 24_813,
            known_mail_bytes: Some(2_300_000_000),
            offline_mail_bytes: Some(1_100_000_000),
            planned_mail_bytes: Some(1_500_000_000),
            indexed_offline_mail_bytes: Some(980_000_000),
            read: 23_565,
            unread: 1_248,
            oldest_known: date(2020, 11, 3),
            newest_known: newest,
            cached_bodies: 11_000,
            oldest_cached_body,
            body_cache_bytes: 440_000_000,
            search_index_bytes: Some(140_000_000),
            last_index_run: newest,
            indexed_full: 21_000,
            indexed_partial_or_unverified: 2_800,
            text_unavailable: 300,
            awaiting_index: 713,
            database_bytes: 1_500_000_000,
            cached_attachments: 42,
            attachment_cache_bytes: Some(260_000_000),
            last_sync: newest,
            sync_problem: self.mail_problem.clone(),
            // 2.36 GB of 10 GB, as a server counting in KiB reports them.
            quota: newest.map(|checked| MailQuota {
                used_bytes: 2_534_000_000,
                limit_bytes: 10_485_760 * 1024,
                checked,
            }),
            months,
            originals: 3_200,
            original_bytes: 410_000_000,
            // Counted with the last sync, as the service would have them by now.
            as_of: newest,
        }]
    }

    /// A sync of the sample mail account under way (`mail.sync_status`, issue #422), started by "Sync
    /// now" three minutes ago: the third of four folders (the Archive of [`Demo::mail_stats`]) is
    /// loading headers, and the run before it stopped at the same folder with a lost connection.
    fn mail_sync(&self) -> MailSyncStatus {
        let now = Utc::now();
        let ago = |seconds: i64| now - Duration::seconds(seconds);
        let folder = |id: &str, name: &str, on_server, stored, synced: Option<(i64, u64)>, state| MailFolderSync {
            folder: id.into(),
            name: name.into(),
            on_server: Some(on_server),
            stored,
            last_synced: synced.map(|(seconds, _)| ago(seconds)),
            duration_ms: synced.map(|(_, ms)| ms),
            steps: synced.map_or_else(MailFolderSteps::default, |(_, ms)| MailFolderSteps {
                checking_ms: ms,
                ..MailFolderSteps::default()
            }),
            state,
        };
        MailSyncStatus {
            account: format!("mail:{MAIL_ADDRESS}"),
            running: Some(MailSyncRun {
                trigger: MailSyncTrigger::Manual,
                started: ago(180),
                phase: MailSyncPhase::Headers,
                folder_index: 3,
                folder_count: 4,
                folder: Some("f:demo-archive".into()),
                done: 400,
                of: 1_240,
            }),
            queued: false,
            last_run: Some(MailSyncLastRun {
                trigger: MailSyncTrigger::Scheduled,
                started: ago(720),
                finished: ago(720 - 134),
                ok: false,
                problem: Some(tr("Connection lost").into()),
                folders_done: 2,
                folder_count: 4,
                failed_at: Some(3),
                listing_ms: 900,
                finishing_ms: 0,
            }),
            folders: vec![
                folder("f:demo-inbox", "Inbox", 12_000, 12_000, Some((170, 800)), MailFolderSyncState::UpToDate),
                folder("f:demo-sent", "Sent", 2_100, 2_100, Some((165, 400)), MailFolderSyncState::Synced),
                folder("f:demo-archive", "Archive", 10_513, 9_273, None, MailFolderSyncState::Running),
                folder("f:demo-junk", "Junk", 200, 200, Some((600, 62_000)), MailFolderSyncState::Waiting),
            ],
        }
    }

    /// Deliberately separate all-mail counts from the old 153-message catch-up sample.
    fn category_job_preview(&self, scope: &CategoryJobScope) -> CategoryJobPreview {
        let all = scope.since.is_none() && scope.folders.is_empty();
        let (total, unclassified, automatic, protected) =
            if all { (24_813, 3_012, 19_516, 2_285) } else { (153, 53, 88, 12) };
        let eligible = unclassified + if scope.again { automatic } else { 0 };
        CategoryJobPreview {
            total,
            unclassified,
            automatic,
            protected,
            eligible,
            // About four mails a second with the model, the rules alone at once (issue #454).
            seconds: Some(if scope.apply_model { eligible.div_ceil(4) } else { eligible.div_ceil(400) }),
            request_scope: Some(scope.clone()),
        }
    }

    /// The sample inbox sources (`inbox.list_sources`, task S.20): Talk is muted, so "Sources"
    /// shows a switch turned off; the others are on.
    fn sources(&self) -> Vec<SourceInfo> {
        let source = |source: SourceRef, open, muted| SourceInfo {
            source,
            open,
            muted,
            health: None,
            notice: None,
            repos: None,
        };
        // The GitHub token of anna-dev is a classic one without `repo` (issue #947), so its row says
        // that only public repositories come.
        let public_only =
            SourceInfo { notice: Some(SourceNotice::PublicOnly), ..source(SourceRef::github("anna-dev"), 2, false) };
        vec![
            source(SourceRef::nextcloud("anna@cloud.example.org"), 3, false),
            source(SourceRef::talk("anna@cloud.example.org"), 0, true),
            public_only,
            source(SourceRef::ntfy("push.example.org"), 1, false),
            source(SourceRef::mail(MAIL_ADDRESS), 7, false),
        ]
    }

    /// The sample rules with what they caught (`inbox.list_rules`, task S.20): a remembered lane,
    /// a muted source, a trait hidden (an ntfy tag: mail is never hidden, issue #339) and a muted
    /// trait – one of each kind the section shows.
    fn rules(&self) -> (Vec<Rule>, Vec<RuleHits>) {
        let made = |day| Utc.with_ymd_and_hms(2026, 10, day, 9, 0, 0).single().unwrap_or_else(Utc::now);
        let rule = |id: &str, source: SourceRef, effect, day| Rule {
            id: id.into(),
            source,
            sender: None,
            domain: None,
            effect,
            created: made(day),
            facet: None,
            until: None,
        };
        let rules = vec![
            rule("r1", SourceRef::script("nightly-build"), RuleEffect::Lane { lane: Lane::Info }, 10),
            rule("r2", SourceRef::script("cron"), RuleEffect::Muted, 11),
            Rule {
                facet: Some(Facet { key: FacetKey::Tag, value: "backup".into() }),
                ..rule("r3", SourceRef::ntfy("push.example.org"), RuleEffect::Muted, 12)
            },
            Rule {
                facet: Some(Facet { key: FacetKey::Bulk, value: "bulk".into() }),
                ..rule("r4", SourceRef::mail(MAIL_ADDRESS), RuleEffect::Lane { lane: Lane::Info }, 13)
            },
            // "Not fraud" with the sender trusted (issue #506): on the pages of Spam and Phishing.
            Rule {
                sender: Some("max@example.org".into()),
                ..rule("r5", SourceRef::mail(MAIL_ADDRESS), RuleEffect::Trusted, 14)
            },
            // "Always for this sender" (issue #577), the sorting rule `k1` as the core lists it: on
            // the page of Invoice in the mail window, not in the Notification Hub.
            Rule {
                sender: Some("billing@shop.example".into()),
                ..rule(
                    "k1",
                    SourceRef::mail(MAIL_ADDRESS),
                    RuleEffect::Category { category: torro_mail::Category::Invoice },
                    15,
                )
            },
        ];
        let hits = vec![
            RuleHits { rule: "r1".into(), hits: 9, since: made(10) },
            RuleHits { rule: "r2".into(), hits: 31, since: made(11) },
            RuleHits { rule: "r3".into(), hits: 12, since: made(12) },
            RuleHits { rule: "r4".into(), hits: 0, since: made(13) },
        ];
        (rules, hits)
    }

    /// Who the sample assistant is.
    fn profile(&self) -> Profile {
        Profile {
            name: "Torro".into(),
            description: "Your assistant for this computer".into(),
            avatar: LETTER_AVATAR.into(),
            personality: "Be calm and brief.".into(),
            person_name: "Anna Berg".into(),
        }
    }

    /// Two notes of the sample memory, oldest first.
    fn memories(&self) -> Vec<Note> {
        let at = |day| Utc.with_ymd_and_hms(2026, 10, day, 9, 0, 0).single().unwrap_or_else(Utc::now);
        vec![
            Note { id: "1a2b3c4d".into(), text: "Anna works in sales.".into(), created: at(12), local_only: false },
            Note { id: "5e6f7a8b".into(), text: "ACME owes 400 €.".into(), created: at(14), local_only: true },
        ]
    }

    /// Two skills of the sample assistant (issue #703), by name.
    fn skills(&self) -> Vec<Skill> {
        vec![
            Skill {
                name: tr("Invoices").into(),
                description: tr("How I sort and pay invoices").into(),
                text: tr("Sort invoices by month. Pay those due this week first.").into(),
            },
            Skill {
                name: tr("Offers").into(),
                description: tr("How I write offers").into(),
                text: tr("1. Greet the customer by name.\n2. Name the price and what it includes.\n3. Close with when the offer holds.").into(),
            },
        ]
    }

    /// The sample bots of the assistant's demo (`torroassistant::demo`), so Access lists what its
    /// sidebar does: "Release helper", which may use no data yet, and "Travel planner".
    fn bots(&self) -> Vec<BotSummary> {
        let release = BotSummary {
            id: "b0000002".into(),
            name: tr("Release helper").into(),
            description: tr("Writes release notes and checks what is open").into(),
            avatar: "radar".into(),
            engine: "ai:openrouter@openrouter.ai".into(),
            model: Some("qwen/qwen3-32b".into()),
            client: "c0000002".into(),
        };
        vec![
            release,
            BotSummary {
                id: "b0000001".into(),
                name: tr("Travel planner").into(),
                description: tr("Plans trips by train").into(),
                avatar: LETTER_AVATAR.into(),
                engine: "ai:ollama@localhost:11434".into(),
                model: None,
                client: "c0000001".into(),
            },
        ]
    }

    /// The assistant's own tools as `tools.list_tools` lists them for the app key: `allowed` always
    /// (the app key may use every tool).
    fn tools(&self) -> Vec<ToolInfo> {
        ToolId::ALL
            .into_iter()
            .map(|id| ToolInfo {
                id,
                name: id.title().to_string(),
                description: match id {
                    ToolId::Pdf => {
                        tr("Makes PDFs from the assistant's text, set after the templates in its settings.").to_string()
                    }
                    ToolId::Files => tr(
                        "Lists, finds, copies and moves files in the allowed folders, without reading what they hold.",
                    )
                    .to_string(),
                    ToolId::Web => tr("Searches the web and reads web pages for the assistant, with the providers \
                                       you switch on.")
                    .to_string(),
                    ToolId::FileContents => tr("Reads, searches, writes and changes text files in the allowed \
                                                folders; changing one waits for your yes.")
                    .to_string(),
                },
                allowed: true,
            })
            .collect()
    }

    /// The installed MCP servers as `extensions.list_extensions` lists them (task MA.10), for the
    /// rows of Access under "Extensions": "Time", switched on, with two read tools a person allowed;
    /// "Notes", a server of one's own switched off after its tools were allowed, so its row shows the
    /// mark of a server that is off. Nothing runs: the demo starts no program.
    fn extensions(&self) -> Vec<ExtensionInfo> {
        let tool = |server: &str, name: &str, description: &str, access| ExtensionTool {
            extension: server.into(),
            extension_name: server.into(),
            name: name.into(),
            tool_name: torro_ipc::extensions::tool_name(server, name),
            description: description.into(),
            input_schema: serde_json::json!({ "type": "object" }),
            access,
            state: ToolState::Allowed,
        };
        let server = |id: &str, name: &str, command: &str, enabled, tools| ExtensionInfo {
            id: id.into(),
            name: name.into(),
            source: Source::Custom,
            server: ServerSpec::Stdio { command: command.into(), args: Vec::new(), env: Default::default() },
            enabled,
            status: Status::Stopped,
            tools,
            secrets: Vec::new(),
            notes: Vec::new(),
            fingerprint: Some(format!("demo-{id}")),
            folder: None,
            folder_unusable: false,
        };
        vec![
            server(
                "time",
                "Time",
                "uvx",
                true,
                vec![
                    tool("time", "get_current_time", "Get the current time in a time zone.", Access::Read),
                    tool("time", "convert_time", "Convert a time between time zones.", Access::Read),
                ],
            ),
            server(
                "notes",
                "Notes",
                "/usr/local/bin/notes-mcp",
                false,
                vec![
                    tool("notes", "search_notes", "Search the notes.", Access::Read),
                    tool("notes", "add_note", "Add a note.", Access::Write),
                    tool("notes", "delete_note", "Delete a note for good.", Access::Delete),
                ],
            ),
        ]
    }

    /// The sample engine: an AI account. Coding agents are not offered any more (task C.19,
    /// issue #219), and the demo shows what the product can do.
    fn engines(&self) -> Vec<Engine> {
        vec![Engine {
            id: "ai:ollama@localhost:11434".into(),
            kind: EngineKind::Ai,
            name: "Ollama".into(),
            problem: None,
            models: Vec::new(),
        }]
    }

    /// The models the sample AI account offers (`ai.list_models`): one that writes and one that
    /// only decides, which is what sorting mail needs (task E12.10), both turned on; one turned
    /// off, which no choice offers (task S.26); and a decision model in Ollama's cloud (issue #424).
    fn models(&self) -> Vec<AiModel> {
        vec![
            AiModel {
                id: "qwen3:8b".into(),
                name: "qwen3:8b".into(),
                tools: Some(true),
                open_weights: Some(true),
                context: Some(40960),
                max_output: None,
                parameters: Some("8.2B".into()),
                quantization: Some("Q4_K_M".into()),
                size: Some(5225388164),
                reasoning: Some(true),
                remote: Some(false),
                decision: None,
                enabled: true,
            },
            AiModel {
                id: "nimble".into(),
                name: "nimble".into(),
                tools: Some(false),
                open_weights: Some(true),
                context: Some(131072),
                max_output: None,
                parameters: Some("3.8B".into()),
                quantization: Some("Q4_K_M".into()),
                size: Some(2491000000),
                reasoning: Some(false),
                remote: Some(false),
                decision: Some(true),
                enabled: true,
            },
            AiModel {
                id: "llama3.3:70b".into(),
                name: "llama3.3:70b".into(),
                tools: Some(true),
                open_weights: Some(true),
                context: None,
                max_output: None,
                parameters: None,
                quantization: None,
                size: None,
                reasoning: Some(false),
                remote: Some(false),
                decision: Some(true),
                enabled: false,
            },
            // Issue #424: a model of Ollama's cloud, offered under "In the cloud – mail leaves this
            // computer"; picking it asks first.
            AiModel {
                id: "clef:cloud".into(),
                name: "clef:cloud".into(),
                tools: Some(false),
                open_weights: Some(true),
                context: Some(131072),
                max_output: None,
                parameters: None,
                quantization: None,
                size: None,
                reasoning: Some(false),
                remote: Some(true),
                decision: Some(true),
                enabled: true,
            },
        ]
    }

    /// What each function of the suite uses (`ai.list_assignments`): no exception – sorting mail
    /// takes the slot Sorting of the settings (issue #325). Every function of the list, so a new one
    /// shows up here by itself – unassigned until the sample says otherwise.
    fn assignments(&self) -> Vec<torro_ipc::AiAssignmentInfo> {
        use torro_core::ai::{AiAssignment, AiFunction};
        AiFunction::ALL
            .into_iter()
            .map(|function| torro_ipc::AiAssignmentInfo {
                assignment: AiAssignment::none(function),
                label: function.label().to_string(),
                needs_decision: function.needs_decision(),
            })
            .collect()
    }

    /// Both slots as the sample settings hold them (`ai.list_assignments`, issue #325).
    fn slots(&self) -> Vec<torro_ipc::AiSlotInfo> {
        torro_core::ai::AiSlot::ALL
            .into_iter()
            .map(|slot| torro_ipc::AiSlotInfo {
                slot,
                label: slot.label().to_string(),
                chosen: self.settings.ai_slots.get(slot).cloned(),
            })
            .collect()
    }

    /// The catalogue of mail categories (`inbox.list_categories`): the suite's own, one renamed,
    /// and one of the person's own (task E15.5).
    fn categories(&self) -> Vec<torro_ipc::inbox::CategoryInfo> {
        let defs = self.catalogue.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone();
        let defs = defs.unwrap_or_else(Demo::sample_catalogue);
        // Mail in each category (issue #454): the tab Categories shows its numbers, four digits too.
        const MAILS: [u32; 12] = [214, 96, 42, 18, 1046, 7, 3, 1318, 402, 77, 2140, 0];
        defs.iter()
            .enumerate()
            .map(|(at, def)| {
                let messages = MAILS[at % MAILS.len()];
                torro_ipc::inbox::CategoryInfo::of(def, messages / 10, messages)
            })
            .collect()
    }

    /// `inbox.move_category` as the core does it (issue #481): out of its place, into `group` at
    /// `position` among the others there, past the end last; the catalogue stays by group.
    fn move_category(&self, category: torro_mail::Category, group: torro_mail::CategoryGroup, position: u32) {
        let mut stored = self.catalogue.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let mut defs = stored.take().unwrap_or_else(Demo::sample_catalogue);
        if let Some(from) = defs.iter().position(|def| def.category == category) {
            let mut moved = defs.remove(from);
            moved.group = group;
            let places: Vec<usize> =
                defs.iter().enumerate().filter(|(_, def)| def.group == group).map(|(at, _)| at).collect();
            let at = match places.get(position as usize) {
                Some(at) => *at,
                None => places.last().map_or(defs.len(), |last| last + 1),
            };
            defs.insert(at, moved);
            defs.sort_by_key(|def| def.group.database_id());
        }
        *stored = Some(defs);
    }

    /// The suite's catalogue with the sample edits: "Bills" for Invoice, and a category "Tax".
    fn sample_catalogue() -> Vec<torro_mail::CategoryDef> {
        let mut defs = torro_mail::CategoryDef::defaults();
        if let Some(invoice) = defs.iter_mut().find(|def| def.category == torro_mail::Category::Invoice) {
            invoice.name = Some("Bills".into());
        }
        if let Some(tax) = torro_mail::CustomCategory::new(1) {
            defs.push(torro_mail::CategoryDef {
                category: torro_mail::Category::Custom(tax),
                group: torro_mail::CategoryGroup::PaperTrail,
                name: Some("Tax".into()),
                description: Some(
                    "Anything for the tax return: the tax office, the adviser, receipts asked for.".into(),
                ),
                model: true,
                icon: torro_mail::CategoryIcon::Tag,
            });
        }
        defs.sort_by_key(|def| def.group.database_id());
        defs
    }

    /// The sorting rules (`inbox.list_sort_rules`, task E15.5): a kept sender, a domain with an
    /// exception, and one switched off.
    fn sort_rules(&self) -> Vec<torro_inbox::SortRule> {
        use torro_inbox::{SortCondition, SortField, SortRule};
        let on = |field, value: &str| SortCondition {
            comparison: torro_inbox::SortComparison::Auto,
            field,
            value: value.into(),
        };
        let rule = |id: &str, category, conditions, exceptions, enabled| SortRule {
            id: id.into(),
            category,
            conditions,
            exceptions,
            enabled,
            created: chrono::DateTime::from_timestamp(1_760_000_000, 0).unwrap_or_default(),
        };
        let tax =
            torro_mail::CustomCategory::new(1).map_or(torro_mail::Category::Document, torro_mail::Category::Custom);
        vec![
            rule(
                "k1",
                torro_mail::Category::Invoice,
                vec![on(SortField::Sender, "billing@shop.example")],
                vec![],
                true,
            ),
            rule(
                "r2",
                tax,
                vec![on(SortField::Domain, "finanzamt.example")],
                vec![on(SortField::Subject, "newsletter")],
                true,
            ),
            rule("r3", torro_mail::Category::Promotion, vec![on(SortField::Subject, "sale")], vec![], false),
        ]
    }

    /// How far the sample inbox is sorted (`inbox.get_categorization`): most of it done, the rest
    /// waiting for the backlog run.
    fn categorization(&self) -> torro_ipc::inbox::Categorization {
        torro_ipc::inbox::Categorization {
            enabled: true,
            engine: Some("ai:ollama@localhost:11434".into()),
            model: Some("nimble".into()),
            accounts: vec![torro_ipc::inbox::CategoryProgress {
                account: format!("mail:{MAIL_ADDRESS}"),
                messages: 212,
                done: 184,
                state: torro_ipc::inbox::CatchUpState::NotStarted,
            }],
            again: false,
            clear_job: self.category_clear_job.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone(),
        }
    }

    /// How voice stands on the sample computer: Whisper turbo downloaded, one microphone, Pocket TTS
    /// still downloading.
    fn voice(&self) -> VoiceStatus {
        let found = |part, program: &str| VoiceProgram { part, program: Some(program.into()), missing: None };
        VoiceStatus {
            listener: VoiceState::Off,
            installed: true,
            problem: None,
            programs: vec![
                found(VoicePart::WakeWord, torro_core::voice_models::HEY_TORRO),
                found(VoicePart::Recorder, "USB microphone"),
                found(VoicePart::SpeechToText, "whisper-turbo"),
                VoiceProgram { part: VoicePart::Speech, program: None, missing: Some(VoiceMissing::Model) },
            ],
            microphones: vec!["USB microphone".into()],
            folder: Some("/home/anna/.local/share/torroassistant/voice".into()),
        }
    }

    /// The save targets (`mail.list_save_targets`, task M12.7): "Invoices" by month and suggested for
    /// invoices and receipts that are PDFs, "Contracts" by sender and never suggested – the two of
    /// the design and of the mail window's demo. Paths only: the demo reads no folder.
    fn save_targets(&self) -> Vec<torro_mail::SaveTarget> {
        use torro_mail::{Category, DateSource, FileKind, OnConflict, SaveTarget, SaveTargetSpec};
        let mut invoices = SaveTargetSpec::new("Invoices", "/home/anna/Documents/Finance/Invoices");
        invoices.date_from = DateSource::FileName;
        invoices.suggest.categories = vec![Category::Invoice, Category::Receipt];
        invoices.suggest.kinds = vec![FileKind::Pdf];
        invoices.on_conflict = OnConflict::SkipIdentical;
        let mut contracts = SaveTargetSpec::new("Contracts", "/home/anna/Documents/Contracts");
        contracts.subfolders = "{sender}".into();
        contracts.file_name = "{date}_{name}.{ext}".into();
        vec![
            SaveTarget { id: "demo-invoices".into(), spec: invoices },
            SaveTarget { id: "demo-contracts".into(), spec: contracts },
        ]
    }

    /// The mail filters (`mail.list_filters`, issue #339): a newsletter read and filed under
    /// "Promotion" for every account, bills of the sample account filed under "Bills", spam of an old
    /// forum moved to the trash (switched off), and one switched off whose
    /// category is no longer in the catalogue, so the list shows "Unknown category".
    fn mail_filters(&self) -> Vec<torro_mail::MailFilter> {
        use torro_mail::{Category, CustomCategory, FilterFile, MailFilter};
        let created = chrono::DateTime::from_timestamp(1_760_000_000, 0).unwrap_or_default();
        let filter = |id: &str, query: &str| MailFilter {
            id: id.into(),
            query: query.into(),
            account: None,
            file: None,
            mark_read: false,
            category: None,
            enabled: true,
            created,
        };
        vec![
            MailFilter {
                mark_read: true,
                category: Some(Category::Promotion),
                ..filter("f1", "from:news@shop.example")
            },
            MailFilter {
                account: Some(format!("mail:{MAIL_ADDRESS}")),
                category: Some(Category::Invoice),
                ..filter("f2", "from:billing@shop.example has:attachment")
            },
            MailFilter {
                file: Some(FilterFile::Trash),
                enabled: false,
                ..filter("f4", "from:noreply@old-forum.example")
            },
            MailFilter {
                category: CustomCategory::new(9).map(Category::Custom),
                enabled: false,
                ..filter("f3", "subject:\"weekly digest\"")
            },
        ]
    }

    /// What a filter's search finds in the sample inbox (`mail.preview_filter`): twelve mails, the
    /// three newest of them.
    fn mail_filter_preview(&self, account: Option<&str>) -> Response {
        let account = account.map_or_else(|| format!("mail:{MAIL_ADDRESS}"), str::to_string);
        let message = |at: u32, from: &str, subject: &str| torro_mail::MessageSummary {
            caught: false,
            id: format!("m:demo-filter-{at}"),
            account: account.clone(),
            folder: "f:demo-inbox".into(),
            thread_id: format!("t:demo-filter-{at}"),
            from: Some(torro_mail::MailAddress { name: None, address: from.into() }),
            to: vec![torro_mail::MailAddress { name: None, address: MAIL_ADDRESS.into() }],
            subject: subject.into(),
            date: Utc.with_ymd_and_hms(2026, 10, 20 - at, 8, 30, 0).single().unwrap_or_default(),
            snippet: String::new(),
            flags: Vec::new(),
            has_attachments: false,
            invite: None,
            back: None,
            category: None,
            pile: None,
            pile_since: None,
            logo: None,
            untrusted: true,
            suggested: Vec::new(),
        };
        Response::MailFilterPreview {
            count: 12,
            messages: vec![
                message(0, "news@shop.example", "Autumn sale: 30% off"),
                message(1, "news@shop.example", "New in store this week"),
                message(2, "news@shop.example", "Your weekly picks"),
            ],
        }
    }

    /// The folders of the sample account (`mail.list_folders`), as its statistics hold them.
    fn mail_folders(&self) -> Vec<Folder> {
        self.mail_stats().into_iter().flat_map(|account| account.folders).map(|folder| folder.folder).collect()
    }

    /// The save targets as `mail.list_save_targets` answers them, with the Downloads folder.
    fn save_targets_answer(&self) -> Response {
        let downloads = self.settings.mail_attachments.downloads.clone();
        Response::SaveTargets {
            targets: self.save_targets(),
            downloads: downloads.unwrap_or_else(|| "/home/anna/Downloads".into()),
            files: Vec::new(),
            exports: Vec::new(),
        }
    }

    /// Every request it was asked to send, in order: what a section's test looks at.
    pub fn sent(&self) -> Vec<Request> {
        match self.sent.lock() {
            Ok(sent) => sent.clone(),
            // A poisoned lock means a test panicked while holding it; there is nothing to report.
            Err(poisoned) => poisoned.into_inner().clone(),
        }
    }

    /// Notes `request` as sent.
    fn note(&self, request: Request) {
        match self.sent.lock() {
            Ok(mut sent) => sent.push(request),
            Err(poisoned) => poisoned.into_inner().push(request),
        }
    }
}

impl Backend for Demo {
    /// Answers what the sections read with sample data and everything else as done, after noting
    /// it ([`Demo::sent`]). A request the demo has no sample for is answered as done too: a
    /// section shows its empty state then instead of an error nobody can act on.
    fn call(&self, request: Request) -> Answer {
        let workflow_answer =
            self.workflow_demo.lock().unwrap_or_else(std::sync::PoisonError::into_inner).answer(&request);
        if let Some(answer) = workflow_answer {
            self.note(request);
            return Box::pin(async move { Ok(answer) });
        }
        let answer = match &request {
            Request::Settings => Response::Settings { settings: self.settings.clone() },
            Request::ListClients => Response::Clients { clients: self.clients() },
            Request::GetProfile => Response::Profile { profile: self.profile() },
            Request::ListMemories => Response::Memories { notes: self.memories() },
            Request::ListSkills => Response::Skills { skills: self.skills().iter().map(Skill::summary).collect() },
            Request::GetSkill { name } => match self.skills().into_iter().find(|skill| skill.is_named(name)) {
                Some(skill) => Response::Skill { skill },
                None => Response::Error { code: "not-found".into(), message: format!("no skill {name:?}") },
            },
            Request::ListBots => Response::Bots { bots: self.bots() },
            Request::ListTools => Response::Tools { tools: self.tools() },
            Request::ListExtensions => Response::Extensions { extensions: self.extensions() },
            Request::ListEngines => Response::Engines { engines: self.engines() },
            // Each account its own models (design review of #424): OpenRouter's are in the cloud.
            Request::AiModels { account, .. } => {
                let models = match account.as_str() {
                    crate::accounts::demo::DEMO_OPENROUTER => crate::accounts::demo::demo_models(),
                    crate::accounts::demo::DEMO_NETWORK => crate::accounts::demo::demo_network_models(),
                    _ => self.models(),
                };
                Response::AiModels { account: account.clone(), models }
            }
            Request::AiAssignments => Response::AiAssignments { assignments: self.assignments(), slots: self.slots() },
            Request::GetCategorization => Response::Categorization { categorization: self.categorization() },
            Request::PreviewClearCategories => Response::CategoryClearPreview {
                preview: CategoryClearPreview {
                    accounts: vec![CategoryClearAccount {
                        account: format!("mail:{MAIL_ADDRESS}"),
                        categorized: 21_801,
                    }],
                    total: 21_801,
                },
            },
            Request::ClearCategories { disable_automatic, .. } => {
                let now = Utc::now();
                *self.category_clear_job.lock().unwrap_or_else(std::sync::PoisonError::into_inner) =
                    Some(CategoryClearJob {
                        id: "category-clear:demo".into(),
                        state: CategoryJobState::Running,
                        accounts: vec![CategoryClearProgress {
                            account: format!("mail:{MAIL_ADDRESS}"),
                            max_sequence: 24_813,
                            cursor: 1_024,
                            categorized: 21_801,
                            removed: 1_024,
                        }],
                        disable_automatic: *disable_automatic,
                        entries_cleared: false,
                        errors: Vec::new(),
                        started_at: now,
                        updated_at: now,
                        generation: 1,
                    });
                self.note(request);
                Response::Categorization { categorization: self.categorization() }
            }
            Request::ControlClearCategories { action, .. } => {
                if let Some(job) =
                    self.category_clear_job.lock().unwrap_or_else(std::sync::PoisonError::into_inner).as_mut()
                {
                    job.state = match action {
                        CategoryJobControl::Pause => CategoryJobState::Paused,
                        CategoryJobControl::Resume => CategoryJobState::Running,
                        CategoryJobControl::Cancel => CategoryJobState::Cancelled,
                    };
                }
                self.note(request);
                Response::Categorization { categorization: self.categorization() }
            }
            // The kinds of action of the core (issue #603), "Task" switched off to show both states.
            Request::ListActionKinds | Request::SetActionKind { .. } => {
                let kind = |id: &str, label: &str, icon: &str, form, enabled| torro_ipc::actions::ActionKind {
                    id: id.into(),
                    label: label.into(),
                    icon: icon.into(),
                    form,
                    enabled,
                };
                use torro_ipc::actions::ActionForm;
                Response::ActionKinds {
                    kinds: vec![
                        kind("event", "Event", "calendar-plus", ActionForm::Event, true),
                        kind("task", "Task", "list-todo", ActionForm::Task, false),
                    ],
                }
            }
            Request::PreviewCategoryJob { scope } => {
                Response::CategoryJobPreview { preview: self.category_job_preview(scope) }
            }
            Request::GetCategoryJob { .. } => Response::CategoryJob {
                job: self.category_job.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone(),
            },
            Request::StartCategoryJob { scope } => {
                let preview = self.category_job_preview(scope);
                let now = Utc::now();
                let job = CategoryJob {
                    id: "category-job:demo".into(),
                    scope: scope.clone(),
                    state: CategoryJobState::Running,
                    accounts: vec![CategoryJobAccount {
                        account: format!("mail:{MAIL_ADDRESS}"),
                        max_sequence: preview.total as i64,
                        cursor: 11,
                        eligible: preview.eligible,
                        processed: 11,
                        changed: 8,
                        failed: 0,
                    }],
                    errors: Vec::new(),
                    started_at: now,
                    updated_at: now,
                    generation: 1,
                    model_in_cloud: Some(false),
                    sorted_with: Some("demo/qwen3-4b-decide".into()),
                    run_millis: 2_750,
                    left_seconds: None,
                }
                .with_estimate();
                *self.category_job.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Some(job.clone());
                self.note(request);
                Response::CategoryJob { job: Some(job) }
            }
            Request::ControlCategoryJob { action, .. } => {
                let mut stored = self.category_job.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
                if let Some(job) = stored.as_mut() {
                    job.state = match action {
                        CategoryJobControl::Pause => CategoryJobState::Paused,
                        CategoryJobControl::Resume => CategoryJobState::Running,
                        CategoryJobControl::Cancel => CategoryJobState::Cancelled,
                    };
                }
                let job = stored.clone();
                drop(stored);
                self.note(request);
                Response::CategoryJob { job }
            }
            Request::ListCategories { .. } => Response::Categories {
                categories: self.categories(),
                groups: torro_mail::CategoryGroupDef::defaults()
                    .iter()
                    .map(torro_ipc::inbox::CategoryGroupInfo::of)
                    .collect(),
            },
            Request::ListSortRules => Response::SortRules { rules: self.sort_rules() },
            Request::MoveCategory { category, group, position } => {
                self.move_category(*category, *group, *position);
                self.note(request);
                Response::Categories {
                    categories: self.categories(),
                    groups: torro_mail::CategoryGroupDef::defaults()
                        .iter()
                        .map(torro_ipc::inbox::CategoryGroupInfo::of)
                        .collect(),
                }
            }
            Request::VoiceStatus => Response::Voice { voice: self.voice() },
            Request::VoiceTimings => Response::VoiceTimings { timings: voice_timings() },
            // Issue #838: an OpenAI account with its two engines, an xAI account without a key.
            Request::ListLiveEngines => {
                Response::LiveEngines { current: self.settings.voice.live_engine.clone(), engines: live_engines() }
            }
            Request::SpeechStatus => Response::Speech { speech: speech_status(self.settings.voice.speech_provider) },
            // Issue #762: the models follow the buttons, nothing is downloaded.
            Request::ListVoiceModels
            | Request::DownloadVoiceModel { .. }
            | Request::CancelVoiceDownload { .. }
            | Request::RemoveVoiceModel { .. } => {
                let mut models = self.voice_models.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
                demo_voice_models(&mut models, &request);
                Response::VoiceModels { models: models.clone() }
            }
            // "Preview" (issue #745): nothing sounds in the demo.
            Request::Speak { .. } | Request::StopSpeaking => Response::Ok,
            Request::Accounts => Response::Accounts { accounts: self.accounts() },
            Request::MailAccountStats { .. } => Response::MailAccountStats { accounts: self.mail_stats() },
            // Always the same run: the demo never moves on, so it answers at once even with `after`
            // (the mail window asks it only without, so nothing loops).
            Request::MailSyncStatus { account, .. } => {
                let status = self.mail_sync();
                let accounts = if account.as_ref().is_none_or(|account| *account == status.account) {
                    vec![status]
                } else {
                    vec![]
                };
                Response::MailSyncStatus { version: 1, accounts }
            }
            Request::GetMailCachePolicy { account } => Response::MailCachePolicy {
                policy: self.cache_policy.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone().unwrap_or(
                    MailCachePolicy {
                        account: account.clone(),
                        mode: MailCacheMode::Recent90Days,
                        since_date: None,
                        max_local_mb: None,
                        prefetch_attachments: false,
                        attachment_retention_days: 1,
                    },
                ),
            },
            Request::SetMailCachePolicy { policy } => {
                *self.cache_policy.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Some(policy.clone());
                self.note(request.clone());
                Response::MailCachePolicy { policy: policy.clone() }
            }
            Request::PreviewMailCache { account, mode } => Response::MailCacheEstimate {
                estimate: MailCacheEstimate {
                    account: account.clone(),
                    current_bodies: 11_000,
                    bodies_to_fetch: match mode {
                        MailCacheMode::HeadersOnly => 0,
                        MailCacheMode::Recent90Days => 800,
                        MailCacheMode::AllOffline => 13_813,
                        MailCacheMode::SinceDate | MailCacheMode::MaxSize => 800,
                    },
                    bodies_to_remove: match mode {
                        MailCacheMode::HeadersOnly => 11_000,
                        MailCacheMode::Recent90Days => 4_000,
                        MailCacheMode::AllOffline => 0,
                        MailCacheMode::SinceDate | MailCacheMode::MaxSize => 4_000,
                    },
                    estimated_download_bytes: 210_000_000,
                    estimated_reclaim_bytes: 160_000_000,
                },
            },
            Request::StartMailCacheJob { account, action } => {
                let job = MailCacheJob {
                    id: "cache:demo".into(),
                    account: account.clone(),
                    action: *action,
                    state: MailCacheJobState::Running,
                    total: if *action == MailCacheAction::CleanCache { 4_000 } else { 13_813 },
                    processed: 411,
                    cursor: None,
                    estimated_bytes: 210_000_000,
                    error: None,
                };
                *self.cache_job.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Some(job.clone());
                self.note(request);
                Response::MailCacheJob { job: Some(job) }
            }
            Request::MailCacheJobStatus { .. } => Response::MailCacheJob {
                job: self.cache_job.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone(),
            },
            Request::ControlMailCacheJob { resume, .. } => {
                let mut job = self.cache_job.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
                if let Some(job) = job.as_mut() {
                    job.state = if *resume { MailCacheJobState::Running } else { MailCacheJobState::Paused };
                }
                let answer = Response::MailCacheJob { job: job.clone() };
                drop(job);
                self.note(request);
                answer
            }
            Request::CalendarCollections => Response::Collections { collections: self.collections(true) },
            Request::TaskCollections => Response::Collections { collections: self.collections(false) },
            Request::ListAddressBooks { .. } => {
                Response::AddressBooks { books: crate::accounts::demo::address_books() }
            }
            Request::ListSources => Response::Sources { sources: self.sources() },
            Request::ListSaveTargets { .. } => self.save_targets_answer(),
            // A change of a save target is answered as stored, under a new id or its own, and noted;
            // the next load shows the sample targets again.
            Request::CreateSaveTarget { target } => {
                let target = torro_mail::SaveTarget { id: "demo-new".into(), spec: target.clone() };
                self.note(request);
                Response::SaveTarget { target }
            }
            Request::UpdateSaveTarget { id, target } => {
                let target = torro_mail::SaveTarget { id: id.clone(), spec: target.clone() };
                self.note(request);
                Response::SaveTarget { target }
            }
            Request::RemoveSaveTarget { .. } => {
                self.note(request);
                self.save_targets_answer()
            }
            // The mail filters (issue #339): a change is answered as stored and noted; the next
            // load shows the sample filters again.
            Request::ListMailFilters => Response::MailFilters { filters: self.mail_filters() },
            Request::MailFolders { .. } => Response::MailFolders { folders: self.mail_folders() },
            Request::PreviewMailFilter { account, .. } => self.mail_filter_preview(account.as_deref()),
            Request::CreateMailFilter { query, account, file, mark_read, category, enabled } => {
                let filter = torro_mail::MailFilter {
                    id: "f5".into(),
                    query: query.clone(),
                    account: account.clone(),
                    file: file.clone(),
                    mark_read: *mark_read,
                    category: *category,
                    enabled: *enabled,
                    created: Utc::now(),
                };
                self.note(request);
                Response::MailFilter { filter }
            }
            Request::UpdateMailFilter { id, query, account, file, mark_read, category, enabled } => {
                let filter = torro_mail::MailFilter {
                    id: id.clone(),
                    query: query.clone(),
                    account: account.clone(),
                    file: file.clone(),
                    mark_read: *mark_read,
                    category: *category,
                    enabled: enabled.unwrap_or(true),
                    created: Utc::now(),
                };
                self.note(request);
                Response::MailFilter { filter }
            }
            Request::RemoveMailFilter { .. } => {
                self.note(request);
                Response::MailFilters { filters: self.mail_filters() }
            }
            Request::ApplyMailFilter { .. } => {
                self.note(request);
                Response::MailFilterApplied { applied: 12, failed: 0, more: false }
            }
            Request::ListRules => {
                let (rules, hits) = self.rules();
                Response::Rules { rules, hits }
            }
            // The answer is what "Say something" shows, so the demo has words for it; it is still
            // noted, because a test is something the window asked for.
            Request::TestVoice => {
                self.note(request);
                Response::Transcript { text: "What is on today?".into() }
            }
            // What the pages Accounts and AI ask (issue #410): the control centre's demo answers,
            // over these accounts; a refusal among them ("wrong" as the password) is the error.
            _ => {
                let seen =
                    crate::Data { accounts: self.accounts(), settings: self.settings.clone(), ..Default::default() };
                let answer = crate::accounts::demo::demo_answer(&request, &seen);
                self.note(request);
                match answer {
                    Some(Response::Error { message, .. }) => return Box::pin(async move { Err(message) }),
                    Some(answer) => answer,
                    None => Response::Ok,
                }
            }
        };
        Box::pin(async move { Ok(answer) })
    }

    /// [`Backend::call`], but a refusal of the account pages' answers stays a `Response::Error`
    /// with its code, as the core gives it.
    fn ask(&self, request: Request) -> Answer {
        let seen = crate::Data { accounts: self.accounts(), settings: self.settings.clone(), ..Default::default() };
        match crate::accounts::demo::demo_answer(&request, &seen) {
            Some(refusal @ Response::Error { .. }) => {
                self.note(request);
                Box::pin(async move { Ok(refusal) })
            }
            _ => self.call(request),
        }
    }

    fn demo(&self) -> bool {
        true
    }
}

/// The calendars and task lists of the apps' own sample (`torro_pim::demo::sample`), without its
/// GitHub filter lists: those are made in the tasks app, not fetched with an account
/// (`account_infos` in the core gives a GitHub account no collections either).
fn pim_collections() -> Vec<Collection> {
    let (collections, _, _) = torro_pim::demo::sample(chrono::Local::now().date_naive());
    collections.into_iter().filter(|collection| collection.source.is_none()).collect()
}

/// The id of the collection of the apps' own sample named `name` ("Work", "Family").
fn pim_id(name: &str) -> Option<String> {
    pim_collections().into_iter().find(|collection| collection.name == name).map(|collection| collection.id)
}

/// The accounts of the apps' own sample (`torro_pim::demo::sample_accounts`) as
/// `accounts.list_accounts` answers them: each with the collections whose id starts with its own.
fn pim_accounts() -> Vec<AccountInfo> {
    let collections = pim_collections();
    torro_pim::demo::sample_accounts()
        .into_iter()
        .map(|account| {
            let prefix = format!("{}/", account.id);
            AccountInfo {
                collections: collections.iter().filter(|c| c.id.starts_with(&prefix)).cloned().collect(),
                id: account.id,
                kind: account.kind,
                label: account.label,
                state: account.state,
                scopes: account.scopes,
                mail: None,
                ntfy: None,
                services: None,
            }
        })
        .collect()
}

/// Who reads aloud on the sample computer (issues #745, #762), for the demos of the settings and the
/// control centre: Pocket TTS, whose model is still downloading, and no OpenAI account; the core's
/// choice is Pocket TTS.
pub fn speech_status(current: Option<torro_core::settings::SpeechProvider>) -> torro_ipc::SpeechStatus {
    use torro_core::settings::{OPENAI_RECOMMENDED, OPENAI_VOICES, POCKET_RECOMMENDED, POCKET_VOICES, SpeechProvider};
    use torro_ipc::{SpeechMissing, SpeechOption, SpeechStatus, SpeechVoice};
    let voices = |ids: &[&str], recommended: &dyn Fn(&str) -> bool| {
        ids.iter().map(|id| SpeechVoice { id: (*id).to_string(), recommended: recommended(id) }).collect()
    };
    SpeechStatus {
        gpu: None,
        fast_enough: true,
        recommended: SpeechProvider::Pocket,
        current: current.unwrap_or(SpeechProvider::Pocket),
        providers: vec![
            SpeechOption {
                provider: SpeechProvider::Pocket,
                missing: Some(SpeechMissing::Model),
                voices: voices(&POCKET_VOICES, &|id| id == POCKET_RECOMMENDED),
                model: Some(torro_core::voice_models::POCKET_DE.into()),
                setup: None,
            },
            SpeechOption {
                provider: SpeechProvider::OpenAi,
                missing: Some(SpeechMissing::Account),
                voices: voices(&OPENAI_VOICES, &|id| OPENAI_RECOMMENDED.contains(&id)),
                model: Some("gpt-4o-mini-tts".into()),
                setup: None,
            },
        ],
    }
}

/// The voice models of the sample computer (issue #762), one in each state the design review looks
/// at: Whisper turbo downloaded, Parakeet failed without a network, Pocket TTS at 62 %.
pub fn voice_models() -> Vec<torro_ipc::VoiceModel> {
    use torro_ipc::{VoiceModel, VoiceModelState};
    torro_core::voice_models::MODELS
        .iter()
        .map(|model| {
            let (state, completed, error) = match model.id {
                torro_core::voice_models::WHISPER_TURBO => (VoiceModelState::Ready, model.bytes(), None),
                torro_core::voice_models::PARAKEET => (
                    VoiceModelState::Failed,
                    0,
                    Some(tr("No connection to the internet. Check the network and try again.").to_string()),
                ),
                _ => (VoiceModelState::Running, model.bytes() * 62 / 100, None),
            };
            VoiceModel {
                id: model.id.into(),
                name: model.name.into(),
                kind: model.kind,
                bytes: model.bytes(),
                recommended: model.recommended,
                state,
                completed,
                error,
            }
        })
        .collect()
}

/// What Download, Cancel and Remove do to the demo's `models`: the state changes, nothing loads.
pub fn demo_voice_models(models: &mut [torro_ipc::VoiceModel], request: &Request) {
    use torro_ipc::VoiceModelState;
    let (id, state) = match request {
        Request::DownloadVoiceModel { model } => (model, VoiceModelState::Running),
        Request::CancelVoiceDownload { model } => (model, VoiceModelState::Cancelled),
        Request::RemoveVoiceModel { model } => (model, VoiceModelState::Missing),
        _ => return,
    };
    for model in models.iter_mut().filter(|model| model.id == *id) {
        model.state = state;
        model.error = None;
        if state == VoiceModelState::Missing {
            model.completed = 0;
        }
    }
}

/// The conversation engines of the demo (issue #838): OpenAI Realtime and its mini, Grok Voice without a key, and
/// Gemini Live (issue #918).
fn live_engines() -> Vec<torro_ipc::LiveEngineOption> {
    use torro_core::ai::AiProvider;
    let engine = |account: &str, provider, model: &str, name: &str, missing| torro_ipc::LiveEngineOption {
        account: account.into(),
        account_name: provider_name(provider),
        provider,
        model: model.into(),
        name: name.into(),
        missing,
        assistant: model.starts_with("gpt-live"),
    };
    vec![
        engine("ai:openai@api.openai.com", AiProvider::OpenAi, "gpt-realtime-2.1", "OpenAI Realtime", None),
        engine("ai:openai@api.openai.com", AiProvider::OpenAi, "gpt-realtime-2.1-mini", "OpenAI Realtime mini", None),
        // In the order the core lists them: by account, then as `live_models` names them.
        engine("ai:openai@api.openai.com", AiProvider::OpenAi, "gpt-live-1.1", "GPT-Live", None),
        engine(
            "ai:xai@api.x.ai",
            AiProvider::Xai,
            "grok-voice-latest",
            "Grok Voice",
            Some(torro_ipc::LiveMissing::Key),
        ),
        engine(
            "ai:gemini@generativelanguage.googleapis.com",
            AiProvider::Gemini,
            "gemini-3.8-live",
            "Gemini Live",
            None,
        ),
    ]
}

/// The product's name of `provider`, as an account is named.
fn provider_name(provider: torro_core::ai::AiProvider) -> String {
    provider.name().to_string()
}

/// Twelve spoken rounds (issue #828), a little apart from each other, as the timings show them; every fourth
/// waited out a pause (issue #836) and ended after the short pause of a finished sentence otherwise.
fn voice_timings() -> torro_ipc::VoiceTimings {
    let start = Utc.with_ymd_and_hms(2026, 11, 15, 9, 0, 0).single().unwrap_or_default();
    let rounds = (0..12u32)
        .map(|n| torro_ipc::VoiceRound {
            at: start + Duration::minutes(i64::from(n)),
            pause_ms: if n % 4 == 3 { 2000 } else { 500 },
            recognize_ms: 760 + n * 10,
            first_word_ms: 1290 + n * 10,
            first_sound_ms: 610 + n * 5,
            held: n % 4 == 3,
            engine: None,
        })
        .collect();
    torro_ipc::VoiceTimings { rounds }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;

    /// Reading answers with the sample data, without any daemon.
    #[tokio::test]
    async fn settings_come_from_memory() {
        let demo = Demo::new();
        let answer = demo.call(Request::Settings).await.expect("the demo answers");
        assert_eq!(answer, Response::Settings { settings: demo.settings().clone() });
        assert!(demo.sent().is_empty(), "reading is not a change");
    }

    /// Task MA.10: the MCP servers come with a load that asks for them, so Access offers each a
    /// level; the assistant's client reads "Time", one of its tools switched off.
    #[tokio::test]
    async fn the_servers_reach_access() {
        let demo: Arc<dyn Backend> = Arc::new(Demo::new());
        let data = crate::load(demo, vec![Request::ListClients, Request::ListExtensions]).await;
        let known = crate::rights::Known::of(&data);
        let ids: Vec<&str> = known.extensions.iter().map(|server| server.id.as_str()).collect();
        assert_eq!(ids, ["time", "notes"]);
        assert!(known.extensions.iter().any(|server| !server.enabled), "one switched off, with its mark");
        let assistant = data.clients.iter().find(|client| client.kind == ASSISTANT_CLIENT).expect("the assistant");
        assert_eq!(assistant.rights.extension("time"), Level::Read);
        let listed = crate::rights::server_tools(&known.extensions[0], &assistant.rights);
        assert_eq!(listed.len(), 2, "both read tools");
        assert_eq!(crate::rights::server_off_count(&known.extensions[0], &assistant.rights), 1);
    }

    /// DS.1 (#314): the sample account's folders, months and originals add up to its numbers, and
    /// the folder sizes to the quota in use.
    #[test]
    fn the_sample_mail_numbers_add_up() {
        let stats = Demo::new().mail_stats().remove(0);
        let folders = &stats.folders;
        assert_eq!(folders.len(), 4);
        assert_eq!(folders.iter().map(|folder| u64::from(folder.folder.total)).sum::<u64>(), stats.messages);
        assert_eq!(folders.iter().map(|folder| u64::from(folder.folder.unread)).sum::<u64>(), stats.unread);
        assert_eq!(folders.iter().map(|folder| folder.cached_bodies).sum::<u64>(), stats.cached_bodies);
        assert_eq!(folders.iter().map(|folder| folder.indexed_full).sum::<u64>(), stats.indexed_full);
        assert_eq!(folders.iter().map(|folder| folder.awaiting_index).sum::<u64>(), stats.awaiting_index);
        assert_eq!(folders.iter().map(|folder| folder.originals).sum::<u64>(), stats.originals);
        assert_eq!(folders.iter().map(|folder| folder.original_bytes).sum::<u64>(), stats.original_bytes);
        let on_server: u64 = folders.iter().filter_map(|folder| folder.server_bytes).sum();
        assert_eq!(Some(on_server), stats.quota.map(|quota| quota.used_bytes));
        assert_eq!(stats.months.len(), 72, "six years");
        assert_eq!(stats.months.iter().map(|month| month.messages).sum::<u64>(), stats.messages);
        assert_eq!(stats.months.iter().map(|month| month.cached_bodies).sum::<u64>(), stats.cached_bodies);
        assert!(stats.months.iter().all(|month| month.cached_bodies <= month.messages && month.messages > 0));
    }

    /// Issue #544: the settings of the calendar and the tasks app show the accounts of their own
    /// sample, each list at its account; mail, ntfy and AI stay.
    #[test]
    fn the_pim_sample_brings_the_apps_own_accounts() {
        let demo = Demo::with_pim_sample();
        let accounts = demo.accounts();
        let pim: Vec<AccountInfo> =
            accounts.iter().filter(|a| matches!(a.kind.as_str(), "nextcloud" | "caldav" | "github")).cloned().collect();
        let sample = torro_pim::demo::sample_accounts();
        let ids = |list: &[AccountInfo]| list.iter().map(|a| a.id.clone()).collect::<Vec<_>>();
        assert_eq!(ids(&pim), sample.iter().map(|a| a.id.clone()).collect::<Vec<_>>());
        assert_eq!(ids(&accounts[..pim.len()]), ids(&pim), "the sample first");
        let listed: Vec<&Collection> = pim.iter().flat_map(|a| a.collections.iter()).collect();
        let expected = pim_collections();
        assert_eq!(listed.len(), expected.len(), "every calendar and list of the sample");
        for account in &pim {
            assert!(
                account.collections.iter().all(|c| c.id.starts_with(&format!("{}/", account.id))),
                "{}",
                account.id
            );
        }
        let github = pim.iter().find(|a| a.kind == "github").expect("the GitHub account");
        assert!(github.collections.is_empty(), "filter lists are made in the app, not fetched");
        assert!(accounts.iter().any(|a| a.kind == "mail") && accounts.iter().any(|a| a.kind == "ntfy"));
        assert!(demo.settings().hidden_collections.is_empty());
        let work = pim_id("Work").expect("Work");
        assert_eq!(demo.settings().reminders.calendars.get(&work), Some(&CalendarReminders::FullScreen));
        // The plain demo keeps the control centre's sample accounts.
        assert!(Demo::new().accounts().iter().any(|a| a.id == "nextcloud:anna@cloud.example.org"));
    }

    /// A change is answered as done and remembered, but nothing is kept.
    #[tokio::test]
    async fn a_change_is_remembered_but_not_kept() {
        let demo = Arc::new(Demo::new());
        let request = Request::SetSetting { key: torro_ipc::SettingKey::Appearance, value: serde_json::json!("light") };
        assert_eq!(demo.call(request.clone()).await, Ok(Response::Ok));
        assert_eq!(demo.sent(), vec![request]);
        assert_eq!(demo.settings().appearance, Appearance::Dark, "the demo stores nothing");
    }
}
