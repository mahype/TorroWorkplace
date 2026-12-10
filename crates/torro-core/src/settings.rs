//! Suite-wide settings, set in the control centre (`torroworkplace ui`) and read by every
//! part of the suite: `settings.json` in the core's config directory.
//!
//! Task S.1 in `docs/tasks/steuerzentrale.md` fills in [`load`] and [`save`]. The type is the
//! contract: add fields with `#[serde(default)]` so older files keep loading.

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::AppId;
use crate::paths::AppPaths;
use crate::theme::Appearance;

/// The language the suite speaks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    /// Follow the system (`LANG` and friends).
    #[default]
    System,
    English,
    German,
}

/// All suite-wide settings.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    /// Language of the suite: `system` follows the desktop, `english` and `german` fix it.
    /// Applies to processes started afterwards.
    #[serde(default)]
    pub language: Language,
    /// Light or dark colours for every app; `System` follows the desktop.
    #[serde(default)]
    pub appearance: Appearance,
    /// Start `torroworkplace daemon` when the user logs in.
    #[serde(default)]
    pub start_at_login: bool,
    /// Collections (calendar and task list ids) the apps do not show.
    #[serde(default)]
    pub hidden_collections: Vec<String>,
    /// How large every window of the suite draws, like the zoom of a browser (task Z.1). One
    /// value for all apps, so tiled windows stay alike; stored as the factor (`1.1`).
    #[serde(default)]
    pub zoom: Zoom,
    /// When the night is (task K.27): the calendar's timeline folds it, the radar shades it, and
    /// neither counts it as free time. Stored as `{"from": "22:00", "to": "06:00"}`.
    #[serde(default)]
    pub night: Night,
    /// When the working day is (task K.33): the calendar draws it as a thin, muted line in day,
    /// week, timeline and radar. The same every day, never over midnight. Stored as
    /// `{"from": "08:00", "to": "17:00"}`.
    #[serde(default)]
    pub working_hours: WorkingHours,
    /// How each task list is ordered, by list id (`<account-id>/<list URL>`, task P.3a). A list
    /// that is not named here is grouped by due date ([`ListOrder::DueDate`]), so only lists in
    /// [`ListOrder::Manual`] are stored.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub list_orders: BTreeMap<String, ListOrder>,
    /// How many open tasks may ask for focus today (issue #596): 1 to 5, 3 unless changed. A value
    /// out of range in the file reads as the default.
    #[serde(default, skip_serializing_if = "FocusSlots::is_default", deserialize_with = "lenient")]
    pub focus_slots: FocusSlots,
    /// Count postponed tasks (issue #623, `docs/aufschieben.md`): while on, the service notes on this
    /// computer every move of an open task to a later due day it writes. Off unless turned on.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub postpone_stats: bool,
    /// How many days the history of postponed tasks is kept (issue #623): 30 to 1095, 365 unless changed.
    #[serde(default, skip_serializing_if = "PostponeRetention::is_default", deserialize_with = "lenient")]
    pub postpone_retention: PostponeRetention,
    /// "Quiet during busy events" (task E3.4): while a busy event of a shown calendar runs (not
    /// all-day, not marked free), only urgent inbox entries pop up; the rest is told in one
    /// message when it ends. On unless turned off.
    #[serde(default = "on")]
    pub quiet_when_busy: bool,
    /// Show the hidden address books in the contacts app (`docs/kontakte.md`): Nextcloud's system
    /// address book and "Recently contacted". Only what the app shows; what a client may reach
    /// stays with its rights. Off unless turned on.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub contacts_show_hidden_books: bool,
    /// "Show others when I am online" (`docs/chat.md`, decision 10): while on, the service tells
    /// every Nextcloud account's server every five minutes that the person is at the computer.
    /// Off unless a person turns it on: "I am online" tells something about them.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub presence_heartbeat: bool,
    /// "Ring for incoming calls" (`docs/chat.md`, decision 9 and stage 6): while on, the service asks every
    /// Nextcloud account with Talk every 10 seconds whether someone calls, and opens the chat's ringing
    /// window when someone does. On unless turned off; off, nothing is asked and nothing rings.
    #[serde(default = "on")]
    pub chat_ring: bool,
    /// The spacing level every window draws with (issue #484, `docs/design-pakete.md`): `"torro"`
    /// ([`crate::design::STANDARD_ID`], the standard), `"comfort"` or `"dense"`. It sets only spacing;
    /// the font, the colour scheme and the mail view are settings of their own.
    ///
    /// Read through [`crate::design::known_id`]: a stored `"compact"` or `"console"` (issue #291)
    /// becomes `"dense"`, any other id – a design of the old designs folder – the standard. The same
    /// holds for `settings.update_settings`.
    #[serde(default = "standard_design", deserialize_with = "known_design")]
    pub design: String,
    /// The font every window draws with (task L.22, `docs/design-pakete.md` "Wählen"): its id, the folder
    /// name under `<data>/fonts/`, or `"torro"` ([`crate::design::STANDARD_ID`]) for the standard. Kept as
    /// written even when the font is gone or broken; choosing a design never changes it.
    ///
    /// A settings file without it reads as the standard. Left out of `settings.update_settings` (or sent
    /// as `""`), the stored one stays.
    // Read from JSON without it, it is empty until `Settings::fill_unnamed_parts` fills it in: `load`
    // with the standard, the core with the stored one.
    #[serde(default)]
    pub font: String,
    /// The colour scheme every window draws with (task L.22): its id, the folder name under
    /// `<data>/color-schemes/`, or `"torro"` for the standard. Kept as written; choosing a design never
    /// changes it. A settings file without it reads as the standard. Left out of
    /// `settings.update_settings` (or sent as `""`), the stored one stays.
    // Empty until filled in, like `font`.
    #[serde(default)]
    pub color_scheme: String,
    /// How long the assistant keeps a conversation after its last entry (task C.1, decision 8 in
    /// `docs/assistent.md`): 30 days unless changed, or forever. Pinned conversations stay anyway.
    #[serde(default)]
    pub assistant_retention: Retention,
    /// Talking to the assistant by voice (task C.9, `docs/assistent.md`, "Sprache"): off unless a
    /// person switches it on in the control centre ([`Voice`]).
    #[serde(default)]
    pub voice: Voice,
    /// The model of each slot (issue #325, `docs/tasks/ki-modellwahl.md`): `chat` is what a new chat
    /// of the assistant starts with (issue #131, `None`: the engine and model used last), `decide`
    /// what sorts mail unless `inbox.categorize` has an assignment of its own. Read leniently: a slot
    /// that does not read is empty, never a settings file that fails.
    #[serde(default, skip_serializing_if = "crate::ai::AiSlots::is_empty", deserialize_with = "lenient")]
    pub ai_slots: crate::ai::AiSlots,
    /// What a new chat started with before the slots (issue #131, `assistantDefault`): only read from
    /// a file of an older version, never written, and taken over into [`Settings::ai_slots`] when the
    /// file is loaded ([`Settings::take_over_old_ai`]). Named so that no reader of the old field is
    /// left over.
    #[serde(default, rename = "assistantDefault", skip_serializing, deserialize_with = "crate::ai::lenient_slot")]
    #[schemars(skip)]
    pub legacy_assistant_default: Option<AssistantDefault>,
    /// Where the first-run setup stands (task W.1, `docs/einrichtung.md`): not finished yet,
    /// put off or done, and the version of the setup last finished or put off. Read leniently: a
    /// value that does not read is the default, never a settings file that fails.
    #[serde(default, deserialize_with = "lenient")]
    pub setup: Setup,
    /// The components a person turned off (task W.1); every other one is on. Only the ones turned
    /// off are stored, so a component added later starts on, and so do installations from before.
    /// A name this version does not know is dropped when the file is read.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty", deserialize_with = "known_names")]
    pub components_off: BTreeSet<Component>,
    /// How a mail that has HTML first shows in the reader (task M9.5, decision 9 in
    /// `docs/mail.md`): formatted ([`MailFormat::Html`], the default) or as plain text. The reader
    /// can switch a mail it shows; this is where it starts. Read leniently: a value that does not
    /// read is the default.
    #[serde(default, deserialize_with = "lenient")]
    pub mail_view: MailFormat,
    /// The colours of a mail's content in the reader (task M9.5): like the suite
    /// ([`MailAppearance::App`], the default), or always light or dark. Only the mail itself, never
    /// the rest of the window. Read leniently, like [`Settings::mail_view`].
    #[serde(default, deserialize_with = "lenient")]
    pub mail_appearance: MailAppearance,
    /// The paper of the compose window (issue #460): light (the default) or dark, only the background
    /// of the text, whatever the window's appearance and the reader's `mail_appearance`. The mail sent
    /// stays the same. Read leniently, like [`Settings::mail_view`].
    #[serde(default, deserialize_with = "lenient")]
    pub compose_paper: ComposePaper,
    /// Account id used for a newly composed mail when no account was requested explicitly.
    /// Replies keep the account of the message. A removed account is ignored by the composer.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mail_sender: Option<String>,
    /// What a click on an attachment's name does and where "Save to Downloads" puts files (issue
    /// #290, [`MailAttachments`]). The save targets themselves are not here but in their own file
    /// (`mail.list_save_targets`), so `settings.update_settings` never writes them. Read leniently:
    /// a value that does not read gives the defaults (open, the system's Downloads folder).
    #[serde(default, deserialize_with = "lenient")]
    pub mail_attachments: MailAttachments,
    /// Which AI account and model each function of the suite uses (task E12.5, `docs/ki.md`
    /// "Zuordnung je Funktion"), by the function. Only functions a person set up are stored, so a
    /// new one starts unassigned. Read leniently ([`known_assignments`]): an entry that does not
    /// fit, or names a function this version does not know, is dropped and never makes the file
    /// fail.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty", deserialize_with = "known_assignments")]
    pub ai_assignments: BTreeMap<crate::ai::AiFunction, crate::ai::AiAssignment>,
    /// The mail categories the sidebar leaves out (task E12.10, `docs/kategorien.md`). Only the
    /// ones hidden are stored, so a category added later starts shown. A key this version does
    /// not know is dropped when the file is read.
    #[serde(default, skip_serializing_if = "Vec::is_empty", deserialize_with = "known_categories")]
    pub hidden_categories: Vec<torro_mail::Category>,
    /// The kinds of action Torro no longer looks for in new mail (issue #603, `docs/vorschlaege.md`,
    /// `mail.set_action_kind`), by their id (`event`, `task`). Only those switched off are stored, so
    /// a kind added later starts on. An id no kind has any more is kept and ignored.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub mail_actions_off: BTreeSet<String>,
    /// The data rule of the slot Sorting from before issue #664 (`decideMailToCloud`): only read from
    /// a file of an older version, never written. A file that has it was written by a version with the
    /// slots, so [`Settings::take_over_old_ai`] takes nothing over from it. The rule itself is gone:
    /// what a model reads follows from the rights and the model chosen (issue #663).
    #[serde(default, rename = "decideMailToCloud", skip_serializing)]
    #[schemars(skip)]
    pub legacy_decide_mail_to_cloud: Option<bool>,
    /// Whether the AI choices of a file from before the slots were taken over (issue #664,
    /// [`Settings::take_over_old_ai`]): `false` only in a file of a version before this field, so
    /// loading takes the old choices over once and sets it; every write of this version stores `true`.
    #[serde(default)]
    pub ai_slots_taken: bool,
    /// "Mail from contacts is personal" (issue #390, `docs/kategorien.md` "Vorrang"): while on,
    /// new mail from an address in the person's address books goes to the group Personal ("From
    /// people") before any model, which may then only choose within that group. Mail filters,
    /// sorting rules, newsletters, invitations and automatic replies still come first. On unless a
    /// person turned it off.
    #[serde(default = "on")]
    pub mail_contacts_personal: bool,
    /// "Logos of known senders" (issue #453): while on, the core checks the DKIM signature of new
    /// mail itself and shows, in the mail list and the mail's head, the logo of a sender whose mail
    /// passed, fetched once per domain from the domain's BIMI record or website. Off, nothing is
    /// checked or fetched and no mail shows a logo. On unless a person turned it off.
    #[serde(default = "on")]
    pub mail_sender_logos: bool,
    /// How long the hint after a change of mail offers "Undo" (issue #992, setting
    /// `mail_undo_seconds`): 5 to 30 seconds, 10 unless changed. Ctrl + Z takes changes back after it
    /// as well. A value out of range in the file reads as the default.
    #[serde(default, skip_serializing_if = "UndoSeconds::is_default", deserialize_with = "lenient")]
    pub mail_undo_seconds: UndoSeconds,
    /// Reminders of events (task ER1.2, `docs/erinnerungen.md`): whether they come, which events,
    /// and per calendar as a notification or over the whole screen. Read leniently: a value that
    /// does not read gives the defaults, never a settings file that fails.
    #[serde(default, deserialize_with = "lenient_reminders")]
    pub reminders: Reminders,
    /// The small map and the place search of the event editor (task TE.1, [`Maps`]): off until a
    /// person turns them on. Read leniently: a value that does not read gives the defaults (off).
    /// Left out of `settings.update_settings`, the stored ones stay.
    // Read from JSON without it, its addresses are empty until `Settings::fill_unnamed_parts` fills
    // them in, like `font`.
    #[serde(default = "Maps::unnamed", deserialize_with = "lenient_maps")]
    #[schemars(transform = without_default)]
    pub maps: Maps,
    /// The suite's built-in tools (issue #225, `docs/assistent.md` "Eigene Werkzeuge"): how the PDF
    /// tool sets its pages and the folders the file tools may reach ([`Tools`]). The tools are always
    /// there (issue #666); who may use them is a matter of rights. Read leniently: a value that does
    /// not read gives the defaults, never a settings file that fails.
    #[serde(default, deserialize_with = "lenient")]
    pub tools: Tools,
    /// The web search of the tool `web` (issue #305, `docs/assistent.md` "Werkzeug Web"): which search
    /// providers a person switched on and the address of their own SearXNG ([`WebSearch`]). Read
    /// leniently: a provider this version does not know and an address that does not fit are dropped,
    /// a value that does not read gives the defaults (none on), never a settings file that fails.
    #[serde(default, deserialize_with = "lenient_web_search")]
    pub web_search: WebSearch,
    /// Workspace templates (issue #243): the modifiers held with the digit keys that load them
    /// ([`WorkspaceSettings`]). Read leniently: a value that does not read gives the defaults of
    /// this system (Linux super_alt, macOS ctrl_alt, Windows ctrl_shift).
    #[serde(default, deserialize_with = "lenient")]
    #[schemars(transform = without_default)]
    pub workspaces: WorkspaceSettings,
    /// Content from other providers (issue #672, Settings › Privacy): whether pictures of a mail, link
    /// previews and embedded videos in the chat load always, after asking (the default) or never, and the
    /// providers a person allowed or blocked (`torro_core::privacy::Privacy`). Only a person changes it
    /// (`settings.set_setting privacy_content` and `privacy_provider`, app key only). Read leniently: an
    /// entry that does not fit is dropped, a value that does not read gives the defaults.
    #[serde(
        default,
        skip_serializing_if = "crate::privacy::Privacy::is_default",
        deserialize_with = "crate::privacy::lenient"
    )]
    pub privacy: crate::privacy::Privacy,
    /// Preview providers per kind of file (issue #791, `torro_core::previews`): which provider gives the picture
    /// of a file card, in order. `None` (left out): the defaults ([`crate::previews::defaults`]). Only a person
    /// changes it (`extensions.set_preview_provider`, app key only); `settings.update_settings` keeps it as
    /// stored. Read leniently ([`crate::previews::lenient`]).
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "crate::previews::lenient")]
    pub preview_providers: Option<Vec<crate::previews::KindProviders>>,
}

/// What the suite does with workspace templates (issue #243, `settings.set_setting
/// workspace_shortcuts`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceSettings {
    /// The modifiers held with a digit key `1` … `0` to load the template that has the key, one
    /// choice for all templates; default per system: Linux super_alt, macOS ctrl_alt, Windows ctrl_shift.
    #[serde(default)]
    #[schemars(transform = without_default)]
    pub modifiers: ShortcutModifiers,
}

/// Drops the `default` schemars takes from `#[serde(default)]`: the default of the template keys
/// depends on the system the core runs on, and a schema built on one system would state it for
/// all (the API reference, built on macOS, would differ from one built on Linux). The description
/// names the default of each system instead.
fn without_default(schema: &mut Schema) {
    schema.remove("default");
}

/// The modifiers of the template keys (issue #243): pressed with a digit, they load the template
/// with that key. Names as on Linux; on macOS Super is Command and Alt is Option, on Windows Super
/// is the Windows key. The default is per system ([`ShortcutModifiers::default`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ShortcutModifiers {
    /// `"super_alt"`: Super + Alt, the default on Linux.
    SuperAlt,
    /// `"super_ctrl"`: Super + Ctrl.
    SuperCtrl,
    /// `"ctrl_alt"`: Ctrl + Alt (Control + Option on macOS), the default on macOS.
    CtrlAlt,
    /// `"ctrl_shift"`: Ctrl + Shift, the default on Windows.
    CtrlShift,
}

impl ShortcutModifiers {
    /// Every choice, in the order the control centre offers them.
    pub const ALL: [ShortcutModifiers; 4] = [
        ShortcutModifiers::SuperAlt,
        ShortcutModifiers::SuperCtrl,
        ShortcutModifiers::CtrlAlt,
        ShortcutModifiers::CtrlShift,
    ];
}

impl Default for ShortcutModifiers {
    /// The default of the system this runs on ([`default_modifiers_on`]).
    fn default() -> ShortcutModifiers {
        default_modifiers_on(std::env::consts::OS)
    }
}

/// The default modifiers of the template keys on the system `os` names (as `std::env::consts::OS`):
/// Super + Alt on Linux and every other system (Hyprland binds Super + digit itself), Ctrl + Option on
/// `"macos"` (Command + Option + digit is taken by many apps), Ctrl + Shift on `"windows"`: Windows
/// reports AltGr as Ctrl + Alt, so Ctrl + Alt + digit would take the keys that type `{ [ ] } ² ³` on
/// a German keyboard, and the Windows key with a digit belongs to the taskbar.
fn default_modifiers_on(os: &str) -> ShortcutModifiers {
    match os {
        "macos" => ShortcutModifiers::CtrlAlt,
        "windows" => ShortcutModifiers::CtrlShift,
        _ => ShortcutModifiers::SuperAlt,
    }
}

/// How a mail that has HTML first shows in the reader (`settings.set_setting mail_view`, task
/// M9.5). A mail without HTML always shows its text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum MailFormat {
    /// `"html"`: formatted, as the sender wrote it (the cleaned HTML part).
    #[default]
    Html,
    /// `"text"`: the plain text of the mail.
    Text,
}

/// The colours of a mail's content in the reader (`settings.set_setting mail_appearance`, task
/// M9.5). Dark recolours the mail's HTML for a dark background; pictures stay as they are. It
/// can be switched off because recoloured newsletters often look worse.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum MailAppearance {
    /// `"app"`: light or dark as the suite draws now ([`Settings::appearance`], so `System`
    /// follows the desktop).
    #[default]
    App,
    /// `"light"`: always the mail's own colours.
    Light,
    /// `"dark"`: always recoloured for a dark background.
    Dark,
}

/// The paper the compose window writes on (`settings.set_setting compose_paper`, issue #460): light or
/// dark behind the text, independent of the window (as in Outlook). Only how it is drawn there; the
/// mail sent is the same either way.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum ComposePaper {
    /// `"light"`: dark text on a light page, the default.
    #[default]
    Light,
    /// `"dark"`: light text on a dark page.
    Dark,
}

/// How reminders of events come (task ER1.2, `settings.set_setting reminders`), as one object:
/// `{"enabled": true, "defaultLead": 1, "calendars": {"<calendar id>": "full_screen"}, …}`. Read
/// from a file, fields left out have their defaults; a change ([`Reminders::merged`]) touches only
/// the fields it names.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", default)]
pub struct Reminders {
    /// Reminders come at all. On unless switched off.
    pub enabled: bool,
    /// Minutes before the start for events without a reminder of their own (0 to
    /// [`Reminders::MAX_LEAD`]); `null` for none. One minute unless changed.
    pub default_lead: Option<u32>,
    /// How each calendar shows its reminders, by calendar id from `calendar.list_calendars`. A
    /// calendar that is not named here shows them as a notification.
    pub calendars: BTreeMap<String, CalendarReminders>,
    /// Only events the person accepted (or organises); declined ones never remind. On.
    pub only_accepted: bool,
    /// All-day events remind too. Off.
    pub all_day: bool,
    /// Events marked free (`TRANSP:TRANSPARENT`) remind too. Off.
    pub free_events: bool,
    /// Events outside the work hours remind too. On; it only matters once work hours exist (K.33).
    pub outside_work_hours: bool,
    /// A full-screen reminder covers every display, not only the main one. On.
    pub all_displays: bool,
    /// While an event with a call link runs, a full-screen reminder comes as a notification. On.
    pub never_during_call: bool,
    /// The sound of a reminder. The system's unless changed.
    pub sound: ReminderSound,
}

/// How a calendar shows its reminders.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum CalendarReminders {
    /// No reminders from this calendar.
    Off,
    /// A desktop notification and an inbox entry, the default.
    #[default]
    Notification,
    /// Over the whole screen until the person reacts.
    FullScreen,
}

/// The sound of a reminder.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ReminderSound {
    /// The system's notification sound.
    #[default]
    System,
    /// Silent.
    None,
}

impl Default for Reminders {
    fn default() -> Reminders {
        Reminders {
            enabled: true,
            default_lead: Some(1),
            calendars: BTreeMap::new(),
            only_accepted: true,
            all_day: false,
            free_events: false,
            outside_work_hours: true,
            all_displays: true,
            never_during_call: true,
            sound: ReminderSound::System,
        }
    }
}

impl Reminders {
    /// The longest default lead: one week, in minutes.
    pub const MAX_LEAD: u32 = 7 * 24 * 60;

    /// How the calendar `id` shows its reminders.
    pub fn calendar(&self, id: &str) -> CalendarReminders {
        self.calendars.get(id).copied().unwrap_or_default()
    }

    /// The reminders in `value`, or why they do not fit: an object of the fields above (left-out
    /// ones keep their defaults), a lead of at most [`Reminders::MAX_LEAD`] minutes. Calendars
    /// that show notifications, the default, are not stored. For `settings.set_setting`.
    pub fn from_value(value: &serde_json::Value) -> Result<Reminders, String> {
        let mut reminders: Reminders = serde_json::from_value(value.clone())
            .map_err(|err| format!("{value} is not a setting for reminders ({err})"))?;
        if reminders.default_lead.is_some_and(|lead| lead > Self::MAX_LEAD) {
            return Err(format!("the default reminder is at most {} minutes before", Self::MAX_LEAD));
        }
        reminders.calendars.retain(|_, shown| *shown != CalendarReminders::Notification);
        Ok(reminders)
    }

    /// The reminders as `settings.set_setting` takes them.
    pub fn to_value(&self) -> serde_json::Value {
        serde_json::to_value(self).unwrap_or(serde_json::Value::Null)
    }

    /// These reminders with the fields `change` names, or why it does not fit: an object whose
    /// fields replace the ones here (left-out fields stay as they are), and whose `calendars` change
    /// only the calendars it names (`"notification"` sets one back to the default). Checked like
    /// [`Reminders::from_value`]. Two clients changing different fields so never undo each other.
    pub fn merged(&self, change: &serde_json::Value) -> Result<Reminders, String> {
        let serde_json::Value::Object(change) = change else {
            return Err(format!("{change} is not a setting for reminders: send an object"));
        };
        let mut merged = match self.to_value() {
            serde_json::Value::Object(current) => current,
            _ => serde_json::Map::new(),
        };
        for (field, value) in change {
            match (field.as_str(), merged.get_mut(field), value) {
                ("calendars", Some(serde_json::Value::Object(calendars)), serde_json::Value::Object(named)) => {
                    calendars.extend(named.iter().map(|(id, shown)| (id.clone(), shown.clone())));
                }
                _ => {
                    merged.insert(field.clone(), value.clone());
                }
            }
        }
        Reminders::from_value(&serde_json::Value::Object(merged))
    }
}

/// `reminders` as written, or the defaults when it does not read.
fn lenient_reminders<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Reminders, D::Error> {
    let value = serde_json::Value::deserialize(deserializer)?;
    Ok(Reminders::from_value(&value).unwrap_or_default())
}

/// The map and the place search of the event editor (task TE.1, `docs/termin-editor.md` "Ort und
/// Karte", `settings.set_setting maps`), as one object: `{"enabled": false, "geocoder":
/// "https://photon.komoot.io", "geocoderKind": "photon", "tiles":
/// "https://tile.openstreetmap.org/{z}/{x}/{y}.png", "openWith": "osm", "contactLookup": false}`.
///
/// Off until a person turns it on: the search sends what was typed, and the map the coordinates,
/// with the computer's IP address to services of others. Turning it on, turning on the lookup of
/// contact addresses (issue #355) and changing either address is the person's alone (point 6 of
/// "Was nie nach außen geht", `docs/api.md`). Addresses with a
/// query (`?key=…`) or a sign-in (`user:pass@`) are refused ([`Maps::check_changes`]): services
/// that need a key of their own come later, with the key in the keyring, never in the settings.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", default)]
pub struct Maps {
    /// The small map and the place search are on. Off unless a person turned them on.
    pub enabled: bool,
    /// The base address of the place search service (`https://photon.komoot.io` unless changed):
    /// `http` or `https`, without query and without sign-in.
    pub geocoder: String,
    /// Which protocol the place search service speaks: `photon` (the default) or `nominatim`.
    pub geocoder_kind: GeocoderKind,
    /// The address of the map tiles, with `{z}`, `{x}` and `{y}` for zoom and tile
    /// (`https://tile.openstreetmap.org/{z}/{x}/{y}.png` unless changed): `http` or `https`, without
    /// query and without sign-in.
    pub tiles: String,
    /// What "Open in Maps" opens: `osm` (openstreetmap.org, the default), `google`, `apple` (macOS
    /// only) or `geo` (the `geo:` link, for the program the system has for it).
    pub open_with: MapsApp,
    /// The addresses of contacts are looked up on the place search service to show them on a map
    /// (issue #355, `contacts.locate_contact`): the address of a contact the person opens goes to
    /// that service. Off unless a person turned it on; it counts only while maps are on.
    pub contact_lookup: bool,
}

/// The protocol of a place search service ([`Maps::geocoder_kind`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum GeocoderKind {
    /// Photon (`/api?q=…`), the default.
    #[default]
    Photon,
    /// Nominatim (`/search?format=jsonv2`); the OpenStreetMap Foundation's own server only as a
    /// deliberate choice, its rules allow one search a second for the whole suite.
    Nominatim,
}

/// What "Open in Maps" opens ([`Maps::open_with`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum MapsApp {
    /// openstreetmap.org in the browser, the default.
    #[default]
    Osm,
    /// Google Maps in the browser.
    Google,
    /// Apple Maps (macOS only; elsewhere openstreetmap.org).
    Apple,
    /// A `geo:` link, for the program the system has for it.
    Geo,
}

impl Default for Maps {
    fn default() -> Maps {
        Maps {
            enabled: false,
            geocoder: Maps::PHOTON.into(),
            geocoder_kind: GeocoderKind::Photon,
            tiles: Maps::OSM_TILES.into(),
            open_with: MapsApp::Osm,
            contact_lookup: false,
        }
    }
}

impl Maps {
    /// The public Photon server of komoot, the standard place search.
    pub const PHOTON: &str = "https://photon.komoot.io";
    /// The OpenStreetMap Foundation's tiles, the standard map.
    pub const OSM_TILES: &str = "https://tile.openstreetmap.org/{z}/{x}/{y}.png";

    /// What [`Settings::maps`] reads as when the JSON leaves it out: both addresses empty, so
    /// [`Settings::fill_unnamed_parts`] can tell "left out" (keep the stored ones) from anything a
    /// client sent. Never stored: filled in on every way in.
    fn unnamed() -> Maps {
        Maps { geocoder: String::new(), tiles: String::new(), ..Maps::default() }
    }

    /// Whether these are [`Maps::unnamed`]: the field was left out.
    fn is_unnamed(&self) -> bool {
        self.geocoder.is_empty() && self.tiles.is_empty()
    }

    /// The settings as `settings.set_setting maps` takes them.
    pub fn to_value(&self) -> serde_json::Value {
        serde_json::to_value(self).unwrap_or(serde_json::Value::Null)
    }

    /// These settings with the fields `change` names (left-out fields stay as they are), or why it
    /// does not fit: not an object, a field of the wrong kind, or an address that changes and is
    /// refused by [`Maps::check_changes`]. For `settings.set_setting maps`.
    pub fn merged(&self, change: &serde_json::Value) -> Result<Maps, String> {
        // The messages name fields, never values: an address may carry a key someone pasted.
        let serde_json::Value::Object(change) = change else {
            return Err("that is not a setting for maps: send an object".into());
        };
        let mut merged = match self.to_value() {
            serde_json::Value::Object(current) => current,
            _ => serde_json::Map::new(),
        };
        merged.extend(change.iter().map(|(field, value)| (field.clone(), value.clone())));
        let fields: Vec<&str> = change.keys().map(String::as_str).collect();
        let maps: Maps = serde_json::from_value(serde_json::Value::Object(merged)).map_err(|_| {
            format!("a field of {} is not a setting for maps: see settings.set_setting maps", fields.join(", "))
        })?;
        maps.check_changes(self)?;
        Ok(maps)
    }

    /// Whether the addresses that differ from `stored` may be used: `http` or `https` with a host,
    /// no query (`?`), no fragment (`#`), no sign-in (`user@`) and no spaces; the tile address
    /// also names `{z}`, `{x}` and `{y}`. An address equal to `stored` is not checked again: a file
    /// edited by hand must not block switching maps off.
    pub fn check_changes(&self, stored: &Maps) -> Result<(), String> {
        if self.geocoder != stored.geocoder
            && let Some(why) = address_problem(&self.geocoder, false)
        {
            return Err(format!("the place search address is refused: {why}"));
        }
        if self.tiles != stored.tiles
            && let Some(why) = address_problem(&self.tiles, true)
        {
            return Err(format!("the map tile address is refused: {why}"));
        }
        Ok(())
    }

    /// The settings a client may write when it sends `sent` whole (`settings.update_settings`), these
    /// being the stored ones: on only when on now and in `sent` (maps and the lookup of contact
    /// addresses alike), both addresses as stored, the rest as sent. Left out (`sent` unnamed),
    /// everything stays as stored.
    pub fn from_client(&self, sent: &Maps) -> Maps {
        if sent.is_unnamed() {
            return self.clone();
        }
        Maps {
            enabled: self.enabled && sent.enabled,
            geocoder: self.geocoder.clone(),
            tiles: self.tiles.clone(),
            geocoder_kind: sent.geocoder_kind,
            open_with: sent.open_with,
            contact_lookup: self.contact_lookup && sent.contact_lookup,
        }
    }

    /// Whether writing `sent` whole over these stored settings is a person's alone: it turns maps
    /// or the lookup of contact addresses on, or changes an address. Left out (`sent` unnamed), it
    /// changes nothing.
    pub fn needs_a_person(&self, sent: &Maps) -> bool {
        !sent.is_unnamed()
            && ((sent.enabled && !self.enabled)
                || (sent.contact_lookup && !self.contact_lookup)
                || sent.geocoder != self.geocoder
                || sent.tiles != self.tiles)
    }
}

/// Why `address` may not be used for maps (`tiles`: as the map tile address), as a sentence for
/// people that [`crate::i18n::tr`] translates; `None` when it may. `http` or `https` with a host, no
/// query (`?`), no fragment (`#`), no sign-in (`user@`) and no spaces; the tile address also names
/// `{z}`, `{x}` and `{y}`. The settings page shows it in the language of the suite, the API in
/// English (the review of PR #294).
pub fn address_problem(address: &str, tiles: bool) -> Option<&'static str> {
    let rest = address.strip_prefix("https://").or_else(|| address.strip_prefix("http://"));
    let Some(rest) = rest else { return Some("The address must start with https:// or http://.") };
    let host = rest.split('/').next().unwrap_or_default();
    if host.is_empty() {
        return Some("The address names no server.");
    }
    if host.contains('@') {
        return Some("The address may not carry a sign-in (user@). Services with a key of their own come later.");
    }
    if address.contains(['?', '#']) {
        return Some(
            "The address may not carry a query (?…) or a fragment (#…). Services with a key of their own come later.",
        );
    }
    if address.chars().any(char::is_whitespace) {
        return Some("The address may not contain spaces.");
    }
    if tiles && !["{z}", "{x}", "{y}"].iter().all(|part| address.contains(part)) {
        return Some("The map tile address must name {z}, {x} and {y}.");
    }
    None
}

/// `maps` as written, or the defaults (off) when it does not read; a file edited by hand keeps its
/// addresses, which are checked only when they change.
fn lenient_maps<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Maps, D::Error> {
    let value = serde_json::Value::deserialize(deserializer)?;
    Ok(serde_json::from_value(value).unwrap_or_default())
}

/// What a new chat of the assistant starts with (issue #131): the model of the slot Chat
/// ([`crate::ai::SlotModel`]), under its old name for the readers from before the slots.
pub type AssistantDefault = crate::ai::SlotModel;

/// The value as written, or the default when it does not read: one damaged setting must not cost
/// the others.
fn lenient<'de, D: Deserializer<'de>, T: serde::de::DeserializeOwned + Default>(
    deserializer: D,
) -> Result<T, D::Error> {
    let value = serde_json::Value::deserialize(deserializer)?;
    Ok(serde_json::from_value(value).unwrap_or_default())
}

/// The assignments as written (task E12.5), without the functions this version does not know (a
/// file from a newer one) and without an entry whose value does not fit: one damaged assignment
/// must not stop the suite from starting.
fn known_assignments<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<BTreeMap<crate::ai::AiFunction, crate::ai::AiAssignment>, D::Error> {
    let value = serde_json::Value::deserialize(deserializer)?;
    let entries = value.as_object().cloned().unwrap_or_default();
    Ok(entries
        .into_iter()
        .filter_map(|(key, value)| {
            let function = crate::ai::AiFunction::from_key(&key)?;
            let assignment: crate::ai::AiAssignment = serde_json::from_value(value).ok()?;
            Some((function, assignment))
        })
        .collect())
}

/// The categories in a list as written (task E12.10), without the keys this version does not
/// know and without anything that is not a key.
fn known_categories<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Vec<torro_mail::Category>, D::Error> {
    let value = serde_json::Value::deserialize(deserializer)?;
    let keys = value.as_array().map(Vec::as_slice).unwrap_or_default();
    Ok(keys.iter().filter_map(|key| serde_json::from_value(key.clone()).ok()).collect())
}

/// The components or tools in a list as written, without the names this version does not know (a
/// file written by a newer one) and without anything that is not a name.
fn known_names<'de, D: Deserializer<'de>, T: serde::de::DeserializeOwned + Ord>(
    deserializer: D,
) -> Result<BTreeSet<T>, D::Error> {
    let value = serde_json::Value::deserialize(deserializer)?;
    let names = value.as_array().map(Vec::as_slice).unwrap_or_default();
    Ok(names.iter().filter_map(|name| serde_json::from_value(name.clone()).ok()).collect())
}

/// The id of the standard design, font and colour scheme, for settings from before design packs.
fn standard_design() -> String {
    crate::design::STANDARD_ID.to_string()
}

/// [`Settings::design`] as one of the built-in levels (issue #484): [`crate::design::known_id`], else
/// the standard. Anything but a string reads as the standard too, so an odd value never makes the
/// whole settings file unreadable.
fn known_design<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<String, D::Error> {
    let value = serde_json::Value::deserialize(deserializer)?;
    let id = value.as_str().and_then(crate::design::known_id).unwrap_or(crate::design::STANDARD_ID);
    Ok(id.to_string())
}

impl Settings {
    /// Puts the font and the colour scheme of `stored` where these settings name none (an empty id: the
    /// field was left out of the JSON they were read from, task L.22), and so the maps when they were
    /// left out (task TE.1). For the settings file `stored` is [`Settings::default`], so a file without
    /// them draws with the standard and has maps off; for the settings a client sends it is the stored
    /// settings, so a client that does not know the fields keeps the person's choice.
    pub fn fill_unnamed_parts(&mut self, stored: &Settings) {
        if self.font.is_empty() {
            self.font = stored.font.clone();
        }
        if self.color_scheme.is_empty() {
            self.color_scheme = stored.color_scheme.clone();
        }
        if self.maps.is_unnamed() {
            self.maps = stored.maps.clone();
        }
    }

    /// Takes the AI choices of a file from before the slots over (issue #325), once, right after it
    /// was read: `assistantDefault` becomes the slot Chat; the assignment of `inbox.categorize` that
    /// is switched on (and names an account) becomes the slot Sorting and is no exception any more –
    /// one switched off stays, so sorting stays off.
    ///
    /// A file a version with the slots wrote has [`Settings::ai_slots_taken`] (or, before issue #664,
    /// `decideMailToCloud`); then nothing is taken over, so an assignment of `inbox.categorize` set
    /// later stays the exception it is. A slot that is set is never written over. `assistantDefault`
    /// and `decideMailToCloud` are dropped in any case, and `ai_slots_taken` is set afterwards: the
    /// next load takes nothing over again.
    pub fn take_over_old_ai(&mut self) {
        let legacy = self.legacy_assistant_default.take();
        let written_with_slots = self.legacy_decide_mail_to_cloud.take().is_some();
        if std::mem::replace(&mut self.ai_slots_taken, true) || written_with_slots {
            return;
        }
        if self.ai_slots.chat.is_none() {
            self.ai_slots.chat = legacy;
        }
        let function = crate::ai::AiFunction::InboxCategorize;
        let ready = self.ai_assignments.get(&function).filter(|assigned| assigned.is_ready()).cloned();
        if let (Some(assigned), None) = (ready, &self.ai_slots.decide) {
            self.ai_assignments.remove(&function);
            self.ai_slots.decide = assigned.engine.map(|engine| crate::ai::SlotModel {
                engine,
                model: assigned.model,
                effort: assigned.effort,
            });
        }
    }
}

/// `true`, for settings that are on unless the file says otherwise.
fn on() -> bool {
    true
}

impl Default for Settings {
    fn default() -> Settings {
        Settings {
            language: Language::default(),
            appearance: Appearance::default(),
            start_at_login: false,
            hidden_collections: Vec::new(),
            zoom: Zoom::default(),
            night: Night::default(),
            working_hours: WorkingHours::default(),
            list_orders: BTreeMap::new(),
            focus_slots: FocusSlots::default(),
            postpone_stats: false,
            postpone_retention: PostponeRetention::default(),
            quiet_when_busy: on(),
            contacts_show_hidden_books: false,
            presence_heartbeat: false,
            chat_ring: true,
            design: standard_design(),
            font: standard_design(),
            color_scheme: standard_design(),
            assistant_retention: Retention::default(),
            voice: Voice::default(),
            ai_slots: crate::ai::AiSlots::default(),
            legacy_assistant_default: None,
            setup: Setup::default(),
            components_off: BTreeSet::new(),
            mail_view: MailFormat::default(),
            mail_appearance: MailAppearance::default(),
            compose_paper: ComposePaper::default(),
            mail_sender: None,
            mail_attachments: MailAttachments::default(),
            legacy_decide_mail_to_cloud: None,
            // Written by this version: nothing to take over from before the slots.
            ai_slots_taken: true,
            mail_contacts_personal: on(),
            mail_sender_logos: on(),
            mail_undo_seconds: UndoSeconds::default(),
            reminders: Reminders::default(),
            maps: Maps::default(),
            ai_assignments: BTreeMap::new(),
            hidden_categories: Vec::new(),
            mail_actions_off: BTreeSet::new(),
            tools: Tools::default(),
            web_search: WebSearch::default(),
            workspaces: WorkspaceSettings::default(),
            privacy: crate::privacy::Privacy::default(),
            preview_providers: None,
        }
    }
}

/// A part of the suite a person can turn off (task W.1, `docs/einrichtung.md`, "Komponenten an
/// und aus"). Off means: not in the tray and the overview, and nothing runs in
/// the background only for it. Its accounts and data stay, and its requests keep answering.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Component {
    /// The calendar app and the calendars of the accounts.
    Calendar,
    /// The tasks app and the task lists of the accounts.
    Tasks,
    /// Mail: the mail accounts and their fetching.
    Mail,
    /// The inbox and its sources.
    Inbox,
    /// The assistant, its chat window and listening by voice.
    Assistant,
    /// Saving and loading workspace templates of the tiling manager.
    Workspaces,
}

impl Component {
    /// Every component, in the order the setup and the Apps page show them.
    pub const ALL: [Component; 6] = [
        Component::Calendar,
        Component::Tasks,
        Component::Mail,
        Component::Inbox,
        Component::Assistant,
        Component::Workspaces,
    ];
}

/// The `value` of the setting `component` (`settings.set_setting`, task W.1): one component and
/// whether it is on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ComponentSwitch {
    /// The component: `calendar`, `tasks`, `mail`, `inbox`, `assistant` or `workspaces`.
    pub component: Component,
    /// `true` turns it on, `false` off.
    pub enabled: bool,
}

/// Where the first-run setup stands (task W.1, `docs/einrichtung.md`, "Wann sie erscheint").
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
pub struct Setup {
    /// Not finished yet, put off or done.
    #[serde(default)]
    pub state: SetupState,
    /// The version of the setup ([`Setup::VERSION`]) that was last finished or put off; 0 before.
    /// When it is lower than the current one, the setup has steps the person has not seen.
    #[serde(default)]
    pub version: u32,
}

impl Setup {
    /// The version of the setup this build brings. Raised when a release adds a step the person
    /// should be told about ("New in setup: AI"). 2: the step "Web search" (task WEB.7). 3: the step
    /// Documents (#303). 4: the five points (#326).
    pub const VERSION: u32 = 4;

    /// The setup after a person moved it to `state`: finishing or putting it off records this
    /// build's version; starting it again keeps the version of the last run.
    pub fn moved_to(self, state: SetupState) -> Setup {
        let version = match state {
            SetupState::Pending => self.version,
            SetupState::Skipped | SetupState::Done => Setup::VERSION,
        };
        Setup { state, version }
    }

    /// The setup was finished or put off with an older version, so it has steps the person has not
    /// seen. Never while it is still pending: then all of it is new anyway.
    pub fn has_new_steps(self) -> bool {
        self.state != SetupState::Pending && self.version < Setup::VERSION
    }
}

/// How far the first-run setup got.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum SetupState {
    /// Not finished: on a first start without accounts the core opens it.
    #[default]
    Pending,
    /// Put off with "Set up later": the overview offers to continue it.
    Skipped,
    /// Finished.
    Done,
}

/// A time of day on the quarter hour, `00:00` to `23:45`, the grid of [`Night`]. Kept as minutes
/// since midnight; written and read as `"HH:MM"` (its `Display`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Quarter(u16);

impl Quarter {
    /// Minutes in a day.
    const DAY: u16 = 24 * 60;

    /// `hour:minute`, or `None` when the hour is 24 or more or the minute is not 0, 15, 30 or 45.
    pub fn new(hour: u32, minute: u32) -> Option<Quarter> {
        (hour < 24 && minute < 60 && minute.is_multiple_of(15)).then(|| Quarter((hour * 60 + minute) as u16))
    }

    /// Every quarter of a day in order, `00:00` to `23:45` (96), for the time fields.
    pub fn all() -> impl Iterator<Item = Quarter> {
        (0..Quarter::DAY).step_by(15).map(Quarter)
    }

    /// `"22:00"` as a quarter; `None` for anything else, also `"22:10"` or `"7:00"`.
    pub fn parse(text: &str) -> Option<Quarter> {
        let (hour, minute) = text.split_once(':')?;
        let digits = |part: &str| part.len() == 2 && part.bytes().all(|b| b.is_ascii_digit());
        if !digits(hour) || !digits(minute) {
            return None;
        }
        Quarter::new(hour.parse().ok()?, minute.parse().ok()?)
    }

    pub fn hour(self) -> u32 {
        u32::from(self.0 / 60)
    }

    pub fn minute(self) -> u32 {
        u32::from(self.0 % 60)
    }

    /// Minutes since midnight.
    pub fn minutes(self) -> u32 {
        u32::from(self.0)
    }
}

impl std::fmt::Display for Quarter {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:02}:{:02}", self.hour(), self.minute())
    }
}

/// The night of the suite (task K.27): from `from` to `to`, mostly over midnight (22:00–06:00).
/// `from == to` means no night at all: nothing is folded or shaded.
///
/// Reading a settings file is lenient, like [`Zoom`]: a night that is not two quarter hours gives
/// [`Night::DEFAULT`], so a hand-edited file never keeps the suite from starting. A value sent to
/// the core is checked with [`Night::from_value`], which refuses it with a reason.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Night {
    pub from: Quarter,
    pub to: Quarter,
}

impl Night {
    /// 22:00 to 06:00.
    pub const DEFAULT: Night = Night { from: Quarter(22 * 60), to: Quarter(6 * 60) };

    /// No night (both ends at `at`).
    pub fn none_at(at: Quarter) -> Night {
        Night { from: at, to: at }
    }

    /// There is no night: `from == to`.
    pub fn is_none(self) -> bool {
        self.from == self.to
    }

    /// How long the night lasts, in minutes (480 for 22:00–06:00, 0 for none).
    pub fn minutes(self) -> u32 {
        (self.to.minutes() + u32::from(Quarter::DAY) - self.from.minutes()) % u32::from(Quarter::DAY)
    }

    /// The night in `value`, which must be `{"from": "HH:MM", "to": "HH:MM"}` on the quarter hour;
    /// otherwise why not. For `settings.set_setting`.
    pub fn from_value(value: &serde_json::Value) -> Result<Night, String> {
        let shape = || format!("{value} is not a night: send {{\"from\": \"22:00\", \"to\": \"06:00\"}}");
        let object = value.as_object().ok_or_else(shape)?;
        if object.keys().any(|key| key != "from" && key != "to") {
            return Err(shape());
        }
        let end = |name: &str| {
            let text = object.get(name).and_then(|v| v.as_str()).ok_or_else(shape)?;
            Quarter::parse(text).ok_or_else(|| {
                format!("{text:?} is not a time for {name}: use HH:MM on the quarter hour (00, 15, 30, 45)")
            })
        };
        Ok(Night { from: end("from")?, to: end("to")? })
    }

    /// The night as `settings.set_setting` takes it: `{"from": "22:00", "to": "06:00"}`.
    pub fn to_value(self) -> serde_json::Value {
        serde_json::json!({ "from": self.from.to_string(), "to": self.to.to_string() })
    }
}

impl Default for Night {
    fn default() -> Night {
        Night::DEFAULT
    }
}

impl Serialize for Night {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.to_value().serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for Night {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Night, D::Error> {
        let value = serde_json::Value::deserialize(deserializer)?;
        Ok(Night::from_value(&value).unwrap_or_default())
    }
}

impl JsonSchema for Night {
    fn schema_name() -> Cow<'static, str> {
        "Night".into()
    }

    fn inline_schema() -> bool {
        true
    }

    fn json_schema(_generator: &mut SchemaGenerator) -> Schema {
        let time = json_schema!({ "type": "string", "pattern": "^([01][0-9]|2[0-3]):(00|15|30|45)$" });
        json_schema!({
            "type": "object",
            "properties": { "from": time, "to": time },
            "required": ["from", "to"],
            "additionalProperties": false,
            "description": "The night as two times of day on the quarter hour, usually over midnight \
                            ({\"from\": \"22:00\", \"to\": \"06:00\"}). The same time twice means no night."
        })
    }
}

/// The working hours of the suite (task K.33): from `from` to `to`, the same every day. Unlike
/// [`Night`] never over midnight, so `from` lies before `to`; `from == to` means no working hours
/// at all, and the calendar draws no line.
///
/// Reading a settings file is lenient, like [`Night`]: anything else gives
/// [`WorkingHours::DEFAULT`]. A value sent to the core is checked with
/// [`WorkingHours::from_value`], which refuses it with a reason.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct WorkingHours {
    pub from: Quarter,
    pub to: Quarter,
}

impl WorkingHours {
    /// 08:00 to 17:00.
    pub const DEFAULT: WorkingHours = WorkingHours { from: Quarter(8 * 60), to: Quarter(17 * 60) };

    /// There are no working hours: `from == to`.
    pub fn is_none(self) -> bool {
        self.from == self.to
    }

    /// The working hours in `value`, which must be `{"from": "HH:MM", "to": "HH:MM"}` on the
    /// quarter hour with `from` not after `to`; otherwise why not. For `settings.set_setting`.
    pub fn from_value(value: &serde_json::Value) -> Result<WorkingHours, String> {
        let shape = || format!("{value} are not working hours: send {{\"from\": \"08:00\", \"to\": \"17:00\"}}");
        let object = value.as_object().ok_or_else(shape)?;
        if object.keys().any(|key| key != "from" && key != "to") {
            return Err(shape());
        }
        let end = |name: &str| {
            let text = object.get(name).and_then(|v| v.as_str()).ok_or_else(shape)?;
            Quarter::parse(text).ok_or_else(|| {
                format!("{text:?} is not a time for {name}: use HH:MM on the quarter hour (00, 15, 30, 45)")
            })
        };
        let hours = WorkingHours { from: end("from")?, to: end("to")? };
        if hours.from > hours.to {
            return Err(format!(
                "working hours from {} to {} would run over midnight: from must not be after to",
                hours.from, hours.to
            ));
        }
        Ok(hours)
    }

    /// The working hours as `settings.set_setting` takes them: `{"from": "08:00", "to": "17:00"}`.
    pub fn to_value(self) -> serde_json::Value {
        serde_json::json!({ "from": self.from.to_string(), "to": self.to.to_string() })
    }
}

impl Default for WorkingHours {
    fn default() -> WorkingHours {
        WorkingHours::DEFAULT
    }
}

impl Serialize for WorkingHours {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.to_value().serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for WorkingHours {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<WorkingHours, D::Error> {
        let value = serde_json::Value::deserialize(deserializer)?;
        Ok(WorkingHours::from_value(&value).unwrap_or_default())
    }
}

impl JsonSchema for WorkingHours {
    fn schema_name() -> Cow<'static, str> {
        "WorkingHours".into()
    }

    fn inline_schema() -> bool {
        true
    }

    fn json_schema(_generator: &mut SchemaGenerator) -> Schema {
        let time = json_schema!({ "type": "string", "pattern": "^([01][0-9]|2[0-3]):(00|15|30|45)$" });
        json_schema!({
            "type": "object",
            "properties": { "from": time, "to": time },
            "required": ["from", "to"],
            "additionalProperties": false,
            "description": "The working hours as two times of day on the quarter hour, the same every day and \
                            never over midnight, from before to ({\"from\": \"08:00\", \"to\": \"17:00\"}). \
                            The same time twice means no working hours."
        })
    }
}

/// How long the assistant keeps a conversation after its last entry (task C.1): a number of days,
/// or forever. Written as the number (`30`) or `"forever"`.
///
/// Reading a settings file is lenient, like [`Night`], but towards keeping: a value that does not
/// read gives [`Retention::Forever`], because a damaged file must never delete conversations the
/// person meant to keep. A file without the field has the default of 30 days. A value sent to the
/// core is checked with [`Retention::from_value`], which refuses it with a reason.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Retention {
    /// This many days, from 1 to [`Retention::MAX_DAYS`].
    Days(u16),
    /// Conversations are kept until they are deleted.
    Forever,
}

impl Retention {
    /// The longest number of days: ten years. Longer is "forever".
    pub const MAX_DAYS: u16 = 3650;

    /// 30 days (decision 8 in `docs/assistent.md`).
    pub const DEFAULT: Retention = Retention::Days(30);

    /// The retention in `value`: a whole number of days from 1 to [`Retention::MAX_DAYS`], or
    /// `"forever"`; otherwise why not. For `settings.set_setting`.
    pub fn from_value(value: &serde_json::Value) -> Result<Retention, String> {
        if value.as_str() == Some("forever") {
            return Ok(Retention::Forever);
        }
        value
            .as_u64()
            .filter(|days| (1..=u64::from(Retention::MAX_DAYS)).contains(days))
            .and_then(|days| u16::try_from(days).ok())
            .map(Retention::Days)
            .ok_or_else(|| {
                format!("{value} is not a retention: send days from 1 to {} or \"forever\"", Retention::MAX_DAYS)
            })
    }

    /// The retention as `settings.set_setting` takes it: the number of days or `"forever"`.
    pub fn to_value(self) -> serde_json::Value {
        match self {
            Retention::Days(days) => serde_json::Value::from(days),
            Retention::Forever => serde_json::Value::from("forever"),
        }
    }

    /// How many days after its last entry a conversation is kept; `None` for forever.
    pub fn days(self) -> Option<u16> {
        match self {
            Retention::Days(days) => Some(days),
            Retention::Forever => None,
        }
    }
}

impl Default for Retention {
    fn default() -> Retention {
        Retention::DEFAULT
    }
}

impl Serialize for Retention {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.to_value().serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for Retention {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Retention, D::Error> {
        let value = serde_json::Value::deserialize(deserializer)?;
        Ok(Retention::from_value(&value).unwrap_or(Retention::Forever))
    }
}

impl JsonSchema for Retention {
    fn schema_name() -> Cow<'static, str> {
        "Retention".into()
    }

    fn inline_schema() -> bool {
        true
    }

    fn json_schema(_generator: &mut SchemaGenerator) -> Schema {
        json_schema!({
            "anyOf": [
                { "type": "integer", "minimum": 1, "maximum": Retention::MAX_DAYS },
                { "const": "forever" }
            ],
            "description": "How many days the assistant keeps a conversation after its last entry, or \"forever\". \
                            Pinned conversations are always kept."
        })
    }
}

/// The wake word while it cannot be chosen yet (decision 11 in `docs/assistent.md`).
pub const WAKE_WORD: &str = "hey torro";

/// Talking to the assistant by voice (task C.9): the listener `torroassistant --listen` waits for
/// the wake word, records what follows, turns it into text and sends it to the assistant; the
/// answer is shown and, if wanted, spoken. Everything runs on this computer, built into the assistant
/// app, with models downloaded in the settings (issue #762, [`crate::voice_models`]).
///
/// Switching it on is a person's switch (point 6 of "Was nie nach außen geht" in `docs/api.md`):
/// only the app key may set [`Voice::enabled`] to `true`; anyone allowed to change settings may
/// switch it off. A file without the entry, or one that does not read, leaves it off.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Voice {
    /// The listener runs: the microphone is open for the wake word. Off unless switched on.
    #[serde(default)]
    pub enabled: bool,
    /// The phrase that wakes the assistant; fixed to [`WAKE_WORD`] for now.
    #[serde(default = "wake_word")]
    pub wake_word: String,
    /// The microphone by the name the system's sound layer gives it (`settings.voice_status`); `None`
    /// for the system's default. A name that is no longer there falls back to the default.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub microphone: Option<String>,
    /// Speak the answers after "Hey Torro" as well as showing them, with the provider and voice of
    /// reading aloud (issue #745). On unless turned off.
    #[serde(default = "on")]
    pub speak_answers: bool,
    /// The model that turns speech into text, for dictating, the sentence after the wake word and the
    /// conversation mode. Whisper unless Parakeet is chosen (decision 3 of #762), also for files written before
    /// the choice existed.
    #[serde(default)]
    pub recognizer: Recognizer,
    /// The language Whisper recognises (decision 4 of #762): `"auto"` or a code of
    /// [`crate::voice_models::WHISPER_LANGUAGES`]; `None` for the language of the suite
    /// ([`Voice::language_or_default`]). Parakeet finds the language itself.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub language: Option<String>,
    /// Read the assistant's answers aloud in its chat windows (issue #745, the speaker in the input
    /// field). Off unless switched on: "Speak answers" above was on before, and the chat should not
    /// start talking after an update. "Hey Torro" follows [`Voice::speak_answers`] instead.
    #[serde(default)]
    pub read_aloud: bool,
    /// Who reads aloud (issue #745); `None` until a person chooses: then Pocket TTS on this computer
    /// ([`SpeechProvider`], #762). OpenAI only when chosen, since the text leaves the computer. A
    /// file with Piper, which is gone, reads as `None`. Qwen3-TTS stays chosen in every build, so a
    /// build without it that writes the file keeps it for one with it (#764); what reads is
    /// [`Voice::speech_provider_here`].
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "lenient_provider")]
    pub speech_provider: Option<SpeechProvider>,
    /// The voice of Pocket TTS, one of [`POCKET_VOICES`]; `None` for [`POCKET_RECOMMENDED`] (#762).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pocket_voice: Option<String>,
    /// The voice of Qwen3-TTS, one of [`QWEN_VOICES`]; `None` for [`QWEN_RECOMMENDED`] (#764). Kept by
    /// builds without Qwen3-TTS too, so it is still there when a build with it reads the file.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub qwen_voice: Option<String>,
    /// The voice of OpenAI, one of [`OPENAI_VOICES`]; `None` for the first of [`OPENAI_RECOMMENDED`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub openai_voice: Option<String>,
    /// How fast Pocket TTS speaks, in percent (issue #782); `None` for 100. The assistant stretches
    /// the sound itself, since sherpa-onnx does not read a speed for Pocket
    /// ([`Voice::pocket_speed_or_default`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pocket_speed: Option<u16>,
    /// The extra silence after each sentence of Pocket TTS, in milliseconds (issue #782); `None` for
    /// none, as before ([`Voice::pocket_pause_or_default`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pocket_pause: Option<u16>,
    /// How OpenAI speaks, in a person's words (`instructions` of the speech API, issue #782); `None`
    /// for OpenAI's own way. It only travels once a person chose OpenAI as [`Voice::speech_provider`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub openai_style: Option<String>,
    /// After how many minutes without an entry "Hey Torro" starts a new conversation "Voice" (issue
    /// #831); `None` for 30, `0` for never ([`Voice::new_after_or_default`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub new_after: Option<u16>,
    /// Say briefly what the voice chat does while an answer takes a moment (issue #837), like "One
    /// moment, I'm checking your calendar". Only spoken, never stored in the conversation. On unless
    /// turned off, also for files written before the choice existed.
    #[serde(default = "on")]
    pub announce: bool,
    /// The pause after a finished sentence before the voice chat takes it as said, in milliseconds (issue
    /// #836); `None` for 500 ([`Voice::pause_done_or_default`]). Only with Silero VAD.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pause_done: Option<u16>,
    /// The pause after an unfinished sentence ("and then …", "um"), in milliseconds (issue #836); `None` for
    /// 2000 ([`Voice::pause_open_or_default`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pause_open: Option<u16>,
    /// How long "wait a moment" holds the turn, in seconds (issue #836); `None` for 15
    /// ([`Voice::hold_or_default`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hold: Option<u16>,
    /// The conversation engine in the cloud that hears and speaks itself (issue #838, way B of
    /// `docs/sprachchat.md`); `None` for the local chain on this computer. Everything the microphone hears
    /// during a conversation then goes to its provider, so only a person chooses one
    /// (`torro_ipc::Request::kept_for_people`). A value that does not read is `None`.
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "lenient_engine")]
    pub live_engine: Option<LiveEngine>,
}

/// A conversation engine in the cloud (issue #838): a model of an AI account that hears and speaks
/// itself (`torro_core::ai::live_models`). Names the account by its id, never its key.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
pub struct LiveEngine {
    /// The id of the AI account (`ai.list_accounts`).
    pub account: String,
    /// The model of the engine, like `gpt-realtime-2.1` or `grok-voice-latest`.
    pub model: String,
}

/// A live engine that does not read (written by a newer version, or broken) is `None`: the local chain.
fn lenient_engine<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<Option<LiveEngine>, D::Error> {
    let value = Option::<serde_json::Value>::deserialize(deserializer)?;
    Ok(value.and_then(|value| serde_json::from_value(value).ok()))
}

/// Who reads the assistant's answers aloud (issue #745, `docs/assistent.md` "Vorlesen"). More may
/// come later; a file with one this version does not know reads as `None` (the core's choice), so
/// does the Piper of earlier versions (#762). Qwen3-TTS is read in every build but reads only where it
/// is built ([`QWEN_BUILT`], [`Voice::speech_provider_here`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
pub enum SpeechProvider {
    /// `pocket`: Pocket TTS by Kyutai, built into the assistant, on the processor and without a
    /// graphics card or network (#762); its model is downloaded in the settings.
    #[serde(rename = "pocket")]
    Pocket,
    /// `qwen`: Qwen3-TTS (0.6B Base) through Crane in the program `torro-qwen-tts` (#808), on an NVIDIA
    /// graphics card, cloning the voice templates of the app (#764). Only in builds with [`QWEN_BUILT`]; its
    /// model is downloaded in the settings like Pocket's.
    #[serde(rename = "qwen")]
    Qwen,
    /// `openai`: OpenAI's `gpt-4o-mini-tts` with the OpenAI account of Settings › AI. The text of each
    /// answer goes to OpenAI, so only a person chooses it (`torro_ipc::Request::kept_for_people`).
    #[serde(rename = "openai")]
    OpenAi,
}

impl SpeechProvider {
    /// Every provider, in the order the settings offer them; Qwen3-TTS only where it is built
    /// ([`SpeechProvider::built`]).
    pub const ALL: [SpeechProvider; 3] = [SpeechProvider::Pocket, SpeechProvider::Qwen, SpeechProvider::OpenAi];

    /// Its name in settings and requests: `pocket`, `qwen`, `openai`.
    pub fn id(self) -> &'static str {
        match self {
            SpeechProvider::Pocket => "pocket",
            SpeechProvider::Qwen => "qwen",
            SpeechProvider::OpenAi => "openai",
        }
    }

    /// Whether the text it speaks leaves this computer.
    pub fn online(self) -> bool {
        self == SpeechProvider::OpenAi
    }

    /// Whether this build can read with it: all but Qwen3-TTS always, Qwen3-TTS with [`QWEN_BUILT`].
    pub fn built(self) -> bool {
        self != SpeechProvider::Qwen || QWEN_BUILT
    }
}

/// Whether this build has Qwen3-TTS (#764): the feature `qwen-tts`, switched on by
/// `torroassistant/qwen-cuda`. The releases are built without it.
pub const QWEN_BUILT: bool = cfg!(feature = "qwen-tts");

/// The voices of Pocket TTS (#762, decision 2): Alba, Fantine and Marius by Kyutai (their files come
/// with the model [`crate::voice_models::POCKET_DE`]) and the templates of the assistant, "Warm
/// woman" and "Calm man". Cosette and Jean are left out: their recordings are for non-commercial use.
pub const POCKET_VOICES: [&str; 5] = ["alba", "fantine", "marius", "warm_woman", "calm_man"];

/// The Pocket voice used when none is chosen, marked "(recommended)".
pub const POCKET_RECOMMENDED: &str = "alba";

/// The voices of Qwen3-TTS (#764): the templates of the assistant, cloned for each piece, so every
/// answer sounds alike. "Warm woman" first: it won the comparison of 14 November 2026 (#745).
pub const QWEN_VOICES: [&str; 2] = ["warm_woman", "calm_man"];

/// The Qwen voice used when none is chosen, marked "(recommended)".
pub const QWEN_RECOMMENDED: &str = "warm_woman";

/// The voices of OpenAI's speech endpoint (`POST /v1/audio/speech`, `gpt-4o-mini-tts`).
pub const OPENAI_VOICES: [&str; 13] =
    ["alloy", "ash", "ballad", "cedar", "coral", "echo", "fable", "marin", "nova", "onyx", "sage", "shimmer", "verse"];

/// The OpenAI voices marked "(recommended)"; the first is used when none is chosen.
pub const OPENAI_RECOMMENDED: [&str; 2] = ["marin", "cedar"];

fn wake_word() -> String {
    WAKE_WORD.to_string()
}

/// The model that turns speech into text (`settings.set_setting speech_recognizer`, #749). Both are
/// built into the assistant (#762); Whisper turbo is recommended and the default (decision 3): it
/// takes the language to listen for ([`Voice::language`]), Parakeet is faster and finds it itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Recognizer {
    /// `"parakeet"`: Nvidia Parakeet TDT 0.6B v3 ([`crate::voice_models::PARAKEET`]).
    Parakeet,
    /// `"whisper"`: Whisper turbo ([`crate::voice_models::WHISPER_TURBO`]).
    #[default]
    Whisper,
}

impl Recognizer {
    /// The model of the catalogue it recognises with.
    pub fn model(self) -> &'static str {
        match self {
            Recognizer::Parakeet => crate::voice_models::PARAKEET,
            Recognizer::Whisper => crate::voice_models::WHISPER_TURBO,
        }
    }
}

/// A provider this version does not know (written by a newer one) reads as `None`, the core's choice,
/// instead of making the voice settings unreadable. One this build lacks (Qwen3-TTS without
/// [`QWEN_BUILT`]) is kept, so writing the file does not lose it, and reads with Pocket TTS
/// ([`Voice::speech_provider_here`]).
fn lenient_provider<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<Option<SpeechProvider>, D::Error> {
    let value = Option::<serde_json::Value>::deserialize(deserializer)?;
    Ok(value.and_then(|value| serde_json::from_value(value).ok()))
}

impl Default for Voice {
    fn default() -> Voice {
        Voice {
            enabled: false,
            wake_word: wake_word(),
            microphone: None,
            speak_answers: on(),
            recognizer: Recognizer::default(),
            language: None,
            read_aloud: false,
            speech_provider: None,
            pocket_voice: None,
            qwen_voice: None,
            openai_voice: None,
            pocket_speed: None,
            pocket_pause: None,
            openai_style: None,
            new_after: None,
            announce: on(),
            pause_done: None,
            pause_open: None,
            hold: None,
            live_engine: None,
        }
    }
}

/// The speeds of Pocket TTS a person can choose, in percent (issue #782): from, to and the step.
pub const POCKET_SPEEDS: (u16, u16, u16) = (70, 150, 10);

/// The extra pauses after a sentence of Pocket TTS, in milliseconds (issue #782): from, to and the step.
pub const POCKET_PAUSES: (u16, u16, u16) = (0, 1000, 250);

/// The pauses after which "Hey Torro" starts a new conversation "Voice", in minutes (issue #831): from,
/// to and the step; 0 means never.
pub const VOICE_NEW_AFTER: (u16, u16, u16) = (0, 240, 15);

/// The pause [`Voice::new_after_or_default`] takes when none is chosen, in minutes (issue #831).
pub const VOICE_NEW_AFTER_DEFAULT: u16 = 30;

/// The pauses after a finished sentence, in milliseconds (issue #836): from, to and the step.
pub const VOICE_PAUSE_DONE: (u16, u16, u16) = (300, 1500, 100);

/// The pause [`Voice::pause_done_or_default`] takes when none is chosen, in milliseconds (issue #836).
pub const VOICE_PAUSE_DONE_DEFAULT: u16 = 500;

/// The pauses after an unfinished sentence, in milliseconds (issue #836): from, to and the step.
pub const VOICE_PAUSE_OPEN: (u16, u16, u16) = (1000, 4000, 500);

/// The pause [`Voice::pause_open_or_default`] takes when none is chosen, in milliseconds (issue #836).
pub const VOICE_PAUSE_OPEN_DEFAULT: u16 = 2000;

/// How long "wait a moment" may hold the turn, in seconds (issue #836): from, to and the step.
pub const VOICE_HOLD: (u16, u16, u16) = (5, 30, 5);

/// The hold [`Voice::hold_or_default`] takes when none is chosen, in seconds (issue #836).
pub const VOICE_HOLD_DEFAULT: u16 = 15;

/// The longest speaking style `settings.set_setting` takes, in characters (issue #782).
pub const MAX_STYLE_CHARS: usize = 500;

/// `value` if it lies within `steps` (from, to, step) and on a step, else `None`.
fn on_step(value: Option<u16>, (from, to, step): (u16, u16, u16)) -> Option<u16> {
    value.filter(|value| (from..=to).contains(value) && (value - from) % step == 0)
}

/// The number in `value` within `steps` (from, to, step), rounded to the nearest step, or `null` for
/// the default. `what` names the setting in the refusal.
fn stepped_from(
    value: &serde_json::Value,
    (from, to, step): (u16, u16, u16),
    what: &str,
) -> Result<Option<u16>, String> {
    let refused = || format!("{value} is not a {what}: send a number from {from} to {to} or null");
    match value {
        serde_json::Value::Null => Ok(None),
        serde_json::Value::Number(number) => {
            let number = number.as_f64().ok_or_else(refused)?;
            if !(f64::from(from)..=f64::from(to)).contains(&number) {
                return Err(refused());
            }
            let steps = ((number - f64::from(from)) / f64::from(step)).round();
            // Within the range, so the rounded step fits in u16.
            let rounded = u16::try_from(steps as i64).map_err(|_| refused())?;
            Ok(Some(from + rounded * step))
        }
        _ => Err(refused()),
    }
}

/// The longest microphone name `settings.set_setting` takes, in characters.
const MAX_MICROPHONE_CHARS: usize = 200;

/// The longest path `settings.set_setting` takes, in bytes.
const MAX_PATH_BYTES: usize = 4096;

impl Voice {
    /// The wake word in `value`: [`WAKE_WORD`] in any case and spacing; anything else is refused
    /// until the wake word can be chosen (decision 11). For `settings.set_setting`.
    pub fn wake_word_from(value: &serde_json::Value) -> Result<String, String> {
        let words = value.as_str().map(|text| text.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase());
        match words.as_deref() {
            Some(WAKE_WORD) => Ok(WAKE_WORD.to_string()),
            _ => Err(format!("{value} is not a wake word: only \"{WAKE_WORD}\" can be used for now")),
        }
    }

    /// The microphone in `value`: a name, or `null`, `""` or `"default"` for the system's default.
    /// A name is one line of at most 200 characters and does not start with `-`, so a recording
    /// program never reads it as an option. For `settings.set_setting`.
    pub fn microphone_from(value: &serde_json::Value) -> Result<Option<String>, String> {
        let refused = || {
            format!(
                "{value} is not a microphone: send its name (one line, at most {MAX_MICROPHONE_CHARS} characters) or null"
            )
        };
        let name = match value {
            serde_json::Value::Null => return Ok(None),
            serde_json::Value::String(name) => name.trim(),
            _ => return Err(refused()),
        };
        if name.is_empty() || name == "default" {
            return Ok(None);
        }
        let fits = name.chars().count() <= MAX_MICROPHONE_CHARS
            && !name.starts_with('-')
            && !name.chars().any(char::is_control);
        fits.then(|| Some(name.to_string())).ok_or_else(refused)
    }
}

impl Voice {
    /// The Pocket voice to speak with: the chosen one, or [`POCKET_RECOMMENDED`].
    pub fn pocket_voice_or_default(&self) -> &str {
        self.pocket_voice.as_deref().filter(|id| POCKET_VOICES.contains(id)).unwrap_or(POCKET_RECOMMENDED)
    }

    /// The language Whisper listens for: the chosen one, else the language of the suite (`"de"`,
    /// `"en"`); `"auto"` lets Whisper guess (decision 4 of #762).
    pub fn language_or_default(&self) -> &str {
        match self.language.as_deref() {
            Some(code) if code == "auto" || crate::voice_models::whisper_language(code).is_some() => code,
            _ => match crate::i18n::lang() {
                crate::i18n::Lang::De => "de",
                crate::i18n::Lang::En => "en",
            },
        }
    }

    /// The language in `value`: `"auto"` or a code of [`crate::voice_models::WHISPER_LANGUAGES`]
    /// (any case), or `null` or `""` for the language of the suite. For `settings.set_setting`.
    pub fn speech_language_from(value: &serde_json::Value) -> Result<Option<String>, String> {
        let refused = || format!("{value} is not a language: send \"auto\", a code like \"de\" or null");
        match value {
            serde_json::Value::Null => Ok(None),
            serde_json::Value::String(code) if code.trim().is_empty() => Ok(None),
            serde_json::Value::String(code) => {
                let code = code.trim().to_lowercase();
                (code == "auto" || crate::voice_models::whisper_language(&code).is_some())
                    .then_some(Some(code))
                    .ok_or_else(refused)
            }
            _ => Err(refused()),
        }
    }

    /// The provider that reads in this build: the chosen one, unless this build lacks it (Qwen3-TTS
    /// without [`QWEN_BUILT`], #764); `None` for the core's choice, Pocket TTS.
    pub fn speech_provider_here(&self) -> Option<SpeechProvider> {
        self.speech_provider.filter(|provider| provider.built())
    }

    /// The Qwen voice to speak with: the chosen one, or [`QWEN_RECOMMENDED`].
    pub fn qwen_voice_or_default(&self) -> &str {
        self.qwen_voice.as_deref().filter(|id| QWEN_VOICES.contains(id)).unwrap_or(QWEN_RECOMMENDED)
    }

    /// The voice the local provider `provider` reads with, as the core sends it to the helper: Qwen's
    /// for Qwen3-TTS, else Pocket's.
    pub fn local_voice_or_default(&self, provider: Option<SpeechProvider>) -> &str {
        match provider {
            Some(SpeechProvider::Qwen) => self.qwen_voice_or_default(),
            _ => self.pocket_voice_or_default(),
        }
    }

    /// The OpenAI voice to speak with: the chosen one, or the first of [`OPENAI_RECOMMENDED`].
    pub fn openai_voice_or_default(&self) -> &str {
        self.openai_voice.as_deref().filter(|id| OPENAI_VOICES.contains(id)).unwrap_or(OPENAI_RECOMMENDED[0])
    }

    /// How fast Pocket TTS speaks, in percent: the chosen speed if it is one of [`POCKET_SPEEDS`],
    /// else 100 (issue #782).
    pub fn pocket_speed_or_default(&self) -> u16 {
        on_step(self.pocket_speed, POCKET_SPEEDS).unwrap_or(100)
    }

    /// The extra pause after each sentence of Pocket TTS, in milliseconds: the chosen one if it is one
    /// of [`POCKET_PAUSES`], else 0 (issue #782).
    pub fn pocket_pause_or_default(&self) -> u16 {
        on_step(self.pocket_pause, POCKET_PAUSES).unwrap_or(0)
    }

    /// After how many minutes without an entry "Hey Torro" starts a new conversation "Voice": the chosen
    /// pause if it is one of [`VOICE_NEW_AFTER`], else [`VOICE_NEW_AFTER_DEFAULT`]; 0 means never (issue
    /// #831).
    pub fn new_after_or_default(&self) -> u16 {
        on_step(self.new_after, VOICE_NEW_AFTER).unwrap_or(VOICE_NEW_AFTER_DEFAULT)
    }

    /// The pause after a finished sentence, in milliseconds: the chosen one if it is one of
    /// [`VOICE_PAUSE_DONE`], else [`VOICE_PAUSE_DONE_DEFAULT`] (issue #836).
    pub fn pause_done_or_default(&self) -> u16 {
        on_step(self.pause_done, VOICE_PAUSE_DONE).unwrap_or(VOICE_PAUSE_DONE_DEFAULT)
    }

    /// The pause after an unfinished sentence, in milliseconds: the chosen one if it is one of
    /// [`VOICE_PAUSE_OPEN`], else [`VOICE_PAUSE_OPEN_DEFAULT`] (issue #836).
    pub fn pause_open_or_default(&self) -> u16 {
        on_step(self.pause_open, VOICE_PAUSE_OPEN).unwrap_or(VOICE_PAUSE_OPEN_DEFAULT)
    }

    /// How long "wait a moment" holds the turn, in seconds: the chosen hold if it is one of [`VOICE_HOLD`],
    /// else [`VOICE_HOLD_DEFAULT`] (issue #836).
    pub fn hold_or_default(&self) -> u16 {
        on_step(self.hold, VOICE_HOLD).unwrap_or(VOICE_HOLD_DEFAULT)
    }

    /// The speaking style for OpenAI, or `None` for OpenAI's own way (issue #782).
    pub fn openai_style_or_none(&self) -> Option<&str> {
        self.openai_style.as_deref().map(str::trim).filter(|style| !style.is_empty())
    }

    /// The speed in `value`: a number from 70 to 150, rounded to tens, or `null` for 100. For
    /// `settings.set_setting` with `pocket_speed`.
    pub fn pocket_speed_from(value: &serde_json::Value) -> Result<Option<u16>, String> {
        stepped_from(value, POCKET_SPEEDS, "speed in percent")
    }

    /// The pause in `value`: a number of milliseconds from 0 to 1000, rounded to 250, or `null` for
    /// none. For `settings.set_setting` with `pocket_pause`.
    pub fn pocket_pause_from(value: &serde_json::Value) -> Result<Option<u16>, String> {
        stepped_from(value, POCKET_PAUSES, "pause in milliseconds")
    }

    /// The pause in `value`: a number of minutes from 0 to 240, rounded to 15, or `null` for 30. For
    /// `settings.set_setting` with `voice_new_after` (issue #831).
    pub fn new_after_from(value: &serde_json::Value) -> Result<Option<u16>, String> {
        stepped_from(value, VOICE_NEW_AFTER, "pause in minutes")
    }

    /// The pause in `value`: milliseconds from 300 to 1500, rounded to 100, or `null` for 500. For
    /// `settings.set_setting` with `voice_pause_done` (issue #836).
    pub fn pause_done_from(value: &serde_json::Value) -> Result<Option<u16>, String> {
        stepped_from(value, VOICE_PAUSE_DONE, "pause in milliseconds")
    }

    /// The pause in `value`: milliseconds from 1000 to 4000, rounded to 500, or `null` for 2000. For
    /// `settings.set_setting` with `voice_pause_open` (issue #836).
    pub fn pause_open_from(value: &serde_json::Value) -> Result<Option<u16>, String> {
        stepped_from(value, VOICE_PAUSE_OPEN, "pause in milliseconds")
    }

    /// The hold in `value`: seconds from 5 to 30, rounded to 5, or `null` for 15. For `settings.set_setting`
    /// with `voice_hold` (issue #836).
    pub fn hold_from(value: &serde_json::Value) -> Result<Option<u16>, String> {
        stepped_from(value, VOICE_HOLD, "hold in seconds")
    }

    /// The speaking style in `value`: one line of at most 500 characters without control characters,
    /// trimmed; `null` or `""` for none. The refusal never repeats the text. For
    /// `settings.set_setting` with `openai_style`.
    pub fn openai_style_from(value: &serde_json::Value) -> Result<Option<String>, String> {
        let refused =
            || format!("this is not a speaking style: send one line of at most {MAX_STYLE_CHARS} characters or null");
        let style = match value {
            serde_json::Value::Null => return Ok(None),
            serde_json::Value::String(style) => style.trim(),
            _ => return Err(refused()),
        };
        if style.is_empty() {
            return Ok(None);
        }
        let fits = style.chars().count() <= MAX_STYLE_CHARS && !style.chars().any(char::is_control);
        fits.then(|| Some(style.to_string())).ok_or_else(refused)
    }

    /// The value of `settings.set_setting live_engine` (issue #838): `null` for the local chain, or
    /// `{"account": "<id>", "model": "<id>"}` with both ids not empty. Whether the account offers the model
    /// is the core's check.
    pub fn live_engine_from(value: &serde_json::Value) -> Result<Option<LiveEngine>, String> {
        if value.is_null() {
            return Ok(None);
        }
        let engine: LiveEngine = serde_json::from_value(value.clone())
            .map_err(|_| "live_engine takes null or {\"account\": \"<id>\", \"model\": \"<id>\"}".to_string())?;
        let engine = LiveEngine { account: engine.account.trim().to_string(), model: engine.model.trim().to_string() };
        if engine.account.is_empty() || engine.model.is_empty() {
            return Err("live_engine needs an account and a model".into());
        }
        Ok(Some(engine))
    }

    /// The provider in `value`: `"pocket"`, `"qwen"` (only in a build with [`QWEN_BUILT`]) or
    /// `"openai"`, or `null` or `""` for the core's choice. For `settings.set_setting`; the `"piper"`
    /// of earlier versions is refused, and so is `"qwen"` in a build without it.
    pub fn speech_provider_from(value: &serde_json::Value) -> Result<Option<SpeechProvider>, String> {
        let known = || {
            let ids: Vec<String> = SpeechProvider::ALL
                .into_iter()
                .filter(|provider| provider.built())
                .map(|provider| format!("\"{}\"", provider.id()))
                .collect();
            format!("{value} is not a speech provider: send {} or null", ids.join(", "))
        };
        match value {
            serde_json::Value::Null => Ok(None),
            serde_json::Value::String(id) if id.trim().is_empty() => Ok(None),
            serde_json::Value::String(id) if id.trim() == SpeechProvider::Qwen.id() && !QWEN_BUILT => {
                Err("this build has no Qwen3-TTS".to_string())
            }
            serde_json::Value::String(id) => {
                SpeechProvider::ALL.into_iter().find(|provider| provider.id() == id.trim()).map(Some).ok_or_else(known)
            }
            _ => Err(known()),
        }
    }

    /// The voice in `value`, one of `voices`, or `null` or `""` for the recommended one. For
    /// `settings.set_setting` with `pocket_voice`, `qwen_voice` and `openai_voice`.
    pub fn speech_voice_from(value: &serde_json::Value, voices: &[&str]) -> Result<Option<String>, String> {
        let refused = || format!("{value} is not a voice: send one of {} or null", voices.join(", "));
        match value {
            serde_json::Value::Null => Ok(None),
            serde_json::Value::String(id) if id.trim().is_empty() => Ok(None),
            serde_json::Value::String(id) => {
                let id = id.trim().to_lowercase();
                voices.contains(&id.as_str()).then_some(Some(id)).ok_or_else(refused)
            }
            _ => Err(refused()),
        }
    }
}

/// One of the assistant's own tools (issue #225, `docs/assistent.md` "Eigene Werkzeuge"): a skill
/// that only the assistant and its bots have, with a switch of its own ([`Tools::enabled`]) and a
/// place in the rights (`torro_ipc::api::Rights::tools`). `torro_ipc::tools` passes it on as the
/// API's type; it lives here because the settings name it.
///
/// A command of a tool runs only when the tool is switched on, the client's rights in the area
/// `tools` cover it and the tool is in the client's selection.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ToolId {
    /// `pdf`: sets a PDF from Markdown after one of three templates and saves it
    /// (`tools.create_pdf`); its files are opened and saved elsewhere with `tools.open_file` and
    /// `tools.save_file_as`.
    Pdf,
    /// `web` (issue #305, `docs/assistent.md` "Werkzeug Web"): searches the web with the providers a
    /// person switched on ([`WebSearch`], `tools.web_search`) and reads a web page as Markdown
    /// (`tools.fetch_page`). Both only read, but send search words or an address out of the computer,
    /// so a client reaches it only when a person ticked it ([`ToolId::needs_naming`]).
    Web,
    /// `files` (issue #304, "Werkzeug Dateien" in `docs/assistent.md`): organizes files in the folders a
    /// person allowed ([`Tools::folders`]) – lists a folder, finds files by name, makes a folder, copies,
    /// moves or renames and moves to the trash (`tools.list_folder`, `tools.find_files`,
    /// `tools.create_folder`, `tools.copy_file`, `tools.move_file`, `tools.trash_file`). Never reads or
    /// changes what a file holds; that is [`ToolId::FileContents`].
    Files,
    /// `file_contents` (issue #705, "Werkzeug Dateiinhalte" in `docs/assistent.md`): reads text files
    /// page by page, searches in what they hold, writes a new one and changes one by find and replace
    /// (`tools.read_file`, `tools.search_in_files`, `tools.write_file`, `tools.edit_file`), in the same
    /// folders and with the same locks as [`ToolId::Files`]. What it reads goes to the model's
    /// provider, so a client reaches it only when a person ticked it ([`ToolId::needs_naming`]).
    FileContents,
}

impl ToolId {
    /// Every tool, in the order the settings and the control centre show them.
    pub const ALL: [ToolId; 4] = [ToolId::Pdf, ToolId::Web, ToolId::Files, ToolId::FileContents];

    /// The id on the wire and in a selection of the rights: `pdf`, `web`, `files`, `file_contents`.
    pub fn name(self) -> &'static str {
        match self {
            ToolId::Pdf => "pdf",
            ToolId::Web => "web",
            ToolId::Files => "files",
            ToolId::FileContents => "file_contents",
        }
    }

    /// What people call it, the same in every language: `PDF`, `Web`, `Files`, `File contents`.
    pub fn title(self) -> &'static str {
        match self {
            ToolId::Pdf => "PDF",
            ToolId::Web => "Web",
            ToolId::Files => "Files",
            ToolId::FileContents => "File contents",
        }
    }

    /// The tool the catalogue command `name` belongs to: `tools.create_pdf`, `tools.open_file` and
    /// `tools.save_file_as` to [`ToolId::Pdf`] (every file a tool makes is a PDF for now),
    /// `tools.web_search` and `tools.fetch_page` to [`ToolId::Web`], `tools.list_folder`,
    /// `tools.find_files`, `tools.create_folder`, `tools.copy_file`, `tools.move_file` and
    /// `tools.trash_file` to [`ToolId::Files`], `tools.read_file`, `tools.search_in_files`,
    /// `tools.write_file` and `tools.edit_file` to [`ToolId::FileContents`]. `None` for `tools.list_tools` and
    /// `tools.list_search_providers`, which belong to no tool, and for every other name. The core
    /// checks the switch and the selection of exactly this tool before such a command runs.
    pub fn of_command(name: &str) -> Option<ToolId> {
        match name {
            "tools.create_pdf" | "tools.open_file" | "tools.save_file_as" => Some(ToolId::Pdf),
            "tools.web_search" | "tools.fetch_page" => Some(ToolId::Web),
            "tools.list_folder"
            | "tools.find_files"
            | "tools.create_folder"
            | "tools.copy_file"
            | "tools.move_file"
            | "tools.trash_file" => Some(ToolId::Files),
            "tools.read_file" | "tools.search_in_files" | "tools.write_file" | "tools.edit_file" => {
                Some(ToolId::FileContents)
            }
            _ => None,
        }
    }

    /// Whether a client reaches the tool only when its selection names it (decision 26 in
    /// `docs/assistent.md`): `web`, which sends search words and addresses out of the computer, and
    /// `file_contents` (issue #705), which hands what files hold to the model's provider. "All tools"
    /// (`Selection::All`, every template of the rights) does not cover them, so no client that held the
    /// templates' rights before gets them without a person ticking them. `pdf` and `files` are covered.
    pub fn needs_naming(self) -> bool {
        matches!(self, ToolId::Web | ToolId::FileContents)
    }
}

/// One of the three fixed page templates of the PDF tool (decision 16 in `docs/assistent.md`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum PdfTemplateId {
    /// `letter`: a letter, wide margins, no page numbers.
    Letter,
    /// `report`: a report with the title in the header and page numbers; what `tools.create_pdf`
    /// uses when it names no template.
    #[default]
    Report,
    /// `note`: a short note, narrow margins, small type, nothing in header or footer.
    Note,
}

impl PdfTemplateId {
    /// Every template, in the order the settings show them.
    pub const ALL: [PdfTemplateId; 3] = [PdfTemplateId::Letter, PdfTemplateId::Report, PdfTemplateId::Note];

    /// The id on the wire: `letter`, `report`, `note`.
    pub fn name(self) -> &'static str {
        match self {
            PdfTemplateId::Letter => "letter",
            PdfTemplateId::Report => "report",
            PdfTemplateId::Note => "note",
        }
    }
}

/// The paper a PDF template sets its pages on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum Paper {
    /// `a4`: 210 × 297 mm.
    #[default]
    A4,
    /// `a5`: 148 × 210 mm.
    A5,
    /// `letter`: US Letter, 8.5 × 11 in.
    Letter,
}

/// How one PDF template sets its pages (setting `pdf_template`). The font is always the text and
/// heading font of the chosen font ([`Settings::font`], task L.22), so a PDF looks like the suite.
///
/// Checked by [`PdfTemplate::check`] whenever it comes from outside; a hand-edited file is read as
/// it is.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct PdfTemplate {
    /// The paper: `a4`, `a5` or `letter`.
    pub paper: Paper,
    /// The margins in millimetres, top, right, bottom, left (as in CSS), each from
    /// [`PdfTemplate::MIN_MARGIN_MM`] to [`PdfTemplate::MAX_MARGIN_MM`].
    pub margins_mm: [u8; 4],
    /// The size of the body text in points, from [`PdfTemplate::MIN_FONT_PT`] to
    /// [`PdfTemplate::MAX_FONT_PT`]; headings scale with it.
    pub font_size_pt: u8,
    /// The line at the top of every page, at most [`PdfTemplate::MAX_LINE_CHARS`] characters on
    /// one line; `{title}` becomes the document's title and `{date}` the day it was made. Empty for
    /// none.
    #[serde(default)]
    pub header: String,
    /// The line at the bottom of every page, like [`PdfTemplate::header`]. Empty for none.
    #[serde(default)]
    pub footer: String,
    /// "Page 1 of 3" at the bottom of every page.
    #[serde(default)]
    pub page_numbers: bool,
    /// A picture in the header: an absolute path to a `.png`, `.jpg` or `.jpeg` file; `None` for
    /// none. Only a person sets one (point 9 of "Was nie nach außen geht": it reads a file into the
    /// PDF); anyone allowed to change settings may remove it. Whether the file exists is checked
    /// when a PDF is made: it may be on a drive that is not mounted yet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub logo: Option<String>,
}

impl PdfTemplate {
    /// The narrowest margin, in millimetres.
    pub const MIN_MARGIN_MM: u8 = 5;
    /// The widest margin, in millimetres.
    pub const MAX_MARGIN_MM: u8 = 50;
    /// The smallest body text, in points.
    pub const MIN_FONT_PT: u8 = 8;
    /// The largest body text, in points.
    pub const MAX_FONT_PT: u8 = 16;
    /// The longest header or footer, in characters.
    pub const MAX_LINE_CHARS: usize = 200;

    /// The template `id` as it comes: Letter A4, margins 25, 11 pt, nothing in header and footer;
    /// Report A4, margins 20, 11 pt, the title in the header, page numbers; Note A4, margins 15,
    /// 10 pt, nothing in header and footer. No logo.
    pub fn standard(id: PdfTemplateId) -> PdfTemplate {
        let (margin, font_size_pt, header, page_numbers) = match id {
            PdfTemplateId::Letter => (25, 11, "", false),
            PdfTemplateId::Report => (20, 11, "{title}", true),
            PdfTemplateId::Note => (15, 10, "", false),
        };
        PdfTemplate {
            paper: Paper::A4,
            margins_mm: [margin; 4],
            font_size_pt,
            header: header.to_string(),
            footer: String::new(),
            page_numbers,
            logo: None,
        }
    }

    /// Whether the template fits, else why not: every margin within 5 and 50 mm, a body text of 8
    /// to 16 pt, header and footer one line of at most 200 characters, a logo an absolute path to a
    /// `.png`, `.jpg` or `.jpeg` file.
    pub fn check(&self) -> Result<(), String> {
        let margins = Self::MIN_MARGIN_MM..=Self::MAX_MARGIN_MM;
        if !self.margins_mm.iter().all(|margin| margins.contains(margin)) {
            return Err(format!(
                "margins are {} to {} mm each (top, right, bottom, left)",
                Self::MIN_MARGIN_MM,
                Self::MAX_MARGIN_MM
            ));
        }
        if !(Self::MIN_FONT_PT..=Self::MAX_FONT_PT).contains(&self.font_size_pt) {
            return Err(format!("the font size is {} to {} pt", Self::MIN_FONT_PT, Self::MAX_FONT_PT));
        }
        for (name, line) in [("header", &self.header), ("footer", &self.footer)] {
            if line.chars().count() > Self::MAX_LINE_CHARS || line.chars().any(char::is_control) {
                return Err(format!("the {name} is one line of at most {} characters", Self::MAX_LINE_CHARS));
            }
        }
        let picture = |path: &str| {
            Path::new(path)
                .extension()
                .and_then(|found| found.to_str())
                .is_some_and(|found| ["png", "jpg", "jpeg"].iter().any(|known| found.eq_ignore_ascii_case(known)))
        };
        match self.logo.as_deref() {
            Some(logo) if !absolute_path(logo) || !picture(logo) => {
                Err(format!("{logo:?} is not a logo: send an absolute path to a .png, .jpg or .jpeg file, or null"))
            }
            _ => Ok(()),
        }
    }

    /// The template in `value`, or why it does not fit: `{"template": "letter" | "report" | "note",
    /// "paper": …, "marginsMm": […], "fontSizePt": …, "header": …, "footer": …, "pageNumbers": …,
    /// "logo": …}`; header, footer, page numbers and logo may be left out (empty, off, none), and a
    /// logo of `""` is none. It replaces the template whole. Checked by [`PdfTemplate::check`]. For
    /// `settings.set_setting pdf_template`.
    pub fn from_value(value: &serde_json::Value) -> Result<(PdfTemplateId, PdfTemplate), String> {
        let refused = |err: String| format!("{value} is not a PDF template: {err}");
        let serde_json::Value::Object(fields) = value else {
            return Err(refused("send an object with `template` and the template's fields".into()));
        };
        let mut fields = fields.clone();
        let id = fields.remove("template").ok_or_else(|| refused("`template` is missing".into()))?;
        let id: PdfTemplateId = serde_json::from_value(id).map_err(|err| refused(err.to_string()))?;
        let mut template: PdfTemplate =
            serde_json::from_value(serde_json::Value::Object(fields)).map_err(|err| refused(err.to_string()))?;
        if template.logo.as_deref().is_some_and(|logo| logo.trim().is_empty()) {
            template.logo = None;
        }
        template.check().map_err(refused)?;
        Ok((id, template))
    }

    /// The template `id` as `settings.set_setting pdf_template` takes it.
    pub fn to_value(&self, id: PdfTemplateId) -> serde_json::Value {
        let mut value = serde_json::to_value(self).unwrap_or(serde_json::Value::Null);
        if let serde_json::Value::Object(fields) = &mut value {
            fields.insert("template".into(), serde_json::Value::String(id.name().into()));
        }
        value
    }
}

/// The settings of the PDF tool: where its files go and the three templates.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", default)]
pub struct PdfSettings {
    /// The folder new PDFs are saved in, an absolute path; `None` for the desktop (or the home
    /// folder when there is none). Only a person sets one (point 9 of "Was nie nach außen geht":
    /// a folder in a synchronised directory would carry content off the computer); anyone allowed
    /// to change settings may remove it. A folder that does not exist when a PDF is made is passed
    /// over.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub folder: Option<String>,
    /// The template `letter`.
    pub letter: PdfTemplate,
    /// The template `report`.
    pub report: PdfTemplate,
    /// The template `note`.
    pub note: PdfTemplate,
}

impl Default for PdfSettings {
    fn default() -> PdfSettings {
        PdfSettings {
            folder: None,
            letter: PdfTemplate::standard(PdfTemplateId::Letter),
            report: PdfTemplate::standard(PdfTemplateId::Report),
            note: PdfTemplate::standard(PdfTemplateId::Note),
        }
    }
}

impl PdfSettings {
    /// The template `id`.
    pub fn template(&self, id: PdfTemplateId) -> &PdfTemplate {
        match id {
            PdfTemplateId::Letter => &self.letter,
            PdfTemplateId::Report => &self.report,
            PdfTemplateId::Note => &self.note,
        }
    }

    /// The template `id`, to change it.
    pub fn template_mut(&mut self, id: PdfTemplateId) -> &mut PdfTemplate {
        match id {
            PdfTemplateId::Letter => &mut self.letter,
            PdfTemplateId::Report => &mut self.report,
            PdfTemplateId::Note => &mut self.note,
        }
    }

    /// The folder in `value`: an absolute path, or `null` or `""` for the desktop. Whether it
    /// exists is checked when a PDF is made. For `settings.set_setting pdf_folder`.
    pub fn folder_from(value: &serde_json::Value) -> Result<Option<String>, String> {
        let refused = || format!("{value} is not a folder: send an absolute path or null");
        let path = match value {
            serde_json::Value::Null => return Ok(None),
            serde_json::Value::String(path) => path.trim(),
            _ => return Err(refused()),
        };
        match path.is_empty() {
            true => Ok(None),
            false => absolute_path(path).then(|| Some(path.to_string())).ok_or_else(refused),
        }
    }

    /// Whether the folder and the templates that differ from `stored` fit, else why not: a folder
    /// an absolute path, each template as [`PdfTemplate::check`] wants it. What equals `stored` is
    /// not checked again: a hand-edited file is read as it is and must not block changing anything
    /// else. For `settings.update_settings`, which carries these settings whole.
    pub fn check_changes(&self, stored: &PdfSettings) -> Result<(), String> {
        if self.folder != stored.folder
            && let Some(folder) = &self.folder
            && !absolute_path(folder)
        {
            return Err(format!("{folder:?} is not a folder: send an absolute path or null"));
        }
        for id in PdfTemplateId::ALL {
            let template = self.template(id);
            if template != stored.template(id) {
                template.check().map_err(|err| format!("the PDF template {:?} does not fit: {err}", id.name()))?;
            }
        }
        Ok(())
    }
}

/// The suite's built-in tools (issue #225): the settings of each. The tools themselves are always
/// there (issue #666); who may use one is a matter of rights.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", default)]
pub struct Tools {
    /// The PDF tool. Boxed: three templates would make [`Settings`], which requests carry whole
    /// (`settings.update_settings`), much larger than every other request.
    pub pdf: Box<PdfSettings>,
    /// The folders a person allowed the tools that work with files (issue #304, decision 27 in
    /// `docs/assistent.md`): one list for all of them – the tool `files` now, ArtCraft later (#303) –
    /// each with how far a tool may go there. Only a person manages it, removing included (point 9
    /// of "Was nie nach außen geht"). At most [`MAX_ALLOWED_FOLDERS`], checked when it changes
    /// ([`Tools::check_folders`]); an entry this version cannot read is dropped when the file is read.
    #[serde(skip_serializing_if = "Vec::is_empty", deserialize_with = "readable_entries")]
    pub folders: Vec<AllowedFolder>,
    /// The assistant's terminal (issue #754, `docs/terminal.md`): whether it may run commands, when it
    /// asks before one and what a person allowed for good. Only a person changes any of it (point 15 of
    /// "Was nie nach außen geht"); it stands outside the rights, since only the assistant can have it.
    #[serde(skip_serializing_if = "TerminalSettings::is_default")]
    pub terminal: TerminalSettings,
}

/// When the assistant asks before it runs a command in the terminal ([`TerminalSettings::mode`], issue #754).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum TerminalMode {
    /// `every`: before every command, unless that exact command was allowed for good in its folder. The default.
    #[default]
    Every,
    /// `dangerous`: only before a command that looks dangerous by the patterns taken over from Hermes Agent, unless
    /// each pattern it matches was allowed for good.
    Dangerous,
}

/// One thing a person allowed the terminal for good ("Always", issue #754): in the mode
/// [`TerminalMode::Dangerous`] a pattern of dangerous commands by its name, in [`TerminalMode::Every`] one exact
/// command in one folder.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum TerminalAlways {
    /// `pattern`: every command that matches the pattern `key` (its description, `recursive delete`), in any
    /// allowed folder.
    Pattern {
        /// The pattern's description, as the approval card names it.
        key: String,
    },
    /// `command`: exactly this command text in exactly this folder.
    Command {
        /// The whole command as it runs (`cargo test`, or the shell line).
        command: String,
        /// The working folder, as the core resolved it.
        folder: String,
    },
}

/// At most this many entries of [`TerminalSettings::always`]; beyond them the oldest goes.
pub const MAX_TERMINAL_ALWAYS: usize = 200;

/// The settings of the assistant's terminal ([`Tools::terminal`], issue #754).
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(default)]
pub struct TerminalSettings {
    /// The assistant may run commands at all. Off by default.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub enabled: bool,
    /// When it asks before a command.
    pub mode: TerminalMode,
    /// What a person allowed for good, at most [`MAX_TERMINAL_ALWAYS`]; an entry this version cannot read is
    /// dropped when the file is read.
    #[serde(skip_serializing_if = "Vec::is_empty", deserialize_with = "readable_entries")]
    pub always: Vec<TerminalAlways>,
}

impl TerminalSettings {
    /// Nothing set: off, every command asks, nothing allowed for good.
    pub fn is_default(&self) -> bool {
        *self == TerminalSettings::default()
    }

    /// Keeps `entry` for good, once; the oldest entries go beyond [`MAX_TERMINAL_ALWAYS`].
    pub fn allow_always(&mut self, entry: TerminalAlways) {
        if self.always.contains(&entry) {
            return;
        }
        self.always.push(entry);
        let over = self.always.len().saturating_sub(MAX_TERMINAL_ALWAYS);
        self.always.drain(..over);
    }
}

/// At most this many allowed folders ([`Tools::folders`]).
pub const MAX_ALLOWED_FOLDERS: usize = 50;

/// How far a tool may go in an allowed folder ([`AllowedFolder`], issue #304). When folders lie one
/// inside the other, the innermost one's counts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum FolderAccess {
    /// `read`: list and find, and copy from it; nothing in it is made, changed, moved or trashed. What a
    /// person adds starts so.
    Read,
    /// `read_write`: also make folders, copy and move into it, move and rename in it and move to the trash.
    ReadWrite,
}

/// One folder a person allowed the tools that work with files ([`Tools::folders`], issue #304). A tool
/// reaches what is in it, resolved (`canonicalize`), and nothing outside; the suite's own folders and the
/// system's key stores stay out also inside it (decision 31).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct AllowedFolder {
    /// The folder, an absolute path as the person chose it (`/Users/anna/Documents`): one line of at most
    /// 4096 bytes ([`AllowedFolder::check`]). Whether it exists is the tool's check when it runs: a drive
    /// may not be mounted yet.
    pub path: String,
    /// How far a tool may go in it.
    pub access: FolderAccess,
}

impl AllowedFolder {
    /// Whether the path can be an allowed folder, else why not: absolute on this system, without control
    /// characters, at most 4096 bytes. The message does not repeat the path.
    pub fn check(&self) -> Result<(), String> {
        match absolute_path(&self.path) {
            true => Ok(()),
            false => Err("an allowed folder is an absolute path of one line, at most 4096 bytes".into()),
        }
    }
}

/// One change of the allowed folders, the value of `settings.set_setting allowed_folder` (issue #304):
/// `{"path": "/abs", "access": "read" | "read_write" | null}`. With an access the folder is added, or a
/// folder of that path already there gets it; with `null` the folder of that path is removed (nothing
/// happens when there is none). Applied with [`Tools::change_folder`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FolderChange {
    /// The folder, an absolute path; compared with the stored ones as a path (`/a/b/` is `/a/b`).
    pub path: String,
    /// Its new access, `None` to remove it.
    pub access: Option<FolderAccess>,
}

impl FolderChange {
    /// The change in `value`, or why it does not read: an object with exactly `path` (a string) and
    /// `access` (`"read"`, `"read_write"` or `null`, never left out, so a forgotten field removes nothing).
    /// A path to add must pass [`AllowedFolder::check`]; one to remove only be a string. No message repeats
    /// the path.
    pub fn from_value(value: &serde_json::Value) -> Result<FolderChange, String> {
        const FORM: &str = "send {\"path\": \"<absolute path>\", \"access\": \"read\" | \"read_write\" | null}";
        let fields = value.as_object().filter(|fields| fields.len() == 2).ok_or_else(|| FORM.to_string())?;
        let path = fields.get("path").and_then(serde_json::Value::as_str).ok_or_else(|| FORM.to_string())?;
        let access = match fields.get("access") {
            Some(serde_json::Value::Null) => None,
            Some(access) => Some(serde_json::from_value(access.clone()).map_err(|_| FORM.to_string())?),
            None => return Err(FORM.to_string()),
        };
        if let Some(access) = access {
            AllowedFolder { path: path.to_string(), access }.check()?;
        }
        Ok(FolderChange { path: path.to_string(), access })
    }
}

impl Tools {
    /// Whether going from these tools (as stored) to `new` does what only a person may (point 9 of
    /// "Was nie nach außen geht"): set a folder other than the stored one, set a logo other than the
    /// stored one, or change the allowed folders in any way (adding, removing, another access, issue
    /// #304). Removing the PDF folder or a logo is no such change. The core refuses a client's
    /// `settings.update_settings` with it.
    pub fn needs_a_person(&self, new: &Tools) -> bool {
        let set_anew = |stored: &Option<String>, new: &Option<String>| new.is_some() && new != stored;
        let folder = set_anew(&self.pdf.folder, &new.pdf.folder);
        let logo =
            PdfTemplateId::ALL.into_iter().any(|id| set_anew(&self.pdf.template(id).logo, &new.pdf.template(id).logo));
        folder || logo || new.folders != self.folders
    }

    /// `sent` as a client may store it over these tools (as stored), for `settings.update_settings`:
    /// the folder and each logo are removed when `sent` removes them and otherwise stay as stored; the
    /// other fields of the templates are taken from `sent`; the allowed folders stay as stored, whatever
    /// `sent` says (issue #304). So a client removes a PDF path like any admin change, and a person who
    /// removed a path between the core's check and the write is not undone.
    pub fn from_client(&self, sent: &Tools) -> Tools {
        let mut tools = sent.clone();
        tools.pdf.folder = kept_or_removed(&self.pdf.folder, &sent.pdf.folder);
        for id in PdfTemplateId::ALL {
            tools.pdf.template_mut(id).logo = kept_or_removed(&self.pdf.template(id).logo, &sent.pdf.template(id).logo);
        }
        tools.folders = self.folders.clone();
        // The terminal is a person's alone (issue #754), in either direction.
        tools.terminal = self.terminal.clone();
        tools
    }

    /// Applies `change` to the allowed folders: a path already there (compared as a path) gets the new
    /// access or is removed with `None`; a new one is added at the end with its access, a new one with
    /// `None` changes nothing. The limits are [`Tools::check_folders`]'s, after it.
    pub fn change_folder(&mut self, change: FolderChange) {
        let at = self.folders.iter().position(|folder| Path::new(&folder.path) == Path::new(&change.path));
        match (at, change.access) {
            (Some(at), Some(access)) => self.folders[at].access = access,
            (Some(at), None) => {
                self.folders.remove(at);
            }
            (None, Some(access)) => self.folders.push(AllowedFolder { path: change.path, access }),
            (None, None) => {}
        }
    }

    /// Whether the allowed folders fit, else why not: at most [`MAX_ALLOWED_FOLDERS`], each as
    /// [`AllowedFolder::check`] wants it, no path twice (compared as a path). For every write that changes
    /// them (`set_setting allowed_folder`, `update_settings`); what is stored is not checked again, so a
    /// hand-edited file does not block changing anything else. No message repeats a path.
    pub fn check_folders(&self) -> Result<(), String> {
        if self.folders.len() > MAX_ALLOWED_FOLDERS {
            return Err(format!("at most {MAX_ALLOWED_FOLDERS} folders can be allowed"));
        }
        for (at, folder) in self.folders.iter().enumerate() {
            folder.check()?;
            if self.folders[..at].iter().any(|before| Path::new(&before.path) == Path::new(&folder.path)) {
                return Err("a folder is allowed only once; change its access instead".into());
            }
        }
        Ok(())
    }
}

/// The entries of a list as written, without those this version cannot read (an access a newer one
/// added): a damaged entry must not cost the other settings.
fn readable_entries<'de, D: Deserializer<'de>, T: serde::de::DeserializeOwned>(
    deserializer: D,
) -> Result<Vec<T>, D::Error> {
    let value = serde_json::Value::deserialize(deserializer)?;
    let entries = value.as_array().map(Vec::as_slice).unwrap_or_default();
    Ok(entries.iter().filter_map(|entry| serde_json::from_value(entry.clone()).ok()).collect())
}

/// A path as a client may store it: `None` when it sends none (removing is an admin change), else
/// the stored one (setting a path is a person's, point 9).
pub fn kept_or_removed(stored: &Option<String>, sent: &Option<String>) -> Option<String> {
    sent.as_ref().and(stored.clone())
}

/// A web search provider of the tool `web` (issue #305, `docs/assistent.md` "Werkzeug Web"). The core
/// asks the switched-on ones in [`SearchProviderId::ORDER`]; on a block, a limit or a missing key the
/// next one. Wikipedia is no fallback but asked besides.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum SearchProviderId {
    /// `searxng`: the person's own SearXNG instance (`<address>/search?format=json`,
    /// [`WebSearch::searxng`]); no key.
    Searxng,
    /// `brave`: the Brave Search API, with a key of the person's own. Its results may only be used
    /// for the answer, never stored, so the core never keeps them in its cache.
    Brave,
    /// `tavily`: the Tavily search API, with a key of the person's own.
    Tavily,
    /// `exa`: the Exa search API, with a key of the person's own.
    Exa,
    /// `mojeek`: the Mojeek search API, with a key of the person's own.
    Mojeek,
    /// `duckduckgo`: DuckDuckGo's results page (`html.duckduckgo.com`), read like a browser; no key and
    /// no official interface, so DuckDuckGo may block it at any time.
    Duckduckgo,
    /// `wikipedia`: the REST search of Wikipedia in the suite's language; no key. Asked besides the
    /// others, never instead of them.
    Wikipedia,
}

impl SearchProviderId {
    /// Every provider in the order the core asks them and the settings show them: SearXNG, Brave,
    /// Tavily, Exa, Mojeek, DuckDuckGo, Wikipedia. The first five fall back to the next on a block, a
    /// limit or a missing key; Wikipedia, last, is not part of that fallback but comes besides.
    pub const ORDER: [SearchProviderId; 7] = [
        SearchProviderId::Searxng,
        SearchProviderId::Brave,
        SearchProviderId::Tavily,
        SearchProviderId::Exa,
        SearchProviderId::Mojeek,
        SearchProviderId::Duckduckgo,
        SearchProviderId::Wikipedia,
    ];

    /// The id on the wire and in the settings: `searxng`, `brave`, `tavily`, `exa`, `mojeek`,
    /// `duckduckgo`, `wikipedia`.
    pub fn name(self) -> &'static str {
        match self {
            SearchProviderId::Searxng => "searxng",
            SearchProviderId::Brave => "brave",
            SearchProviderId::Tavily => "tavily",
            SearchProviderId::Exa => "exa",
            SearchProviderId::Mojeek => "mojeek",
            SearchProviderId::Duckduckgo => "duckduckgo",
            SearchProviderId::Wikipedia => "wikipedia",
        }
    }

    /// What people call it, the same in every language: `SearXNG`, `Brave`, `Tavily`, `Exa`,
    /// `Mojeek`, `DuckDuckGo`, `Wikipedia`.
    pub fn title(self) -> &'static str {
        match self {
            SearchProviderId::Searxng => "SearXNG",
            SearchProviderId::Brave => "Brave",
            SearchProviderId::Tavily => "Tavily",
            SearchProviderId::Exa => "Exa",
            SearchProviderId::Mojeek => "Mojeek",
            SearchProviderId::Duckduckgo => "DuckDuckGo",
            SearchProviderId::Wikipedia => "Wikipedia",
        }
    }
}

/// The value of the setting `search_provider` (`settings.set_setting`, issue #305): one provider and
/// whether it is on. Only a person switches one on (point 6 of "Was nie nach außen geht" in
/// `docs/api.md`); anyone allowed to change settings may switch one off.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SearchProviderSwitch {
    /// The provider: `searxng`, `brave`, `tavily`, `exa`, `mojeek`, `duckduckgo` or `wikipedia`.
    pub provider: SearchProviderId,
    /// `true` switches it on, `false` off.
    pub enabled: bool,
}

/// The web search of the tool `web` (issue #305): the providers a person switched on and the address of
/// their own SearXNG. Search words go only to the providers here. Keys of providers that need one are
/// never here but in the system keychain (`websearch-<id>`).
///
/// Switching a provider on and setting an address other than the stored one is a person's alone
/// (point 6 of "Was nie nach außen geht", [`WebSearch::needs_a_person`]); switching off and removing
/// the address are anyone's with admin rights in `settings`.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", default)]
pub struct WebSearch {
    /// The providers a person switched on; every other one is off, also one added later. None is on
    /// unless a person switched it on.
    #[serde(skip_serializing_if = "BTreeSet::is_empty", deserialize_with = "known_names")]
    pub providers: BTreeSet<SearchProviderId>,
    /// The base address of the person's own SearXNG (`https://search.example.org`): `http` or
    /// `https`, without query and without sign-in; it may lie in the local network. `None` until a
    /// person sets one; SearXNG is asked only with one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub searxng: Option<String>,
}

impl WebSearch {
    /// Whether `provider` is switched on.
    pub fn is_on(&self, provider: SearchProviderId) -> bool {
        self.providers.contains(&provider)
    }

    /// The providers a search can ask now, in [`SearchProviderId::ORDER`]: those switched on, SearXNG
    /// only with an address. The one rule for building the providers of a search, for whether a
    /// search is `not-connected` and for whom the question of the web's yes names. A provider without
    /// its key counts: whether it is stored needs the keychain, and the search says `auth` then.
    pub fn askable(&self) -> Vec<SearchProviderId> {
        SearchProviderId::ORDER
            .into_iter()
            .filter(|provider| self.is_on(*provider))
            .filter(|provider| *provider != SearchProviderId::Searxng || self.searxng.is_some())
            .collect()
    }

    /// Switches `provider` on or off.
    pub fn set_on(&mut self, provider: SearchProviderId, on: bool) {
        if on {
            self.providers.insert(provider);
        } else {
            self.providers.remove(&provider);
        }
    }

    /// The SearXNG address in `value`: `null` or a blank string for none, else the trimmed address,
    /// refused by [`address_problem`] with its reason (`http`/`https` with a host, no query, no
    /// fragment, no sign-in, no spaces). For `settings.set_setting searxng_address`.
    pub fn address_from(value: &serde_json::Value) -> Result<Option<String>, String> {
        let address = match value {
            serde_json::Value::Null => return Ok(None),
            serde_json::Value::String(address) => address.trim(),
            _ => return Err("that is not a SearXNG address: send a string or null".into()),
        };
        if address.is_empty() {
            return Ok(None);
        }
        match address_problem(address, false) {
            Some(why) => Err(format!("the SearXNG address is refused: {why}")),
            None => Ok(Some(address.to_string())),
        }
    }

    /// Whether the address that differs from `stored` may be used ([`WebSearch::address_from`]'s
    /// rule); an address equal to `stored`, and none, are not checked. For `settings.update_settings`,
    /// which carries these settings whole.
    pub fn check_changes(&self, stored: &WebSearch) -> Result<(), String> {
        match &self.searxng {
            Some(address) if self.searxng != stored.searxng => match address_problem(address, false) {
                Some(why) => Err(format!("the SearXNG address is refused: {why}")),
                None => Ok(()),
            },
            _ => Ok(()),
        }
    }

    /// Whether going from these settings (as stored) to `new` is a person's alone: a provider is
    /// switched on (the set grows), or an address other than the stored one is set. Switching off and
    /// removing the address are no such change. The core refuses a client's `settings.update_settings`
    /// with it.
    pub fn needs_a_person(&self, new: &WebSearch) -> bool {
        let switches_on = !new.providers.is_subset(&self.providers);
        let new_address = new.searxng.is_some() && new.searxng != self.searxng;
        switches_on || new_address
    }

    /// `sent` as a client may store it over these settings (as stored), for `settings.update_settings`:
    /// a provider stays on only when it is on in both, the address stays as stored. So a person who
    /// switched a provider off between the core's check and the write is not undone.
    pub fn from_client(&self, sent: &WebSearch) -> WebSearch {
        WebSearch {
            providers: self.providers.intersection(&sent.providers).copied().collect(),
            searxng: self.searxng.clone(),
        }
    }
}

/// `webSearch` as written, without providers this version does not know and without an address that
/// does not fit ([`WebSearch::address_from`]); the defaults (none on) when it does not read at all.
fn lenient_web_search<'de, D: Deserializer<'de>>(deserializer: D) -> Result<WebSearch, D::Error> {
    let value = serde_json::Value::deserialize(deserializer)?;
    let mut web: WebSearch = serde_json::from_value(value).unwrap_or_default();
    let address = web.searxng.take().map(serde_json::Value::String).unwrap_or_default();
    web.searxng = WebSearch::address_from(&address).ok().flatten();
    Ok(web)
}

/// Whether `path` can be a path from outside: one line of at most [`MAX_PATH_BYTES`], absolute on
/// this system.
fn absolute_path(path: &str) -> bool {
    path.len() <= MAX_PATH_BYTES && !path.chars().any(char::is_control) && Path::new(path).is_absolute()
}

/// What a click on an attachment's name in the mail window does (issue #290, setting
/// `mail_attachment_click`). The triangle beside it always offers every way.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum AttachmentClick {
    /// `"open"`: opens it with the system's program for it (the default).
    #[default]
    Open,
    /// `"downloads"`: saves it in the Downloads folder ([`MailAttachments::downloads`]).
    Downloads,
    /// `"save_as"`: asks where in the system's save dialog.
    SaveAs,
    /// `"suggested"`: saves it to the target suggested for it with certainty, else opens it. A
    /// category the model only guessed never saves by itself (decision 4 of issue #290).
    Suggested,
    /// `{"target": "<id>"}`: saves it to this save target (`mail.list_save_targets`). A target that
    /// is gone opens the file instead; removing a target sets the click back to `"open"`.
    Target(String),
}

/// What the mail window does with attachments (issue #290): the click on a name, and the folder
/// "Save to Downloads" uses. Stored in `settings.json` as `mailAttachments`.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", default)]
pub struct MailAttachments {
    /// What a click on an attachment's name does.
    pub click: AttachmentClick,
    /// The folder "Save to Downloads" saves in, an absolute path; `None` for the system's
    /// Downloads folder. Only a person sets one (point 9 of "Was nie nach außen geht", like the
    /// PDF folder); anyone allowed to change settings may remove it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub downloads: Option<String>,
}

impl MailAttachments {
    /// The Downloads folder in `value`: an absolute path, or `null` or `""` for the system's.
    /// Whether it exists is checked when a file is saved. For `settings.set_setting
    /// mail_downloads_folder`.
    pub fn downloads_from(value: &serde_json::Value) -> Result<Option<String>, String> {
        PdfSettings::folder_from(value)
    }

    /// Whether going from these settings (as stored) to `new` does what only a person may (point 9):
    /// set a Downloads folder other than the stored one. Removing it and the click are no such
    /// change. The core refuses a client's `settings.update_settings` with it.
    pub fn needs_a_person(&self, new: &MailAttachments) -> bool {
        new.downloads.is_some() && new.downloads != self.downloads
    }

    /// `sent` as a client may store it over these settings (as stored), for
    /// `settings.update_settings`: the click as sent, the Downloads folder removed when `sent`
    /// removes it and otherwise as stored ([`kept_or_removed`]). So a person who removed the folder
    /// between the core's check and the write is not undone.
    pub fn from_client(&self, sent: &MailAttachments) -> MailAttachments {
        MailAttachments { click: sent.click.clone(), downloads: kept_or_removed(&self.downloads, &sent.downloads) }
    }
}

impl Settings {
    /// Whether `component` is on (task W.1): every component is, unless a person turned it off.
    pub fn component_on(&self, component: Component) -> bool {
        !self.components_off.contains(&component)
    }

    /// Turns `component` on or off.
    pub fn set_component(&mut self, component: Component, on: bool) {
        if on {
            self.components_off.remove(&component);
        } else {
            self.components_off.insert(component);
        }
    }

    /// How the task list `list` (an id) is ordered: as stored, else grouped by due date.
    pub fn list_order(&self, list: &str) -> ListOrder {
        self.list_orders.get(list).copied().unwrap_or_default()
    }

    /// Orders the task list `list` by `order`. The default ([`ListOrder::DueDate`]) is not
    /// stored, so it removes the entry.
    pub fn set_list_order(&mut self, list: &str, order: ListOrder) {
        match order {
            ListOrder::DueDate => {
                self.list_orders.remove(list);
            }
            ListOrder::Manual => {
                self.list_orders.insert(list.to_string(), order);
            }
        }
    }
}

/// How the tasks of one list are shown (task P.3a).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ListOrder {
    /// Grouped by due date (overdue, today, later, no date): how every list starts.
    #[default]
    DueDate,
    /// In the order the user put them by hand: by `X-APPLE-SORT-ORDER`, as Nextcloud Tasks
    /// shows a list sorted manually (`torro_pim::source::manual_order`).
    Manual,
}

/// How many open tasks due today or overdue may ask for focus at once (issue #596, setting
/// `focus_slots`): a whole number from [`FocusSlots::MIN`] to [`FocusSlots::MAX`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(try_from = "u8", into = "u8")]
pub struct FocusSlots(u8);

impl FocusSlots {
    /// The fewest slots one can choose.
    pub const MIN: u8 = 1;
    /// The most slots one can choose: more would no longer be focus.
    pub const MAX: u8 = 5;
    /// Three, as the drafts show it.
    pub const DEFAULT: FocusSlots = FocusSlots(3);

    /// `n` slots, or `None` when `n` is out of range.
    pub fn new(n: u8) -> Option<FocusSlots> {
        (FocusSlots::MIN..=FocusSlots::MAX).contains(&n).then_some(FocusSlots(n))
    }

    /// The number of slots.
    pub fn get(self) -> u8 {
        self.0
    }

    /// The setting `focus_slots` from outside: a whole number in range, or why it is not one.
    pub fn from_value(value: &serde_json::Value) -> Result<FocusSlots, String> {
        value
            .as_u64()
            .and_then(|n| u8::try_from(n).ok())
            .and_then(FocusSlots::new)
            .ok_or_else(|| format!("{value} is not a number of focus slots: send a whole number from 1 to 5"))
    }

    fn is_default(&self) -> bool {
        *self == FocusSlots::DEFAULT
    }
}

impl Default for FocusSlots {
    fn default() -> FocusSlots {
        FocusSlots::DEFAULT
    }
}

impl TryFrom<u8> for FocusSlots {
    type Error = String;

    fn try_from(n: u8) -> Result<FocusSlots, String> {
        FocusSlots::new(n).ok_or_else(|| format!("{n} focus slots are out of range"))
    }
}

impl From<FocusSlots> for u8 {
    fn from(slots: FocusSlots) -> u8 {
        slots.0
    }
}

/// How long the hint after a change of mail offers "Undo" (issue #992, setting `mail_undo_seconds`):
/// whole seconds from [`UndoSeconds::MIN`] to [`UndoSeconds::MAX`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(try_from = "u8", into = "u8")]
pub struct UndoSeconds(u8);

impl UndoSeconds {
    /// The shortest: time to read the hint and press "Undo".
    pub const MIN: u8 = 5;
    /// The longest: longer, the hint covers the list for no use – Ctrl + Z goes on after it anyway.
    pub const MAX: u8 = 30;
    /// Ten seconds, as issue #992 recommends.
    pub const DEFAULT: UndoSeconds = UndoSeconds(10);

    /// `n` seconds, or `None` when `n` is out of range.
    pub fn new(n: u8) -> Option<UndoSeconds> {
        (UndoSeconds::MIN..=UndoSeconds::MAX).contains(&n).then_some(UndoSeconds(n))
    }

    /// The number of seconds.
    pub fn get(self) -> u8 {
        self.0
    }

    /// The time it stands for.
    pub fn duration(self) -> std::time::Duration {
        std::time::Duration::from_secs(u64::from(self.0))
    }

    /// The setting `mail_undo_seconds` from outside: a whole number in range, or why it is not one.
    pub fn from_value(value: &serde_json::Value) -> Result<UndoSeconds, String> {
        value
            .as_u64()
            .and_then(|n| u8::try_from(n).ok())
            .and_then(UndoSeconds::new)
            .ok_or_else(|| format!("{value} is not a time for undo: send a whole number of seconds from 5 to 30"))
    }

    fn is_default(&self) -> bool {
        *self == UndoSeconds::DEFAULT
    }
}

impl Default for UndoSeconds {
    fn default() -> UndoSeconds {
        UndoSeconds::DEFAULT
    }
}

impl TryFrom<u8> for UndoSeconds {
    type Error = String;

    fn try_from(n: u8) -> Result<UndoSeconds, String> {
        UndoSeconds::new(n).ok_or_else(|| format!("{n} seconds for undo are out of range"))
    }
}

impl From<UndoSeconds> for u8 {
    fn from(seconds: UndoSeconds) -> u8 {
        seconds.0
    }
}

/// How many days the history of postponed tasks is kept (issue #623, `docs/aufschieben.md`, setting
/// `postpone_retention`): a whole number from [`PostponeRetention::MIN`] to [`PostponeRetention::MAX`]. A
/// number outside is clamped to the nearest end, from outside as in the file, so a typo never costs the
/// whole history nor keeps it for good.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(from = "i64", into = "i64")]
pub struct PostponeRetention(u16);

impl PostponeRetention {
    /// A month: less shows no pattern over weekdays.
    pub const MIN: u16 = 30;
    /// Three years: more is keeping books.
    pub const MAX: u16 = 1095;
    /// A year, patterns over weekdays and seasons.
    pub const DEFAULT: PostponeRetention = PostponeRetention(365);

    /// `days`, clamped into [`PostponeRetention::MIN`]..=[`PostponeRetention::MAX`].
    pub fn clamped(days: i64) -> PostponeRetention {
        let days = days.clamp(i64::from(PostponeRetention::MIN), i64::from(PostponeRetention::MAX));
        PostponeRetention(u16::try_from(days).unwrap_or(PostponeRetention::MAX))
    }

    /// The number of days.
    pub fn days(self) -> u16 {
        self.0
    }

    /// The setting `postpone_retention` from outside: a whole number of days, clamped; anything else is
    /// refused.
    pub fn from_value(value: &serde_json::Value) -> Result<PostponeRetention, String> {
        let days = value.as_i64().or_else(|| value.as_u64().map(|_| i64::MAX));
        days.map(PostponeRetention::clamped).ok_or_else(|| {
            format!("{value} is not a number of days: send a whole number from 30 to 1095 (others are clamped)")
        })
    }

    fn is_default(&self) -> bool {
        *self == PostponeRetention::DEFAULT
    }
}

impl Default for PostponeRetention {
    fn default() -> PostponeRetention {
        PostponeRetention::DEFAULT
    }
}

impl From<i64> for PostponeRetention {
    fn from(days: i64) -> PostponeRetention {
        PostponeRetention::clamped(days)
    }
}

impl From<PostponeRetention> for i64 {
    fn from(retention: PostponeRetention) -> i64 {
        i64::from(retention.0)
    }
}

/// The `value` of the setting `list_order` (`settings.set_setting`, task P.3a): one task list and
/// how it is to be ordered.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListOrderEntry {
    /// Id of the task list, as `tasks.list_lists` reports it.
    pub list: String,
    /// `"due_date"` (grouped by due date, the default) or `"manual"` (by hand).
    pub order: ListOrder,
}

/// The zoom of the suite's windows: one of the steps of a browser ([`Zoom::STEPS`], 67 % to
/// 200 %). The apps scale the whole window with it (Iced `scale_factor`), so text, spacing and
/// layout grow together.
///
/// Kept as a whole percentage, so the steps compare exactly and `Settings` stays `Eq`. In JSON it
/// is the factor (`1.1` for 110 %); reading rounds any number to the nearest step
/// ([`Zoom::nearest`]), so a hand-edited file never keeps the suite from starting. Whether a
/// value sent to the core is in range is [`Zoom::from_factor`]'s check.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Zoom(u16);

impl Zoom {
    /// The steps in percent, as in Firefox and Chrome.
    pub const STEPS: [u16; 10] = [67, 75, 80, 90, 100, 110, 125, 150, 175, 200];
    /// 100 %.
    pub const DEFAULT: Zoom = Zoom(100);
    /// The smallest step (67 %).
    pub const MIN: Zoom = Zoom(Zoom::STEPS[0]);
    /// The largest step (200 %).
    pub const MAX: Zoom = Zoom(Zoom::STEPS[Zoom::STEPS.len() - 1]);

    /// The step nearest to `factor` (`1.1` → 110 %), or `None` when `factor` is not a number
    /// between 0.67 and 2.0. Compared in whole percent, so `0.666` still counts as 67 %. For
    /// values from outside (`settings.set_setting`), which are refused when out of range.
    pub fn from_factor(factor: f64) -> Option<Zoom> {
        let percent = (factor * 100.0).round();
        let range = f64::from(Zoom::MIN.0)..=f64::from(Zoom::MAX.0);
        range.contains(&percent).then(|| Zoom::nearest(factor))
    }

    /// The step nearest to `factor`; out of range it is the smallest or largest step, a value
    /// that is not a number gives [`Zoom::DEFAULT`]. Halfway between two steps the smaller wins.
    pub fn nearest(factor: f64) -> Zoom {
        if !factor.is_finite() {
            return Zoom::DEFAULT;
        }
        let percent = factor * 100.0;
        let distance = |step: u16| (f64::from(step) - percent).abs();
        let mut best = Zoom::MIN.0;
        for step in Zoom::STEPS {
            if distance(step) < distance(best) {
                best = step;
            }
        }
        Zoom(best)
    }

    /// The factor for Iced's `scale_factor` (1.1 for 110 %).
    pub fn factor(self) -> f32 {
        f32::from(self.0) / 100.0
    }

    /// The whole percentage (110), for showing it.
    pub fn percent(self) -> u16 {
        self.0
    }

    /// The next larger step; the largest stays.
    pub fn larger(self) -> Zoom {
        Zoom::STEPS.into_iter().find(|&step| step > self.0).map_or(Zoom::MAX, Zoom)
    }

    /// The next smaller step; the smallest stays.
    pub fn smaller(self) -> Zoom {
        Zoom::STEPS.into_iter().rev().find(|&step| step < self.0).map_or(Zoom::MIN, Zoom)
    }
}

impl Default for Zoom {
    fn default() -> Zoom {
        Zoom::DEFAULT
    }
}

impl Serialize for Zoom {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_f64(f64::from(self.0) / 100.0)
    }
}

impl<'de> Deserialize<'de> for Zoom {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Zoom, D::Error> {
        f64::deserialize(deserializer).map(Zoom::nearest)
    }
}

impl JsonSchema for Zoom {
    fn schema_name() -> Cow<'static, str> {
        "Zoom".into()
    }

    fn inline_schema() -> bool {
        true
    }

    fn json_schema(_generator: &mut SchemaGenerator) -> Schema {
        json_schema!({
            "type": "number",
            "minimum": 0.67,
            "maximum": 2.0,
            "description": "Zoom of every window as a factor (1.0 = 100 %), rounded to the nearest step: 0.67, 0.75, \
                            0.8, 0.9, 1.0, 1.1, 1.25, 1.5, 1.75, 2.0."
        })
    }
}

/// `settings.json` in the core's config directory; `None` without a home directory.
pub fn settings_file() -> Option<PathBuf> {
    AppPaths::for_app(AppId::WORKPLACE).map(|p| p.config.join("settings.json"))
}

/// The stored settings; defaults when there is no file or it cannot be read (task S.1).
pub fn load() -> Settings {
    match settings_file() {
        Some(path) => load_from(&path),
        None => Settings::default(),
    }
}

/// Writes the settings atomically (task S.1).
pub fn save(settings: &Settings) -> Result<(), String> {
    let path = settings_file().ok_or("no home directory, so no settings file")?;
    save_to(&path, settings)
}

/// Reads `path`. A missing file is normal (first start); any other problem is reported once
/// and the defaults are used, so a broken file never keeps the suite from starting.
fn load_from(path: &Path) -> Settings {
    let text = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(err) => {
            if err.kind() != io::ErrorKind::NotFound {
                eprintln!("torroworkplace: cannot read {}: {err}", path.display());
            }
            return Settings::default();
        }
    };
    let mut settings: Settings = serde_json::from_str(&text).unwrap_or_else(|err| {
        eprintln!("torroworkplace: ignoring {}, it is not valid settings JSON: {err}", path.display());
        Settings::default()
    });
    settings.fill_unnamed_parts(&Settings::default());
    // The AI choices of a file from before the slots (issue #325).
    settings.take_over_old_ai();
    settings
}

fn save_to(path: &Path, settings: &Settings) -> Result<(), String> {
    let dir = path.parent().ok_or_else(|| format!("{} has no directory", path.display()))?;
    fs::create_dir_all(dir).map_err(|err| format!("cannot create {}: {err}", dir.display()))?;
    let mut json = serde_json::to_string_pretty(settings).map_err(|err| err.to_string())?;
    json.push('\n');
    write_atomically(path, &json).map_err(|err| format!("cannot write {}: {err}", path.display()))
}

/// Writes to a temporary file next to `path` and renames it over `path`, so a crash never
/// leaves half a file behind. The process id keeps two writers from sharing a temporary file.
fn write_atomically(path: &Path, content: &str) -> io::Result<()> {
    let tmp = path.with_extension(format!("json.{}.tmp", std::process::id()));
    let written = write_synced(&tmp, content).and_then(|()| fs::rename(&tmp, path));
    if written.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    written
}

fn write_synced(path: &Path, content: &str) -> io::Result<()> {
    let mut file = File::create(path)?;
    file.write_all(content.as_bytes())?;
    file.sync_all()
}

#[cfg(test)]
mod tests {
    /// Issue #838: the engine is `null` or an account with a model; one that does not read is the local chain.
    #[test]
    fn a_live_engine_names_an_account_and_a_model() {
        use serde_json::json;
        let engine = LiveEngine { account: "ai:openai@api.openai.com".into(), model: "gpt-realtime-2.1".into() };
        assert_eq!(Voice::live_engine_from(&json!(null)), Ok(None));
        assert_eq!(
            Voice::live_engine_from(&json!({"account": " ai:openai@api.openai.com ", "model": "gpt-realtime-2.1"})),
            Ok(Some(engine))
        );
        for refused in [json!("openai"), json!({"account": "", "model": "x"}), json!({"account": "a"})] {
            assert!(Voice::live_engine_from(&refused).is_err(), "{refused}");
        }
        let voice: Voice =
            serde_json::from_value(json!({"liveEngine": {"account": "a", "model": "m"}})).expect("voice");
        assert_eq!(voice.live_engine, Some(LiveEngine { account: "a".into(), model: "m".into() }));
        let broken: Voice = serde_json::from_value(json!({"liveEngine": "grok"})).expect("voice");
        assert_eq!(broken.live_engine, None, "a value that does not read is this computer");
        assert!(!serde_json::to_string(&Voice::default()).expect("json").contains("liveEngine"));
    }

    /// Issue #243: the modifiers of the template keys default per system, read their names and
    /// fall back to the default when a file holds something else.
    #[test]
    fn the_template_keys_modifiers_are_read_leniently() {
        use super::{Settings, ShortcutModifiers};

        let default = if cfg!(target_os = "macos") {
            ShortcutModifiers::CtrlAlt
        } else if cfg!(target_os = "windows") {
            ShortcutModifiers::CtrlShift
        } else {
            ShortcutModifiers::SuperAlt
        };
        assert_eq!(Settings::default().workspaces.modifiers, default);
        let old: Settings = serde_json::from_str("{}").expect("old file");
        assert_eq!(old.workspaces.modifiers, default, "a file from before issue #243");
        let set: Settings =
            serde_json::from_value(serde_json::json!({"workspaces": {"modifiers": "ctrl_shift"}})).expect("chosen");
        assert_eq!(set.workspaces.modifiers, ShortcutModifiers::CtrlShift);
        let odd: Settings =
            serde_json::from_value(serde_json::json!({"workspaces": {"modifiers": "hyper"}, "zoom": 1.1}))
                .expect("odd value");
        assert_eq!(odd.workspaces.modifiers, default);
        assert_eq!(serde_json::to_value(ShortcutModifiers::SuperCtrl).expect("json"), "super_ctrl");
    }

    /// PR #259: Linux takes Super + Alt, macOS Ctrl + Option, Windows Ctrl + Shift, since Ctrl + Alt is
    /// AltGr there; any other system names the keys as Linux does.
    #[test]
    fn the_template_keys_default_per_system() {
        use super::{ShortcutModifiers, default_modifiers_on};

        assert_eq!(default_modifiers_on("linux"), ShortcutModifiers::SuperAlt);
        assert_eq!(default_modifiers_on("macos"), ShortcutModifiers::CtrlAlt);
        assert_eq!(default_modifiers_on("windows"), ShortcutModifiers::CtrlShift);
        assert_eq!(default_modifiers_on("freebsd"), ShortcutModifiers::SuperAlt);
        assert_eq!(ShortcutModifiers::default(), default_modifiers_on(std::env::consts::OS));
    }

    /// Task E12.5: the assignments are read leniently – an entry this version cannot use is
    /// dropped, the rest of the settings survive.
    #[test]
    fn assignments_are_read_leniently() {
        use crate::ai::{AiAssignment, AiFunction};

        let file = serde_json::json!({
            "aiAssignments": {
                "inbox.categorize": {
                    "function": "inbox.categorize",
                    "engine": "ai:ollama@localhost:11434",
                    "model": "nimble",
                    "enabled": true
                },
                "inbox.someday": {"function": "inbox.someday", "engine": "ai:x", "enabled": true},
                "inbox.categorize.broken": 42
            },
            "language": "german"
        });
        let settings: super::Settings = serde_json::from_value(file).expect("the file is read");
        assert_eq!(settings.language, super::Language::German, "the rest of the file survives");
        assert_eq!(settings.ai_assignments.len(), 1, "only the function this version knows");
        let kept = settings.ai_assignments.get(&AiFunction::InboxCategorize).expect("the assignment");
        assert_eq!(kept.engine.as_deref(), Some("ai:ollama@localhost:11434"));
        assert_eq!(kept.model.as_deref(), Some("nimble"));
        assert!(kept.is_ready());
        assert!(!AiAssignment::none(AiFunction::InboxCategorize).is_ready());

        // Nothing stored: no field on the wire at all.
        let empty = super::Settings::default();
        let json = serde_json::to_value(&empty).expect("json");
        assert!(json.get("aiAssignments").is_none(), "an empty map is left out");
    }

    use super::*;

    /// A directory under the system temp dir, removed again on drop. torro-core has no
    /// `tempfile` dependency, so the tests use this small helper instead.
    struct TempDir(PathBuf);

    impl TempDir {
        fn new(name: &str) -> TempDir {
            let dir = std::env::temp_dir().join(format!("torro-settings-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).expect("create temp dir");
            TempDir(dir)
        }

        fn file(&self, name: &str) -> PathBuf {
            self.0.join(name)
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    /// Task C.1: 30 days unless changed; days or "forever" from outside, anything else refused
    /// there and read as "forever" from a file, so a damaged file deletes nothing.
    #[test]
    fn the_assistant_keeps_conversations_30_days_or_as_set() {
        assert_eq!(Settings::default().assistant_retention, Retention::Days(30));
        assert_eq!(Retention::from_value(&serde_json::json!(7)), Ok(Retention::Days(7)));
        assert_eq!(Retention::from_value(&serde_json::json!("forever")), Ok(Retention::Forever));
        for refused in
            [serde_json::json!(0), serde_json::json!(3651), serde_json::json!(1.5), serde_json::json!("never")]
        {
            assert!(Retention::from_value(&refused).is_err(), "{refused}");
        }
        assert_eq!(Retention::Forever.days(), None);
        assert_eq!(Retention::Days(7).days(), Some(7));
        for retention in [Retention::Days(90), Retention::Forever] {
            let written = serde_json::to_value(retention).expect("serializes");
            assert_eq!(written, retention.to_value());
            assert_eq!(serde_json::from_value::<Retention>(written).expect("reads"), retention);
        }
        let old: Settings = serde_json::from_str("{}").expect("a file from before the assistant");
        assert_eq!(old.assistant_retention, Retention::DEFAULT);
        let edited: Settings = serde_json::from_str(r#"{"assistantRetention": -3}"#).expect("lenient");
        assert_eq!(edited.assistant_retention, Retention::Forever);
    }

    /// Issue #131, #325: the model of a slot is none unless set, checked from outside and read
    /// leniently from a file, each slot on its own.
    #[test]
    fn the_models_of_the_slots_are_checked_and_read_leniently() {
        use crate::ai::{AiSlot, SlotModel};
        use serde_json::json;
        assert!(Settings::default().ai_slots.is_empty());
        let set = SlotModel::from_value(&json!({"engine": "claude-code", "model": "opus", "effort": "high"}));
        let expected = SlotModel {
            engine: "claude-code".into(),
            model: Some("opus".into()),
            effort: Some(crate::ai::Effort::High),
        };
        assert_eq!(set, Ok(Some(expected.clone())));
        assert_eq!(SlotModel::to_value(Some(&expected))["model"], "opus");
        assert_eq!(SlotModel::to_value(None), json!(null));
        assert_eq!(SlotModel::from_value(&json!(null)), Ok(None));
        for refused in [
            json!({"engine": ""}),
            json!({"engine": "a\nb"}),
            json!({"engine": "x", "model": "a".repeat(301)}),
            json!({"engine": "x", "effort": "max"}),
            json!("claude-code"),
        ] {
            assert!(SlotModel::from_value(&refused).is_err(), "{refused}");
        }
        let mut settings = Settings::default();
        settings.ai_slots.chat = Some(expected.clone());
        let written = serde_json::to_value(&settings).expect("json");
        assert_eq!(written["aiSlots"]["chat"]["effort"], "high");
        assert!(written["aiSlots"].get("decide").is_none(), "an empty slot is left out");
        let read: Settings = serde_json::from_value(written).expect("reads");
        assert_eq!(read.ai_slots.get(AiSlot::Chat), Some(&expected));
        let damaged: Settings =
            serde_json::from_str(r#"{"aiSlots": {"chat": 7, "decide": {"engine": "ai:x"}}, "zoom": 1.1}"#)
                .expect("lenient");
        assert_eq!(damaged.ai_slots.chat, None, "a slot that does not read is empty");
        assert_eq!(damaged.ai_slots.decide.map(|chosen| chosen.engine).as_deref(), Some("ai:x"), "the other stays");
        let wrong: Settings = serde_json::from_str(r#"{"aiSlots": [1], "zoom": 1.1}"#).expect("lenient");
        assert!(wrong.ai_slots.is_empty());
        assert!(serde_json::to_value(Settings::default()).expect("json").get("aiSlots").is_none());
    }

    /// Issue #325: a file from before the slots is taken over when it loads – `assistantDefault`
    /// as the slot Chat, the assignment of `inbox.categorize` that is on as the slot Sorting (and
    /// no exception any more) – and `assistantDefault` is never written again. Issue #664: taken
    /// over once only, also when the file comes from a version with `decideMailToCloud`.
    #[test]
    fn a_file_from_before_the_slots_is_taken_over_when_it_loads() {
        use crate::ai::{AiFunction, AiSlot, Effort};
        let dir = TempDir::new("take-over-ai");
        let path = dir.file("settings.json");
        let load = |json: &str| {
            fs::write(&path, json).expect("write");
            load_from(&path)
        };
        let on = r#"{"function": "inbox.categorize", "engine": "ai:ollama@localhost:11434", "model": "nimble", "enabled": true}"#;
        let old = format!(
            r#"{{"assistantDefault": {{"engine": "claude-code", "model": "opus", "effort": "high"}},
                "mailToCloud": true, "aiAssignments": {{"inbox.categorize": {on}}}}}"#
        );
        let read = load(&old);
        let chat = read.ai_slots.get(AiSlot::Chat).expect("the default became the chat");
        assert_eq!(
            (chat.engine.as_str(), chat.model.as_deref(), chat.effort),
            ("claude-code", Some("opus"), Some(Effort::High))
        );
        let decide = read.ai_slots.get(AiSlot::Decide).expect("the assignment became the slot");
        assert_eq!((decide.engine.as_str(), decide.model.as_deref()), ("ai:ollama@localhost:11434", Some("nimble")));
        assert!(!read.ai_assignments.contains_key(&AiFunction::InboxCategorize), "no exception any more");
        assert_eq!(read.legacy_assistant_default, None);
        assert!(read.ai_slots_taken);

        let written = serde_json::to_value(&read).expect("json");
        assert!(written.get("assistantDefault").is_none(), "never written again");
        assert!(written.get("mailToCloud").is_none() && written.get("decideMailToCloud").is_none(), "#664");
        assert_eq!(written["aiSlotsTaken"], serde_json::json!(true));
        assert_eq!(load(&written.to_string()), read, "taken over once: the new file reads as it is");

        // Switched off, the assignment stays and so sorting stays off.
        let off = on.replace(r#""enabled": true"#, r#""enabled": false"#);
        let read = load(&format!(r#"{{"mailToCloud": true, "aiAssignments": {{"inbox.categorize": {off}}}}}"#));
        assert!(read.ai_slots.is_empty());
        assert!(!read.ai_assignments[&AiFunction::InboxCategorize].enabled, "kept, still off");

        // A file of a version with the slots but before #664 has `decideMailToCloud`: its assignment
        // of `inbox.categorize` is an exception set later, not taken over.
        let read = load(&format!(r#"{{"decideMailToCloud": false, "aiAssignments": {{"inbox.categorize": {on}}}}}"#));
        assert!(read.ai_slots.is_empty() && read.ai_assignments.contains_key(&AiFunction::InboxCategorize));
        assert!(read.ai_slots_taken && read.legacy_decide_mail_to_cloud.is_none());
        let written = serde_json::to_value(&read).expect("json");
        assert!(written.get("decideMailToCloud").is_none(), "never written again");
        assert_eq!(load(&written.to_string()), read, "and not taken over at the next load either");
    }

    /// Issue #325: a file without old AI values reads as it would without the takeover, and one this
    /// version wrote keeps an assignment of `inbox.categorize` as the exception it is.
    #[test]
    fn a_file_without_old_ai_values_stays_as_it_is() {
        use crate::ai::AiFunction;
        let dir = TempDir::new("no-old-ai");
        let path = dir.file("settings.json");
        fs::write(&path, "{}").expect("write");
        assert_eq!(load_from(&path), Settings::default());

        let mut written = Settings::default();
        written.ai_slots.decide = Some(crate::ai::SlotModel { engine: "ai:a".into(), model: None, effort: None });
        let exception = crate::ai::AiAssignment {
            engine: Some("ai:b".into()),
            model: Some("nimble".into()),
            enabled: true,
            ..crate::ai::AiAssignment::none(AiFunction::InboxCategorize)
        };
        written.ai_assignments.insert(AiFunction::InboxCategorize, exception);
        fs::write(&path, serde_json::to_string(&written).expect("json")).expect("write");
        assert_eq!(load_from(&path), written, "a file of this version is not taken over again");
    }

    /// Issues #749 and #762: a file from before the choice recognizes with Whisper turbo, both names
    /// read, and the paths of whisper.cpp and Piper of earlier versions are passed over.
    #[test]
    fn the_recognizer_is_whisper_unless_parakeet_is_chosen() {
        let old: Settings = serde_json::from_str(
            r#"{"voice": {"enabled": true, "sttModel": "/m/ggml-base.bin", "voice": "/v/thorsten.onnx"}}"#,
        )
        .expect("a file from before the choice");
        assert_eq!(old.voice.recognizer, Recognizer::Whisper);
        assert!(old.voice.enabled, "the rest still reads");
        let chosen: Voice = serde_json::from_str(r#"{"recognizer": "parakeet"}"#).expect("parakeet reads");
        assert_eq!(chosen.recognizer, Recognizer::Parakeet);
        assert_eq!(serde_json::to_value(Recognizer::Whisper).expect("json"), serde_json::json!("whisper"));
        assert_eq!(Recognizer::Parakeet.model(), crate::voice_models::PARAKEET);
        assert_eq!(Recognizer::Whisper.model(), crate::voice_models::WHISPER_TURBO);
    }

    /// Issue #762, decision 4: Whisper listens for the language of the suite unless one is chosen;
    /// "auto" and Whisper's codes are taken, anything else is refused.
    #[test]
    fn the_speech_language_follows_the_suite_unless_chosen() {
        use serde_json::json;
        let suite = match crate::i18n::lang() {
            crate::i18n::Lang::De => "de",
            crate::i18n::Lang::En => "en",
        };
        assert_eq!(Voice::default().language_or_default(), suite);
        let chosen = Voice { language: Some("fr".into()), ..Voice::default() };
        assert_eq!(chosen.language_or_default(), "fr");
        let gone = Voice { language: Some("klingon".into()), ..Voice::default() };
        assert_eq!(gone.language_or_default(), suite, "a code that does not read falls back");
        assert_eq!(Voice::speech_language_from(&json!("Auto")), Ok(Some("auto".into())));
        assert_eq!(Voice::speech_language_from(&json!(" EN ")), Ok(Some("en".into())));
        assert_eq!(Voice::speech_language_from(&json!(null)), Ok(None));
        assert_eq!(Voice::speech_language_from(&json!("")), Ok(None));
        for refused in [json!("english"), json!("xx"), json!(1), json!(["de"])] {
            assert!(Voice::speech_language_from(&refused).is_err(), "{refused}");
        }
    }

    /// Issue #831: an old file starts a new conversation "Voice" after 30 minutes; the pause takes
    /// minutes in its range, rounded to 15, and 0 means never.
    #[test]
    fn the_pause_before_a_new_voice_conversation_reads_and_is_checked() {
        use serde_json::json;
        let old: Voice = serde_json::from_str(r#"{"pocketVoice": "marius"}"#).expect("a file from before #831");
        assert_eq!(old.new_after_or_default(), 30);
        assert!(!serde_json::to_string(&Voice::default()).expect("json").contains("newAfter"));
        assert_eq!(Voice { new_after: Some(0), ..Voice::default() }.new_after_or_default(), 0, "never");
        assert_eq!(Voice { new_after: Some(17), ..Voice::default() }.new_after_or_default(), 30, "off the steps");
        assert_eq!(Voice::new_after_from(&json!(0)), Ok(Some(0)));
        assert_eq!(Voice::new_after_from(&json!(240)), Ok(Some(240)));
        assert_eq!(Voice::new_after_from(&json!(20)), Ok(Some(15)));
        assert_eq!(Voice::new_after_from(&json!(null)), Ok(None));
        for refused in [json!(241), json!(-15), json!("30")] {
            assert!(Voice::new_after_from(&refused).is_err(), "{refused}");
        }
    }

    /// Issue #836: an old file ends sentences after 500 ms, 2 s and holds 15 s; the three take numbers in
    /// their range, rounded to the step.
    #[test]
    fn the_pauses_of_the_end_of_a_sentence_read_and_are_checked() {
        use serde_json::json;
        let old: Voice = serde_json::from_str(r#"{"pocketVoice": "marius"}"#).expect("a file from before #836");
        assert_eq!((old.pause_done_or_default(), old.pause_open_or_default(), old.hold_or_default()), (500, 2000, 15));
        let written = serde_json::to_string(&Voice::default()).expect("json");
        assert!(!written.contains("pauseDone") && !written.contains("hold"), "{written}");
        let chosen = Voice { pause_done: Some(800), pause_open: Some(3500), hold: Some(30), ..Voice::default() };
        assert_eq!(
            (chosen.pause_done_or_default(), chosen.pause_open_or_default(), chosen.hold_or_default()),
            (800, 3500, 30)
        );
        let off = Voice { pause_done: Some(350), pause_open: Some(900), hold: Some(7), ..Voice::default() };
        assert_eq!((off.pause_done_or_default(), off.pause_open_or_default(), off.hold_or_default()), (500, 2000, 15));
        assert_eq!(Voice::pause_done_from(&json!(340)), Ok(Some(300)));
        assert_eq!(Voice::pause_done_from(&json!(1500)), Ok(Some(1500)));
        assert_eq!(Voice::pause_open_from(&json!(2300)), Ok(Some(2500)));
        assert_eq!(Voice::hold_from(&json!(12)), Ok(Some(10)));
        assert_eq!(Voice::hold_from(&json!(null)), Ok(None));
        for refused in [json!(200), json!(1600), json!("500")] {
            assert!(Voice::pause_done_from(&refused).is_err(), "{refused}");
        }
        assert!(Voice::pause_open_from(&json!(500)).is_err());
        assert!(Voice::hold_from(&json!(60)).is_err());
    }

    /// Issue #782: an old file speaks as before; speed and pause take numbers in their range,
    /// rounded to the step; the speaking style is one short line and never repeated in a refusal.
    #[test]
    fn the_delivery_reads_with_defaults_and_is_checked() {
        use serde_json::json;
        let old: Voice = serde_json::from_str(r#"{"pocketVoice": "marius"}"#).expect("a file from before #782");
        assert_eq!((old.pocket_speed_or_default(), old.pocket_pause_or_default()), (100, 0));
        assert_eq!(old.openai_style_or_none(), None);
        assert!(!serde_json::to_string(&Voice::default()).expect("json").contains("pocketSpeed"));
        let odd = Voice { pocket_speed: Some(73), pocket_pause: Some(5000), ..Voice::default() };
        assert_eq!((odd.pocket_speed_or_default(), odd.pocket_pause_or_default()), (100, 0), "off the steps");

        assert_eq!(Voice::pocket_speed_from(&json!(70)), Ok(Some(70)));
        assert_eq!(Voice::pocket_speed_from(&json!(150)), Ok(Some(150)));
        assert_eq!(Voice::pocket_speed_from(&json!(124)), Ok(Some(120)));
        assert_eq!(Voice::pocket_speed_from(&json!(125.5)), Ok(Some(130)));
        assert_eq!(Voice::pocket_speed_from(&json!(null)), Ok(None));
        for refused in [json!(69), json!(151), json!("100"), json!(-1)] {
            assert!(Voice::pocket_speed_from(&refused).is_err(), "{refused}");
        }
        assert_eq!(Voice::pocket_pause_from(&json!(0)), Ok(Some(0)));
        assert_eq!(Voice::pocket_pause_from(&json!(1000)), Ok(Some(1000)));
        assert_eq!(Voice::pocket_pause_from(&json!(400)), Ok(Some(500)));
        for refused in [json!(1001), json!(-250), json!(true)] {
            assert!(Voice::pocket_pause_from(&refused).is_err(), "{refused}");
        }

        assert_eq!(Voice::openai_style_from(&json!("  calm, slow ")), Ok(Some("calm, slow".into())));
        assert_eq!(Voice::openai_style_from(&json!("")), Ok(None));
        assert_eq!(Voice::openai_style_from(&json!(null)), Ok(None));
        let long = "a".repeat(MAX_STYLE_CHARS + 1);
        for refused in [json!("secret\nline"), json!(long), json!(3)] {
            let message = Voice::openai_style_from(&refused).expect_err("refused");
            assert!(!message.contains("secret"), "the refusal never repeats the text: {message}");
        }
    }

    /// Task C.9: voice is off unless switched on, answers are spoken unless turned off, and the
    /// values from outside are checked.
    #[test]
    fn voice_is_off_and_checked_from_outside() {
        use serde_json::json;
        let old: Settings = serde_json::from_str("{}").expect("a file from before voice");
        assert_eq!(old.voice, Voice::default());
        assert!(!old.voice.enabled && old.voice.speak_answers);
        assert_eq!(old.voice.wake_word, WAKE_WORD);
        let partial: Settings = serde_json::from_str(r#"{"voice": {"enabled": true}}"#).expect("reads");
        assert!(partial.voice.enabled && partial.voice.speak_answers);
        assert!(old.voice.announce && partial.voice.announce, "issue #837: on for files from before");

        assert_eq!(Voice::wake_word_from(&json!("Hey  Torro")), Ok(WAKE_WORD.to_string()));
        assert!(Voice::wake_word_from(&json!("hey jarvis")).is_err(), "fixed for now");
        assert!(Voice::wake_word_from(&json!(true)).is_err());

        assert_eq!(Voice::microphone_from(&json!(null)), Ok(None));
        assert_eq!(Voice::microphone_from(&json!("default")), Ok(None));
        assert_eq!(Voice::microphone_from(&json!(" USB mic ")), Ok(Some("USB mic".into())));
        for refused in [json!("-D hw:0"), json!("two\nlines"), json!(7), json!("m".repeat(201))] {
            assert!(Voice::microphone_from(&refused).is_err(), "{refused}");
        }
    }

    /// Issue #745: reading aloud is off, the provider is the core's choice and the voices are the
    /// recommended ones until a person chooses; a provider of a newer version reads as that choice.
    #[test]
    fn reading_aloud_starts_off_with_the_recommended_voices() {
        use serde_json::json;
        let old: Voice = serde_json::from_str("{}").expect("json");
        assert!(!old.read_aloud && old.speech_provider.is_none());
        assert_eq!((old.pocket_voice_or_default(), old.openai_voice_or_default()), ("alba", "marin"));
        let newer: Voice = serde_json::from_str(r#"{"speechProvider": "grok", "readAloud": true}"#).expect("json");
        assert_eq!((newer.speech_provider, newer.read_aloud), (None, true), "the rest still reads");
        let chosen: Voice =
            serde_json::from_str(r#"{"speechProvider": "openai", "openaiVoice": "cedar"}"#).expect("json");
        assert_eq!((chosen.speech_provider, chosen.openai_voice_or_default()), (Some(SpeechProvider::OpenAi), "cedar"));
        assert_eq!(serde_json::to_value(SpeechProvider::OpenAi).expect("json"), json!("openai"));

        assert_eq!(Voice::speech_provider_from(&json!("pocket")), Ok(Some(SpeechProvider::Pocket)));
        // Piper is gone (#762): a file with it reads as the core's choice.
        assert!(Voice::speech_provider_from(&json!("piper")).is_err());
        let old: Voice = serde_json::from_value(json!({"speechProvider": "piper"})).expect("json");
        assert_eq!(old.speech_provider, None);
        // Qwen3-TTS only where it is built (#764); elsewhere a file with it reads with Pocket TTS, but the
        // choice and the voice stay in the file for a build with it.
        let qwen: Voice =
            serde_json::from_value(json!({"speechProvider": "qwen", "qwenVoice": "calm_man"})).expect("json");
        assert_eq!(qwen.qwen_voice_or_default(), "calm_man", "the voice is kept in every build");
        assert_eq!(qwen.speech_provider, Some(SpeechProvider::Qwen), "the choice is kept in every build");
        let written = serde_json::to_value(&qwen).expect("json");
        assert_eq!(
            (written["speechProvider"].as_str(), written["qwenVoice"].as_str()),
            (Some("qwen"), Some("calm_man"))
        );
        if QWEN_BUILT {
            assert_eq!(Voice::speech_provider_from(&json!("qwen")), Ok(Some(SpeechProvider::Qwen)));
            assert_eq!(qwen.speech_provider_here(), Some(SpeechProvider::Qwen));
            assert_eq!(qwen.local_voice_or_default(qwen.speech_provider_here()), "calm_man");
        } else {
            assert_eq!(Voice::speech_provider_from(&json!("qwen")), Err("this build has no Qwen3-TTS".into()));
            assert_eq!(qwen.speech_provider_here(), None);
            assert_eq!(qwen.local_voice_or_default(qwen.speech_provider_here()), POCKET_RECOMMENDED);
        }
        assert_eq!(
            SpeechProvider::ALL.into_iter().filter(|provider| provider.built()).count(),
            2 + usize::from(QWEN_BUILT)
        );
        assert_eq!(Voice::default().qwen_voice_or_default(), QWEN_RECOMMENDED);
        assert_eq!(Voice::speech_voice_from(&json!("Calm_Man"), &QWEN_VOICES), Ok(Some("calm_man".into())));
        assert!(Voice::speech_voice_from(&json!("alba"), &QWEN_VOICES).is_err(), "not a Qwen voice");
        assert_eq!(Voice::speech_provider_from(&json!(null)), Ok(None));
        assert_eq!(Voice::speech_provider_from(&json!("")), Ok(None));
        for refused in [json!("grok"), json!(1), json!({"provider": "pocket"})] {
            assert!(Voice::speech_provider_from(&refused).is_err(), "{refused}");
        }
        assert_eq!(Voice::speech_voice_from(&json!("Marin"), &OPENAI_VOICES), Ok(Some("marin".into())));
        assert_eq!(Voice::speech_voice_from(&json!(null), &POCKET_VOICES), Ok(None));
        assert_eq!(Voice::speech_voice_from(&json!("Fantine"), &POCKET_VOICES), Ok(Some("fantine".into())));
        assert!(Voice::speech_voice_from(&json!("marin"), &POCKET_VOICES).is_err(), "not a Pocket voice");
        assert!(Voice::speech_voice_from(&json!("cosette"), &POCKET_VOICES).is_err(), "non-commercial only");
        assert!(Voice::speech_voice_from(&json!(true), &POCKET_VOICES).is_err());
        let unknown = Voice { pocket_voice: Some("gone".into()), ..Voice::default() };
        assert_eq!(unknown.pocket_voice_or_default(), POCKET_RECOMMENDED, "a voice no longer shipped falls back");
    }

    /// Task M9.5: mail shows as HTML in the suite's colours unless set otherwise; the values are
    /// lowercase words, and a file from before them, or with a value that does not read, keeps
    /// the defaults and the other settings.
    #[test]
    fn mail_shows_as_html_in_the_apps_colours_unless_set() {
        let defaults = Settings::default();
        assert_eq!((defaults.mail_view, defaults.mail_appearance), (MailFormat::Html, MailAppearance::App));
        let written = serde_json::to_value(&defaults).expect("json");
        assert_eq!(
            (&written["mailView"], &written["mailAppearance"]),
            (&serde_json::json!("html"), &serde_json::json!("app"))
        );
        for (format, word) in [(MailFormat::Html, "html"), (MailFormat::Text, "text")] {
            assert_eq!(serde_json::to_value(format).expect("json"), serde_json::json!(word));
        }
        for (appearance, word) in
            [(MailAppearance::App, "app"), (MailAppearance::Light, "light"), (MailAppearance::Dark, "dark")]
        {
            assert_eq!(serde_json::to_value(appearance).expect("json"), serde_json::json!(word));
        }
        let set: Settings = serde_json::from_str(r#"{"mailView": "text", "mailAppearance": "dark"}"#).expect("reads");
        assert_eq!((set.mail_view, set.mail_appearance), (MailFormat::Text, MailAppearance::Dark));
        let old: Settings = serde_json::from_str(r#"{"language": "german"}"#).expect("a file from before");
        assert_eq!((old.mail_view, old.mail_appearance), (MailFormat::Html, MailAppearance::App));
        let damaged: Settings =
            serde_json::from_str(r#"{"mailView": "rich", "mailAppearance": 3, "zoom": 1.1}"#).expect("lenient");
        assert_eq!((damaged.mail_view, damaged.mail_appearance), (MailFormat::Html, MailAppearance::App));
        assert_eq!(damaged.zoom.percent(), 110, "the other settings still read");
    }

    /// Issue #460: the compose window writes on light paper unless the person chose dark; a file
    /// from before, or a value that does not read, keeps light and the other settings.
    #[test]
    fn the_compose_paper_is_light_unless_set() {
        assert_eq!(Settings::default().compose_paper, ComposePaper::Light);
        let written = serde_json::to_value(Settings::default()).expect("json");
        assert_eq!(written["composePaper"], serde_json::json!("light"));
        for (paper, word) in [(ComposePaper::Light, "light"), (ComposePaper::Dark, "dark")] {
            assert_eq!(serde_json::to_value(paper).expect("json"), serde_json::json!(word));
        }
        let set: Settings = serde_json::from_str(r#"{"composePaper": "dark"}"#).expect("reads");
        assert_eq!(set.compose_paper, ComposePaper::Dark);
        let old: Settings = serde_json::from_str(r#"{"language": "german"}"#).expect("a file from before");
        assert_eq!(old.compose_paper, ComposePaper::Light);
        let damaged: Settings = serde_json::from_str(r#"{"composePaper": "sepia", "zoom": 1.1}"#).expect("lenient");
        assert_eq!((damaged.compose_paper, damaged.zoom.percent()), (ComposePaper::Light, 110));
    }

    #[test]
    fn missing_file_loads_defaults() {
        let dir = TempDir::new("missing");
        assert_eq!(load_from(&dir.file("settings.json")), Settings::default());
    }

    #[test]
    fn invalid_json_loads_defaults() {
        let dir = TempDir::new("invalid");
        let path = dir.file("settings.json");
        fs::write(&path, "{ not json").expect("write");
        assert_eq!(load_from(&path), Settings::default());
    }

    #[test]
    fn valid_file_loads_its_values() {
        let dir = TempDir::new("valid");
        let path = dir.file("settings.json");
        fs::write(
            &path,
            r#"{"language":"german","appearance":"dark","startAtLogin":true,"hiddenCollections":["work"]}"#,
        )
        .expect("write");
        let expected = Settings {
            language: Language::German,
            appearance: Appearance::Dark,
            start_at_login: true,
            hidden_collections: vec!["work".into()],
            zoom: Zoom::DEFAULT,
            night: Night::DEFAULT,
            working_hours: WorkingHours::DEFAULT,
            list_orders: BTreeMap::new(),
            focus_slots: FocusSlots::DEFAULT,
            postpone_stats: false,
            postpone_retention: PostponeRetention::DEFAULT,
            quiet_when_busy: true,
            contacts_show_hidden_books: false,
            presence_heartbeat: false,
            chat_ring: true,
            design: "torro".into(),
            font: "torro".into(),
            color_scheme: "torro".into(),
            assistant_retention: Retention::DEFAULT,
            voice: Voice::default(),
            ai_slots: crate::ai::AiSlots::default(),
            legacy_assistant_default: None,
            setup: Setup::default(),
            components_off: BTreeSet::new(),
            mail_view: MailFormat::Html,
            mail_appearance: MailAppearance::App,
            compose_paper: ComposePaper::Light,
            mail_sender: None,
            mail_attachments: MailAttachments::default(),
            legacy_decide_mail_to_cloud: None,
            ai_slots_taken: true,
            mail_contacts_personal: true,
            mail_sender_logos: true,
            mail_undo_seconds: UndoSeconds::DEFAULT,
            reminders: Reminders::default(),
            maps: Maps::default(),
            ai_assignments: BTreeMap::new(),
            hidden_categories: Vec::new(),
            mail_actions_off: BTreeSet::new(),
            tools: Tools::default(),
            web_search: WebSearch::default(),
            workspaces: WorkspaceSettings::default(),
            privacy: crate::privacy::Privacy::default(),
            preview_providers: None,
        };
        assert_eq!(load_from(&path), expected);
    }

    /// Issue #290: a file from before attachments could be saved opens them on a click and saves to
    /// the system's Downloads; the setting travels in camelCase with snake_case values.
    #[test]
    fn mail_attachments_load_without_the_field_and_round_trip() {
        let dir = TempDir::new("mail-attachments");
        let path = dir.file("settings.json");
        fs::write(&path, r#"{"language":"german"}"#).expect("write");
        assert_eq!(load_from(&path).mail_attachments, MailAttachments::default());
        assert_eq!(MailAttachments::default().click, AttachmentClick::Open);
        fs::write(&path, r#"{"mailAttachments":{"click":42}}"#).expect("write");
        assert_eq!(load_from(&path).mail_attachments, MailAttachments::default(), "read leniently");

        for (click, wire) in [
            (AttachmentClick::Open, serde_json::json!("open")),
            (AttachmentClick::Downloads, serde_json::json!("downloads")),
            (AttachmentClick::SaveAs, serde_json::json!("save_as")),
            (AttachmentClick::Suggested, serde_json::json!("suggested")),
            (AttachmentClick::Target("0a1b2c3d".into()), serde_json::json!({"target": "0a1b2c3d"})),
        ] {
            assert_eq!(serde_json::to_value(&click).expect("writes"), wire);
            assert_eq!(serde_json::from_value::<AttachmentClick>(wire).expect("reads"), click);
        }
        let set = MailAttachments { click: AttachmentClick::SaveAs, downloads: Some("/Users/anna/Ablage".into()) };
        let json = serde_json::to_value(&set).expect("writes");
        assert_eq!(json, serde_json::json!({"click": "save_as", "downloads": "/Users/anna/Ablage"}));
        assert_eq!(serde_json::from_value::<MailAttachments>(json).expect("reads"), set);
        let settings = Settings { mail_attachments: set.clone(), ..Settings::default() };
        let text = serde_json::to_string(&settings).expect("writes");
        assert!(text.contains(r#""mailAttachments":{"click":"save_as""#), "{text}");
        assert_eq!(serde_json::from_str::<Settings>(&text).expect("reads").mail_attachments, set);
    }

    /// Issue #290, point 9: only a person sets the Downloads folder; a client keeps or removes it and
    /// chooses the click freely.
    #[test]
    fn only_people_set_the_downloads_folder() {
        let folder = |path: Option<&str>| MailAttachments { downloads: path.map(str::to_string), ..Default::default() };
        let stored = folder(Some("/Users/anna/Ablage"));
        assert!(stored.needs_a_person(&folder(Some("/Users/anna/Dropbox"))));
        assert!(folder(None).needs_a_person(&stored));
        assert!(!stored.needs_a_person(&stored) && !stored.needs_a_person(&folder(None)));
        let clicked = MailAttachments { click: AttachmentClick::Downloads, ..stored.clone() };
        assert!(!stored.needs_a_person(&clicked), "the click is an ordinary change");

        let sent = MailAttachments { click: AttachmentClick::Suggested, downloads: Some("/Users/anna/Dropbox".into()) };
        let kept = stored.from_client(&sent);
        assert_eq!(kept, MailAttachments { click: AttachmentClick::Suggested, downloads: stored.downloads.clone() });
        assert_eq!(stored.from_client(&folder(None)).downloads, None, "removing is allowed");
        assert_eq!(folder(None).from_client(&sent).downloads, None, "never set anew");

        let value = |value| MailAttachments::downloads_from(&value);
        assert_eq!(value(serde_json::json!(null)), Ok(None));
        assert_eq!(value(serde_json::json!("")), Ok(None));
        assert!(value(serde_json::json!("Downloads")).is_err(), "absolute only");
        assert!(value(serde_json::json!(3)).is_err());
    }

    /// Issues #664, #665, #666: a file with the switches and rules that are gone (`mailToCloud`,
    /// `decideMailToCloud`, `allowApiKeys`, `allowMcp`, `tools.enabled`) still loads, and they are
    /// never written again.
    #[test]
    fn a_file_with_the_old_switches_still_loads() {
        let dir = TempDir::new("old-switches");
        let path = dir.file("settings.json");
        fs::write(
            &path,
            r#"{"language":"german","mailToCloud":true,"decideMailToCloud":true,"allowApiKeys":false,
                "allowMcp":false,"tools":{"enabled":["pdf","web"],"folders":[{"path":"/home/a","access":"read"}]}}"#,
        )
        .expect("write");
        let read = load_from(&path);
        assert_eq!(read.language, Language::German, "the rest of the file is read");
        assert_eq!(read.tools.folders.len(), 1);
        let written = serde_json::to_value(&read).expect("json");
        for gone in ["mailToCloud", "decideMailToCloud", "allowApiKeys", "allowMcp"] {
            assert!(written.get(gone).is_none(), "{gone} is never written again: {written}");
        }
        assert!(written["tools"].get("enabled").is_none(), "{written}");
    }

    #[test]
    fn undo_seconds_are_ten_and_only_from_five_to_thirty() {
        assert_eq!(Settings::default().mail_undo_seconds.get(), 10);
        assert_eq!(UndoSeconds::new(4), None);
        assert_eq!(UndoSeconds::new(31), None);
        assert_eq!(UndoSeconds::from_value(&serde_json::json!(30)).map(UndoSeconds::get), Ok(30));
        assert!(UndoSeconds::from_value(&serde_json::json!("10")).is_err(), "a number only");
        let read = |text: &str| serde_json::from_str::<Settings>(text).expect("settings").mail_undo_seconds.get();
        assert_eq!(read(r#"{"mailUndoSeconds": 99}"#), 10, "out of range reads as the default");
        assert_eq!(read(r#"{"mailUndoSeconds": 15}"#), 15);
    }

    #[test]
    fn postpone_retention_is_a_year_and_clamped_into_its_span() {
        assert_eq!(Settings::default().postpone_retention.days(), 365);
        assert_eq!(PostponeRetention::clamped(5).days(), PostponeRetention::MIN);
        assert_eq!(PostponeRetention::clamped(-3).days(), PostponeRetention::MIN);
        assert_eq!(PostponeRetention::clamped(5000).days(), PostponeRetention::MAX);
        assert_eq!(PostponeRetention::clamped(90).days(), 90);
        let value = |v: serde_json::Value| PostponeRetention::from_value(&v).map(PostponeRetention::days);
        assert_eq!(value(serde_json::json!(10)), Ok(30));
        assert_eq!(value(serde_json::json!(u64::MAX)), Ok(1095));
        assert!(value(serde_json::json!(90.5)).is_err(), "whole days only");
        assert!(value(serde_json::json!("a year")).is_err());
        // The file clamps as well, and a value that does not read is the default.
        let read = |text: &str| serde_json::from_str::<Settings>(text).expect("settings").postpone_retention.days();
        assert_eq!(read(r#"{"postponeRetention": 4000}"#), 1095);
        assert_eq!(read(r#"{"postponeRetention": "long"}"#), 365);
        assert_eq!(read("{}"), 365);
        let written = serde_json::to_value(Settings::default()).expect("written");
        assert!(written.get("postponeRetention").is_none(), "the default is not written");
    }

    #[test]
    fn quiet_when_busy_is_on_unless_turned_off() {
        let dir = TempDir::new("quiet");
        let path = dir.file("settings.json");
        assert!(Settings::default().quiet_when_busy);
        fs::write(&path, r#"{"language":"german"}"#).expect("write");
        assert!(load_from(&path).quiet_when_busy, "a file from before the setting keeps quiet on");
        fs::write(&path, r#"{"quietWhenBusy":false}"#).expect("write");
        assert!(!load_from(&path).quiet_when_busy);
    }

    #[test]
    fn components_are_on_unless_turned_off() {
        let dir = TempDir::new("components");
        let path = dir.file("settings.json");
        fs::write(&path, r#"{"language":"german"}"#).expect("write");
        let before = load_from(&path);
        assert!(Component::ALL.iter().all(|c| before.component_on(*c)), "a file from before has all on");

        let mut settings = Settings::default();
        settings.set_component(Component::Mail, false);
        settings.set_component(Component::Mail, false);
        assert!(!settings.component_on(Component::Mail) && settings.component_on(Component::Tasks));
        let json = serde_json::to_value(&settings).expect("json");
        assert_eq!(json["componentsOff"], serde_json::json!(["mail"]), "only the ones off, once");
        settings.set_component(Component::Mail, true);
        assert!(serde_json::to_value(&settings).expect("json").get("componentsOff").is_none());
    }

    #[test]
    fn unknown_components_and_a_damaged_setup_do_not_cost_the_file() {
        let dir = TempDir::new("setup-lenient");
        let path = dir.file("settings.json");
        let written = r#"{"language":"german","componentsOff":["mail","whiteboard",3],"setup":{"state":"later"}}"#;
        fs::write(&path, written).expect("write");
        let settings = load_from(&path);
        assert_eq!(settings.language, Language::German, "the rest of the file is kept");
        assert_eq!(settings.components_off, BTreeSet::from([Component::Mail]));
        assert_eq!(settings.setup, Setup::default());
    }

    #[test]
    fn setup_records_the_version_it_was_finished_or_put_off_with() {
        let pending = Setup::default();
        assert_eq!((pending.state, pending.version), (SetupState::Pending, 0));
        assert!(!pending.has_new_steps(), "a setup never run is new as a whole");
        let done = pending.moved_to(SetupState::Done);
        assert_eq!(done, Setup { state: SetupState::Done, version: Setup::VERSION });
        assert!(!done.has_new_steps());
        let again = done.moved_to(SetupState::Pending);
        assert_eq!(again.version, Setup::VERSION, "running it again keeps the version of the last run");
        let old = Setup { state: SetupState::Skipped, version: 0 };
        assert!(old.has_new_steps());
        assert_eq!(old.moved_to(SetupState::Skipped).version, Setup::VERSION);
        // Task WEB.7: whoever finished the setup before the step "Web search" has a step to see.
        let before_web = Setup { state: SetupState::Done, version: 1 };
        assert!(before_web.has_new_steps(), "version 1 had no web search");
        assert!(!before_web.moved_to(SetupState::Done).has_new_steps());
        // Issue #303: and whoever finished it before the step Documents.
        assert_eq!(Setup::VERSION, 4);
        let before_documents = Setup { state: SetupState::Done, version: 2 };
        assert!(before_documents.has_new_steps(), "version 2 had no step Documents");
    }

    #[test]
    fn the_design_is_the_standard_unless_one_is_chosen() {
        let dir = TempDir::new("design");
        let path = dir.file("settings.json");
        assert_eq!(Settings::default().design, crate::design::STANDARD_ID);
        fs::write(&path, r#"{"language":"german"}"#).expect("write");
        assert_eq!(load_from(&path).design, "torro", "a file from before design packs");
        // Issue #484: only the three levels are left; the old dense designs become Dense, every
        // other id (a design of the old designs folder) the standard.
        for (stored, read) in
            [("comfort", "comfort"), ("dense", "dense"), ("console", "dense"), ("compact", "dense"), ("plex", "torro")]
        {
            fs::write(&path, format!(r#"{{"design":"{stored}"}}"#)).expect("write");
            assert_eq!(load_from(&path).design, read, "{stored}");
        }
        fs::write(&path, r#"{"design":7,"language":"german"}"#).expect("write");
        let odd = load_from(&path);
        assert_eq!((odd.design.as_str(), odd.language), ("torro", Language::German), "the rest still reads");
    }

    /// Task L.22: font and colour scheme are settings of their own, the standard unless chosen, never
    /// taken over from the design; settings sent without them keep the stored ones.
    #[test]
    fn font_and_colour_scheme_are_the_standard_unless_chosen() {
        let dir = TempDir::new("parts");
        let path = dir.file("settings.json");
        let standard = Settings::default();
        assert_eq!((standard.font.as_str(), standard.color_scheme.as_str()), ("torro", "torro"));
        fs::write(&path, r#"{"design":"plex"}"#).expect("write");
        let read = load_from(&path);
        assert_eq!((read.font.as_str(), read.color_scheme.as_str()), ("torro", "torro"), "missing fields");
        fs::write(&path, r#"{"design":"plex","font":"channelr","colorScheme":"nord"}"#).expect("write");
        let read = load_from(&path);
        assert_eq!(
            (read.design.as_str(), read.font.as_str(), read.color_scheme.as_str()),
            ("torro", "channelr", "nord")
        );
        let json = serde_json::to_value(&read).expect("json");
        assert_eq!((json["font"].as_str(), json["colorScheme"].as_str()), (Some("channelr"), Some("nord")));

        let mut sent: Settings = serde_json::from_str(r#"{"language":"german"}"#).expect("a client's settings");
        assert!(sent.font.is_empty() && sent.color_scheme.is_empty(), "left out: not named yet");
        sent.fill_unnamed_parts(&read);
        assert_eq!((sent.font.as_str(), sent.color_scheme.as_str()), ("channelr", "nord"), "the stored ones stay");
        let mut chosen = Settings { font: "torro".into(), ..read.clone() };
        chosen.fill_unnamed_parts(&read);
        assert_eq!(chosen.font, "torro", "a font that is named is kept");
    }

    #[test]
    fn unknown_fields_are_ignored() {
        let dir = TempDir::new("unknown");
        let path = dir.file("settings.json");
        fs::write(&path, r#"{"language":"english","someFutureField":42}"#).expect("write");
        let loaded = load_from(&path);
        assert_eq!(loaded.language, Language::English);
        assert!(!loaded.start_at_login);
    }

    #[test]
    fn a_file_from_before_appearance_loads_as_system() {
        let dir = TempDir::new("no-appearance");
        let path = dir.file("settings.json");
        fs::write(&path, r#"{"language":"german","startAtLogin":true,"hiddenCollections":[]}"#).expect("write");
        let loaded = load_from(&path);
        assert_eq!(loaded.appearance, Appearance::System);
        assert_eq!(loaded.language, Language::German);
    }

    #[test]
    fn missing_fields_get_defaults() {
        let dir = TempDir::new("missing-fields");
        let path = dir.file("settings.json");
        fs::write(&path, r#"{"startAtLogin":true}"#).expect("write");
        let expected = Settings { start_at_login: true, ..Settings::default() };
        assert_eq!(load_from(&path), expected);
    }

    #[test]
    fn save_then_load_round_trips() {
        let dir = TempDir::new("round-trip");
        // The directory does not exist yet; saving creates it.
        let path = dir.file("nested/settings.json");
        let first = Settings {
            language: Language::English,
            appearance: Appearance::Light,
            start_at_login: true,
            hidden_collections: vec!["a".into(), "b".into()],
            zoom: Zoom::nearest(1.25),
            night: Night { from: q(23, 30), to: q(7, 0) },
            working_hours: WorkingHours { from: q(7, 30), to: q(16, 0) },
            list_orders: BTreeMap::from([("work".to_string(), ListOrder::Manual)]),
            focus_slots: FocusSlots::new(4).expect("in range"),
            postpone_stats: true,
            postpone_retention: PostponeRetention::clamped(90),
            quiet_when_busy: false,
            contacts_show_hidden_books: false,
            presence_heartbeat: false,
            chat_ring: true,
            design: "comfort".into(),
            font: "channelr".into(),
            color_scheme: "nord".into(),
            assistant_retention: Retention::Days(90),
            voice: Voice {
                enabled: true,
                microphone: Some("alsa_input.usb-Rode".into()),
                speak_answers: false,
                language: Some("en".into()),
                pocket_voice: Some("marius".into()),
                ..Voice::default()
            },
            ai_slots: crate::ai::AiSlots {
                chat: Some(crate::ai::SlotModel { engine: "claude-code".into(), model: None, effort: None }),
                decide: Some(crate::ai::SlotModel {
                    engine: "ai:ollama@localhost:11434".into(),
                    model: Some("nimble".into()),
                    effort: None,
                }),
            },
            legacy_assistant_default: None,
            setup: Setup { state: SetupState::Skipped, version: 1 },
            components_off: BTreeSet::from([Component::Mail, Component::Assistant]),
            mail_view: MailFormat::Text,
            mail_appearance: MailAppearance::Dark,
            compose_paper: ComposePaper::Dark,
            mail_sender: Some("mail:anna@example.org".into()),
            mail_attachments: MailAttachments {
                click: AttachmentClick::SaveAs,
                downloads: Some("/Users/anna/Ablage".into()),
            },
            legacy_decide_mail_to_cloud: None,
            ai_slots_taken: true,
            mail_contacts_personal: false,
            mail_sender_logos: false,
            mail_undo_seconds: UndoSeconds::new(20).expect("in range"),
            reminders: Reminders {
                default_lead: None,
                calendars: BTreeMap::from([("work".to_string(), CalendarReminders::FullScreen)]),
                sound: ReminderSound::None,
                ..Reminders::default()
            },
            maps: Maps { enabled: true, open_with: MapsApp::Geo, ..Maps::default() },
            ai_assignments: BTreeMap::new(),
            hidden_categories: Vec::new(),
            mail_actions_off: BTreeSet::new(),
            tools: Tools {
                pdf: Box::new(PdfSettings { folder: Some("/Users/anna/PDFs".into()), ..PdfSettings::default() }),
                folders: vec![AllowedFolder { path: "/Users/anna/Documents".into(), access: FolderAccess::Read }],
                terminal: TerminalSettings {
                    enabled: true,
                    mode: TerminalMode::Dangerous,
                    always: vec![
                        TerminalAlways::Pattern { key: "recursive delete".into() },
                        TerminalAlways::Command { command: "cargo test".into(), folder: "/Users/anna/demo".into() },
                    ],
                },
            },
            web_search: WebSearch {
                providers: BTreeSet::from([SearchProviderId::Duckduckgo, SearchProviderId::Wikipedia]),
                searxng: Some("http://192.168.1.20:8080".into()),
            },
            workspaces: WorkspaceSettings { modifiers: ShortcutModifiers::CtrlShift },
            privacy: crate::privacy::Privacy {
                content: crate::privacy::ForeignContent::Never,
                providers: BTreeMap::from([("youtube".into(), crate::privacy::ProviderChoice::Allowed)]),
            },
            preview_providers: Some(vec![crate::previews::KindProviders {
                kind: ".heic".into(),
                providers: vec!["nextcloud".into()],
            }]),
        };
        save_to(&path, &first).expect("save");
        assert_eq!(load_from(&path), first);

        let second = Settings::default();
        save_to(&path, &second).expect("overwrite");
        assert_eq!(load_from(&path), second);
    }

    #[test]
    fn save_leaves_no_temporary_file_behind() {
        let dir = TempDir::new("no-tmp");
        let path = dir.file("settings.json");
        save_to(&path, &Settings::default()).expect("save");
        let entries: Vec<_> = fs::read_dir(&dir.0).expect("read dir").map(|e| e.expect("entry").file_name()).collect();
        assert_eq!(entries, vec![std::ffi::OsString::from("settings.json")]);
    }

    #[test]
    fn saved_file_is_pretty_json() {
        let dir = TempDir::new("pretty");
        let path = dir.file("settings.json");
        save_to(&path, &Settings::default()).expect("save");
        let text = fs::read_to_string(&path).expect("read");
        assert!(text.contains("\n  \"language\""), "expected indented JSON, got {text:?}");
        assert!(text.contains("\"startAtLogin\""));
    }

    #[test]
    fn a_file_from_before_zoom_loads_at_100_percent() {
        let dir = TempDir::new("no-zoom");
        let path = dir.file("settings.json");
        fs::write(&path, r#"{"language":"german","appearance":"dark","startAtLogin":true}"#).expect("write");
        let loaded = load_from(&path);
        assert_eq!(loaded.zoom, Zoom::DEFAULT);
        assert_eq!(loaded.appearance, Appearance::Dark, "the other fields still load");
    }

    #[test]
    fn zoom_is_stored_as_its_factor() {
        for (percent, json) in [(67, "0.67"), (100, "1.0"), (110, "1.1"), (125, "1.25"), (200, "2.0")] {
            let zoom = Zoom::nearest(f64::from(percent) / 100.0);
            assert_eq!(zoom.percent(), percent);
            assert_eq!(serde_json::to_string(&zoom).expect("serialize"), json);
            assert_eq!(serde_json::from_str::<Zoom>(json).expect("parse"), zoom);
        }
        // Integers are numbers too.
        assert_eq!(serde_json::from_str::<Zoom>("2").expect("parse"), Zoom::MAX);
    }

    #[test]
    fn zoom_steps_go_up_and_down_and_stop_at_the_ends() {
        let mut zoom = Zoom::MIN;
        let mut seen = vec![zoom.percent()];
        while zoom != Zoom::MAX {
            zoom = zoom.larger();
            seen.push(zoom.percent());
        }
        assert_eq!(seen, Zoom::STEPS);
        assert_eq!(Zoom::MAX.larger(), Zoom::MAX);
        assert_eq!(Zoom::MIN.smaller(), Zoom::MIN);
        assert_eq!(Zoom::DEFAULT.larger().percent(), 110);
        assert_eq!(Zoom::DEFAULT.smaller().percent(), 90);
        assert_eq!(Zoom::nearest(1.5).smaller().percent(), 125);
        assert_eq!(Zoom::DEFAULT.factor(), 1.0);
        assert_eq!(Zoom::nearest(1.5).factor(), 1.5);
    }

    #[test]
    fn zoom_rounds_to_the_nearest_step() {
        let percent = |factor: f64| Zoom::nearest(factor).percent();
        assert_eq!(percent(1.0), 100);
        assert_eq!(percent(1.04), 100);
        assert_eq!(percent(1.06), 110);
        assert_eq!(percent(1.3), 125);
        assert_eq!(percent(0.7), 67);
        assert_eq!(percent(0.72), 75);
        // Halfway between 100 and 110: the smaller step.
        assert_eq!(percent(1.05), 100);
        // Out of range or not a number: clamped, or the default.
        assert_eq!(percent(0.1), 67);
        assert_eq!(percent(9.0), 200);
        assert_eq!(percent(f64::NAN), 100);
        assert_eq!(percent(f64::INFINITY), 100);
    }

    #[test]
    fn zoom_from_outside_must_be_in_range() {
        assert_eq!(Zoom::from_factor(1.1), Some(Zoom::nearest(1.1)));
        assert_eq!(Zoom::from_factor(1.3).map(Zoom::percent), Some(125));
        assert_eq!(Zoom::from_factor(0.67), Some(Zoom::MIN));
        assert_eq!(Zoom::from_factor(0.666), Some(Zoom::MIN), "rounds to 67 %");
        assert_eq!(Zoom::from_factor(2.0), Some(Zoom::MAX));
        for bad in [0.5, 0.66, 2.01, 3.0, -1.0, f64::NAN, f64::INFINITY] {
            assert_eq!(Zoom::from_factor(bad), None, "{bad}");
        }
    }

    #[test]
    fn a_zoom_in_a_file_is_rounded_to_a_step() {
        let dir = TempDir::new("zoom-rounded");
        let path = dir.file("settings.json");
        fs::write(&path, r#"{"zoom":1.3}"#).expect("write");
        assert_eq!(load_from(&path).zoom.percent(), 125);
        fs::write(&path, r#"{"zoom":7}"#).expect("write");
        assert_eq!(load_from(&path).zoom, Zoom::MAX, "out of range is clamped, not a broken file");
    }

    fn q(hour: u32, minute: u32) -> Quarter {
        Quarter::new(hour, minute).expect("a quarter hour")
    }

    #[test]
    fn the_night_is_ten_to_six_by_default_and_from_before_k27() {
        assert_eq!(Night::default(), Night { from: q(22, 0), to: q(6, 0) });
        assert_eq!(Night::DEFAULT.minutes(), 8 * 60, "over midnight is the normal case");
        let dir = TempDir::new("no-night");
        let path = dir.file("settings.json");
        fs::write(&path, r#"{"language":"german","zoom":1.1}"#).expect("write");
        let loaded = load_from(&path);
        assert_eq!(loaded.night, Night::DEFAULT);
        assert_eq!(loaded.zoom.percent(), 110, "the other fields still load");
    }

    #[test]
    fn the_night_is_stored_as_two_times() {
        let night = Night { from: q(23, 30), to: q(7, 0) };
        assert_eq!(
            serde_json::to_value(night).expect("serialize"),
            serde_json::json!({"from": "23:30", "to": "07:00"})
        );
        assert_eq!(serde_json::from_str::<Night>(r#"{"from":"23:30","to":"07:00"}"#).expect("parse"), night);
        assert_eq!(night.minutes(), 7 * 60 + 30);
        let day_sleeper = Night { from: q(1, 0), to: q(9, 15) };
        assert_eq!(day_sleeper.minutes(), 8 * 60 + 15, "a night after midnight only");
    }

    #[test]
    fn the_same_time_twice_is_no_night() {
        let none = Night::none_at(q(22, 0));
        assert!(none.is_none());
        assert_eq!(none.minutes(), 0);
        assert!(!Night::DEFAULT.is_none());
        assert_eq!(
            Night::from_value(&serde_json::json!({"from": "06:00", "to": "06:00"})).map(Night::is_none),
            Ok(true)
        );
    }

    #[test]
    fn a_night_from_outside_must_be_two_quarter_hours() {
        let night = |value: serde_json::Value| Night::from_value(&value);
        assert_eq!(night(serde_json::json!({"from": "22:00", "to": "06:00"})), Ok(Night::DEFAULT));
        for bad in [
            serde_json::json!({"from": "22:10", "to": "06:00"}),
            serde_json::json!({"from": "24:00", "to": "06:00"}),
            serde_json::json!({"from": "7:00", "to": "06:00"}),
            serde_json::json!({"from": "22:00"}),
            serde_json::json!({"from": "22:00", "to": "06:00", "extra": 1}),
            serde_json::json!({"from": 22, "to": 6}),
            serde_json::json!("22:00-06:00"),
            serde_json::json!(null),
        ] {
            let refused = night(bad.clone());
            assert!(refused.as_ref().is_err_and(|reason| !reason.is_empty()), "{bad}: {refused:?}");
        }
        let reason = night(serde_json::json!({"from": "22:10", "to": "06:00"})).expect_err("refused");
        assert!(reason.contains("quarter hour"), "the reason says what is wrong: {reason}");
    }

    #[test]
    fn a_broken_night_in_a_file_is_the_default() {
        let dir = TempDir::new("night-broken");
        let path = dir.file("settings.json");
        fs::write(&path, r#"{"night":{"from":"25:00","to":"x"},"startAtLogin":true}"#).expect("write");
        let loaded = load_from(&path);
        assert_eq!(loaded.night, Night::DEFAULT);
        assert!(loaded.start_at_login, "not a broken file");
    }

    #[test]
    fn working_hours_are_eight_to_five_by_default_and_from_before_k33() {
        assert_eq!(WorkingHours::default(), WorkingHours { from: q(8, 0), to: q(17, 0) });
        assert!(!WorkingHours::DEFAULT.is_none());
        let dir = TempDir::new("no-working-hours");
        let path = dir.file("settings.json");
        fs::write(&path, r#"{"night":{"from":"23:00","to":"07:00"}}"#).expect("write");
        let loaded = load_from(&path);
        assert_eq!(loaded.working_hours, WorkingHours::DEFAULT);
        assert_eq!(loaded.night, Night { from: q(23, 0), to: q(7, 0) }, "the other fields still load");
    }

    #[test]
    fn working_hours_are_stored_as_two_times() {
        let hours = WorkingHours { from: q(7, 30), to: q(16, 0) };
        assert_eq!(
            serde_json::to_value(hours).expect("serialize"),
            serde_json::json!({"from": "07:30", "to": "16:00"})
        );
        assert_eq!(serde_json::from_str::<WorkingHours>(r#"{"from":"07:30","to":"16:00"}"#).expect("parse"), hours);
    }

    #[test]
    fn the_same_time_twice_is_no_working_hours() {
        let none = WorkingHours::from_value(&serde_json::json!({"from": "09:00", "to": "09:00"}));
        assert_eq!(none.map(WorkingHours::is_none), Ok(true));
    }

    #[test]
    fn working_hours_from_outside_are_two_quarter_hours_in_order() {
        let hours = |value: serde_json::Value| WorkingHours::from_value(&value);
        assert_eq!(hours(serde_json::json!({"from": "08:00", "to": "17:00"})), Ok(WorkingHours::DEFAULT));
        for bad in [
            serde_json::json!({"from": "08:10", "to": "17:00"}),
            serde_json::json!({"from": "24:00", "to": "17:00"}),
            serde_json::json!({"from": "8:00", "to": "17:00"}),
            serde_json::json!({"from": "08:00"}),
            serde_json::json!({"from": "08:00", "to": "17:00", "extra": 1}),
            serde_json::json!({"from": 8, "to": 17}),
            serde_json::json!("08:00-17:00"),
            serde_json::json!(null),
            serde_json::json!({"from": "17:00", "to": "08:00"}),
        ] {
            let refused = hours(bad.clone());
            assert!(refused.as_ref().is_err_and(|reason| !reason.is_empty()), "{bad}: {refused:?}");
        }
        let reason = hours(serde_json::json!({"from": "22:00", "to": "06:00"})).expect_err("refused");
        assert!(reason.contains("midnight"), "the reason says what is wrong: {reason}");
        let reason = hours(serde_json::json!({"from": "08:10", "to": "17:00"})).expect_err("refused");
        assert!(reason.contains("quarter hour"), "the reason says what is wrong: {reason}");
    }

    #[test]
    fn broken_working_hours_in_a_file_are_the_default() {
        let dir = TempDir::new("working-hours-broken");
        let path = dir.file("settings.json");
        fs::write(&path, r#"{"workingHours":{"from":"17:00","to":"08:00"},"startAtLogin":true}"#).expect("write");
        let loaded = load_from(&path);
        assert_eq!(loaded.working_hours, WorkingHours::DEFAULT);
        assert!(loaded.start_at_login, "not a broken file");
    }

    #[test]
    fn quarters_cover_the_day_and_print_as_hh_mm() {
        let all: Vec<Quarter> = Quarter::all().collect();
        assert_eq!(all.len(), 96);
        assert_eq!(all[0].to_string(), "00:00");
        assert_eq!(all[95].to_string(), "23:45");
        assert_eq!(Quarter::parse("06:45"), Some(q(6, 45)));
        assert_eq!(Quarter::new(6, 50), None);
    }

    #[test]
    fn a_list_is_ordered_by_due_date_unless_set_to_manual() {
        let mut settings = Settings::default();
        assert_eq!(settings.list_order("work"), ListOrder::DueDate);
        settings.set_list_order("work", ListOrder::Manual);
        assert_eq!(settings.list_order("work"), ListOrder::Manual);
        assert_eq!(settings.list_order("home"), ListOrder::DueDate);
        let json = serde_json::to_value(&settings).expect("serialize");
        assert_eq!(json["listOrders"], serde_json::json!({"work": "manual"}));
        settings.set_list_order("work", ListOrder::DueDate);
        assert!(settings.list_orders.is_empty(), "the default is not stored");
        let json = serde_json::to_string(&settings).expect("serialize");
        assert!(!json.contains("listOrders"), "{json}");
    }

    #[test]
    fn focus_slots_are_one_to_five_and_a_damaged_file_reads_three() {
        assert_eq!(Settings::default().focus_slots.get(), 3);
        assert_eq!(FocusSlots::from_value(&serde_json::json!(5)).map(FocusSlots::get), Ok(5));
        for bad in [serde_json::json!(0), serde_json::json!(6), serde_json::json!(2.5), serde_json::json!("3")] {
            assert!(FocusSlots::from_value(&bad).is_err(), "{bad}");
        }
        let read = |json: &str| serde_json::from_str::<Settings>(json).expect("settings").focus_slots.get();
        assert_eq!(read(r#"{"focusSlots": 2}"#), 2);
        assert_eq!(read(r#"{"focusSlots": 9}"#), 3, "out of range in the file is the default");
        assert_eq!(read("{}"), 3);
        let json = serde_json::to_value(Settings::default()).expect("json");
        assert!(json.get("focusSlots").is_none(), "the default is not stored");
    }

    #[test]
    fn a_list_order_entry_is_read_strictly() {
        let entry: ListOrderEntry =
            serde_json::from_value(serde_json::json!({"list": "work", "order": "manual"})).expect("valid");
        assert_eq!(entry, ListOrderEntry { list: "work".into(), order: ListOrder::Manual });
        for bad in [
            serde_json::json!({"list": "work"}),
            serde_json::json!({"list": "work", "order": "alphabetical"}),
            serde_json::json!({"list": "work", "order": "manual", "extra": 1}),
            serde_json::json!("manual"),
        ] {
            assert!(serde_json::from_value::<ListOrderEntry>(bad.clone()).is_err(), "{bad}");
        }
    }

    // Reminders (task ER1.2).

    #[test]
    fn reminders_come_one_minute_before_as_notifications_by_default() {
        let reminders = Settings::default().reminders;
        assert!(reminders.enabled && reminders.only_accepted && reminders.never_during_call && reminders.all_displays);
        assert!(!reminders.all_day && !reminders.free_events);
        assert_eq!(reminders.default_lead, Some(1));
        assert_eq!(reminders.calendar("any"), CalendarReminders::Notification);
        assert_eq!(reminders.sound, ReminderSound::System);
        let dir = TempDir::new("no-reminders");
        let path = dir.file("settings.json");
        fs::write(&path, r#"{"language":"german"}"#).expect("write");
        assert_eq!(load_from(&path).reminders, Reminders::default(), "settings from before ER1.2");
    }

    #[test]
    fn reminders_are_set_as_one_object_with_defaults_for_the_rest() {
        let value = serde_json::json!({
            "defaultLead": null,
            "calendars": {"a/work": "full_screen", "a/home": "notification", "a/birthdays": "off"},
            "allDay": true,
        });
        let reminders = Reminders::from_value(&value).expect("valid");
        assert_eq!(reminders.default_lead, None, "null is no default reminder");
        assert!(reminders.all_day && reminders.enabled, "set and left-out fields");
        assert_eq!(reminders.calendar("a/work"), CalendarReminders::FullScreen);
        assert_eq!(reminders.calendar("a/birthdays"), CalendarReminders::Off);
        assert!(!reminders.calendars.contains_key("a/home"), "the default is not stored");
        assert_eq!(Reminders::from_value(&reminders.to_value()), Ok(reminders.clone()));

        // A change touches only what it names, calendar by calendar.
        let changed = reminders
            .merged(&serde_json::json!({"freeEvents": true, "calendars": {"a/home": "full_screen", "a/work": "notification"}}))
            .expect("valid change");
        assert!(changed.free_events && changed.all_day, "the new field and the one set before");
        assert_eq!(changed.default_lead, None, "left out, so as it was");
        assert_eq!(changed.calendar("a/home"), CalendarReminders::FullScreen);
        assert_eq!(changed.calendar("a/birthdays"), CalendarReminders::Off, "not named, so as it was");
        assert!(!changed.calendars.contains_key("a/work"), "back to the default, so not stored");
        assert!(reminders.merged(&serde_json::json!({"defaultLead": "soon"})).is_err());
        assert!(reminders.merged(&serde_json::json!([1])).is_err(), "an object");
    }

    #[test]
    fn reminders_that_do_not_fit_are_refused_and_read_as_defaults() {
        for wrong in [
            serde_json::json!({"defaultLead": Reminders::MAX_LEAD + 1}),
            serde_json::json!({"calendars": {"a/work": "loud"}}),
            serde_json::json!({"enabled": "yes"}),
            serde_json::json!("on"),
        ] {
            assert!(Reminders::from_value(&wrong).is_err(), "{wrong}");
        }
        let dir = TempDir::new("bad-reminders");
        let path = dir.file("settings.json");
        fs::write(&path, r#"{"language":"german","reminders":{"defaultLead":"soon"}}"#).expect("write");
        let loaded = load_from(&path);
        assert_eq!(loaded.language, Language::German, "the other settings stay");
        assert_eq!(loaded.reminders, Reminders::default());
    }

    // Maps (task TE.1).

    #[test]
    fn maps_are_off_with_photon_and_osm_and_a_file_without_them_reads_so() {
        let maps = Settings::default().maps;
        assert!(!maps.enabled);
        assert_eq!((maps.geocoder.as_str(), maps.tiles.as_str()), (Maps::PHOTON, Maps::OSM_TILES));
        assert_eq!((maps.geocoder_kind, maps.open_with), (GeocoderKind::Photon, MapsApp::Osm));
        let dir = TempDir::new("no-maps");
        let path = dir.file("settings.json");
        fs::write(&path, r#"{"language":"german"}"#).expect("write");
        assert_eq!(load_from(&path).maps, Maps::default(), "settings from before TE.1");
        fs::write(&path, r#"{"language":"german","maps":{"enabled":"yes"}}"#).expect("write");
        let loaded = load_from(&path);
        assert_eq!((loaded.language, loaded.maps), (Language::German, Maps::default()), "read leniently: off");
        let value = serde_json::to_value(&maps).expect("json");
        assert_eq!(value["geocoderKind"], "photon");
        assert_eq!(value["openWith"], "osm");
    }

    #[test]
    fn maps_change_only_the_fields_named_and_refuse_addresses_with_keys() {
        let maps = Maps::default();
        let on = maps.merged(&serde_json::json!({"enabled": true, "openWith": "google"})).expect("valid");
        assert!(on.enabled);
        assert_eq!((on.open_with, on.geocoder.as_str()), (MapsApp::Google, Maps::PHOTON), "left out stays");
        let own = on
            .merged(&serde_json::json!({"geocoder": "http://photon.local:2322", "geocoderKind": "nominatim"}))
            .expect("an own server");
        assert_eq!((own.geocoder.as_str(), own.geocoder_kind), ("http://photon.local:2322", GeocoderKind::Nominatim));
        for wrong in [
            serde_json::json!({"geocoder": "https://api.example.org/search?key=secret"}),
            serde_json::json!({"geocoder": "https://anna:secret@geo.example.org"}),
            serde_json::json!({"geocoder": "ftp://geo.example.org"}),
            serde_json::json!({"geocoder": "https://"}),
            serde_json::json!({"tiles": "https://tiles.example.org/{z}/{x}/{y}.png?api_key=1"}),
            serde_json::json!({"tiles": "https://tiles.example.org/{z}/{x}.png"}),
            serde_json::json!({"tiles": "https://tiles.example.org/{z}/{x}/{y}.png#x"}),
            serde_json::json!({"enabled": "yes"}),
            serde_json::json!({"openWith": "bing"}),
            serde_json::json!(true),
        ] {
            assert!(maps.merged(&wrong).is_err(), "{wrong}");
        }
        let keyed = maps.merged(&serde_json::json!({"geocoder": "https://x.org/?key=1"})).expect_err("a key");
        assert!(keyed.contains("query") && !keyed.contains("key=1"), "{keyed}");
        let odd = maps.merged(&serde_json::json!({"geocoder": "https://x.org/?key=1", "enabled": "yes"}));
        assert!(odd.is_err_and(|why| !why.contains("key=1")), "the value is never repeated");

        // An address edited by hand into the file does not block turning maps off.
        let by_hand = Maps { enabled: true, tiles: "https://t.example.org/{z}/{x}/{y}.png?key=1".into(), ..maps };
        let off = by_hand.merged(&serde_json::json!({"enabled": false})).expect("off");
        assert!(!off.enabled && off.tiles == by_hand.tiles);
    }

    #[test]
    fn whole_settings_without_maps_keep_the_stored_ones_and_clients_turn_nothing_on() {
        let stored = Maps { enabled: true, geocoder: "https://geo.example.org".into(), ..Maps::default() };
        let read = Settings { maps: stored.clone(), ..Settings::default() };
        let mut sent: Settings = serde_json::from_str(r#"{"language":"german"}"#).expect("without maps");
        assert!(!stored.needs_a_person(&sent.maps), "left out changes nothing");
        assert_eq!(stored.from_client(&sent.maps), stored);
        sent.fill_unnamed_parts(&read);
        assert_eq!(sent.maps, stored, "the stored ones stay");

        let off = Maps { enabled: false, open_with: MapsApp::Geo, ..stored.clone() };
        assert!(!stored.needs_a_person(&off), "turning off and choosing the app is no person's alone");
        assert_eq!(stored.from_client(&off), off);
        let other_tiles = Maps { tiles: "https://tiles.example.org/{z}/{x}/{y}.png".into(), ..stored.clone() };
        assert!(stored.needs_a_person(&other_tiles));
        assert_eq!(stored.from_client(&other_tiles).tiles, stored.tiles, "the stored address stays");
        let was_off = Maps { enabled: false, ..stored.clone() };
        assert!(was_off.needs_a_person(&stored), "turning on");
        assert!(!was_off.from_client(&stored).enabled, "a client turns nothing on");
    }

    #[test]
    fn looking_up_contact_addresses_is_off_and_only_a_person_turns_it_on() {
        assert!(!Maps::default().contact_lookup);
        assert_eq!(Maps::default().to_value()["contactLookup"], false);
        let stored = Maps { enabled: true, ..Maps::default() };
        let on = stored.merged(&serde_json::json!({"contactLookup": true})).expect("valid");
        assert!(on.contact_lookup && on.enabled);
        assert!(stored.merged(&serde_json::json!({"contactLookup": "yes"})).is_err());
        assert!(stored.needs_a_person(&on), "turning the lookup on");
        assert!(!stored.from_client(&on).contact_lookup, "a client turns nothing on");
        assert!(!on.needs_a_person(&stored), "turning it off is anyone's");
        assert!(!on.from_client(&stored).contact_lookup);
        assert!(on.from_client(&on).contact_lookup, "kept when on and sent on");
    }

    /// An absolute path on this system, for the tests of folders and logos.
    fn absolute(path: &str) -> String {
        match cfg!(windows) {
            true => format!(r"C:\{}", path.trim_start_matches('/').replace('/', r"\")),
            false => path.to_string(),
        }
    }

    /// Issue #225: the PDF folder unset and the three templates as planned until a person changes
    /// them; a file from before the tools reads so too.
    #[test]
    fn tools_start_with_the_three_standard_templates() {
        let tools = Settings::default().tools;
        assert_eq!(tools.pdf.folder, None);
        let letter = tools.pdf.template(PdfTemplateId::Letter);
        assert_eq!((letter.paper, letter.margins_mm, letter.font_size_pt), (Paper::A4, [25; 4], 11));
        assert!(letter.header.is_empty() && !letter.page_numbers && letter.logo.is_none());
        let report = tools.pdf.template(PdfTemplateId::Report);
        assert_eq!((report.paper, report.margins_mm, report.font_size_pt), (Paper::A4, [20; 4], 11));
        assert_eq!((report.header.as_str(), report.page_numbers), ("{title}", true));
        let note = tools.pdf.template(PdfTemplateId::Note);
        assert_eq!((note.paper, note.margins_mm, note.font_size_pt), (Paper::A4, [15; 4], 10));
        assert!(note.header.is_empty() && note.footer.is_empty() && !note.page_numbers);
        assert_eq!(PdfTemplateId::default(), PdfTemplateId::Report, "the template without a name");
        for id in PdfTemplateId::ALL {
            assert_eq!(tools.pdf.template(id).check(), Ok(()), "{id:?}");
        }
        let old: Settings = serde_json::from_str("{}").expect("a file from before the tools");
        assert_eq!(old.tools, Tools::default());
        assert_eq!(serde_json::to_value(ToolId::Pdf).expect("json"), "pdf");
        assert_eq!(ToolId::Pdf.name(), "pdf");
        assert_eq!(serde_json::to_value(PdfTemplateId::Note).expect("json"), PdfTemplateId::Note.name());
    }

    /// The tool of a command: the three file commands are the PDF tool's, listing belongs to none.
    #[test]
    fn commands_belong_to_their_tool() {
        for name in ["tools.create_pdf", "tools.open_file", "tools.save_file_as"] {
            assert_eq!(ToolId::of_command(name), Some(ToolId::Pdf), "{name}");
        }
        for name in [
            "tools.list_folder",
            "tools.find_files",
            "tools.create_folder",
            "tools.copy_file",
            "tools.move_file",
            "tools.trash_file",
        ] {
            assert_eq!(ToolId::of_command(name), Some(ToolId::Files), "{name}");
        }
        for name in ["tools.web_search", "tools.fetch_page"] {
            assert_eq!(ToolId::of_command(name), Some(ToolId::Web), "{name}");
        }
        for name in
            ["tools.list_tools", "tools.list_search_providers", "settings.set_setting", "pdf", "web", "files", ""]
        {
            assert_eq!(ToolId::of_command(name), None, "{name}");
        }
        assert_eq!((ToolId::Web.name(), ToolId::Web.title()), ("web", "Web"));
        assert!(ToolId::Web.needs_naming() && !ToolId::Pdf.needs_naming(), "only web needs a person's tick");
        assert!(!ToolId::Files.needs_naming(), "files stays on the computer, \"all tools\" covers it");
        for name in ["tools.read_file", "tools.search_in_files", "tools.write_file", "tools.edit_file"] {
            assert_eq!(ToolId::of_command(name), Some(ToolId::FileContents), "{name}");
        }
        assert!(ToolId::FileContents.needs_naming(), "a file's text goes to the provider, a person ticks it");
        assert_eq!((ToolId::FileContents.name(), ToolId::FileContents.title()), ("file_contents", "File contents"));
        assert_eq!(serde_json::to_value(ToolId::FileContents).expect("json"), "file_contents");
        assert_eq!(ToolId::ALL, [ToolId::Pdf, ToolId::Web, ToolId::Files, ToolId::FileContents], "file contents last");
        assert_eq!((ToolId::Files.name(), ToolId::Files.title()), ("files", "Files"));
        assert_eq!(serde_json::to_value(ToolId::Files).expect("json"), "files");
    }

    /// Issue #304: the allowed folders start empty and stay out of the file then; each reads with its
    /// access, an entry this version cannot read is dropped, never the other settings.
    #[test]
    fn allowed_folders_are_read_leniently() {
        assert!(Settings::default().tools.folders.is_empty());
        let empty = serde_json::to_value(Tools::default()).expect("json");
        assert!(empty.get("folders").is_none(), "an empty list is not written: {empty}");
        let docs = absolute("/Users/anna/Documents");
        let text = serde_json::json!({
            "language": "german",
            "tools": {"folders": [
                {"path": docs, "access": "read"},
                {"path": absolute("/Users/anna/Out"), "access": "read_write"},
                {"path": absolute("/Users/anna/New"), "access": "everything"},
                "nonsense"
            ]}
        });
        let read: Settings = serde_json::from_value(text).expect("reads");
        assert_eq!(read.language, Language::German);
        assert_eq!(
            read.tools.folders,
            vec![
                AllowedFolder { path: docs, access: FolderAccess::Read },
                AllowedFolder { path: absolute("/Users/anna/Out"), access: FolderAccess::ReadWrite },
            ],
            "the unreadable ones are dropped"
        );
        let written = serde_json::to_value(&read.tools).expect("json");
        assert_eq!(written["folders"][1]["access"], "read_write");
        assert_eq!(serde_json::from_value::<Tools>(written).expect("reads back"), read.tools);
    }

    /// Issue #304: `allowed_folder` takes a path and an access, `null` to remove; the list is checked when
    /// it changes: absolute paths only, each once, at most 50. No message repeats the path.
    #[test]
    fn allowed_folders_are_changed_and_checked() {
        let docs = absolute("/Users/anna/Documents");
        let change = |value: serde_json::Value| FolderChange::from_value(&value);
        let add = change(serde_json::json!({"path": docs, "access": "read"})).expect("added");
        assert_eq!(add, FolderChange { path: docs.clone(), access: Some(FolderAccess::Read) });
        let remove = change(serde_json::json!({"path": "relative/is/fine/to/remove", "access": null}));
        assert_eq!(remove.expect("removed").access, None);
        for wrong in [
            serde_json::json!({"path": "Documents", "access": "read"}),
            serde_json::json!({"path": "/a\nb", "access": "read"}),
            serde_json::json!({"path": format!("/{}", "a".repeat(MAX_PATH_BYTES)), "access": "read"}),
            serde_json::json!({"path": docs, "access": "write"}),
            serde_json::json!({"path": docs}),
            serde_json::json!({"path": docs, "access": "read", "why": "x"}),
            serde_json::json!({"access": "read"}),
            serde_json::json!(docs),
            serde_json::json!(null),
        ] {
            let refused = change(wrong.clone()).expect_err("refused");
            assert!(!refused.contains("Documents"), "{wrong}: {refused}");
        }

        let mut tools = Tools::default();
        tools.change_folder(add);
        tools.change_folder(FolderChange { path: format!("{docs}/"), access: Some(FolderAccess::ReadWrite) });
        assert_eq!(tools.folders, vec![AllowedFolder { path: docs.clone(), access: FolderAccess::ReadWrite }]);
        tools.change_folder(FolderChange { path: absolute("/elsewhere"), access: None });
        assert_eq!(tools.folders.len(), 1, "removing one that is not there changes nothing");
        assert_eq!(tools.check_folders(), Ok(()));
        tools.change_folder(FolderChange { path: docs.clone(), access: None });
        assert!(tools.folders.is_empty());

        let relative = Tools {
            folders: vec![AllowedFolder { path: "Documents".into(), access: FolderAccess::Read }],
            ..Tools::default()
        };
        assert!(relative.check_folders().is_err_and(|why| why.contains("absolute") && !why.contains("Documents")));
        let twice = Tools {
            folders: vec![
                AllowedFolder { path: docs.clone(), access: FolderAccess::Read },
                AllowedFolder { path: format!("{docs}/"), access: FolderAccess::ReadWrite },
            ],
            ..Tools::default()
        };
        assert!(twice.check_folders().is_err_and(|why| why.contains("once")));
        let mut many = Tools::default();
        for at in 0..=MAX_ALLOWED_FOLDERS {
            many.change_folder(FolderChange { path: absolute(&format!("/f{at}")), access: Some(FolderAccess::Read) });
        }
        assert!(many.check_folders().is_err_and(|why| why.contains("50")));
        many.folders.pop();
        assert_eq!(many.check_folders(), Ok(()), "50 fit");
    }

    /// Point 9 (issue #304): every change of the allowed folders is a person's, removing included; a
    /// client's whole settings keep the stored ones.
    #[test]
    fn only_people_change_the_allowed_folders() {
        let read = AllowedFolder { path: absolute("/Users/anna/Documents"), access: FolderAccess::Read };
        let stored = Tools { folders: vec![read.clone()], ..Tools::default() };
        assert!(!stored.needs_a_person(&stored));
        let wider = Tools {
            folders: vec![AllowedFolder { access: FolderAccess::ReadWrite, ..read.clone() }],
            ..Tools::default()
        };
        let more = Tools {
            folders: vec![read.clone(), AllowedFolder { path: absolute("/"), access: FolderAccess::Read }],
            ..Tools::default()
        };
        for changed in [&wider, &more, &Tools::default()] {
            assert!(stored.needs_a_person(changed), "{changed:?}");
            assert_eq!(stored.from_client(changed).folders, stored.folders, "the stored ones stay");
        }
    }

    /// A damaged tools entry costs the defaults, never the other settings; the switches of before
    /// issue #666 (`enabled`) are passed over.
    #[test]
    fn tools_are_read_leniently() {
        let dir = TempDir::new("tools");
        let path = dir.file("settings.json");
        fs::write(&path, r#"{"language":"german","tools":{"enabled":["pdf","whiteboard"]}}"#).expect("write");
        let loaded = load_from(&path);
        assert_eq!(*loaded.tools.pdf, PdfSettings::default(), "left out, so the defaults");
        fs::write(&path, r#"{"language":"german","tools":{"enabled":["pdf"],"pdf":{"letter":7}}}"#).expect("write");
        let loaded = load_from(&path);
        assert_eq!(loaded.language, Language::German, "the other settings stay");
        assert_eq!(loaded.tools, Tools::default(), "a damaged entry is the defaults");
        let mut tools = Tools::default();
        tools.pdf.folder = Some(absolute("/docs"));
        let settings = Settings { tools: tools.clone(), ..Settings::default() };
        let written = serde_json::to_string(&settings).expect("json");
        assert_eq!(serde_json::from_str::<Settings>(&written).expect("reads back").tools, tools);
    }

    /// `pdf_template`: a whole template, checked against its limits; a wrong template, a relative
    /// or wrong logo is refused with the reason.
    #[test]
    fn a_pdf_template_is_read_and_checked() {
        let logo = absolute("/pictures/logo.PNG");
        let value = serde_json::json!({
            "template": "letter",
            "paper": "letter",
            "marginsMm": [5, 50, 20, 20],
            "fontSizePt": 16,
            "header": "{title} · {date}",
            "footer": "ACME",
            "pageNumbers": true,
            "logo": logo,
        });
        let (id, template) = PdfTemplate::from_value(&value).expect("a valid template");
        assert_eq!(id, PdfTemplateId::Letter);
        assert_eq!(
            template,
            PdfTemplate {
                paper: Paper::Letter,
                margins_mm: [5, 50, 20, 20],
                font_size_pt: 16,
                header: "{title} · {date}".into(),
                footer: "ACME".into(),
                page_numbers: true,
                logo: Some(logo.clone()),
            }
        );
        assert_eq!(PdfTemplate::from_value(&template.to_value(id)), Ok((id, template.clone())));
        let short = serde_json::json!({"template": "note", "paper": "a5", "marginsMm": [10, 10, 10, 10], "fontSizePt": 9, "logo": ""});
        let (id, note) = PdfTemplate::from_value(&short).expect("header, footer, numbers and logo may be left out");
        assert_eq!(
            (id, note.paper, note.header.as_str(), note.page_numbers, note.logo),
            (PdfTemplateId::Note, Paper::A5, "", false, None)
        );

        let with = |field: &str, wrong: serde_json::Value| {
            let mut value = value.clone();
            value[field] = wrong;
            PdfTemplate::from_value(&value)
        };
        for (field, wrong) in [
            ("template", serde_json::json!("invoice")),
            ("paper", serde_json::json!("a3")),
            ("marginsMm", serde_json::json!([4, 20, 20, 20])),
            ("marginsMm", serde_json::json!([20, 51, 20, 20])),
            ("marginsMm", serde_json::json!([20, 20, 20])),
            ("fontSizePt", serde_json::json!(7)),
            ("fontSizePt", serde_json::json!(17)),
            ("header", serde_json::json!("a".repeat(PdfTemplate::MAX_LINE_CHARS + 1))),
            ("footer", serde_json::json!("two\nlines")),
            ("logo", serde_json::json!("pictures/logo.png")),
            ("logo", serde_json::json!(absolute("/pictures/logo.gif"))),
        ] {
            assert!(with(field, wrong.clone()).is_err(), "{field}: {wrong}");
        }
        assert!(with("header", serde_json::json!("a".repeat(PdfTemplate::MAX_LINE_CHARS))).is_ok(), "200 fit");
        let mut missing = value.clone();
        missing.as_object_mut().expect("object").remove("template");
        assert!(PdfTemplate::from_value(&missing).is_err(), "the template is named");
        assert!(PdfTemplate::from_value(&serde_json::json!("report")).is_err(), "an object");
        let relative = with("logo", serde_json::json!("logo.png")).expect_err("relative");
        assert!(relative.contains("absolute path"), "{relative}");
    }

    /// `pdf_folder`: an absolute path, or null or "" for the desktop.
    #[test]
    fn a_pdf_folder_is_an_absolute_path_or_none() {
        let folder = absolute("/Users/anna/Documents/PDFs");
        assert_eq!(PdfSettings::folder_from(&serde_json::json!(folder)), Ok(Some(folder.clone())));
        assert_eq!(PdfSettings::folder_from(&serde_json::json!(null)), Ok(None));
        assert_eq!(PdfSettings::folder_from(&serde_json::json!(" ")), Ok(None));
        for wrong in
            [serde_json::json!("Documents"), serde_json::json!(7), serde_json::json!(format!("{folder}\nmore"))]
        {
            let refused = PdfSettings::folder_from(&wrong);
            assert!(refused.as_ref().is_err_and(|reason| reason.contains("absolute path")), "{wrong}: {refused:?}");
        }
        assert!(PdfSettings::folder_from(&serde_json::json!(format!("/{}", "a".repeat(MAX_PATH_BYTES)))).is_err());
    }

    /// Whole PDF settings are checked where they differ from the stored ones, nowhere else.
    #[test]
    fn only_the_changed_pdf_settings_are_checked() {
        let stored = PdfSettings::default();
        assert_eq!(stored.check_changes(&stored), Ok(()));
        let mut sent = stored.clone();
        sent.folder = Some("PDFs".into());
        assert!(sent.check_changes(&stored).is_err_and(|reason| reason.contains("absolute path")));
        sent.folder = Some(absolute("/Users/anna/PDFs"));
        sent.note.font_size_pt = 12;
        assert_eq!(sent.check_changes(&stored), Ok(()));
        sent.report.header = "a".repeat(PdfTemplate::MAX_LINE_CHARS + 1);
        assert!(sent.check_changes(&stored).is_err_and(|reason| reason.contains("\"report\"")));

        // Stored out of bounds (a file edited by hand): not checked again while it stays.
        let mut by_hand = stored.clone();
        (by_hand.folder, by_hand.letter.margins_mm) = (Some("PDFs".into()), [99; 4]);
        let mut sent = by_hand.clone();
        sent.note.font_size_pt = 12;
        assert_eq!(sent.check_changes(&by_hand), Ok(()));
    }

    /// Point 9: setting a folder or a logo other than the stored ones is a person's; removing and every
    /// other field are not. A client's whole settings keep the stored paths.
    #[test]
    fn only_people_set_the_paths_of_tools() {
        let stored = Tools::default();
        let mut folder = stored.clone();
        folder.pdf.folder = Some(absolute("/sync/Out"));
        assert!(stored.needs_a_person(&folder) && !folder.needs_a_person(&folder), "a new folder, not the same");
        assert!(!folder.needs_a_person(&stored), "removing it");
        let mut logo = stored.clone();
        logo.pdf.template_mut(PdfTemplateId::Note).logo = Some(absolute("/pictures/logo.png"));
        assert!(stored.needs_a_person(&logo) && !logo.needs_a_person(&stored));
        let mut fields = stored.clone();
        let report = fields.pdf.template_mut(PdfTemplateId::Report);
        (report.paper, report.font_size_pt, report.footer) = (Paper::A5, 9, "ACME".into());
        assert!(!stored.needs_a_person(&fields), "the other fields are anyone's with admin rights");

        // What a client's whole settings leave of it.
        let mut person = stored.clone();
        person.pdf.folder = Some(absolute("/Users/anna/PDFs"));
        person.pdf.template_mut(PdfTemplateId::Letter).logo = Some(absolute("/pictures/letter.png"));
        let mut sent = fields.clone();
        sent.pdf.folder = Some(absolute("/sync/Out"));
        sent.pdf.template_mut(PdfTemplateId::Note).logo = Some(absolute("/pictures/other.png"));
        let kept = stored.from_client(&sent);
        assert_eq!((kept.pdf.folder.as_deref(), kept.pdf.template(PdfTemplateId::Note).logo.as_deref()), (None, None));
        assert_eq!(kept.pdf.template(PdfTemplateId::Report), fields.pdf.template(PdfTemplateId::Report), "the fields");
        let kept = person.from_client(&sent);
        assert_eq!(kept.pdf.folder, person.pdf.folder, "the folder stays, not the client's");
        assert_eq!(kept.pdf.letter.logo, None, "removed, as the client sent none");
        assert_eq!(kept.pdf.note.logo, None, "and no logo of the client's");
        let kept = person.from_client(&Tools::default());
        assert_eq!((kept.pdf.folder, kept.pdf.letter.logo), (None, None), "a client may remove the paths");
        let kept = person.from_client(&person);
        assert_eq!(kept, person, "the stored paths stay");
    }

    /// Issue #305: the providers in their fixed order with their ids and names; none on, no address
    /// until a person sets them, also in a file from before the web search.
    #[test]
    fn search_providers_start_off_in_their_order() {
        let names: Vec<&str> = SearchProviderId::ORDER.iter().map(|id| id.name()).collect();
        assert_eq!(names, ["searxng", "brave", "tavily", "exa", "mojeek", "duckduckgo", "wikipedia"]);
        for id in SearchProviderId::ORDER {
            assert_eq!(serde_json::to_value(id).expect("json"), id.name(), "{id:?}");
        }
        let mut sorted = SearchProviderId::ORDER;
        sorted.sort();
        assert_eq!(sorted, SearchProviderId::ORDER, "a set of them iterates in the order of asking");
        assert_eq!(SearchProviderId::Duckduckgo.title(), "DuckDuckGo");
        assert_eq!(SearchProviderId::Searxng.title(), "SearXNG");
        let old: Settings = serde_json::from_str("{}").expect("a file from before the web search");
        assert_eq!(old.web_search, WebSearch::default());
        assert!(old.web_search.providers.is_empty() && old.web_search.searxng.is_none());
    }

    /// Issue #305: a provider this version does not know and an address that does not fit are dropped
    /// when the file is read, a damaged entry gives the defaults, never the other settings.
    #[test]
    fn the_web_search_is_read_leniently() {
        let dir = TempDir::new("web-search");
        let path = dir.file("settings.json");
        let file = r#"{"language":"german","webSearch":{"providers":["brave","altavista","wikipedia"],
            "searxng":"https://search.example.org?key=1"}}"#;
        fs::write(&path, file).expect("write");
        let loaded = load_from(&path);
        let known = BTreeSet::from([SearchProviderId::Brave, SearchProviderId::Wikipedia]);
        assert_eq!(loaded.web_search.providers, known, "the unknown one is dropped");
        assert_eq!(loaded.web_search.searxng, None, "an address with a query is dropped");
        let file = r#"{"language":"german","webSearch":{"providers":["exa"],"searxng":"http://10.0.0.5:8888"}}"#;
        fs::write(&path, file).expect("write");
        let loaded = load_from(&path);
        assert_eq!(loaded.web_search.searxng.as_deref(), Some("http://10.0.0.5:8888"), "the local network is fine");
        fs::write(&path, r#"{"language":"german","webSearch":{"providers":7}}"#).expect("write");
        let loaded = load_from(&path);
        assert_eq!(loaded.language, Language::German, "the other settings stay");
        assert_eq!(loaded.web_search, WebSearch::default(), "a damaged entry is the defaults");
        let written = serde_json::to_value(Settings::default()).expect("json");
        assert_eq!(written["webSearch"], serde_json::json!({}), "nothing on, nothing written");
    }

    /// Issue #305: the SearXNG address is `http` or `https` without query and sign-in, `null` or blank
    /// for none; only an address that changes is checked.
    #[test]
    fn a_searxng_address_is_checked() {
        let from = |value: serde_json::Value| WebSearch::address_from(&value);
        assert_eq!(
            from(serde_json::json!(" https://search.example.org ")),
            Ok(Some("https://search.example.org".into()))
        );
        assert_eq!(from(serde_json::json!("http://localhost:8888")), Ok(Some("http://localhost:8888".into())));
        assert_eq!(from(serde_json::Value::Null), Ok(None));
        assert_eq!(from(serde_json::json!("  ")), Ok(None));
        for refused in [
            serde_json::json!("search.example.org"),
            serde_json::json!("ftp://search.example.org"),
            serde_json::json!("https://search.example.org/?q=x"),
            serde_json::json!("https://anna:secret@search.example.org"),
            serde_json::json!(7),
        ] {
            assert!(from(refused.clone()).is_err(), "{refused}");
        }
        let stored = WebSearch { searxng: Some("https://user@old.example.org".into()), ..WebSearch::default() };
        assert_eq!(stored.check_changes(&stored), Ok(()), "a stored address is not checked again");
        let new = WebSearch { searxng: Some("https://new.example.org/?x".into()), ..WebSearch::default() };
        assert!(new.check_changes(&stored).is_err());
        assert_eq!(WebSearch::default().check_changes(&stored), Ok(()), "removing it");
    }

    /// Found in the review of #305: SearXNG counts as askable only with an address; the rest in the
    /// fixed order, as switched on.
    #[test]
    fn searxng_is_askable_only_with_an_address() {
        let mut web = WebSearch::default();
        assert!(web.askable().is_empty());
        web.set_on(SearchProviderId::Wikipedia, true);
        web.set_on(SearchProviderId::Searxng, true);
        web.set_on(SearchProviderId::Brave, true);
        assert_eq!(web.askable(), [SearchProviderId::Brave, SearchProviderId::Wikipedia], "no address yet");
        web.searxng = Some("https://search.example.org".into());
        assert_eq!(web.askable(), [SearchProviderId::Searxng, SearchProviderId::Brave, SearchProviderId::Wikipedia]);
        web.set_on(SearchProviderId::Searxng, false);
        assert_eq!(web.askable(), [SearchProviderId::Brave, SearchProviderId::Wikipedia], "an address alone is not on");
    }

    /// Point 6, issue #305: switching a provider on and setting another SearXNG address is a person's;
    /// switching off and removing the address are not. A client's whole settings keep the providers
    /// on in both and the stored address.
    #[test]
    fn only_people_switch_search_providers_on_and_set_the_address() {
        let mut stored = WebSearch::default();
        stored.set_on(SearchProviderId::Duckduckgo, true);
        stored.searxng = Some("https://search.example.org".into());
        let mut more = stored.clone();
        more.set_on(SearchProviderId::Wikipedia, true);
        assert!(stored.needs_a_person(&more) && !more.needs_a_person(&stored), "on, but off is anyone's");
        let other = WebSearch { searxng: Some("https://other.example.org".into()), ..stored.clone() };
        assert!(stored.needs_a_person(&other), "another address");
        let removed = WebSearch { searxng: None, ..stored.clone() };
        assert!(!stored.needs_a_person(&removed) && !stored.needs_a_person(&stored), "removing, the same");
        assert!(!stored.needs_a_person(&WebSearch::default()), "everything off");

        let kept = stored.from_client(&WebSearch {
            providers: BTreeSet::from([SearchProviderId::Duckduckgo, SearchProviderId::Brave]),
            searxng: Some("https://other.example.org".into()),
        });
        assert_eq!(kept.providers, BTreeSet::from([SearchProviderId::Duckduckgo]), "on only when on in both");
        assert_eq!(kept.searxng, stored.searxng, "the stored address stays");
        let kept = stored.from_client(&WebSearch::default());
        assert!(kept.providers.is_empty(), "a client may switch them off");
        assert_eq!(kept.searxng, stored.searxng, "and the address stays");
        let switch: SearchProviderSwitch =
            serde_json::from_value(serde_json::json!({"provider": "duckduckgo", "enabled": false})).expect("reads");
        assert_eq!(switch, SearchProviderSwitch { provider: SearchProviderId::Duckduckgo, enabled: false });
        assert!(
            serde_json::from_value::<SearchProviderSwitch>(serde_json::json!({"provider": "google", "enabled": true}))
                .is_err()
        );
    }
}
