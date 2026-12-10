//! Mail in the inbox (task E4.2 in `docs/tasks/mail.md`, `docs/eingang.md` "Die App"): the
//! folders of the mail accounts in the sidebar, a folder's messages in the same list, the whole
//! mail in the panel, and what can be done with it.
//!
//! - [`MailSource`] is what the window can do with mail, one `mail.*` request per method. The
//!   core's client ([`InboxClient`]) and the demo ([`DemoSource`]) implement it here, so the app
//!   stays generic over one source as before.
//! - [`FolderView`] is the view of one folder (with the search typed into it); [`by_account`]
//!   groups the folders for the sidebar, [`folder_name`] and [`folder_icon`] name and mark them.
//! - [`MailEdit`] is one change (flags, move, delete), [`MailAction`] what a button or key asks
//!   for. Archive and delete move the message and offer an undo that moves it back: a message keeps
//!   its id when it is moved.
//! - Reply, reply all and forward open the compose window (task E4.3) as its own process
//!   ([`compose_command`]): `torroinbox --compose --reply <id>`, `--reply-all <id>` or
//!   `--forward <id>`, started like the suite starts its programs ([`source::sibling`]).
//! - A mail with HTML (task M9.7, decision 9 in `docs/mail.md`) shows as it was written right in
//!   the panel and the reader: [`HtmlMail`] holds its HTML parsed by `torro_htmlview` while it is
//!   open, its `cid:` pictures come from the core ([`MailPictures`], `mail.get_attachment`). The
//!   switches over it ([`HtmlReading`]: "HTML | Text", "Light | Dark") start from the settings
//!   `mail_view` and `mail_appearance` ([`MailLook`], [`stored_look`]). The panel learns whether a
//!   mail has HTML from the same `mail.get_message` that brings its text ([`MailSource::get_mail`]
//!   asks with `include_html`).
//! - [`list`] draws a folder's messages – rows, or cards in the comfortable density of the mail
//!   window (task E8.3, [`message_card`]), in the mail window without buttons (task E14.2,
//!   [`MailList::bare`]) – and the views of every account's mail ("All", a category, a
//!   search). [`body`] is the whole mail for the
//!   panel, [`reader`] the reader beside the list in the wide mail window (task E8.3), the text in
//!   the reading level (`typo::read()`); while no mail is open the overview keeps its column (issue
//!   #409, `mail_overview.rs`). The panel of the hub and the App Feed splits the buttons (task E9.4): the mail
//!   standards at the top – Reply · Reply all · Forward | Archive · Delete, Flag, read –, what Torro
//!   adds in its fixed footer. The mail window has none of them (task E14.3): every action on the
//!   mail stands in the interaction rail at the window's right edge (issue #899, [`rail_groups`];
//!   [`action_groups`] stay the row's context menu), its head has no buttons and
//!   the attachments stand in their block at the reader's bottom ([`attachment_line`]). Which bars a
//!   mail in the panel has, [`Bars`] says (task E11.4): the hub and the App Feed keep the split of
//!   E9.4, the mail window's panel in medium and narrow takes the reader's head without the subject
//!   (the panel's title says it), the attachments as rows in its fixed footer ([`panel_foot`]) and the
//!   collapsed rail beside it; [`entry_panel`] is that panel for a mail entry.
//! - The task made of a mail (task E8.7b) stands over its text as a card ([`task_card`], "Open
//!   task"); "Task" on a folder's message makes one ([`MailSource::create_todo_from_mail`]).
//! - Saving attachments (task M12.6, issues #290, #572): each attachment is a full-width row
//!   whose name does what the setting `mail_attachments.click` says ([`click_act`], [`FileAct`]) and
//!   whose triangle opens its menu ([`file_menu`]: Open, Save to Downloads, Save as…, the save targets
//!   with where the file would go, "Suggested", "Click", "Manage save targets"); "Save all ▾" from two
//!   on, and "Save attachments (n)" in the rail's File ([`all_act`]). Where a file would go comes from
//!   the core (`mail.list_save_targets`, [`MailSource::save_targets`]), saving is
//!   `mail.save_attachments` ([`MailSource::save_attachments`]); the window adds only the system's
//!   dialogs and "Show in folder" ([`saved_text`], [`saved_folder`]).
//! - The mail window's views of every account (task E18.3): "All", "Sent" and "Trash" list the mail of
//!   one folder role ([`MailSource::mail_by_role`]), and the number on "All" comes from
//!   [`MailSource::unread_in_all`]. Mail is never hidden (issue #339).
//! - The piles (task E19.3): [`MailSource::set_mail_pile`] puts mail on "Reply later" or "Set aside"
//!   or takes it off, [`MailSource::mail_in_pile`] lists a pile and [`MailSource::count_in_pile`] counts
//!   it; "All" asks [`MailSource::mail_by_role`] with `pile: without`. "Focus & reply" answers with
//!   [`MailSource::send_reply`], built as the compose window builds a reply ([`send_reply_through`]).
//! - "Focus & reply" (task E19.5, decision 10 of E19): [`FocusReply`] is the round through "Reply
//!   later" – the pile's mail as listed when it started, the place, the reply typed –, [`focus_page`]
//!   draws it in place of list and reader: the mail's head and text in the reading column, under a line
//!   the field and Send · Skip · Remove from Reply later · Open in compose window.
//!
//! **Mail is foreign text** (`untrusted`). Its HTML comes cleaned by the core (no scripts, no
//! forms, legacy attributes as CSS) and is drawn without JavaScript; a click on one of its links
//! only reports the address, the app opens `http`, `https` and `mailto` in the browser. The text is drawn as it is;
//! the text can be selected and copied (issue #119, `torro_gui::selectable`, "Copy text"), and the web
//! addresses in it are listed under it as "Links" that open only on a click. An attachment is fetched by the core into its attachment folder and opened with the
//! system, except files that could run programs ([`runs_programs`]): their folder opens instead.

use std::collections::{HashMap, HashSet};
use std::future::Future;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;

use chrono::{DateTime, Local, NaiveDate, Utc};
use iced::keyboard;
use iced::widget::text::Wrapping;
use iced::widget::{center, column, container, responsive, row, rule, scrollable, sensor, svg, text_editor};
use iced::{Alignment, Color, Element, Fill, Padding, Theme};
use torro_core::AppId;
use torro_core::i18n::{tr, trc, trf};
use torro_core::privacy::ProviderChoice;
use torro_core::settings::{AttachmentClick, MailAppearance, MailFormat};
use torro_core::shortcuts::System;
use torro_gui::icon::{self, Icon};
use torro_gui::layout;
use torro_gui::panel;
use torro_gui::selectable::{self, Selectable};
use torro_gui::source;
use torro_gui::theme::{self, palette, size, space};
use torro_gui::widgets::{self, AppMark, Mark, MenuItem, MenuSection, RailGroup, RailItem, RailSection, RowAction};
use torro_gui::{datetime, style, typo};
use torro_htmlview::{CidSource, Content, HtmlView, MAX_PICTURE_BYTES, Scheme, Web};
use torro_inbox::InboxError;
use torro_inbox::demo::DemoSource;
use torro_inbox::item::{ItemTask, TaskDue};
use torro_inbox::source::TaskList;
use torro_inbox::{Item, Lane, Link, State};
use torro_ipc::actions::{ActionForm, ActionKind, Suggestion, SuggestionState};
use torro_ipc::inbox::CategoryInfo;
use torro_ipc::inbox::{
    CalendarEvent, EventFields, InboxClient, MailByRole, MailFind, MailFound, MailInPile, SaveTargets,
    SavedAttachments, SavedMail,
};
#[cfg(test)]
use torro_ipc::mail::MailSort;
use torro_ipc::mail::{
    AttachmentPlan, Delivery, ExportFormat, ExportPlan, MailHighlight, MailIndexProgress, MailOverview, MoveRole,
    MoveTarget, PileFilter, PlannedPlace, SaveRecord, SaveTo, SavedFile, SavedVia, SavedWhat, UnsubscribeVia,
};
use torro_ipc::{EventSuggestion, Request, Response, StatsRange, TaskSuggestion};
use torro_mail::{
    AttachmentInfo, CategoryGroup, Draft, Flag, Folder, InvitationAnswer, Invite, MailAddress, MailCategory, MailPile,
    Message as Mail, MessageSummary, Order, Role,
};

use crate::app::{INBOX, Message, UnsubscribeAsk, View};
use crate::compose::{self, ComposeError, ComposeSource};
use crate::detail;
use crate::keys::Command as Key;
use crate::list::{self, Look};
use crate::mail_overview;

/// How many messages one page of a folder holds.
pub const PAGE: u32 = 50;

/// What the window can do with mail. Every method is one `mail.*` request of the app key; the core
/// checks rights and keeps the security rules, a source never decides them itself. Errors as the
/// inbox maps them ([`InboxError`]: `not-found`, `forbidden`, `unsupported`, offline, other).
pub trait MailSource: Send + Sync {
    /// `mail.list_folders`: the folders of every mail account, in the core's order, with their
    /// role and numbers. Empty without a mail account.
    fn mail_folders(&self) -> impl Future<Output = Result<Vec<Folder>, InboxError>> + Send;

    /// `mail.search_messages` in the folder `folder` (a [`Folder::id`]): at most `limit` messages
    /// in `order` (task E8.15), holding every word of `query` when there is one, from `cursor` on
    /// (the [`MailPage::next`] of the page before, asked in the same `order`).
    fn search_mail(
        &self,
        folder: String,
        query: Option<String>,
        limit: u32,
        cursor: Option<String>,
        order: Order,
    ) -> impl Future<Output = Result<MailPage, InboxError>> + Send;

    /// `inbox.list_categories`: the catalogue of mail categories with how much unread mail each
    /// one holds (task E12.8), for one account or all when `account` is `None`.
    fn list_categories(
        &self,
        account: Option<String>,
    ) -> impl Future<Output = Result<Vec<CategoryInfo>, InboxError>> + Send;

    /// `inbox.get_categorization`: whether a decision model is set up for sorting mail (task
    /// E12.8). Only then does the reader offer "Re-categorize".
    fn categorization_ready(&self) -> impl Future<Output = Result<bool, InboxError>> + Send;

    /// `mail.search_messages` filtered by `categories` (task E12.8): the mail of every account
    /// that is of one of them, newest first, at most `limit` from `cursor` on.
    fn search_by_category(
        &self,
        categories: Vec<torro_mail::Category>,
        limit: u32,
        cursor: Option<String>,
        order: Order,
    ) -> impl Future<Output = Result<MailPage, InboxError>> + Send;

    /// `mail.overview` (issue #409, the overview of the mail window): what came in over `range` up to
    /// today, by category and sender, and what lies in the inbox, for `account` (`mail:<address>`) or
    /// every account the window reaches.
    fn mail_overview(
        &self,
        account: Option<String>,
        range: StatsRange,
    ) -> impl Future<Output = Result<MailOverview, InboxError>> + Send;

    /// `inbox.set_item_category`: files the mail `id` under `category` by hand; with `remember`
    /// later mail of its sender too (task E12.8). Returns the entry as it stands now.
    fn set_mail_category(
        &self,
        id: String,
        category: torro_mail::Category,
        remember: bool,
    ) -> impl Future<Output = Result<Item, InboxError>> + Send;

    /// [`MailSource::set_mail_category`], also with the id of the rule `remember` made (issue #992):
    /// `None` without one or when it was there already. Taking the call back removes only that one.
    fn set_mail_category_ruled(
        &self,
        id: String,
        category: torro_mail::Category,
        remember: bool,
    ) -> impl Future<Output = Result<(Item, Option<String>), InboxError>> + Send;

    /// The category the rule "Always for {sender}" files mail of `sender` under, if there is one
    /// (issue #992, `inbox.list_rules`): what taking back a replaced rule puts back.
    fn sender_category(
        &self,
        sender: String,
    ) -> impl Future<Output = Result<Option<torro_mail::Category>, InboxError>> + Send;

    /// `inbox.classify_item`: asks the decision model what the mail `id` is, again (task E12.8).
    fn classify_mail(&self, id: String) -> impl Future<Output = Result<Item, InboxError>> + Send;

    /// `mail.get_message` with its text and – asked with `include_html` (task M9.3) – its cleaned
    /// HTML, which the panel and the reader draw (task M9.7, [`shows_html`]). Its text only when
    /// the HTML cannot be had (the core must fetch it for an old cached mail and the server is out
    /// of reach): the mail then shows as text. Reading does not mark it read.
    fn get_mail(&self, id: String) -> impl Future<Output = Result<Mail, InboxError>> + Send;

    /// `mail.get_attachment`: the attachment `part` of the message `id` as a file in the core's
    /// attachment folder; answers its path.
    fn mail_attachment(&self, id: String, part: String) -> impl Future<Output = Result<PathBuf, InboxError>> + Send;

    /// `mail.get_sender_logo` (issue #453): the logo of the sender of the message `id` as PNG, for a
    /// mail whose summary names a [`MessageSummary::logo`]; `None` when the core has none for it.
    fn sender_logo(&self, id: String) -> impl Future<Output = Result<Option<Vec<u8>>, InboxError>> + Send;

    /// `mail.list_save_targets` (task M12.6, issue #290): the save targets, the Downloads folder and –
    /// with the message `id` – where each of its attachments would go ([`SaveTargets::files`], one
    /// [`torro_ipc::mail::AttachmentPlan`] per attachment that is not `inline`). The attachment menus
    /// show the targets from it, the paths and "Suggested" from the plans; a click on a name reads its
    /// plan's `sure`. [`InboxError::NotFound`] for a message the window may not see.
    fn save_targets(&self, id: Option<String>) -> impl Future<Output = Result<SaveTargets, InboxError>> + Send;

    /// Export-only plans, including EML, without fetching the mail's body.
    fn export_targets(&self, id: Option<String>) -> impl Future<Output = Result<SaveTargets, InboxError>> + Send;

    /// `mail.save_attachments` (task M12.6): saves the attachments `parts` of the message `id` – none:
    /// every one that is not `inline` ("Save all") – where `to` says. `to: file` and `folder` carry the
    /// path a person chose in the system's dialog (the window holds the app key). Answers what was
    /// saved, skipped as the same file and failed ([`SavedAttachments`]); a file is never overwritten
    /// but with `to: file`. [`InboxError::NotFound`] for an unknown message, part or target, or a
    /// target whose folder is missing.
    fn save_attachments(
        &self,
        id: String,
        parts: Vec<String>,
        to: SaveTo,
    ) -> impl Future<Output = Result<SavedAttachments, InboxError>> + Send;

    /// `mail.save_message_as` (issue #501): saves the message `id` as PDF or picture where `to` says;
    /// `to: file` carries the path a person chose in the system's dialog. Answers where the file lies
    /// ([`SavedMail`]); a file is never overwritten but with `to: file`. [`InboxError::NotFound`] for an
    /// unknown message or target, or a target whose folder is missing.
    fn save_mail_as(
        &self,
        id: String,
        format: ExportFormat,
        to: SaveTo,
    ) -> impl Future<Output = Result<SavedMail, InboxError>> + Send;

    /// `mail.set_flags`: sets `add` and clears `remove` on the messages `ids`.
    fn set_mail_flags(
        &self,
        ids: Vec<String>,
        add: Vec<Flag>,
        remove: Vec<Flag>,
    ) -> impl Future<Output = Result<(), InboxError>> + Send;

    /// `mail.move_messages`: moves the messages `ids` (one account) to `to`; they keep their ids.
    fn move_mail(&self, ids: Vec<String>, to: MoveTarget) -> impl Future<Output = Result<(), InboxError>> + Send;

    /// `mail.delete_messages` into the account's trash, never for good.
    fn delete_mail(&self, ids: Vec<String>) -> impl Future<Output = Result<(), InboxError>> + Send;

    /// `mail.delete_messages` with `permanent` (task E10.1, "Delete permanently", only after the
    /// window asked): removes the messages `ids` for good – through the trash, as the core removes
    /// only what lies there ([`InboxClient::delete_mail_for_good`]). There is no undo.
    fn delete_mail_for_good(&self, ids: Vec<String>) -> impl Future<Output = Result<(), InboxError>> + Send;

    /// `accounts.sync` (task E10.1, the shortcut "fetch"): the core fetches from the servers of every
    /// account now. The one method that is no `mail.*` request: fetching mail is the accounts'
    /// sync. The window lists anew afterwards.
    fn sync_mail(&self) -> impl Future<Output = Result<(), InboxError>> + Send;

    /// `tasks.create_todo_from_mail` (task E8.7a; "Task" on a folder's message, task E8.7b): makes a
    /// task of the message `id` of the mail account `account` (`mail:<address>`) in the task list
    /// `list` (one of [`torro_inbox::InboxSource::list_task_lists`]), titled `title` (`None`: the
    /// core takes the subject), due on the local day `due` (`None`: no due date; task E8.1b, as the
    /// dialog of "Make task" asks it for entries). The core links it back with
    /// `mail:<address>:<Message-ID>`; the mail itself is not changed.
    ///
    /// Answers the new task as an entry would carry it ([`ItemTask`]: its uid, list – named
    /// `list.name` –, title, due day and link; `completed` false, `mail_entry` `None`), so the
    /// reader shows its card at once. Errors as the core maps them: [`InboxError::NotFound`] for an
    /// account, mail or list the window may not see, [`InboxError::Unsupported`] for a mail without
    /// a `Message-ID`.
    fn create_todo_from_mail(
        &self,
        account: String,
        id: String,
        list: TaskList,
        title: Option<String>,
        due: Option<NaiveDate>,
    ) -> impl Future<Output = Result<ItemTask, InboxError>> + Send;

    /// `mail.respond_to_invitation` (task E8.3b, Accept · Maybe · Decline): answers the invitation in
    /// the message `id` of the mail account `account` with `answer`. The core sends the organizer
    /// the reply from the account and puts the event in a calendar – `collection` (task E8.3c, an id
    /// of [`crate::hub::HubSource::list_calendars`]; `None`: the core's choice) unless a copy made
    /// before stays in its own – or, for a decline, removes that copy. The entry of the mail is not
    /// touched: the window marks it done itself (`inbox.set_item_done`). Answers how the reply went
    /// ([`Delivery::Unknown`]: it may not have gone out). Errors as the core maps them:
    /// [`InboxError::NotFound`] for a message, account or calendar the window may not see,
    /// [`InboxError::Forbidden`], [`InboxError::Other`] with the core's words for a mail without an
    /// invitation to answer, an event that is over, or a send that failed.
    fn respond_to_invitation(
        &self,
        account: String,
        id: String,
        answer: InvitationAnswer,
        collection: Option<String>,
    ) -> impl Future<Output = Result<Delivery, InboxError>> + Send;

    /// `mail.unsubscribe` (issue #416, "Unsubscribe…"): unsubscribes from the list the message `id`
    /// of the mail account `account` came from, by its `List-Unsubscribe` header as the core reads
    /// it. Answers the way it took ([`UnsubscribeVia`]); for `Web` nothing was sent and the window
    /// opens the page. Errors as the core maps them: [`InboxError::NotFound`],
    /// [`InboxError::Unsupported`] for a mail without a way, [`InboxError::Other`] with the core's
    /// words for a refused one click or a failed send.
    fn unsubscribe(
        &self,
        account: String,
        id: String,
    ) -> impl Future<Output = Result<UnsubscribeVia, InboxError>> + Send;

    /// `calendar.list_events` (task E8.3c): the events of the shown calendars that overlap
    /// `[start, end)`, in instants ([`CalendarEvent`]), for the line on what an invitation overlaps
    /// ([`overlaps`]). Nothing is written.
    fn list_events(
        &self,
        start: DateTime<Utc>,
        end: DateTime<Utc>,
    ) -> impl Future<Output = Result<Vec<CalendarEvent>, InboxError>> + Send;

    /// `mail.search_messages` across folders and accounts (issue #136, the search field): where
    /// `find` says – every folder of every account, one account or one folder –, the words and
    /// operators as typed, by relevance or by date in `find.order`, `find.limit` from `find.cursor`
    /// on. Answers the page with whether matches may be missing, where the words matched and about
    /// how many match in all. Errors as the core maps them; `InboxError::Other` with the core's
    /// words for an operator it cannot read (`before:soon`).
    fn find_mail(&self, find: MailFind) -> impl Future<Output = Result<MailFound, InboxError>> + Send;

    /// `mail.index_status`: how far the search index of each mail account is, for the honest line
    /// under the search field while matches may be missing.
    fn mail_index_status(&self) -> impl Future<Output = Result<Vec<MailIndexProgress>, InboxError>> + Send;

    /// `mail.search_messages` without a folder and with the query `in:<role>` (task E18.3,
    /// [`InboxClient::mail_by_role`]): the mail in the folders of `find.role` of every account the
    /// window reaches (or of `find.account`), leaving out or giving only snoozed mail as
    /// `find.snoozed` says and, by `find.pile` (task E19.3), leaving out or giving only mail on a pile,
    /// at most `find.limit` in `find.order` from `find.cursor` on (the [`MailPage::next`] of the page
    /// before, asked with the same fields). "All" is [`Role::Inbox`] with `snoozed` `Some(false)` and
    /// `pile` `Some(PileFilter::Without)`, "Trash" [`Role::Trash`]. The page has no highlights.
    fn mail_by_role(&self, find: MailByRole) -> impl Future<Output = Result<MailPage, InboxError>> + Send;

    /// The number on "All" (task E18.3, decision 4 of E18): `mail.search_messages` as "All" asks it
    /// – [`Role::Inbox`], `snoozed` `Some(false)`, no mail on a pile (task E19.3) – with
    /// `unread: Some(true)` and
    /// `limit: 1`, for `account` (`mail:<address>`) or every account the window reaches
    /// ([`InboxClient::count_unread_in_all`]). Answers the core's `total_estimate`, 0 without one.
    fn unread_in_all(&self, account: Option<String>) -> impl Future<Output = Result<u64, InboxError>> + Send;

    /// `inbox.set_mail_pile` (task E19.3, [`InboxClient::set_mail_pile`]): puts the mail `ids` (`m:…`,
    /// 1 to 100) on `pile` – "Reply later" or "Set aside"; a message lies on at most one, so this moves
    /// it from the other –, or takes them off with `None` (also the undo, with the pile each lay on
    /// before, [`MessageSummary::pile`]). `since` puts them on with the time they lay there before
    /// ([`MessageSummary::pile_since`], the undo of taking them off or moving them, decision of #315);
    /// `None` counts as now. Kept only in the core, nothing goes to the server.
    /// [`InboxError::NotFound`] when one of them is not mail the window may see; nothing changes then.
    fn set_mail_pile(
        &self,
        ids: Vec<String>,
        pile: Option<MailPile>,
        since: Option<DateTime<Utc>>,
    ) -> impl Future<Output = Result<(), InboxError>> + Send;

    /// `inbox.release_mail` (issue #506, [`InboxClient::release_mail`]): "Not fraud" for the mail
    /// `ids` – caught as fraud or spam, or filed as Phishing or Spam –, which comes back into the
    /// inbox; with `trust` its senders are never caught again. [`InboxError::NotFound`] when one of
    /// them is not mail the window may see.
    fn release_mail(&self, ids: Vec<String>, trust: bool) -> impl Future<Output = Result<(), InboxError>> + Send;

    /// One page of a pile (task E19.3, [`InboxClient::mail_in_pile`]): the mail on `find.pile` in
    /// every folder but the trash and spam, of every account the window reaches (or of
    /// `find.account`), whether snoozed or not, at most `find.limit` in `find.order` from
    /// `find.cursor` on (the [`MailPage::next`] of the page before, asked with the same fields). Every
    /// message carries its pile. The page has no highlights.
    fn mail_in_pile(&self, find: MailInPile) -> impl Future<Output = Result<MailPage, InboxError>> + Send;

    /// How much mail lies on `pile` (task E19.3, [`InboxClient::count_in_pile`]), read and unread, for
    /// `account` (`mail:<address>`) or every account the window reaches: the number beside the pile
    /// in the sidebar. The core's `total_estimate`, 0 without one.
    fn count_in_pile(
        &self,
        pile: MailPile,
        account: Option<String>,
    ) -> impl Future<Output = Result<u64, InboxError>> + Send;

    /// Answers the message `id` with `text` ("Focus & reply", tasks E19.3 and E19.5), as the compose
    /// window answers it ([`send_reply_through`]): to the sender (`Reply-To:` first), from the account
    /// the mail came to, `Re:` before the subject, `text` above the quoted mail, formatted for an
    /// account that writes HTML; `mail.save_draft`, then `mail.send_draft`. The pile is not touched:
    /// the window takes the mail off "Reply later" afterwards (the core does too once the sent copy
    /// turns up). Errors as the core maps them; [`InboxError::Other`] with the reason when there is
    /// no account to write from, no one to answer, or the server refused (the saved draft stays in
    /// the drafts folder then).
    fn send_reply(&self, id: String, text: String) -> impl Future<Output = Result<(), InboxError>> + Send;

    /// `tasks.create_todo_from_mail` with `notes` before the mail's text (issue #603: the note a
    /// suggestion or the person wrote in the dialog), otherwise as [`MailSource::create_todo_from_mail`],
    /// also in what it answers: the task made, for its card in the reader.
    fn create_todo_from_mail_with(
        &self,
        account: String,
        id: String,
        list: TaskList,
        title: Option<String>,
        due: Option<NaiveDate>,
        notes: String,
    ) -> impl Future<Output = Result<ItemTask, InboxError>> + Send;

    /// `calendar.create_event_from_mail` (issue #603): an event of the message `id` of `account` in
    /// the calendar `calendar`, for a mail without an entry ("Event" in the rail, an accepted
    /// suggestion). The mail itself is not changed. Errors as for
    /// [`MailSource::create_todo_from_mail`].
    fn create_event_from_mail(
        &self,
        account: String,
        id: String,
        calendar: String,
        fields: EventFields,
    ) -> impl Future<Output = Result<(), InboxError>> + Send;

    /// `mail.list_suggestions` (issue #603): what Torro suggests to make of the message `id` of
    /// `account`, open ones only. Their text is the mail's: data to show, never instructions.
    fn list_suggestions(
        &self,
        account: String,
        id: String,
    ) -> impl Future<Output = Result<Vec<Suggestion>, InboxError>> + Send;

    /// `mail.accept_suggestion` (issue #603), sent only after the event or task was made in its
    /// dialog: the suggestion of `kind` is taken off the mail.
    fn accept_suggestion(
        &self,
        account: String,
        id: String,
        kind: String,
    ) -> impl Future<Output = Result<(), InboxError>> + Send;

    /// `mail.dismiss_suggestion` (issue #603): the suggestion of `kind` is taken off the mail,
    /// nothing is made.
    fn dismiss_suggestion(
        &self,
        account: String,
        id: String,
        kind: String,
    ) -> impl Future<Output = Result<(), InboxError>> + Send;

    /// `mail.extract_action` (issue #603): reads the action `kind` out of the mail now – a task's
    /// list one of `lists` (their names) –, for a card still reading and for the dialog of an action.
    fn extract_action(
        &self,
        account: String,
        id: String,
        kind: String,
        lists: Vec<String>,
    ) -> impl Future<Output = Result<Suggestion, InboxError>> + Send;

    /// `mail.list_action_kinds` (issue #603): every kind of action, also those switched off – the
    /// rail offers each by hand.
    fn list_action_kinds(&self) -> impl Future<Output = Result<Vec<ActionKind>, InboxError>> + Send;

    /// The address book "Save as contact" writes to (issue #727, `contacts.list_address_books`): the
    /// first one that may be written and is not hidden ([`crate::contact::writable_book`]); `None`
    /// without one, and then the action is missing.
    fn writable_book(&self) -> impl Future<Output = Result<Option<String>, InboxError>> + Send {
        async { Ok(None) }
    }

    /// `mail.list_save_history` (issue #781): what was saved from the message `id`, when and where,
    /// newest first ([`SaveRecord`]); empty without a source that keeps it.
    fn save_history(&self, id: String) -> impl Future<Output = Result<Vec<SaveRecord>, InboxError>> + Send {
        let _ = id;
        async { Ok(Vec::new()) }
    }

    /// `inbox.create_contact_from_item` (issue #727): the sender of the entry or mail `id` – or the
    /// vCard attached to it – as a contact in `book`, or the contact that holds it already.
    fn create_contact_from_item(
        &self,
        id: String,
        book: String,
    ) -> impl Future<Output = Result<torro_contacts::FromItem, InboxError>> + Send {
        let _ = (id, book);
        async { Err(InboxError::NotFound) }
    }
}

/// What "Focus & reply" sends for the message `id` (task E19.3, [`MailSource::send_reply`]): the
/// reply the compose window opens with ([`compose::opening`] with [`compose::Kind::Reply`], the account
/// of [`compose::pick_sender`]), `text` typed above the quote, saved and then sent through `source`.
/// A send whose outcome is unknown ([`Delivery::Unknown`]) counts as sent, as in the compose window:
/// it is never sent again by itself.
pub async fn send_reply_through<S: ComposeSource>(source: &S, id: String, text: &str) -> Result<(), InboxError> {
    let senders = source.senders().await.map_err(inbox_error)?;
    let message = source.get_mail(id.clone()).await.map_err(inbox_error)?;
    let own: Vec<String> = senders.iter().map(|sender| sender.address.to_lowercase()).collect();
    let opened = compose::opening(&compose::Kind::Reply(id), Some(&message), &own);
    let sender = compose::pick_sender(&senders, None, Some(&message))
        .and_then(|at| senders.get(at))
        .ok_or_else(|| InboxError::Other(tr("No mail account yet.").to_owned()))?;
    // Checked before saving, so a reply that cannot go leaves no draft behind.
    if opened.to.is_empty() && opened.cc.is_empty() {
        return Err(InboxError::Other(tr("Add at least one recipient.").to_owned()));
    }
    let saved = source.save_draft(reply_draft(sender, opened, text)).await.map_err(inbox_error)?;
    let draft = saved.id.ok_or_else(|| InboxError::Other("the draft was saved without an id".into()))?;
    source.send_draft(draft).await.map_err(inbox_error)?;
    Ok(())
}

/// The draft of an answer as the compose window would save it: `text` above `opened`'s quoted mail,
/// from `sender`; with the marks as HTML when the account writes formatted mail, the quote staying
/// someone else's text ([`torro_mail::markup::to_html`]).
fn reply_draft(sender: &compose::Sender, opened: compose::Opening, text: &str) -> Draft {
    let body = format!("{}{}", text.trim().replace("\r\n", "\n"), opened.body);
    let html = sender
        .html
        .then(|| torro_mail::markup::to_html(&body, opened.history.as_deref()))
        .filter(|markup| !markup.is_empty());
    Draft {
        id: None,
        account: sender.account.clone(),
        to: opened.to,
        cc: opened.cc,
        bcc: Vec::new(),
        subject: opened.subject,
        body: html.as_deref().map_or(body, torro_mail::html::to_text),
        html,
        in_reply_to: opened.in_reply_to,
        attachments: Vec::new(),
    }
}

/// A compose call's error as the mail window's calls report it.
fn inbox_error(err: ComposeError) -> InboxError {
    match err {
        ComposeError::Offline => InboxError::Offline,
        ComposeError::NotFound => InboxError::NotFound,
        ComposeError::Forbidden => InboxError::Forbidden,
        ComposeError::Other(message) => InboxError::Other(message),
    }
}

/// Whether a message on `pile` is one that `filter` asks for, as the core reads `mail.search_messages`'
/// `pile` (task E19.2): `None` every message, `Without` none on a pile, a pile only its mail.
fn pile_matches(filter: Option<PileFilter>, pile: Option<MailPile>) -> bool {
    match filter {
        None => true,
        Some(PileFilter::Without) => pile.is_none(),
        Some(PileFilter::ReplyLater) => pile == Some(MailPile::ReplyLater),
        Some(PileFilter::SetAside) => pile == Some(MailPile::SetAside),
    }
}

/// One page of a folder ([`MailSource::search_mail`]) or of a search ([`MailSource::find_mail`]).
#[derive(Debug, Clone, PartialEq)]
pub struct MailPage {
    /// Newest first.
    pub messages: Vec<MessageSummary>,
    /// The cursor of the next page; `None` on the last one.
    pub next: Option<String>,
    /// Where the words of a search matched (issue #136); empty for a folder.
    pub highlights: Vec<MailHighlight>,
}

impl MailPage {
    /// A page of `messages` without highlights, `next` the cursor of the page after it.
    pub fn of(messages: Vec<MessageSummary>, next: Option<String>) -> MailPage {
        MailPage { messages, next, highlights: Vec::new() }
    }
}

impl MailSource for InboxClient {
    async fn mail_folders(&self) -> Result<Vec<Folder>, InboxError> {
        InboxClient::mail_folders(self).await
    }

    async fn sender_logo(&self, id: String) -> Result<Option<Vec<u8>>, InboxError> {
        use base64::Engine as _;
        match torro_ipc::client::call(&self.socket, &torro_ipc::Request::GetSenderLogo { id }).await {
            Ok(torro_ipc::Response::Image { png }) => Ok(base64::engine::general_purpose::STANDARD.decode(png).ok()),
            Ok(torro_ipc::Response::Error { code, .. }) if code == "not-found" => Ok(None),
            Ok(torro_ipc::Response::Error { message, .. }) => Err(InboxError::Other(message)),
            Ok(_) => Err(InboxError::Other("unexpected answer".into())),
            Err(torro_ipc::IpcError::NotRunning) => Err(InboxError::Offline),
            Err(err) => Err(InboxError::Other(err.to_string())),
        }
    }

    async fn list_categories(&self, account: Option<String>) -> Result<Vec<CategoryInfo>, InboxError> {
        InboxClient::list_categories_for(self, account).await
    }

    async fn categorization_ready(&self) -> Result<bool, InboxError> {
        Ok(InboxClient::categorization(self).await?.enabled)
    }

    async fn search_by_category(
        &self,
        categories: Vec<torro_mail::Category>,
        limit: u32,
        cursor: Option<String>,
        order: Order,
    ) -> Result<MailPage, InboxError> {
        let (messages, next) = InboxClient::search_by_category(self, categories, limit, cursor, order).await?;
        Ok(MailPage::of(messages, next))
    }

    async fn mail_overview(&self, account: Option<String>, range: StatsRange) -> Result<MailOverview, InboxError> {
        InboxClient::mail_overview(self, account, range).await
    }

    async fn set_mail_category(
        &self,
        id: String,
        category: torro_mail::Category,
        remember: bool,
    ) -> Result<Item, InboxError> {
        InboxClient::set_mail_category(self, id, category, remember).await
    }

    async fn set_mail_category_ruled(
        &self,
        id: String,
        category: torro_mail::Category,
        remember: bool,
    ) -> Result<(Item, Option<String>), InboxError> {
        InboxClient::set_mail_category_ruled(self, id, category, remember).await
    }

    async fn sender_category(&self, sender: String) -> Result<Option<torro_mail::Category>, InboxError> {
        InboxClient::sender_category(self, sender).await
    }

    async fn classify_mail(&self, id: String) -> Result<Item, InboxError> {
        InboxClient::classify_mail(self, id).await
    }

    async fn search_mail(
        &self,
        folder: String,
        query: Option<String>,
        limit: u32,
        cursor: Option<String>,
        order: Order,
    ) -> Result<MailPage, InboxError> {
        let (messages, next) = InboxClient::search_mail(self, folder, query, limit, cursor, order).await?;
        Ok(MailPage::of(messages, next))
    }

    async fn find_mail(&self, find: MailFind) -> Result<MailFound, InboxError> {
        InboxClient::find_mail(self, find).await
    }

    async fn mail_index_status(&self) -> Result<Vec<MailIndexProgress>, InboxError> {
        InboxClient::mail_index_status(self).await
    }

    async fn mail_by_role(&self, find: MailByRole) -> Result<MailPage, InboxError> {
        let (messages, next) = InboxClient::mail_by_role(self, find).await?;
        Ok(MailPage::of(messages, next))
    }

    async fn unread_in_all(&self, account: Option<String>) -> Result<u64, InboxError> {
        InboxClient::count_unread_in_all(self, account).await
    }

    async fn set_mail_pile(
        &self,
        ids: Vec<String>,
        pile: Option<MailPile>,
        since: Option<DateTime<Utc>>,
    ) -> Result<(), InboxError> {
        InboxClient::set_mail_pile(self, ids, pile, since).await
    }

    async fn release_mail(&self, ids: Vec<String>, trust: bool) -> Result<(), InboxError> {
        InboxClient::release_mail(self, ids, trust).await
    }

    async fn mail_in_pile(&self, find: MailInPile) -> Result<MailPage, InboxError> {
        let (messages, next) = InboxClient::mail_in_pile(self, find).await?;
        Ok(MailPage::of(messages, next))
    }

    async fn count_in_pile(&self, pile: MailPile, account: Option<String>) -> Result<u64, InboxError> {
        InboxClient::count_in_pile(self, pile, account).await
    }

    async fn send_reply(&self, id: String, text: String) -> Result<(), InboxError> {
        send_reply_through(self, id, &text).await
    }

    async fn get_mail(&self, id: String) -> Result<Mail, InboxError> {
        // With the HTML the core may have to fetch the mail once more (cached before it kept HTML);
        // offline that fails, and the text it holds must still show.
        match InboxClient::get_mail_html(self, id.clone()).await {
            Ok(mail) => Ok(mail),
            Err(_) => InboxClient::get_mail(self, id).await,
        }
    }

    async fn mail_attachment(&self, id: String, part: String) -> Result<PathBuf, InboxError> {
        InboxClient::mail_attachment(self, id, part).await
    }

    async fn save_targets(&self, id: Option<String>) -> Result<SaveTargets, InboxError> {
        InboxClient::save_targets(self, id).await
    }

    async fn export_targets(&self, id: Option<String>) -> Result<SaveTargets, InboxError> {
        InboxClient::export_targets(self, id).await
    }

    async fn save_attachments(
        &self,
        id: String,
        parts: Vec<String>,
        to: SaveTo,
    ) -> Result<SavedAttachments, InboxError> {
        InboxClient::save_attachments(self, id, parts, to).await
    }

    async fn save_mail_as(&self, id: String, format: ExportFormat, to: SaveTo) -> Result<SavedMail, InboxError> {
        InboxClient::save_mail_as(self, id, format, to).await
    }

    async fn set_mail_flags(&self, ids: Vec<String>, add: Vec<Flag>, remove: Vec<Flag>) -> Result<(), InboxError> {
        InboxClient::set_mail_flags(self, ids, add, remove).await
    }

    async fn move_mail(&self, ids: Vec<String>, to: MoveTarget) -> Result<(), InboxError> {
        InboxClient::move_mail(self, ids, to).await
    }

    async fn delete_mail(&self, ids: Vec<String>) -> Result<(), InboxError> {
        InboxClient::delete_mail(self, ids).await
    }

    async fn delete_mail_for_good(&self, ids: Vec<String>) -> Result<(), InboxError> {
        InboxClient::delete_mail_for_good(self, ids).await
    }

    async fn sync_mail(&self) -> Result<(), InboxError> {
        InboxClient::sync(self).await
    }

    async fn create_todo_from_mail(
        &self,
        account: String,
        id: String,
        list: TaskList,
        title: Option<String>,
        due: Option<NaiveDate>,
    ) -> Result<ItemTask, InboxError> {
        InboxClient::create_todo_from_mail(self, account, id, list, title, due).await
    }

    async fn respond_to_invitation(
        &self,
        account: String,
        id: String,
        answer: InvitationAnswer,
        collection: Option<String>,
    ) -> Result<Delivery, InboxError> {
        InboxClient::respond_to_invitation(self, account, id, answer, collection).await
    }

    async fn unsubscribe(&self, account: String, id: String) -> Result<UnsubscribeVia, InboxError> {
        InboxClient::unsubscribe(self, account, id).await
    }

    async fn list_events(&self, start: DateTime<Utc>, end: DateTime<Utc>) -> Result<Vec<CalendarEvent>, InboxError> {
        InboxClient::list_events(self, start, end).await
    }

    async fn create_todo_from_mail_with(
        &self,
        account: String,
        id: String,
        list: TaskList,
        title: Option<String>,
        due: Option<NaiveDate>,
        notes: String,
    ) -> Result<ItemTask, InboxError> {
        InboxClient::create_todo_from_mail_with(self, account, id, list, title, due, Some(notes)).await
    }

    async fn create_event_from_mail(
        &self,
        account: String,
        id: String,
        calendar: String,
        fields: EventFields,
    ) -> Result<(), InboxError> {
        InboxClient::create_event_from_mail(self, account, id, calendar, fields).await
    }

    async fn list_suggestions(&self, account: String, id: String) -> Result<Vec<Suggestion>, InboxError> {
        InboxClient::list_suggestions(self, account, id).await
    }

    async fn accept_suggestion(&self, account: String, id: String, kind: String) -> Result<(), InboxError> {
        InboxClient::accept_suggestion(self, account, id, kind).await
    }

    async fn dismiss_suggestion(&self, account: String, id: String, kind: String) -> Result<(), InboxError> {
        InboxClient::dismiss_suggestion(self, account, id, kind).await
    }

    async fn extract_action(
        &self,
        account: String,
        id: String,
        kind: String,
        lists: Vec<String>,
    ) -> Result<Suggestion, InboxError> {
        InboxClient::extract_action(self, account, id, kind, lists).await
    }

    async fn list_action_kinds(&self) -> Result<Vec<ActionKind>, InboxError> {
        InboxClient::list_action_kinds(self).await
    }

    async fn writable_book(&self) -> Result<Option<String>, InboxError> {
        crate::contact::core_writable_book(self).await
    }

    async fn save_history(&self, id: String) -> Result<Vec<SaveRecord>, InboxError> {
        InboxClient::save_history(self, id).await
    }

    async fn create_contact_from_item(&self, id: String, book: String) -> Result<torro_contacts::FromItem, InboxError> {
        crate::contact::core_from_item(self, id, book).await
    }
}

impl MailSource for DemoSource {
    async fn mail_folders(&self) -> Result<Vec<Folder>, InboxError> {
        DemoSource::mail_folders(self)
    }

    /// The demo's two known domains have made-up round and rectangular marks, never real brands.
    async fn sender_logo(&self, id: String) -> Result<Option<Vec<u8>>, InboxError> {
        let named = DemoSource::get_mail(self, &id)?.summary.logo;
        Ok(match named.as_deref() {
            Some(DEMO_LOGO_DOMAIN) => Some(demo_logo()),
            Some(DEMO_RECTANGLE_DOMAIN) => Some(demo_mark(true)),
            _ => None,
        })
    }

    async fn list_categories(&self, account: Option<String>) -> Result<Vec<CategoryInfo>, InboxError> {
        Ok(DemoSource::category_counts_for(self, account.as_deref())
            .into_iter()
            .filter_map(|(category, unread, messages)| {
                torro_mail::CategoryDef::built_in(category).map(|def| CategoryInfo::of(&def, unread, messages))
            })
            .collect())
    }

    /// The demo has no AI account, so it offers no "Re-categorize".
    async fn categorization_ready(&self) -> Result<bool, InboxError> {
        Ok(false)
    }

    async fn search_by_category(
        &self,
        categories: Vec<torro_mail::Category>,
        limit: u32,
        _cursor: Option<String>,
        order: Order,
    ) -> Result<MailPage, InboxError> {
        Ok(MailPage::of(DemoSource::by_category(self, &categories, limit, order), None))
    }

    /// The demo counts nothing: its overview is made up around its inbox ([`mail_overview::demo`]),
    /// whose mail – and senders – are its own.
    async fn mail_overview(&self, account: Option<String>, range: StatsRange) -> Result<MailOverview, InboxError> {
        let inbox = DemoSource::by_role(self, Role::Inbox, account.as_deref(), None, Order::NewestFirst);
        // The demo's "now" is its newest mail's day; `--now` moves both.
        let today =
            inbox.first().map_or_else(|| Local::now().date_naive(), |m| m.date.with_timezone(&Local).date_naive());
        Ok(mail_overview::demo(today, range, account.is_some(), &inbox))
    }

    async fn set_mail_category(
        &self,
        id: String,
        category: torro_mail::Category,
        _remember: bool,
    ) -> Result<Item, InboxError> {
        DemoSource::set_mail_category(self, &id, category)
    }

    /// The demo keeps no rules: the mail only.
    async fn set_mail_category_ruled(
        &self,
        id: String,
        category: torro_mail::Category,
        _remember: bool,
    ) -> Result<(Item, Option<String>), InboxError> {
        DemoSource::set_mail_category(self, &id, category).map(|item| (item, None))
    }

    async fn sender_category(&self, _sender: String) -> Result<Option<torro_mail::Category>, InboxError> {
        Ok(None)
    }

    async fn classify_mail(&self, id: String) -> Result<Item, InboxError> {
        // The demo has no model: it answers what the mail already says.
        DemoSource::classified(self, &id)
    }

    async fn search_mail(
        &self,
        folder: String,
        query: Option<String>,
        limit: u32,
        cursor: Option<String>,
        order: Order,
    ) -> Result<MailPage, InboxError> {
        let (mut messages, next) =
            DemoSource::search_mail(self, &folder, query.as_deref(), limit, cursor.as_deref(), order)?;
        for message in &mut messages {
            message.invite = demo_invite(&message.id, message.date);
        }
        Ok(MailPage::of(messages, next))
    }

    async fn find_mail(&self, find: MailFind) -> Result<MailFound, InboxError> {
        let mut found = crate::search::demo_find(self, find)?;
        for message in &mut found.messages {
            message.invite = demo_invite(&message.id, message.date);
        }
        Ok(found)
    }

    async fn mail_index_status(&self) -> Result<Vec<MailIndexProgress>, InboxError> {
        crate::search::demo_index(self)
    }

    /// The demo's mail of the role ([`DemoSource::by_role`]) with the piles `find.pile` asks for, a
    /// page at a time; the cursor is the place of the next page, as in the demo's folders.
    async fn mail_by_role(&self, find: MailByRole) -> Result<MailPage, InboxError> {
        let mut found = DemoSource::by_role(self, find.role, find.account.as_deref(), find.snoozed, find.order);
        found.retain(|message| pile_matches(find.pile, message.pile));
        // "All" leaves out what the core caught as fraud or spam (issue #506), as the client asks it.
        if find.role == Role::Inbox && find.pile == Some(PileFilter::Without) {
            found.retain(|message| !message.caught);
        }
        let mut page = demo_page(found, find.limit, find.cursor.as_deref())?;
        for message in &mut page.messages {
            message.invite = demo_invite(&message.id, message.date);
        }
        Ok(page)
    }

    /// The unread mail of what "All" lists, counted exactly: none on a pile.
    async fn unread_in_all(&self, account: Option<String>) -> Result<u64, InboxError> {
        let all = DemoSource::by_role(self, Role::Inbox, account.as_deref(), Some(false), Order::NewestFirst);
        let unread = |message: &&MessageSummary| {
            message.pile.is_none() && !message.caught && !message.flags.contains(&Flag::Seen)
        };
        Ok(all.iter().filter(unread).count() as u64)
    }

    async fn set_mail_pile(
        &self,
        ids: Vec<String>,
        pile: Option<MailPile>,
        since: Option<DateTime<Utc>>,
    ) -> Result<(), InboxError> {
        DemoSource::set_mail_pile(self, &ids, pile, since)
    }

    /// The demo brings the mail back and trusts nobody: there is no core to keep a rule.
    async fn release_mail(&self, ids: Vec<String>, _trust: bool) -> Result<(), InboxError> {
        DemoSource::release_mail(self, &ids)
    }

    /// The demo's pile ([`DemoSource::in_pile`]) a page at a time, as its roles.
    async fn mail_in_pile(&self, find: MailInPile) -> Result<MailPage, InboxError> {
        let found = DemoSource::in_pile(self, find.pile, find.account.as_deref(), find.order);
        let mut page = demo_page(found, find.limit, find.cursor.as_deref())?;
        for message in &mut page.messages {
            message.invite = demo_invite(&message.id, message.date);
        }
        Ok(page)
    }

    /// The demo's pile counted exactly.
    async fn count_in_pile(&self, pile: MailPile, account: Option<String>) -> Result<u64, InboxError> {
        Ok(DemoSource::in_pile(self, pile, account.as_deref(), Order::NewestFirst).len() as u64)
    }

    /// Built and sent as for the core; the demo keeps the answer as sent and takes the conversation
    /// off "Reply later", as the core does ([`DemoSource::send_draft`]).
    async fn send_reply(&self, id: String, text: String) -> Result<(), InboxError> {
        send_reply_through(self, id, &text).await
    }

    async fn get_mail(&self, id: String) -> Result<Mail, InboxError> {
        let mut mail = DemoSource::get_mail(self, &id)?;
        mail.summary.invite = demo_invite(&mail.summary.id, mail.summary.date);
        mail.invitation = mail.summary.invite.is_some();
        demo_vcard(&mut mail);
        Ok(mail)
    }

    async fn mail_attachment(&self, id: String, part: String) -> Result<PathBuf, InboxError> {
        DemoSource::mail_attachment(self, &id, &part)
    }

    /// The demo's two save targets ([`torro_inbox::demo::save_targets`]) and, for a message, where
    /// each of its attachments would go – planned as the core plans it ([`demo_plan`]).
    async fn save_targets(&self, id: Option<String>) -> Result<SaveTargets, InboxError> {
        let targets = torro_inbox::demo::save_targets();
        let (files, exports) = match id {
            Some(id) => {
                let mail = DemoSource::get_mail(self, &id)?;
                (
                    demo_plans(&mail, &targets),
                    demo_exports(&mail, &targets).into_iter().filter(|plan| plan.format != ExportFormat::Eml).collect(),
                )
            }
            None => (Vec::new(), Vec::new()),
        };
        Ok(SaveTargets { targets, downloads: torro_inbox::demo::DEMO_DOWNLOADS.to_owned(), files, exports })
    }

    async fn export_targets(&self, id: Option<String>) -> Result<SaveTargets, InboxError> {
        let targets = torro_inbox::demo::save_targets();
        let exports = match id {
            Some(id) => demo_exports(&DemoSource::get_mail(self, &id)?, &targets),
            None => Vec::new(),
        };
        Ok(SaveTargets { targets, downloads: torro_inbox::demo::DEMO_DOWNLOADS.to_owned(), files: Vec::new(), exports })
    }

    /// The demo writes no file (issue #290): it answers where the core would have put each one
    /// ([`demo_saved`]), so the window's hint and "Show in folder" have a path.
    async fn save_attachments(
        &self,
        id: String,
        parts: Vec<String>,
        to: SaveTo,
    ) -> Result<SavedAttachments, InboxError> {
        let mail = DemoSource::get_mail(self, &id)?;
        demo_saved(&mail, &parts, &to)
    }

    /// The demo draws no mail (issue #501): it answers where the core would have put the file
    /// ([`demo_saved_mail`]).
    async fn save_mail_as(&self, id: String, format: ExportFormat, to: SaveTo) -> Result<SavedMail, InboxError> {
        let mail = DemoSource::get_mail(self, &id)?;
        demo_saved_mail(&mail, format, &to)
    }

    async fn set_mail_flags(&self, ids: Vec<String>, add: Vec<Flag>, remove: Vec<Flag>) -> Result<(), InboxError> {
        DemoSource::set_mail_flags(self, &ids, &add, &remove)
    }

    async fn move_mail(&self, ids: Vec<String>, to: MoveTarget) -> Result<(), InboxError> {
        match to {
            MoveTarget::Folder(folder) => DemoSource::move_mail(self, &ids, &folder),
            MoveTarget::Role(role) => DemoSource::move_mail_to(self, &ids, role.role()),
        }
    }

    async fn delete_mail(&self, ids: Vec<String>) -> Result<(), InboxError> {
        DemoSource::move_mail_to(self, &ids, Role::Trash)
    }

    /// The demo can remove no mail: the message goes to the trash, where the demo's next list
    /// finds it.
    async fn delete_mail_for_good(&self, ids: Vec<String>) -> Result<(), InboxError> {
        DemoSource::move_mail_to(self, &ids, Role::Trash)
    }

    /// The demo has no server to fetch from.
    async fn sync_mail(&self) -> Result<(), InboxError> {
        Ok(())
    }

    /// The demo keeps no tasks of folder mail: it answers the task the core would make – the
    /// subject as title when none is given, the day as due date –, linked by the message's id (its
    /// mail has no Message-ID).
    async fn create_todo_from_mail(
        &self,
        account: String,
        id: String,
        list: TaskList,
        title: Option<String>,
        due: Option<NaiveDate>,
    ) -> Result<ItemTask, InboxError> {
        let mail = DemoSource::get_mail(self, &id)?;
        let title = title.filter(|title| !title.trim().is_empty()).unwrap_or_else(|| subject(&mail.summary));
        Ok(ItemTask {
            uid: format!("demo-task-{id}"),
            collection: list.id,
            list: list.name,
            title,
            due: due.map(TaskDue::Date),
            completed: false,
            link: format!("{account}:{}@demo", id.trim_start_matches("m:")),
            mail_entry: None,
        })
    }

    /// The demo sends nothing and keeps no calendar: an invitation of its own ([`demo_invite`]) is
    /// answered as sent, any other message is no invitation; a calendar it does not have
    /// ([`crate::hub::HubSource::list_invitation_calendars`]) is not found.
    async fn respond_to_invitation(
        &self,
        _account: String,
        id: String,
        _answer: InvitationAnswer,
        collection: Option<String>,
    ) -> Result<Delivery, InboxError> {
        let mail = DemoSource::get_mail(self, &id)?;
        let calendars = crate::hub::HubSource::list_invitation_calendars(self).await?;
        if collection.is_some_and(|wanted| !calendars.iter().any(|calendar| calendar.id == wanted)) {
            return Err(InboxError::NotFound);
        }
        match demo_invite(&mail.summary.id, mail.summary.date) {
            Some(_) => Ok(Delivery::Accepted),
            None => Err(InboxError::Other(tr("This mail holds no invitation that can be answered.").to_owned())),
        }
    }

    /// The demo sends nothing: a mail of its own that offers unsubscribing – or that its overview
    /// offers it for, a newsletter or promotion ([`crate::mail_overview::demo`]) – is left by one click
    /// at its sender's domain, any other is [`InboxError::Unsupported`].
    async fn unsubscribe(&self, _account: String, id: String) -> Result<UnsubscribeVia, InboxError> {
        let mail = DemoSource::get_mail(self, &id)?;
        let listed = mail.summary.category.as_ref().is_some_and(|held| {
            matches!(held.category, torro_mail::Category::Newsletter | torro_mail::Category::Promotion)
        });
        if !mail.traits.list_unsubscribe && !listed {
            return Err(InboxError::Unsupported);
        }
        let from = mail.summary.from.map(|from| from.address).unwrap_or_default();
        let host = from.rsplit_once('@').map_or("example.org", |(_, domain)| domain).to_string();
        Ok(UnsubscribeVia::OneClick { host })
    }

    /// The demo's calendar ([`demo_events`]), as far as it overlaps `[start, end)`.
    async fn list_events(&self, start: DateTime<Utc>, end: DateTime<Utc>) -> Result<Vec<CalendarEvent>, InboxError> {
        let lunch = DemoSource::get_mail(self, "m:w4").ok().and_then(|mail| demo_invite("m:w4", mail.summary.date));
        Ok(demo_events(lunch.as_ref()).into_iter().filter(|event| event.start < end && start < event.end).collect())
    }

    /// As [`MailSource::create_todo_from_mail`] of the demo; the note is kept nowhere.
    async fn create_todo_from_mail_with(
        &self,
        account: String,
        id: String,
        list: TaskList,
        title: Option<String>,
        due: Option<NaiveDate>,
        _notes: String,
    ) -> Result<ItemTask, InboxError> {
        MailSource::create_todo_from_mail(self, account, id, list, title, due).await
    }

    /// The demo keeps no calendar: a mail it has and a calendar of its own are made an event.
    async fn create_event_from_mail(
        &self,
        _account: String,
        id: String,
        calendar: String,
        _fields: EventFields,
    ) -> Result<(), InboxError> {
        DemoSource::get_mail(self, &id)?;
        let calendars = crate::hub::HubSource::list_calendars(self).await?;
        if calendars.iter().any(|known| known.id == calendar) { Ok(()) } else { Err(InboxError::NotFound) }
    }

    /// The kinds the sample mail carries ([`torro_inbox::demo::SUGGESTED_MAIL`]), read out at once
    /// ([`demo_suggestion`]).
    async fn list_suggestions(&self, _account: String, id: String) -> Result<Vec<Suggestion>, InboxError> {
        let mail = DemoSource::get_mail(self, &id)?;
        Ok(mail.summary.suggested.iter().map(|kind| demo_suggestion(&mail, kind)).collect())
    }

    async fn accept_suggestion(&self, _account: String, id: String, kind: String) -> Result<(), InboxError> {
        DemoSource::take_suggestion(self, &id, &kind)
    }

    async fn dismiss_suggestion(&self, _account: String, id: String, kind: String) -> Result<(), InboxError> {
        DemoSource::take_suggestion(self, &id, &kind)
    }

    /// Any kind of the two forms reads out of any mail ([`demo_suggestion`]); a task's list is the
    /// last one offered, as the demo's AI picks it.
    async fn extract_action(
        &self,
        _account: String,
        id: String,
        kind: String,
        lists: Vec<String>,
    ) -> Result<Suggestion, InboxError> {
        let mail = DemoSource::get_mail(self, &id)?;
        let mut suggestion = demo_suggestion(&mail, &kind);
        if let Some(task) = suggestion.task.as_mut().filter(|task| task.list.is_none()) {
            task.list = lists.last().cloned();
        }
        Ok(suggestion)
    }

    async fn list_action_kinds(&self) -> Result<Vec<ActionKind>, InboxError> {
        Ok(fallback_kinds())
    }

    /// The demo's own book of `torro_contacts::demo`, as the compose window's demo writes to.
    async fn writable_book(&self) -> Result<Option<String>, InboxError> {
        Ok(Some(torro_contacts::demo::CONTACTS.to_owned()))
    }

    /// The demo keeps no history (issue #781): a mail with attachments shows what [`demo_history`] says.
    async fn save_history(&self, id: String) -> Result<Vec<SaveRecord>, InboxError> {
        Ok(demo_history(&DemoSource::get_mail(self, &id)?))
    }

    async fn create_contact_from_item(&self, id: String, book: String) -> Result<torro_contacts::FromItem, InboxError> {
        crate::contact::demo_from_item(self, id, book).await
    }
}

/// The empty inbox of the tests has no mail account: no folders, every message unknown.
#[cfg(test)]
impl MailSource for crate::empty::EmptySource {
    async fn mail_folders(&self) -> Result<Vec<Folder>, InboxError> {
        Ok(Vec::new())
    }

    async fn sender_logo(&self, _id: String) -> Result<Option<Vec<u8>>, InboxError> {
        Ok(None)
    }

    async fn list_categories(&self, _account: Option<String>) -> Result<Vec<CategoryInfo>, InboxError> {
        Ok(Vec::new())
    }

    async fn categorization_ready(&self) -> Result<bool, InboxError> {
        Ok(false)
    }

    async fn search_by_category(
        &self,
        _categories: Vec<torro_mail::Category>,
        _limit: u32,
        _cursor: Option<String>,
        _order: Order,
    ) -> Result<MailPage, InboxError> {
        Ok(MailPage::of(Vec::new(), None))
    }

    async fn mail_overview(&self, _account: Option<String>, range: StatsRange) -> Result<MailOverview, InboxError> {
        Ok(mail_overview::nothing(NaiveDate::default(), range))
    }

    async fn set_mail_category(
        &self,
        _id: String,
        _category: torro_mail::Category,
        _remember: bool,
    ) -> Result<Item, InboxError> {
        Err(InboxError::Unsupported)
    }

    async fn set_mail_category_ruled(
        &self,
        _id: String,
        _category: torro_mail::Category,
        _remember: bool,
    ) -> Result<(Item, Option<String>), InboxError> {
        Err(InboxError::Unsupported)
    }

    async fn sender_category(&self, _sender: String) -> Result<Option<torro_mail::Category>, InboxError> {
        Ok(None)
    }

    async fn classify_mail(&self, _id: String) -> Result<Item, InboxError> {
        Err(InboxError::Unsupported)
    }

    async fn search_mail(
        &self,
        _folder: String,
        _query: Option<String>,
        _limit: u32,
        _cursor: Option<String>,
        _order: Order,
    ) -> Result<MailPage, InboxError> {
        Err(InboxError::NotFound)
    }

    async fn get_mail(&self, _id: String) -> Result<Mail, InboxError> {
        Err(InboxError::NotFound)
    }

    async fn mail_attachment(&self, _id: String, _part: String) -> Result<PathBuf, InboxError> {
        Err(InboxError::NotFound)
    }

    async fn save_targets(&self, id: Option<String>) -> Result<SaveTargets, InboxError> {
        match id {
            Some(_) => Err(InboxError::NotFound),
            None => Ok(SaveTargets::default()),
        }
    }

    async fn export_targets(&self, id: Option<String>) -> Result<SaveTargets, InboxError> {
        MailSource::save_targets(self, id).await
    }

    async fn save_attachments(
        &self,
        _id: String,
        _parts: Vec<String>,
        _to: SaveTo,
    ) -> Result<SavedAttachments, InboxError> {
        Err(InboxError::NotFound)
    }

    async fn save_mail_as(&self, _id: String, _format: ExportFormat, _to: SaveTo) -> Result<SavedMail, InboxError> {
        Err(InboxError::NotFound)
    }

    async fn set_mail_flags(&self, _ids: Vec<String>, _add: Vec<Flag>, _remove: Vec<Flag>) -> Result<(), InboxError> {
        Err(InboxError::NotFound)
    }

    async fn move_mail(&self, _ids: Vec<String>, _to: MoveTarget) -> Result<(), InboxError> {
        Err(InboxError::NotFound)
    }

    async fn delete_mail(&self, _ids: Vec<String>) -> Result<(), InboxError> {
        Err(InboxError::NotFound)
    }

    async fn delete_mail_for_good(&self, _ids: Vec<String>) -> Result<(), InboxError> {
        Err(InboxError::NotFound)
    }

    async fn sync_mail(&self) -> Result<(), InboxError> {
        Ok(())
    }

    async fn create_todo_from_mail(
        &self,
        _account: String,
        _id: String,
        _list: TaskList,
        _title: Option<String>,
        _due: Option<NaiveDate>,
    ) -> Result<ItemTask, InboxError> {
        Err(InboxError::NotFound)
    }

    async fn respond_to_invitation(
        &self,
        _account: String,
        _id: String,
        _answer: InvitationAnswer,
        _collection: Option<String>,
    ) -> Result<Delivery, InboxError> {
        Err(InboxError::NotFound)
    }

    async fn unsubscribe(&self, _account: String, _id: String) -> Result<UnsubscribeVia, InboxError> {
        Err(InboxError::NotFound)
    }

    async fn list_events(&self, _start: DateTime<Utc>, _end: DateTime<Utc>) -> Result<Vec<CalendarEvent>, InboxError> {
        Ok(Vec::new())
    }

    async fn find_mail(&self, _find: MailFind) -> Result<MailFound, InboxError> {
        Err(InboxError::NotFound)
    }

    async fn mail_index_status(&self) -> Result<Vec<MailIndexProgress>, InboxError> {
        Ok(Vec::new())
    }

    async fn mail_by_role(&self, _find: MailByRole) -> Result<MailPage, InboxError> {
        Ok(MailPage::of(Vec::new(), None))
    }

    async fn unread_in_all(&self, _account: Option<String>) -> Result<u64, InboxError> {
        Ok(0)
    }

    /// There is no mail to put on a pile.
    async fn set_mail_pile(
        &self,
        _ids: Vec<String>,
        _pile: Option<MailPile>,
        _since: Option<DateTime<Utc>>,
    ) -> Result<(), InboxError> {
        Err(InboxError::NotFound)
    }

    /// There is no mail to bring back.
    async fn release_mail(&self, _ids: Vec<String>, _trust: bool) -> Result<(), InboxError> {
        Err(InboxError::NotFound)
    }

    async fn mail_in_pile(&self, _find: MailInPile) -> Result<MailPage, InboxError> {
        Ok(MailPage::of(Vec::new(), None))
    }

    async fn count_in_pile(&self, _pile: MailPile, _account: Option<String>) -> Result<u64, InboxError> {
        Ok(0)
    }

    /// There is no mail to answer.
    async fn send_reply(&self, _id: String, _text: String) -> Result<(), InboxError> {
        Err(InboxError::NotFound)
    }

    async fn create_todo_from_mail_with(
        &self,
        _account: String,
        _id: String,
        _list: TaskList,
        _title: Option<String>,
        _due: Option<NaiveDate>,
        _notes: String,
    ) -> Result<ItemTask, InboxError> {
        Err(InboxError::NotFound)
    }

    async fn create_event_from_mail(
        &self,
        _account: String,
        _id: String,
        _calendar: String,
        _fields: EventFields,
    ) -> Result<(), InboxError> {
        Err(InboxError::NotFound)
    }

    async fn list_suggestions(&self, _account: String, _id: String) -> Result<Vec<Suggestion>, InboxError> {
        Err(InboxError::NotFound)
    }

    async fn accept_suggestion(&self, _account: String, _id: String, _kind: String) -> Result<(), InboxError> {
        Err(InboxError::NotFound)
    }

    async fn dismiss_suggestion(&self, _account: String, _id: String, _kind: String) -> Result<(), InboxError> {
        Err(InboxError::NotFound)
    }

    async fn extract_action(
        &self,
        _account: String,
        _id: String,
        _kind: String,
        _lists: Vec<String>,
    ) -> Result<Suggestion, InboxError> {
        Err(InboxError::NotFound)
    }

    async fn list_action_kinds(&self) -> Result<Vec<ActionKind>, InboxError> {
        Ok(Vec::new())
    }
}

/// The page of the demo's `found` that starts at `cursor` (the place the demo gave out, `None`: the
/// start), at most `limit` long, with the cursor of the page after it. [`InboxError::Other`] for a
/// cursor the demo did not give out, as its folders answer it.
fn demo_page(found: Vec<MessageSummary>, limit: u32, cursor: Option<&str>) -> Result<MailPage, InboxError> {
    let start = match cursor {
        None => 0,
        Some(cursor) => cursor.parse::<usize>().map_err(|_| InboxError::Other("not a cursor".into()))?,
    };
    let limit = usize::try_from(limit).unwrap_or(usize::MAX);
    let total = found.len();
    let messages: Vec<MessageSummary> = found.into_iter().skip(start).take(limit).collect();
    let next = (start + messages.len() < total).then(|| (start + messages.len()).to_string());
    Ok(MailPage::of(messages, next))
}

/// What the sidebar's group "Categories" shows (task E12.8): a whole group of mail categories, or
/// one category of it. Both list the mail of every account's inbox that is of one of them.
///
/// Made from the catalogue the window loaded (task E15.2): which categories a group holds and
/// what a category is called are the person's to change, so the view keeps both as they were
/// when it was opened.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CategoryView {
    /// The group, which gives the entry its icon and its colour.
    pub group: CategoryGroup,
    /// One category of the group, or `None` for the whole group.
    pub only: Option<torro_mail::Category>,
    /// The categories it lists: the one chosen, else every one of the group.
    pub categories: Vec<torro_mail::Category>,
    /// What a person reads for it.
    pub label: String,
}

impl CategoryView {
    /// The whole `group`, with the categories the catalogue puts in it now.
    pub fn of_group(group: CategoryGroup, catalogue: &[CategoryInfo]) -> CategoryView {
        let categories = catalogue.iter().filter(|held| held.group == group).map(|held| held.category).collect();
        let label = catalogue
            .iter()
            .find(|held| held.group == group)
            .map_or_else(|| torro_core::category::group_label(group).to_string(), |held| held.group_label.clone());
        CategoryView { group, only: None, categories, label }
    }

    /// The one category of `held`.
    pub fn of_category(held: &CategoryInfo) -> CategoryView {
        CategoryView {
            group: held.group,
            only: Some(held.category),
            categories: vec![held.category],
            label: held.label.clone(),
        }
    }

    /// The categories this view lists: the one chosen, else every one of the group.
    pub fn categories(&self) -> Vec<torro_mail::Category> {
        self.categories.clone()
    }

    /// What a person reads for it.
    pub fn label(&self) -> String {
        self.label.clone()
    }

    /// Which listing its messages belong to, so one view's page is never shown as another's.
    pub fn listing(&self) -> String {
        match self.only {
            Some(category) => format!("category:{}", category.key()),
            None => format!("category-group:{}", self.group.key()),
        }
    }
}

/// The view of one folder: which one, with its name and role. A search in it is a view of its own
/// (`search::SearchView`, issue #136).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FolderView {
    /// The folder's id from the core (`f:…`).
    pub id: String,
    /// Its account, `mail:<address>`.
    pub account: String,
    /// The name to show ([`folder_name`]).
    pub name: String,
    pub role: Option<Role>,
}

impl FolderView {
    /// The folder `folder`.
    pub fn of(folder: &Folder) -> FolderView {
        FolderView {
            id: folder.id.clone(),
            account: folder.account.clone(),
            name: folder_name(folder),
            role: folder.role,
        }
    }
}

/// The folders of one account, for a group in the sidebar.
#[derive(Debug, Clone, PartialEq)]
pub struct AccountFolders<'a> {
    /// `mail:<address>`.
    pub account: &'a str,
    /// In the order of [`folder_order`].
    pub folders: Vec<&'a Folder>,
}

/// `folders` by account, the accounts in the order the core lists their first folder, each
/// account's folders in [`folder_order`].
pub fn by_account(folders: &[Folder]) -> Vec<AccountFolders<'_>> {
    let mut groups: Vec<AccountFolders<'_>> = Vec::new();
    for folder in folders {
        match groups.iter_mut().find(|group| group.account == folder.account) {
            Some(group) => group.folders.push(folder),
            None => groups.push(AccountFolders { account: &folder.account, folders: vec![folder] }),
        }
    }
    for group in &mut groups {
        group.folders.sort_by_key(|folder| folder_order(folder));
    }
    groups
}

/// Where a folder stands in its account: the folders with a role first, as mail apps list them
/// (Inbox, Drafts, Sent, Archive, Junk, Trash), then the others by name.
pub fn folder_order(folder: &Folder) -> (usize, String) {
    let place = match folder.role {
        Some(Role::Inbox) => 0,
        Some(Role::Drafts) => 1,
        Some(Role::Sent) => 2,
        Some(Role::Archive) => 3,
        Some(Role::Junk) => 4,
        Some(Role::Trash) => 5,
        None => 6,
    };
    (place, folder.name.to_lowercase())
}

/// The inbox of the first account, where a window of mail starts (`--source mail`).
pub fn first_inbox(folders: &[Folder]) -> Option<&Folder> {
    by_account(folders).into_iter().flat_map(|group| group.folders).find(|folder| folder.role == Some(Role::Inbox))
}

/// The address of an account id: `anna@example.org` for `mail:anna@example.org`.
pub fn address(account: &str) -> &str {
    account.strip_prefix("mail:").unwrap_or(account)
}

/// The name of a folder in the user's language: the role's name for the folders with a role
/// (a German server's "Entwürfe" and an English one's "Drafts" read the same), else the server's
/// name on one line.
pub fn folder_name(folder: &Folder) -> String {
    match folder.role {
        Some(Role::Inbox) => tr("Inbox").to_owned(),
        Some(Role::Drafts) => tr("Drafts").to_owned(),
        Some(Role::Sent) => tr("Sent").to_owned(),
        Some(Role::Archive) => tr("Archive").to_owned(),
        Some(Role::Junk) => tr("Junk").to_owned(),
        Some(Role::Trash) => tr("Trash").to_owned(),
        None => list::one_line(&folder.name),
    }
}

/// The icon of a folder with `role`, as in the sidebar and the panel's path.
pub fn folder_icon(role: Option<Role>) -> Icon {
    match role {
        Some(Role::Inbox) => Icon::Inbox,
        Some(Role::Drafts) => Icon::FilePenLine,
        Some(Role::Sent) => Icon::Send,
        Some(Role::Archive) => Icon::Archive,
        Some(Role::Junk) => Icon::ShieldAlert,
        Some(Role::Trash) => Icon::Trash2,
        None => Icon::Folder,
    }
}

/// Whether the sidebar shows a folder's unread number: not for drafts, sent mail, junk and the
/// trash, where unread mail is no news.
pub fn counts_unread(role: Option<Role>) -> bool {
    !matches!(role, Some(Role::Drafts | Role::Sent | Role::Junk | Role::Trash))
}

/// What a button or key of the panel asks for a message.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MailAction {
    /// Write an answer to the sender (`r`).
    Reply,
    /// Write an answer to everyone on the message (`a`).
    ReplyAll,
    /// Pass it on (`f`).
    Forward,
    /// Into the account's archive (`e` in a folder).
    Archive,
    /// Into the account's trash (`#`).
    Delete,
    /// Into the account's junk folder (task E10.1, the shortcut "junk").
    Junk,
    /// Set (`true`) or clear the flag.
    Flag(bool),
    /// Mark read (`true`) or unread.
    Read(bool),
    /// Write on a saved draft in the compose window (`r` on a draft, issue #502).
    ContinueDraft,
}

/// Which compose window [`compose_command`] opens.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Compose {
    Reply,
    ReplyAll,
    Forward,
    /// The saved draft, to write on (`--draft`, issue #502).
    Draft,
}

impl Compose {
    /// The compose window `action` opens, if it opens one.
    pub fn of(action: MailAction) -> Option<Compose> {
        match action {
            MailAction::Reply => Some(Compose::Reply),
            MailAction::ReplyAll => Some(Compose::ReplyAll),
            MailAction::Forward => Some(Compose::Forward),
            MailAction::ContinueDraft => Some(Compose::Draft),
            MailAction::Archive | MailAction::Delete | MailAction::Junk | MailAction::Flag(_) | MailAction::Read(_) => {
                None
            }
        }
    }

    /// The flag that names the message to answer or pass on.
    fn flag(self) -> &'static str {
        match self {
            Compose::Reply => "--reply",
            Compose::ReplyAll => "--reply-all",
            Compose::Forward => "--forward",
            Compose::Draft => "--draft",
        }
    }
}

/// The arguments of the compose window for the message `id`: `--compose --reply <id>` (or
/// `--reply-all`, `--forward`, `--draft`), with `--demo` when this window runs on the demo, so the compose
/// window finds the same sample mail. The window itself is task E4.3; it reads exactly these.
pub fn compose_args(kind: Compose, id: &str, demo: bool) -> Vec<String> {
    let mut args = vec!["--compose".to_owned(), kind.flag().to_owned(), id.to_owned()];
    if demo {
        args.push("--demo".to_owned());
    }
    args
}

/// The command that opens the compose window: this app's binary next to the running one (as the
/// suite starts its programs, [`source::sibling`]) with [`compose_args`].
pub fn compose_command(kind: Compose, id: &str, demo: bool) -> Command {
    let mut command = Command::new(source::sibling(INBOX.binary));
    command.args(compose_args(kind, id, demo));
    command
}

/// Whether `mail` can show as HTML (task M9.7): it came with cleaned HTML. A mail with a text part
/// and an HTML part has it as well as one made from HTML (`from_html`).
pub fn shows_html(mail: &Mail) -> bool {
    mail.html.as_deref().is_some_and(|html| !html.trim().is_empty())
}

/// Whether a link clicked in a mail's HTML (task M9.7) opens in the browser: `http`, `https` and
/// `mailto` only (the widget reports no other; checked again here all the same).
pub fn opens_in_browser(url: &str) -> bool {
    let scheme = url.split_once(':').map(|(scheme, _)| scheme.to_ascii_lowercase());
    matches!(scheme.as_deref(), Some("http" | "https" | "mailto"))
}

/// How the window shows mail, as the settings `mail_view` and `mail_appearance` say (task M9.5),
/// and what a click on an attachment does (`mail_attachments`, task M12.6). The switches over a mail
/// start from it and go back to it whenever the setting changes.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MailLook {
    /// HTML or text first (`mail_view`); a mail without HTML always shows its text.
    pub format: MailFormat,
    /// The colours of the mail's content (`mail_appearance`); [`scheme_for`] resolves `app`.
    pub colors: MailAppearance,
    /// The categories the sidebar leaves out (task E12.10, `hidden_categories`): what the person
    /// switched off under Settings › Categorization.
    pub hidden_categories: Vec<torro_mail::Category>,
    /// What a click on an attachment's name does (task M12.6, `mail_attachments.click`); "Open"
    /// until the core said otherwise, and in the demo.
    pub click: AttachmentClick,
    /// How long the hint after a change offers "Undo" (issue #992, `mail_undo_seconds`); 10 s until
    /// the core said otherwise, and in the demo.
    pub undo_for: torro_core::settings::UndoSeconds,
}

/// Reads [`MailLook`] from the settings of the core (`settings.get_settings`), on every tick like
/// the appearance, so a change in the control centre reaches the open window. The demo has no core
/// and keeps the defaults (HTML, like the app).
pub async fn stored_look(suite: &source::Source) -> Result<MailLook, String> {
    let source::Source::Core(client) = suite else {
        return Ok(MailLook::default());
    };
    match torro_ipc::client::call(&client.socket, &Request::Settings).await {
        Ok(Response::Settings { settings }) => Ok(MailLook {
            format: settings.mail_view,
            colors: settings.mail_appearance,
            hidden_categories: settings.hidden_categories,
            click: settings.mail_attachments.click,
            undo_for: settings.mail_undo_seconds,
        }),
        Ok(_) => Err("unexpected answer to settings.get_settings".to_owned()),
        Err(err) => Err(err.to_string()),
    }
}

/// The colours a mail's content is drawn in for `colors`: light and dark as they say, `app` like
/// the window (`dark`: the window's theme is dark – "System" already resolved by the theme).
pub fn scheme_for(colors: MailAppearance, dark: bool) -> Scheme {
    match colors {
        MailAppearance::Light => Scheme::Light,
        MailAppearance::Dark => Scheme::Dark,
        MailAppearance::App if dark => Scheme::Dark,
        MailAppearance::App => Scheme::Light,
    }
}

/// The HTML of the mail held by the window, parsed for drawing (task M9.7). Lives as long as the
/// mail is open: dropping it stops the pictures still loading. Not `Send`: it stays with the window.
#[derive(Debug)]
pub struct HtmlMail {
    /// The message it belongs to.
    pub id: String,
    pub content: Content,
    /// Where its web pictures may come from ([`web_of`]): when that changes (a provider allowed,
    /// "Show once"), the mail is parsed again.
    pub web: Web,
}

impl HtmlMail {
    /// Parses the HTML of `mail` (`None` without HTML, [`shows_html`]) and starts loading its
    /// pictures: `cid:` ones from `inbox` ([`MailPictures`]) when the mail has parts with a
    /// Content-ID, web ones from where Settings › Privacy allows ([`web_of`], issue #672) unless
    /// `offline`. `shown_once`: the person chose "Show once" for this mail. The demo and the tests are
    /// offline: they never touch the network.
    pub fn new<S: MailSource + 'static>(
        mail: &Mail,
        inbox: &Arc<S>,
        offline: bool,
        shown_once: bool,
    ) -> Option<HtmlMail> {
        let html = mail.html.as_deref().filter(|_| shows_html(mail))?;
        let pictures = MailPictures::of(mail, inbox).map(|pictures| Arc::new(pictures) as Arc<dyn CidSource>);
        let web = web_of(mail, offline, shown_once);
        let content = Content::with_web(html, pictures, web.clone());
        Some(HtmlMail { id: mail.summary.id.clone(), content, web })
    }
}

/// Where the web pictures of `mail` may load from (issue #672), as the core said in `external`: nowhere
/// `offline` or when it named nothing, from every host at "Always show", else from the hosts of the
/// providers allowed – and, after "Show once" (`shown_once`), also from those not asked about yet.
pub fn web_of(mail: &Mail, offline: bool, shown_once: bool) -> Web {
    let Some(external) = mail.external.as_ref().filter(|_| !offline) else { return Web::Off };
    if external.all {
        return Web::All;
    }
    let mut hosts = external.load.clone();
    if shown_once {
        hosts.extend(external.ask.iter().flat_map(|provider| provider.hosts.iter().cloned()));
    }
    if hosts.is_empty() { Web::Off } else { Web::Hosts(hosts) }
}

/// The pictures a mail carries with it (`cid:`), from the core: `mail.get_attachment` places the
/// part whose Content-ID matches, then its file is read. Only the parts of this one mail.
pub struct MailPictures<S> {
    inbox: Arc<S>,
    /// The message.
    id: String,
    /// `(content id, part)` of every part of the mail that has a Content-ID.
    parts: Vec<(String, String)>,
}

impl<S: MailSource + 'static> MailPictures<S> {
    /// The pictures of `mail` from `inbox`; `None` when no part of it has a Content-ID.
    pub fn of(mail: &Mail, inbox: &Arc<S>) -> Option<MailPictures<S>> {
        let parts: Vec<(String, String)> =
            mail.attachments.iter().filter_map(|file| Some((file.content_id.clone()?, file.part.clone()))).collect();
        (!parts.is_empty()).then(|| MailPictures { inbox: Arc::clone(inbox), id: mail.summary.id.clone(), parts })
    }
}

impl<S: MailSource + 'static> CidSource for MailPictures<S> {
    /// Runs on the picture fetcher's worker thread: it may wait for the core and the disk.
    fn picture(&self, content_id: &str) -> Option<Vec<u8>> {
        let part = self.parts.iter().find(|(id, _)| id == content_id).map(|(_, part)| part.clone())?;
        let path = wait_for(self.inbox.mail_attachment(self.id.clone(), part))?.ok()?;
        read_picture(&path)
    }
}

/// The bytes of the file at `path`, or `None` when it cannot be read or is larger than a picture
/// may be ([`MAX_PICTURE_BYTES`], the library's own limit): a huge part is never read into memory
/// only to be refused afterwards. The read stops one byte past the limit, so a file that grows
/// between the check and the read is refused too.
fn read_picture(path: &std::path::Path) -> Option<Vec<u8>> {
    use std::io::Read as _;
    let file = std::fs::File::open(path).ok()?;
    if file.metadata().ok()?.len() > MAX_PICTURE_BYTES {
        return None;
    }
    let mut bytes = Vec::new();
    file.take(MAX_PICTURE_BYTES + 1).read_to_end(&mut bytes).ok()?;
    (bytes.len() as u64 <= MAX_PICTURE_BYTES).then_some(bytes)
}

/// Waits for `future` on this (blocking) thread: on the runtime it was started from when there is
/// one – the fetcher's, whose reactor serves the core's socket –, else on a small one of its own.
/// `None` when no runtime can be had.
fn wait_for<F: Future>(future: F) -> Option<F::Output> {
    match tokio::runtime::Handle::try_current() {
        Ok(handle) => Some(handle.block_on(future)),
        Err(_) => {
            let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().ok()?;
            Some(runtime.block_on(future))
        }
    }
}

/// Starts `command` and lets it run on its own; a thread waits for it, so it leaves no zombie.
pub fn start(mut command: Command) -> Result<(), String> {
    let mut child = command.spawn().map_err(|err| err.to_string())?;
    std::thread::spawn(move || child.wait());
    Ok(())
}

/// One change of messages, one [`MailSource`] call each. The panel's buttons, the keys and every
/// undo end here.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MailEdit {
    /// Set `add` and clear `remove` (`mail.set_flags`).
    Flags { ids: Vec<String>, add: Vec<Flag>, remove: Vec<Flag> },
    /// Move to a folder or the folder of a role (`mail.move_messages`).
    Move { ids: Vec<String>, to: MoveTarget },
    /// Into the trash (`mail.delete_messages`).
    Delete { ids: Vec<String> },
    /// Removed for good (task E10.1, `mail.delete_messages` with `permanent`), no undo.
    DeleteForGood { ids: Vec<String> },
}

impl MailEdit {
    /// The messages it changes.
    pub fn ids(&self) -> &[String] {
        match self {
            MailEdit::Flags { ids, .. }
            | MailEdit::Move { ids, .. }
            | MailEdit::Delete { ids }
            | MailEdit::DeleteForGood { ids } => ids,
        }
    }

    /// Sends the edit to `source`; the error as people read it.
    pub async fn apply<S: MailSource>(self, source: Arc<S>) -> Result<(), String> {
        let result = match self {
            MailEdit::Flags { ids, add, remove } => source.set_mail_flags(ids, add, remove).await,
            MailEdit::Move { ids, to } => source.move_mail(ids, to).await,
            MailEdit::Delete { ids } => source.delete_mail(ids).await,
            MailEdit::DeleteForGood { ids } => source.delete_mail_for_good(ids).await,
        };
        result.map_err(|err| err.to_string())
    }
}

/// The edit `action` makes of the message `id`; `None` for the actions that write (they open the
/// compose window instead).
pub fn edit_of(action: MailAction, id: &str) -> Option<MailEdit> {
    let ids = vec![id.to_owned()];
    let flag = |flag: Flag, set: bool| {
        let (add, remove) = if set { (vec![flag], Vec::new()) } else { (Vec::new(), vec![flag]) };
        MailEdit::Flags { ids: ids.clone(), add, remove }
    };
    match action {
        MailAction::Archive => Some(MailEdit::Move { ids: ids.clone(), to: MoveTarget::Role(MoveRole::Archive) }),
        MailAction::Delete => Some(MailEdit::Delete { ids: ids.clone() }),
        MailAction::Junk => Some(MailEdit::Move { ids: ids.clone(), to: MoveTarget::Role(MoveRole::Junk) }),
        MailAction::Flag(set) => Some(flag(Flag::Flagged, set)),
        MailAction::Read(read) => Some(flag(Flag::Seen, read)),
        MailAction::Reply | MailAction::ReplyAll | MailAction::Forward | MailAction::ContinueDraft => None,
    }
}

/// Where a message of a row or card can be filed (issue #118): the buttons Archive and Delete for
/// the message `id` of `account` (`mail:<address>`) lying in the folder `folder` (`None`: its
/// account's inbox, where an entry's mail lies), in this order. Each sends
/// [`Message::Mail`] – what `e` in a folder and `#` do – so the move, its toast and its undo are
/// those of the keys (`App::mail_action`).
///
/// A button shows only where it can work, as every action bar does (skill `torro-design`, "Nur
/// Aktionen, die für den Eintrag gehen"): Archive needs a folder of the role Archive in the account
/// and a message outside it, Delete a Trash and a message outside the trash – otherwise the core
/// answers `NO_ROLE_FOLDER` or there is nothing to do. `archive_key` is the key shown in Archive's
/// tooltip: `"E"` wherever `e` archives – in a folder, and at a mail entry since task E18.5.
pub fn filing_actions<'a>(
    folders: &[Folder],
    account: &str,
    folder: Option<&str>,
    id: &str,
    archive_key: &'static str,
) -> Vec<RowAction<'a, Message>> {
    let filing = Filing::of(folders, account, folder);
    let mut actions = Vec::new();
    if filing.archive {
        let archive = Message::Mail(MailAction::Archive, id.to_owned());
        actions.push(RowAction::new(Icon::Archive, trc("action", "Archive"), archive_key, archive));
    }
    if filing.delete {
        actions.push(RowAction::new(Icon::Trash2, tr("Delete"), "#", Message::Mail(MailAction::Delete, id.to_owned())));
    }
    actions
}

/// Where a message can be filed, by the rule of [`filing_actions`]: its rows and cards and the mail's
/// action rail (task E14.3, [`action_groups`]) offer the same.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Filing {
    /// The account has a folder of the role Archive and the message lies outside it.
    archive: bool,
    /// The account has a Trash and the message lies outside it.
    delete: bool,
    /// The message can be followed up: it lies outside the archive, the trash and spam
    /// ([`follows_up`]).
    follow_up: bool,
    /// The message can go on a pile: it lies outside the trash and spam ([`takes_piles`]).
    piles: bool,
}

impl Filing {
    /// For the message of `account` (`mail:<address>`) in the folder `folder` (`None`: its account's
    /// inbox), among every account's `folders`.
    fn of(folders: &[Folder], account: &str, folder: Option<&str>) -> Filing {
        let role_of = |folder: &str| folders.iter().find(|f| f.id == folder).and_then(|f| f.role);
        let lies_in = folder.map_or(Some(Role::Inbox), role_of);
        let has = |role: Role| folders.iter().any(|f| f.account == account && f.role == Some(role));
        Filing {
            archive: has(Role::Archive) && lies_in != Some(Role::Archive),
            delete: has(Role::Trash) && lies_in != Some(Role::Trash),
            follow_up: !matches!(lies_in, Some(Role::Archive | Role::Trash | Role::Junk)),
            piles: !matches!(lies_in, Some(Role::Trash | Role::Junk)),
        }
    }
}

/// Whether a mail in the folder `folder` (a [`Folder::id`]) can go on "Reply later" or "Set aside"
/// (review of PR #327): not in the trash or spam, whose mail a pile leaves out (decision 3 of E19); the
/// archive can – setting archived mail aside is the main case. A folder not known, as one without a
/// role, can.
pub fn takes_piles(folders: &[Folder], folder: &str) -> bool {
    let role = folders.iter().find(|held| held.id == folder).and_then(|held| held.role);
    !matches!(role, Some(Role::Trash | Role::Junk))
}

/// Whether a mail in the folder `folder` (a [`Folder::id`]) can be followed up (decision of #315):
/// not in the archive, the trash or spam – archived counts as done (decision 6 of E19), so a
/// follow-up there would never come back in the mail window. A folder not known, as one without a
/// role, can.
pub fn follows_up(folders: &[Folder], folder: &str) -> bool {
    let role = folders.iter().find(|held| held.id == folder).and_then(|held| held.role);
    !matches!(role, Some(Role::Archive | Role::Trash | Role::Junk))
}

/// The hint after archiving (`delete: false`) or deleting.
pub fn moved_text(delete: bool) -> &'static str {
    if delete { tr("Moved to Trash") } else { tr("Archived") }
}

/// The hint after archiving with `App::archive_mails` (issue #615): in the view of a pile the mail
/// left that pile as well (`pile`), elsewhere only archived.
pub fn filed_text(pile: Option<MailPile>) -> &'static str {
    match pile {
        None => tr("Archived"),
        Some(MailPile::SetAside) => tr("Archived and removed from Set aside."),
        Some(MailPile::ReplyLater) => tr("Archived and removed from Reply later."),
    }
}

/// The hint after archiving `n` marked mails (issue #992, design): with their number when there are
/// several and they left no pile, else as [`filed_text`] says it.
pub fn filed_several_text(pile: Option<MailPile>, n: usize) -> String {
    match (pile, n) {
        (None, 2..) => trf("{n} messages archived", &[("n", &n)]),
        _ => filed_text(pile).to_owned(),
    }
}

/// The hint after deleting `n` mails into the trash (issue #992, design): with their number when
/// there are several.
pub fn trashed_text(n: usize) -> String {
    match n {
        2.. => trf("{n} messages moved to Trash", &[("n", &n)]),
        _ => tr("Moved to Trash").to_owned(),
    }
}

/// The hint after marking `n` mails read or unread, flagging or unflagging them by hand (`action`,
/// issue #992): with their number when there are several. Empty for any other action.
pub fn marked_text(action: MailAction, n: usize) -> String {
    let several = n >= 2;
    match (action, several) {
        (MailAction::Read(true), false) => tr("Marked as read").to_owned(),
        (MailAction::Read(false), false) => tr("Marked as unread").to_owned(),
        (MailAction::Flag(true), false) => tr("Flagged").to_owned(),
        (MailAction::Flag(false), false) => tr("Unflagged").to_owned(),
        (MailAction::Read(true), true) => trf("{n} messages marked as read", &[("n", &n)]),
        (MailAction::Read(false), true) => trf("{n} messages marked as unread", &[("n", &n)]),
        (MailAction::Flag(true), true) => trf("{n} messages flagged", &[("n", &n)]),
        (MailAction::Flag(false), true) => trf("{n} messages unflagged", &[("n", &n)]),
        _ => String::new(),
    }
}

/// The hint after filing `n` mails under the category called `name` by hand (issue #992, design):
/// "Filed under …" – a category is no folder, nothing moved.
pub fn categorized_text(name: &str, n: usize) -> String {
    match n {
        2.. => trf("{n} messages filed under {category}", &[("n", &n), ("category", &name)]),
        _ => trf("Filed under {category}", &[("category", &name)]),
    }
}

/// `flags` after `edit` (only [`MailEdit::Flags`] changes them), sorted as the core keeps them.
pub fn flags_after(flags: &[Flag], edit: &MailEdit) -> Vec<Flag> {
    let mut flags = flags.to_vec();
    if let MailEdit::Flags { add, remove, .. } = edit {
        flags.retain(|flag| !remove.contains(flag));
        flags.extend(add.iter().filter(|flag| !flags.contains(flag)).copied().collect::<Vec<_>>());
        flags.sort();
    }
    flags
}

/// Whether a file of this name could run a program when the system opens it (scripts, installers,
/// programs, shortcuts, desktop entries). Such attachments are never opened from mail; their
/// folder is shown instead, so the person decides.
pub fn runs_programs(name: &str) -> bool {
    const RISKY: [&str; 30] = [
        "app", "appimage", "apk", "bat", "bin", "cmd", "com", "command", "cpl", "deb", "desktop", "dmg", "exe", "hta",
        "jar", "js", "jse", "lnk", "msi", "pkg", "ps1", "py", "rpm", "run", "scr", "sh", "url", "vbs", "workflow",
        "wsf",
    ];
    let extension = Path::new(name).extension().and_then(|ext| ext.to_str()).map(str::to_ascii_lowercase);
    extension.is_none_or(|ext| RISKY.contains(&ext.as_str()))
}

/// The command that opens `path` with the system's program for it: `open` on macOS, `xdg-open`
/// on Linux, the Explorer on Windows.
pub fn opener(path: &Path) -> Command {
    #[cfg(target_os = "macos")]
    let program = "open";
    #[cfg(target_os = "windows")]
    let program = "explorer";
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    let program = "xdg-open";
    let mut command = Command::new(program);
    command.arg(path);
    command
}

/// What became of an attachment ([`open_attachment`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Opened {
    /// Opened with the system's program for it.
    File(PathBuf),
    /// A file that could run a program ([`runs_programs`]): its folder was opened instead.
    Folder(PathBuf),
}

/// Fetches the attachment `part` of the message `id` through `source` and opens it with the
/// system – or, for a file that could run a program, its folder.
pub async fn open_attachment<S: MailSource>(source: Arc<S>, id: String, part: String) -> Result<Opened, String> {
    let path = source.mail_attachment(id, part).await.map_err(|err| err.to_string())?;
    let name = path.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
    if runs_programs(&name) {
        let folder = path.parent().map_or_else(|| path.clone(), Path::to_path_buf);
        start(opener(&folder))?;
        return Ok(Opened::Folder(path));
    }
    start(opener(&path))?;
    Ok(Opened::File(path))
}

/// `name <address>`, or the address alone, on one line.
pub fn person(who: &MailAddress) -> String {
    match who.name.as_deref().map(list::one_line).filter(|name| !name.is_empty()) {
        Some(name) => format!("{name} <{}>", list::one_line(&who.address)),
        None => list::one_line(&who.address),
    }
}

/// The name to show for a sender in a list: the display name, else the address.
pub fn sender_name(from: Option<&MailAddress>) -> String {
    from.map(|who| who.name.as_deref().map(list::one_line).filter(|name| !name.is_empty()))
        .and_then(|name| name.or_else(|| from.map(|who| list::one_line(&who.address))))
        .unwrap_or_else(|| tr("Unknown sender").to_owned())
}

/// The names of `people`, comma separated.
fn names(people: &[MailAddress]) -> String {
    people.iter().map(|who| sender_name(Some(who))).collect::<Vec<_>>().join(", ")
}

/// A person in the head of a mail (issue #905): the sender, or a recipient in To or Cc by their
/// place there. A right-click or a click on them opens their menu ([`person_menu`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HeadPerson {
    /// Who sent the mail.
    From,
    /// A recipient in To.
    To(usize),
    /// A recipient in Cc, known once the whole mail is loaded.
    Cc(usize),
}

impl HeadPerson {
    /// The address this person stands for in the mail of `summary` and `loaded`; `None` when the
    /// mail has no such person (any more): Cc only once the whole mail is loaded.
    pub fn who<'a>(
        self,
        summary: &'a MessageSummary,
        loaded: Option<&'a Result<Mail, String>>,
    ) -> Option<&'a MailAddress> {
        match self {
            Self::From => summary.from.as_ref(),
            Self::To(at) => summary.to.get(at),
            Self::Cc(at) => match loaded {
                Some(Ok(mail)) => mail.cc.get(at),
                _ => None,
            },
        }
    }
}

/// The display name of `who` on one line, `None` when there is none or it only repeats the address.
fn shown_name(who: &MailAddress) -> Option<String> {
    let name = who.name.as_deref().map(list::one_line).unwrap_or_default();
    (!name.is_empty() && !name.eq_ignore_ascii_case(&list::one_line(&who.address))).then_some(name)
}

/// `who` as an address field takes it (issue #905, decision 4): `Anna Berg <anna@firma.de>`. A name
/// with a comma or another sign that has a meaning in addresses stands in quotes, its own quotes and
/// backslashes escaped (`"Berg, Anna" <anna@firma.de>`), so the result pastes into any address field.
/// Without a name – or one that only repeats the address – the address alone.
pub fn name_and_address(who: &MailAddress) -> String {
    let address = list::one_line(&who.address);
    let Some(name) = shown_name(who) else {
        return address;
    };
    if name.chars().any(|c| ",;:<>@()[]\"\\".contains(c)) {
        let quoted = name.replace('\\', "\\\\").replace('"', "\\\"");
        return format!("\"{quoted}\" <{address}>");
    }
    format!("{name} <{address}>")
}

/// How many of the people in the head's line show in `room` (issue #905): `widths` are theirs in
/// order, the sender first, each with the separator in front of it. Where not all fit, `more` – the
/// width of "+N" with its gap – is kept free for the rest. The sender always counts, however narrow.
pub fn people_shown(widths: &[f32], room: f32, more: f32) -> usize {
    if widths.iter().sum::<f32>() <= room {
        return widths.len();
    }
    let room = room - more;
    let mut used = 0.0;
    let mut shown = 0;
    for width in widths {
        if used + width > room {
            break;
        }
        used += width;
        shown += 1;
    }
    shown.max(1).min(widths.len())
}

/// The menu of a person in the head (issue #905): their name as its title (the address without one),
/// "Copy address" and – for a person with a name – "Copy name and address", each with what it
/// copies as its second line.
pub fn person_menu<'a>(who: &MailAddress) -> Vec<MenuSection<'a, Message>> {
    let address = list::one_line(&who.address);
    let mut items = vec![
        MenuItem::new(Icon::Copy, tr("Copy address"), Message::CopyAddress(address.clone())).detail(address.clone()),
    ];
    if shown_name(who).is_some() {
        let full = name_and_address(who);
        items.push(
            MenuItem::new(Icon::Copy, tr("Copy name and address"), Message::CopyAddress(full.clone())).detail(full),
        );
    }
    vec![MenuSection::titled(sender_name(Some(who)), items)]
}

/// The people of the mail's head in their order (issue #905): the sender by address, then the
/// recipients and – once loaded – the copies by name, each with the quiet words in front of it
/// (" → ", ", ", " · cc ").
fn head_people(summary: &MessageSummary, loaded: Option<&Result<Mail, String>>) -> Vec<(String, HeadPerson, String)> {
    let mut people = Vec::new();
    if let Some(from) = &summary.from {
        people.push((String::new(), HeadPerson::From, list::one_line(&from.address)));
    }
    for (at, who) in summary.to.iter().enumerate() {
        let lead = if at == 0 { " → " } else { ", " };
        people.push((lead.to_owned(), HeadPerson::To(at), sender_name(Some(who))));
    }
    if let Some(Ok(mail)) = loaded {
        for (at, who) in mail.cc.iter().enumerate() {
            let lead = if at == 0 { format!(" · {} ", tr("cc")) } else { ", ".to_owned() };
            people.push((lead, HeadPerson::Cc(at), sender_name(Some(who))));
        }
    }
    people
}

/// One person of the head (issue #905): `label` in `META` as a quiet button that shows a light
/// ground on hover; a click or a right-click opens their menu, which hangs at it (`anchors.person`)
/// while it is open.
fn person_button<'a>(
    reading: &Reading<'a>,
    anchors: &detail::Anchors,
    person: HeadPerson,
    label: String,
) -> Element<'a, Message> {
    let text = typo::text(typo::meta(), label).wrapping(Wrapping::None);
    // At least a click target high (design rule 4), the text in its middle.
    let text = container(text).center_y(size::target());
    let button = iced::widget::button(text)
        .padding(Padding::ZERO)
        .style(style::button::path_step)
        .on_press(Message::ContextPerson(person, None));
    let area = widgets::context_area(button, move |at| Message::ContextPerson(person, Some(at)));
    widgets::anchored_if((reading.person_menu == Some(person)).then_some(&anchors.person), area)
}

/// `people` ([`head_people`]) as one piece each: the quiet words in front, then the person's button.
fn person_piece<'a>(
    reading: &Reading<'a>,
    anchors: &detail::Anchors,
    (lead, person, label): (String, HeadPerson, String),
) -> Element<'a, Message> {
    let button = person_button(reading, anchors, person, label);
    if lead.is_empty() {
        return button;
    }
    row![typo::text(typo::meta(), lead).style(theme::text_3).wrapping(Wrapping::None), button]
        .align_y(Alignment::Center)
        .into()
}

/// Every person of the head, broken over as many lines as they need (issue #905): an invitation's
/// head, and the line opened by "+N" – then with `last` at its end ("Show less").
fn people_wrapped<'a>(
    reading: &Reading<'a>,
    anchors: &detail::Anchors,
    people: Vec<(String, HeadPerson, String)>,
    last: Option<Element<'a, Message>>,
) -> Element<'a, Message> {
    // The quiet words go behind the person before them here, so no line starts with ", ".
    let trails: Vec<String> = people.iter().skip(1).map(|(lead, _, _)| lead.trim_end().to_owned()).collect();
    let pieces: Vec<Element<'a, Message>> = people
        .into_iter()
        .enumerate()
        .map(|(at, (_, person, label))| {
            let button = person_button(reading, anchors, person, label);
            match trails.get(at) {
                Some(trail) => {
                    let trail = format!("{trail} ");
                    row![button, typo::text(typo::meta(), trail).style(theme::text_3).wrapping(Wrapping::None)]
                        .align_y(Alignment::Center)
                        .into()
                }
                None => button,
            }
        })
        .chain(last)
        .collect();
    row(pieces).align_y(Alignment::Center).wrap().into()
}

/// A quiet word as a button in the head's line ("+2", "Show less", issue #905).
fn head_toggle<'a>(label: String) -> Element<'a, Message> {
    iced::widget::button(container(typo::text(typo::meta(), label).wrapping(Wrapping::None)).center_y(size::target()))
        .padding(Padding::ZERO)
        .style(style::button::path_step)
        .on_press(Message::ToggleHeadPeople)
        .into()
}

/// A size in bytes as people read it: "860 B", "3 KB", "12 MB".
pub fn size_text(bytes: u64) -> String {
    const KB: u64 = 1024;
    if bytes < KB {
        trf("{n} B", &[("n", &bytes)])
    } else if bytes < KB * KB {
        trf("{n} KB", &[("n", &bytes.div_ceil(KB))])
    } else {
        trf("{n} MB", &[("n", &bytes.div_ceil(KB * KB))])
    }
}

/// The subject on one line, or "(no subject)".
pub fn subject(summary: &MessageSummary) -> String {
    let subject = list::one_line(&summary.subject);
    if subject.is_empty() { tr("(no subject)").to_owned() } else { subject }
}

/// What the message list gets to draw.
pub struct MailList<'a> {
    pub messages: &'a [MessageSummary],
    /// The catalogue of categories (task E15.2): what a mail's category is called and where it
    /// stands now.
    pub categories: &'a [CategoryInfo],
    /// The view shown: a folder, a view of every account's mail, or a window of mail waiting for
    /// its folders ([`View::Mail`]).
    pub view: &'a View,
    /// The mail accounts have no folders at all (no account connected).
    pub no_accounts: bool,
    /// Id of the message under the cursor.
    pub selected: Option<&'a str>,
    /// Additional messages chosen with Ctrl/Cmd, Shift or Select All.
    pub selected_ids: &'a [String],
    pub now: DateTime<Utc>,
    /// Registered by the selected row (`row`) and its buttons that open a menu (issue #122).
    pub anchors: detail::Anchors,
    /// The addresses of the mail accounts in the sidebar's order: the avatars take the colour of
    /// the folder's account, as in the overview (`list::account_index`).
    pub accounts: Vec<&'a str>,
    /// More messages wait on the server: the list loads them as its end comes near, a line
    /// "Loading more…" ends it until they are in (issue #612).
    pub more: bool,
    /// The next page failed: the end of the list says so with "Retry" in place of "Loading more…",
    /// until the timer asks again.
    pub more_failed: bool,
    /// Counts the lists and pages the line "Loading more…" stood under, and the retries after a
    /// failed one (issue #612): with the number of mails, it asks again once either changed while it
    /// is in view.
    pub more_round: u64,
    /// The attention colour of the theme, for the flag.
    pub attention: Color,
    /// Rows or cards (task E8.3).
    pub look: Look,
    /// The open entries of "For me" (task E8.11): an invitation's card whose mail has its entry here
    /// ([`entry_of`]) offers that entry's "Later" and "…", as the same mail does under "For me".
    pub entries: &'a [Item],
    /// Every folder of every account: Archive and Delete show only where the message's account has
    /// such a folder ([`filing_actions`], issue #118).
    pub folders: &'a [Folder],
    /// Where the words of a search matched (issue #136): the rows and cards of a search show their
    /// subject and passage with the matches stressed (`list::Hits`); empty elsewhere.
    pub highlights: &'a [MailHighlight],
    /// The text colour of the theme, for the matches in a passage.
    pub text: Color,
    /// Rows and cards without buttons (task E14.2, as `list::Rows::bare`): `true` in the mail window –
    /// the selected row shows its preview and is as high as unchosen, its menus hang at the row –,
    /// else (a search of mail in the hub) the strip of buttons where the text starts ([`message_buttons`]).
    /// Cards show only in the mail window and never carry buttons.
    pub bare: bool,
    /// The senders' logos the window holds (issue #453), for the circles of the rows.
    pub logos: &'a Logos,
}

impl<'a> MailList<'a> {
    /// The matches of the message `id`, if the search has some for it.
    fn hits(&self, id: &str) -> Option<list::Hits<'a>> {
        let highlight = self.highlights.iter().find(|highlight| highlight.id == id)?;
        Some(list::Hits { highlight, text: self.text })
    }
}

/// What the mail window without an account says under "No mail account yet." (issue #410).
const NO_ACCOUNT_HINT: &str = "Connect your mailbox to read and write mail here.";

/// The open entry of `entries` that holds the message `id` (it links to it, [`Link::Mail`]).
pub fn entry_of<'a>(entries: &'a [Item], id: &str) -> Option<&'a Item> {
    entries
        .iter()
        .find(|item| matches!(&item.link, Some(Link::Mail { message }) if message == id) && item.state.is_open())
}

/// A folder's messages, scrolling, ending in "Loading more…" while there are more – the next page
/// loads as the end comes near (issue #612); the empty state of the folder or the search when there are none.
pub fn list<'a>(data: MailList<'a>) -> Element<'a, Message> {
    if data.messages.is_empty() {
        let (which, title, hint) = match data.view {
            // Mail connects its accounts itself (issue #410): the button opens the dialog.
            _ if data.no_accounts => {
                let add = (tr("Add mail account…"), Message::AddMailAccount);
                return list::empty_state_with(Icon::Mail, tr("No mail account yet."), tr(NO_ACCOUNT_HINT), add);
            }
            View::Search(search) => crate::search::empty_texts(search),
            View::Folder(folder) => {
                (folder_icon(folder.role), tr("No messages here."), tr("Mail in this folder shows up here."))
            }
            // The views of every account's mail (task E18.4).
            View::All => (Icon::Mail, tr("No mail in your inboxes."), tr("New mail shows up here.")),
            View::Sent => (Icon::Send, tr("No sent mail."), tr("Mail you send shows up here.")),
            View::Trash => (Icon::Trash2, tr("The trash is empty."), tr("Mail you delete shows up here.")),
            View::Drafts => (Icon::FilePenLine, tr("No drafts."), tr("Drafts you save show up here.")),
            View::Archive => (Icon::Archive, tr("No archived mail."), tr("Mail you archive shows up here.")),
            // The piles (task E19.4): the hint names the key that fills them (`w`, `b`).
            View::ReplyLater => (
                Icon::MessageSquareReply,
                tr("Nothing to reply to later."),
                tr("Press W on a mail to answer it later."),
            ),
            View::SetAside => (Icon::Bookmark, tr("Nothing set aside."), tr("Press B on a mail to set it aside.")),
            // A category whose mail all lies on a pile (#873): the list leaves those out.
            View::Category(shown) => category_empty(shown, data.categories),
            _ => return widgets::loading(),
        };
        return list::empty_state(which, title, hint);
    }
    responsive(move |bounds| rows(&data, bounds.width)).into()
}

/// The empty state of a category's view: its own symbol (the group's for a whole group), and
/// that nothing is left, since mail on a pile is not listed (#873).
fn category_empty(shown: &CategoryView, categories: &[CategoryInfo]) -> (Icon, &'static str, &'static str) {
    let icon = match shown.only {
        Some(only) => categories.iter().find(|info| info.category == only).map(|info| category_symbol(info.icon)),
        None => categories.iter().find(|info| info.group == shown.group).map(|info| category_symbol(info.group_icon)),
    };
    (icon.unwrap_or(Icon::Tag), tr("Nothing left here."), tr("New mail of this category shows up here."))
}

/// The rows at `width`, or a column of cards.
fn rows<'a>(data: &MailList<'a>, width: f32) -> Element<'a, Message> {
    let mut rows = column![].width(Fill);
    if data.look.cards() {
        let inner = width - list::cards_side();
        let cards = data.messages.iter().map(|message| message_card(data, message, inner));
        rows = rows.push(container(column(cards).spacing(size::card_gap())).padding(list::cards_inset()));
    } else if slim(data.bare) {
        // The mail window's slim list (issue #458): two lines a mail, under the head of its day.
        let heads = day_heads(data.view);
        let mut day = None;
        for message in data.messages {
            let this = local_day(message.date);
            if heads && day != Some(this) {
                rows = rows.push(list::day_head(day_label(this, local_day(data.now))));
                day = Some(this);
            }
            rows = rows.push(slim_row(data, message, width));
        }
    } else {
        rows = rows.extend(data.messages.iter().map(|message| message_row(data, message, width)));
    }
    if data.more {
        // No button (issue #612): scrolling near the end asks for the next page, this line only says
        // that it comes. The scrollable reports nothing while its content fits the window, so the
        // line asks itself once it is in view – again for every list, page and retry, its key.
        // In the rows' rhythm: as much air above and below as a row has.
        let end = |content: Element<'a, Message>| {
            container(content).width(Fill).center_x(Fill).padding(Padding::from([space::m(), space::s()]))
        };
        rows = rows.push(if data.more_failed {
            // Not "loading" while nothing loads (issue #560): what failed, and the way to ask again.
            Element::from(end(more_failed()))
        } else {
            let note = end(widgets::refresh_note(tr("Loading more…")));
            sensor(note).key((data.messages.len(), data.more_round)).on_show(|_| Message::MailEndShown).into()
        });
    }
    scrollable(rows)
        .id(list::SCROLL)
        .on_scroll(|viewport| {
            Message::MailScrolled(
                viewport.absolute_offset().y,
                viewport.bounds().height,
                viewport.content_bounds().height,
            )
        })
        .direction(scrollable::Direction::Vertical(style::scrollbar()))
        .style(style::scrollable)
        .width(Fill)
        .height(Fill)
        .into()
}

/// The end of the list when its next page failed (issue #612): the alert in the error colour, what
/// happened and "Retry", which asks for the page again.
fn more_failed<'a>() -> Element<'a, Message> {
    let alert = icon::icon(Icon::CircleAlert, icon::SIZE_SM)
        .style(|t: &Theme, _| svg::Style { color: Some(palette(t).error_text) });
    let what = typo::text(typo::meta(), tr("Couldn't load more messages.")).style(theme::text_2);
    let retry = widgets::text_button(None, tr("Retry"), style::button::ghost, Some(Message::MailEndShown));
    row![alert, what, retry].spacing(space::s()).align_y(Alignment::Center).into()
}

/// One message in a row `width` wide: the mail row of the overview (task E3.11,
/// `list::mail_content`) – avatar with the sender's initials in the account's colour, sender ·
/// domain · paperclip · flag · time, the subject (medium weight while unread, with the dot at the
/// avatar), the start of the text –, [`list::message_height`] high. Under the cursor its action bar
/// (issue #118, [`row_buttons`]) hangs below its lines, as an entry's row – not in the mail window,
/// whose rows are bare (task E14.2, [`MailList::bare`]): there the row stays as high as any.
fn message_row<'a>(data: &MailList<'a>, message: &'a MessageSummary, width: f32) -> Element<'a, Message> {
    let mut marks: Vec<(Element<'a, Message>, f32)> = Vec::new();
    // What the mail is (task E12.8), before the other marks: it says most about the row.
    marks.extend(message.category.map(|held| category_mark(held, data.categories)));
    // An invitation (task E8.3b): its time and the answers stand on its card and in the reader.
    marks.extend(message.invite.as_ref().map(|invite| invite_mark(invite, data.now)));
    if message.has_attachments {
        marks.push((widgets::with_tooltip(small_icon(Icon::Paperclip, None), tr("Has attachments")), icon::SIZE_SM));
    }
    if message.flags.contains(&Flag::Flagged) {
        let flag = widgets::with_tooltip(small_icon(Icon::Flag, Some(data.attention)), tr("Flagged"));
        marks.push((flag, icon::SIZE_SM));
    }
    if archived(data, message) {
        marks.push(archive_mark());
    }
    // What Torro suggests to make of it (issue #603).
    marks.extend(suggestion_mark(message));
    let (name, domain, face) = row_names(data.view, message);
    let account = data.accounts.iter().position(|account| *account == address(&message.account));
    let snippet = Some(list::one_line(&message.snippet)).filter(|snippet| !snippet.is_empty());
    let lines = list::MailLines {
        name,
        domain,
        time: list::stamp(message.date, data.now),
        marks,
        subject: subject(message),
        new: !message.flags.contains(&Flag::Seen),
        count: None,
        preview: snippet,
        account,
        // "Sent" names the mailbox it went out by: a line shows it before the time (issue #449).
        account_name: (*data.view == View::Sent).then(|| address(&message.account).to_owned()),
        hits: data.hits(&message.id),
        face,
        domain_tail: names_recipient(data.view),
        no_marks: no_marks(data),
        mailboxes: if *data.view == View::Sent {
            data.accounts.iter().map(|account| (*account).to_owned()).collect()
        } else {
            Vec::new()
        },
    };
    let selected = (data.selected_ids.is_empty() && data.selected == Some(message.id.as_str()))
        || data.selected_ids.contains(&message.id);
    let on_press = Message::SelectMail(message.id.clone());
    let actions = data.anchors.mark(true, row_buttons(data, message));
    // Below the lines, as the rows of entries (`list::entry_row`): nothing covers the row.
    let strip = if actions.is_empty() { 0.0 } else { list::strip_height() };
    let content = list::with_strip(list::mail_content(lines, width, selected), actions, width, Some(selected));
    let id = message.id.clone();
    let row = widgets::context_area(
        list::sized_row(
            content,
            selected,
            Some(!message.flags.contains(&Flag::Seen)),
            on_press,
            list::message_height() + strip,
        ),
        move |at| Message::ContextMail(id.clone(), at),
    );
    // The menus and dialogs of the keys hang at the selected row – in a bare list it has nothing else.
    if data.selected == Some(message.id.as_str()) { widgets::anchored(&data.anchors.row, row) } else { row }
}

/// Whether a list of mail is the slim one of issue #458: the mail window's (`bare`), in a design that
/// draws its lists as rows – Console's single lines (`style = "line"`) and cards stay as they are.
pub fn slim(bare: bool) -> bool {
    bare && layout::list().style == torro_core::design::ListStyle::Rows
}

/// Whether the slim list shows the heads of the days (issue #458): wherever the mail stands by date –
/// not in a search ordered by relevance.
pub fn day_heads(view: &View) -> bool {
    view.search().is_none_or(|search| search.sort == torro_ipc::mail::MailSort::Date)
}

/// The day of `at` in local time.
pub fn local_day(at: DateTime<Utc>) -> NaiveDate {
    at.with_timezone(&Local).date_naive()
}

/// The head of `day` seen on `today` (issue #458): "Today", "Yesterday", the weekday within the last
/// six days, else the date – with its year only when it is not this one's.
pub fn day_label(day: NaiveDate, today: NaiveDate) -> String {
    let ago = (today - day).num_days();
    match ago {
        0 => tr("Today").to_owned(),
        1 => tr("Yesterday").to_owned(),
        2..=6 => datetime::weekday_name(day, false).to_owned(),
        _ if chrono::Datelike::year(&day) == chrono::Datelike::year(&today) => datetime::format_day_month(day),
        _ => datetime::format_short_date(day, today),
    }
}

/// Where row `index` of the slim list lies as `(top, bottom)` (issue #458): the rows above, each
/// [`list::slim_message_height`] high, and the heads of their days (with `heads`) – the row's own day's
/// head counts to the row when it is its day's first, so scrolling up to it shows the head too.
pub fn slim_span(messages: &[MessageSummary], index: usize, heads: bool) -> Option<(f32, f32)> {
    messages.get(index)?;
    let (row, head) = (list::slim_message_height(), list::day_head_height());
    let mut top = 0.0;
    let mut day = None;
    for (at, message) in messages.iter().enumerate() {
        let this = local_day(message.date);
        let starts = heads && day != Some(this);
        day = Some(this);
        if at == index {
            let first = if starts { top + head } else { top };
            return Some((top, first + row));
        }
        top += row + if starts { head } else { 0.0 };
    }
    None
}

/// The demo's sender with a logo ([`DemoSource::sender_logo`]).
const DEMO_LOGO_DOMAIN: &str = "github.example";
const DEMO_RECTANGLE_DOMAIN: &str = "work.example.org";

/// A made-up mark for the demo's known sender: a dark ring on a white disc, cut round as the core
/// cuts every logo (`mail::logos` of the core), never anyone's real logo.
fn demo_logo() -> Vec<u8> {
    demo_mark(false)
}

/// Normalized synthetic examples, not a substitute for the core's renderer regression tests.
fn demo_mark(rectangle: bool) -> Vec<u8> {
    let edge = 128u32;
    let mut picture = image::RgbaImage::from_pixel(edge, edge, image::Rgba([255, 255, 255, 255]));
    let centre = edge as f32 / 2.0;
    for (x, y, pixel) in picture.enumerate_pixels_mut() {
        let distance = ((x as f32 + 0.5 - centre).powi(2) + (y as f32 + 0.5 - centre).powi(2)).sqrt();
        let (dx, dy) = ((x as f32 + 0.5 - centre).abs(), (y as f32 + 0.5 - centre).abs());
        let ink = if rectangle {
            dx <= 51.0 && dy <= 25.0 && !(dx < 36.0 && dy < 12.0)
        } else {
            (31.0..=57.0).contains(&distance)
        };
        if ink {
            *pixel = image::Rgba([0x24, 0x29, 0x2F, 255]);
        }
        pixel.0[3] = ((centre - distance + 0.5).clamp(0.0, 1.0) * 255.0).round() as u8;
    }
    let mut out = std::io::Cursor::new(Vec::new());
    match image::DynamicImage::ImageRgba8(picture).write_to(&mut out, image::ImageFormat::Png) {
        Ok(()) => out.into_inner(),
        Err(_) => Vec::new(),
    }
}

/// A sender's logo as the window holds it (issue #453), by the domain a mail names
/// ([`MessageSummary::logo`]): asked once, then here or known to be missing.
#[derive(Debug, Clone)]
pub enum Logo {
    /// Asked for, the answer not in yet.
    Asked,
    Here(iced::widget::image::Handle),
    /// The core has none (any more): the circle shows its mark.
    Missing,
    /// The core could not be asked (it restarts, say): asked again after [`LOGO_RETRY`].
    Failed(std::time::Instant),
}

/// How long a logo that could not be asked waits before it is asked again.
pub const LOGO_RETRY: std::time::Duration = std::time::Duration::from_secs(60);

/// The logos the window holds, by domain.
pub type Logos = HashMap<String, Logo>;

/// The logo the circle of `message` with `face` shows (issue #453), when the window holds one for
/// the domain the mail names: never for unwanted mail, which keeps the skull on deep red, and never
/// in "Sent" (`sent`), where the circle stands for the recipient.
fn logo_for<'a>(
    logos: &'a Logos,
    message: &MessageSummary,
    face: widgets::Face,
    sent: bool,
) -> Option<&'a iced::widget::image::Handle> {
    if sent || face == widgets::Face::Junk {
        return None;
    }
    match logos.get(message.logo.as_deref()?)? {
        Logo::Here(handle) => Some(handle),
        Logo::Asked | Logo::Missing | Logo::Failed(_) => None,
    }
}

/// The circle in front of a mail (issues #458, #453), `edge` wide: the sender's logo where
/// [`logo_for`] gives one – round already (the core cuts it so) and with a hairline in `line_strong`
/// over it, so white on the white list stays a circle –, else the mark `face` in the colour of `hue`.
/// A contact's photo (#358) will come before the logo.
pub fn circle_of<'a, M: 'a>(
    face: widgets::Face,
    hue: Option<usize>,
    logo: Option<&iced::widget::image::Handle>,
    edge: f32,
) -> Element<'a, M> {
    let Some(logo) = logo else { return widgets::sender_circle(face, hue, edge) };
    let picture = iced::widget::image(logo.clone()).width(edge).height(edge).border_radius(edge / 2.0);
    let ring =
        container(iced::widget::Space::new()).width(edge).height(edge).style(move |t: &Theme| container::Style {
            border: iced::border::rounded(edge / 2.0).color(palette(t).line_strong).width(size::HAIRLINE),
            ..container::Style::default()
        });
    iced::widget::stack![picture, ring].width(edge).height(edge).into()
}

/// What the circle of `message` shows (issue #458): the skull for the group "Unwanted", the portrait
/// for a category with the person's mark, the category's own mark otherwise, the envelope without a
/// category. A sender's logo (#453) stands in front of the mark ([`circle_of`]); the match with the
/// contacts (#358) comes later.
pub fn face_of(message: &MessageSummary, categories: &[CategoryInfo]) -> widgets::Face {
    let Some(held) = message.category else { return widgets::Face::Icon(Icon::Mail) };
    let (_, group) = category_look(categories, held.category);
    if group == CategoryGroup::Junk {
        return widgets::Face::Junk;
    }
    let icon = categories
        .iter()
        .find(|info| info.category == held.category)
        .map(|info| info.icon)
        .unwrap_or_else(|| held.category.default_icon());
    match icon {
        torro_mail::CategoryIcon::User => widgets::Face::Portrait,
        icon => widgets::Face::Icon(category_symbol(icon)),
    }
}

/// One mail of the slim list `width` wide (issue #458, [`list::slim_mail_content`]): the sender's
/// circle in the colour its address picks, sender and paperclip and time, subject and the flag.
fn slim_row<'a>(data: &MailList<'a>, message: &'a MessageSummary, width: f32) -> Element<'a, Message> {
    let (name, _, _) = row_names(data.view, message);
    // In "Sent" the row names the recipient, and the circle takes the recipient's colour.
    let address = match (data.view, message.to.first()) {
        (View::Sent | View::Drafts, Some(to)) => to.address.as_str(),
        _ => message.from.as_ref().map(|from| from.address.as_str()).unwrap_or_default(),
    };
    let edge = layout::list().avatar;
    let face = face_of(message, data.categories);
    let logo = logo_for(data.logos, message, face, matches!(data.view, View::Sent));
    let circle = (edge > 0.0).then(|| circle_of(face, Some(widgets::sender_hue(address)), logo, edge));
    let mut marks = Vec::new();
    // An invitation (task E8.3b) keeps its mark; its time and answers stand in the reader.
    marks.extend(message.invite.as_ref().map(|invite| invite_mark(invite, data.now)));
    if message.flags.contains(&Flag::Flagged) {
        marks.push(list::flag_field());
    }
    if archived(data, message) {
        marks.push(archive_mark());
    }
    // What Torro suggests to make of it (issue #603).
    marks.extend(suggestion_mark(message));
    // What the mail is, at the right end of the subject line (issues #613, #635): the whole pill where it
    // fits, else its field; the circle keeps its mark too.
    let category = message.category.map(|held| {
        let (label, _) = category_look(data.categories, held.category);
        let (field, field_width) = category_field(held, data.categories);
        list::SlimCategory {
            pill: category_pill(held, data.categories),
            pill_width: widgets::category_pill_width(&label),
            field,
            field_width,
        }
    });
    let lines = list::SlimLines {
        name,
        time: list::stamp(message.date, data.now),
        subject: subject(message),
        new: !message.flags.contains(&Flag::Seen),
        attachment: message.has_attachments,
        marks,
        circle,
        hits: data.hits(&message.id),
        category,
    };
    let selected = (data.selected_ids.is_empty() && data.selected == Some(message.id.as_str()))
        || data.selected_ids.contains(&message.id);
    let content = list::slim_mail_content(lines, width, selected);
    let id = message.id.clone();
    let row = widgets::context_area(
        list::sized_row(
            content,
            selected,
            Some(!message.flags.contains(&Flag::Seen)),
            Message::SelectMail(message.id.clone()),
            list::slim_message_height(),
        ),
        move |at| Message::ContextMail(id.clone(), at),
    );
    if data.selected == Some(message.id.as_str()) { widgets::anchored(&data.anchors.row, row) } else { row }
}

/// What the strip of `message`'s row holds ([`message_row`]): under the cursor its buttons
/// with the bell last ([`message_buttons`]); nothing for the other rows and for every bare row
/// ([`MailList::bare`], the mail window, task E14.2).
fn row_buttons<'a>(data: &MailList<'_>, message: &MessageSummary) -> Vec<RowAction<'a, Message>> {
    if data.bare || data.selected != Some(message.id.as_str()) {
        return Vec::new();
    }
    let (mut buttons, more) = message_buttons(message, data.entries, data.folders, data.now);
    buttons.extend(more);
    buttons
}

/// The card of a message `width` wide (task E8.3, `list::mail_card`): the lines of its row and, as
/// chips, "Attachments" and "Flagged"; no buttons (task E14.2). An invitation (task E8.3b)
/// shows when it is and the answer given as chips, an archived mail in a search with the archive
/// "Archived" ([`archived`], issue #476). In a search, "All" and "Trash", which hold every account's
/// mail, the head names the account.
fn message_card<'a>(data: &MailList<'a>, message: &'a MessageSummary, width: f32) -> Element<'a, Message> {
    let mut chips = Vec::new();
    // What the mail is (task E12.8): the whole pill, where the card has room for it.
    chips.extend(message.category.map(|held| category_pill(held, data.categories)));
    if let Some(invite) = &message.invite {
        chips.extend(invite_chips(invite, data.now));
    }
    if message.has_attachments {
        chips.push(widgets::state_pill(Icon::Paperclip, tr("Attachments")));
    }
    if message.flags.contains(&Flag::Flagged) {
        chips.push(widgets::state_pill(Mark::Tinted(Icon::Flag, data.attention), tr("Flagged")));
    }
    if archived(data, message) {
        chips.push(widgets::state_pill(Icon::Archive, tr("Archived")));
    }
    if !message.suggested.is_empty() {
        chips.push(widgets::state_pill(Icon::Lightbulb, suggestion_words(&message.suggested)));
    }
    let (name, domain, face) = row_names(data.view, message);
    let account = data.accounts.iter().position(|account| *account == address(&message.account));
    let several =
        matches!(data.view, View::Search(_) | View::All | View::Trash | View::Archive) && data.accounts.len() > 1;
    let lines = list::MailLines {
        name,
        domain,
        time: list::stamp(message.date, data.now),
        marks: Vec::new(),
        subject: subject(message),
        new: !message.flags.contains(&Flag::Seen),
        count: None,
        preview: Some(list::one_line(&message.snippet)).filter(|snippet| !snippet.is_empty()),
        account,
        account_name: several.then(|| account_name(&message.account)),
        hits: data.hits(&message.id),
        face,
        domain_tail: names_recipient(data.view),
        no_marks: false,
        mailboxes: Vec::new(),
    };
    let selected = (data.selected_ids.is_empty() && data.selected == Some(message.id.as_str()))
        || data.selected_ids.contains(&message.id);
    let card = list::MailCard { lines, chips, selected, on_press: Message::SelectMail(message.id.clone()) };
    let id = message.id.clone();
    let card = widgets::context_area(list::mail_card(card, width), move |at| Message::ContextMail(id.clone(), at));
    if data.selected == Some(message.id.as_str()) { widgets::anchored(&data.anchors.row, card) } else { card }
}

/// The action bar of the row of `message` at `now` outside the mail window (a search of mail in the
/// hub, [`MailList::bare`] `false`), with the bell "Mute…" (`m`, issue #123) as the second part:
///
/// - a message: Archive (`e`, what "done" is in a folder) and Delete (`#`, into the trash) as far as
///   its account has those folders ([`filing_actions`], issue #118), then Task (`t`,
///   `tasks.create_todo_from_mail`, task E8.7b); a message has no "Later" of its own. No Reply:
///   from a list the mail is not read yet – Reply stands in the reader. The bell acts on the
///   message: its entry's menu when it has one, else the message's own traits;
/// - an invitation whose event is not over (task E8.3b): Accept · Maybe · Decline
///   ([`Message::AnswerInvitation`]) · Later · Task, as the same mail under "For me" (task E8.11):
///   "Later" and the bell act on its entry in `entries` ([`entry_of`], `Message::Act` with its id);
///   without an open entry, only the answers and Task, and the bell on the message.
pub fn message_buttons<'a>(
    message: &MessageSummary,
    entries: &[Item],
    folders: &[Folder],
    now: DateTime<Utc>,
) -> (Vec<RowAction<'a, Message>>, Option<RowAction<'a, Message>>) {
    let id = || message.id.clone();
    // `Act`, as `t` at the row: the dialog then opens at this button, not at the reader's (issue #122).
    let task = RowAction::new(Icon::ListTodo, tr("Task"), "T", Message::Act(id(), Key::MakeTask));
    let bell = |id: String| RowAction::new(Icon::BellOff, tr("Mute…"), "M", Message::Act(id, Key::Hide));
    if message.invite.as_ref().is_none_or(|invite| invite_over(invite, now)) {
        let mut buttons = filing_actions(folders, &message.account, Some(&message.folder), &message.id, "E");
        buttons.push(task);
        return (buttons, Some(bell(id())));
    }
    let answer = |(icon, word, answer): (Icon, &'static str, InvitationAnswer)| {
        RowAction::new(icon, word, "", Message::AnswerInvitation(message.account.clone(), id(), answer))
    };
    let mut buttons: Vec<_> = answers().into_iter().map(answer).collect();
    let entry = entry_of(entries, &message.id);
    let act = |item: &Item, command| Message::Act(item.id.clone(), command);
    buttons.extend(entry.map(|item| RowAction::new(Icon::Clock, tr("Later"), "S", act(item, Key::Snooze))));
    buttons.push(task);
    (buttons, Some(bell(entry.map_or_else(id, |item| item.id.clone()))))
}

/// The height of the card of `message`, `width` wide ([`message_card`]): its preview takes the lines
/// it needs at that width (task E8.11, `list::preview_lines`).
pub fn message_card_height(message: &MessageSummary, width: f32) -> f32 {
    let chips = message.has_attachments
        || message.flags.contains(&Flag::Flagged)
        || message.invite.is_some()
        || !message.suggested.is_empty();
    let snippet = Some(list::one_line(&message.snippet)).filter(|snippet| !snippet.is_empty());
    list::mail_card_height(list::preview_lines(snippet.as_deref(), width), chips)
}

/// Whether no message of "Sent" on the page has a mark (what the category, an invitation, an attachment
/// or a flag show): a line then leaves the marks' column out (issue #445).
fn no_marks(data: &MailList<'_>) -> bool {
    names_recipient(data.view)
        && !data.messages.iter().any(|message| {
            message.category.is_some()
                || message.invite.is_some()
                || message.has_attachments
                || message.flags.contains(&Flag::Flagged)
                || !message.suggested.is_empty()
        })
}

/// Whether the rows of `view` name the recipient, not the sender: "Sent", and "Drafts" (issue #502),
/// whose mail is Anna's own too.
pub(crate) fn names_recipient(view: &View) -> bool {
    matches!(view, View::Sent | View::Drafts)
}

/// The name, the domain and the avatar's text of `message`'s row or card in `view`: the sender's, or
/// in "Sent" and "Drafts" the recipient's and the mailbox ([`sent_lines`]).
fn row_names(view: &View, message: &MessageSummary) -> (String, Option<String>, Option<String>) {
    if names_recipient(view) {
        let (name, mailbox, face) = sent_lines(message);
        return (name, mailbox, Some(face));
    }
    let (name, domain) = sender_parts(message.from.as_ref());
    (name, domain, None)
}

/// What a row or card of "Sent" names (issue #445): "To: <first recipient>" – with "+n" from two
/// recipients on – in place of the sender, the mailbox it went out through ("via <address>", the whole
/// address, as two accounts may share a domain) in place of the sender's domain, and the text the
/// avatar takes its initials from, the first recipient's name (none: "?").
pub fn sent_lines(message: &MessageSummary) -> (String, Option<String>, String) {
    let first = message.to.first();
    let recipient = match first {
        Some(_) => sender_name(first),
        None => tr("No recipient").to_owned(),
    };
    let name = match message.to.len() {
        0 | 1 => trf("To: {recipient}", &[("recipient", &recipient)]),
        more => trf("To: {recipient} +{more}", &[("recipient", &recipient), ("more", &(more - 1))]),
    };
    let face = if first.is_some() { recipient } else { String::new() };
    let mailbox = trf("via {account}", &[("account", &address(&message.account))]);
    (name, Some(mailbox), face)
}

/// The name of the account `mail:<address>` on a card: the domain of its address, as a row names
/// an entry's account (`list::account_label`).
fn account_name(account: &str) -> String {
    let address = address(account);
    torro_inbox::rules::domain_of(address).unwrap_or_else(|| list::one_line(address))
}

/// The demo's mail with a vCard attached (issue #727): its rail and footer offer "Add contact" in
/// place of "Save as contact".
pub const DEMO_VCARD_MAIL: &str = "m:w2";

/// Lena's card on [`DEMO_VCARD_MAIL`], laid over the demo's data as [`demo_invite`] lays an
/// invitation: the shared demo of `torro_inbox` has no mail with a vCard. Only the whole mail carries
/// it, the list's row keeps no paperclip.
fn demo_vcard(mail: &mut Mail) {
    if mail.summary.id != DEMO_VCARD_MAIL || mail.attachments.iter().any(crate::contact::is_vcard) {
        return;
    }
    let part = (mail.attachments.len() + 2).to_string();
    mail.attachments.push(AttachmentInfo {
        part,
        filename: Some("lena-hoffmann.vcf".into()),
        content_type: "text/vcard".into(),
        size: 412,
        inline: false,
        content_id: None,
    });
    mail.summary.has_attachments = true;
}

/// The demo's invitations (task E8.3b): Maria's "Lunch next week?" (`m:w4`) invites to lunch on the
/// Tuesday of next week at 12:00 for an hour, Paul's "Weekend plans" (`m:p1`) to a hike all
/// Saturday. Counted from the demo's "now" (the mail's `date` plus how long before "now" the demo
/// dated it), so `--now` gives the same pictures. `None` for every other message `id`. The entries
/// of these mails carry them too (task E8.3c, [`demo_entry_invite`]).
fn demo_invite(id: &str, date: DateTime<Utc>) -> Option<Invite> {
    let (title, before, all_day) = match id {
        "m:w4" => (tr("Lunch with Maria"), chrono::TimeDelta::hours(26), false),
        "m:p1" => (tr("Hike"), chrono::TimeDelta::minutes(50), true),
        _ => return None,
    };
    let today = (date + before).with_timezone(&Local).date_naive();
    let (start, end) = if all_day {
        // The coming Saturday, a week on when today is one.
        let ahead = match (12 - chrono::Datelike::weekday(&today).num_days_from_monday()) % 7 {
            0 => 7,
            days => days,
        };
        let saturday = today + chrono::Days::new(u64::from(ahead));
        let midnight = |day: NaiveDate| day.and_time(chrono::NaiveTime::MIN).and_utc();
        (midnight(saturday), midnight(saturday + chrono::Days::new(1)))
    } else {
        // The Tuesday of next week.
        let ahead = 8 - chrono::Datelike::weekday(&today).num_days_from_monday();
        let tuesday = today + chrono::Days::new(u64::from(ahead));
        let noon = datetime::to_utc(tuesday.and_hms_opt(12, 0, 0).unwrap_or_default());
        (noon, noon + chrono::TimeDelta::hours(1))
    };
    Some(Invite { title: title.to_owned(), start, end: Some(end), all_day, answered: None })
}

/// The invitation the core would put on the demo's entry `item` (task E8.3c, [`Item::invite`]): the
/// one of the message it links to ([`demo_invite`]; the demo's entries are dated as their mail).
pub fn demo_entry_invite(item: &Item) -> Option<Invite> {
    match &item.link {
        Some(Link::Mail { message }) => demo_invite(message, item.updated),
        _ => None,
    }
}

/// The demo's calendar around its invitations (task E8.3c): the busy "Team sync" from half past
/// twelve on the day of Maria's lunch (`lunch`) for an hour, so lunch overlaps it, and a free "Focus
/// time" before it, which overlaps nothing. The hike on Saturday has the day to itself.
fn demo_events(lunch: Option<&Invite>) -> Vec<CalendarEvent> {
    let Some(lunch) = lunch else { return Vec::new() };
    let sync = lunch.start + chrono::TimeDelta::minutes(30);
    let focus = lunch.start - chrono::TimeDelta::hours(2);
    vec![
        CalendarEvent { title: tr("Focus time").to_owned(), start: focus, end: lunch.start, busy: false },
        CalendarEvent {
            title: tr("Team sync").to_owned(),
            start: sync,
            end: sync + chrono::TimeDelta::hours(1),
            busy: true,
        },
    ]
}

/// The event of `invite` is over at `now`: its end (its start without one) has passed. Such an
/// invitation is not answered any more (the core says `error`).
pub fn invite_over(invite: &Invite, now: DateTime<Utc>) -> bool {
    invite.end.unwrap_or(invite.start) <= now
}

/// When the event of `invite` is, in local time: "Tue 20 Oct · 12:00–13:00", for a whole day "Sat
/// 17 Oct", for several days "Sat 17 Oct – Sun 18 Oct" (the end of an all-day event is the day after
/// its last).
pub fn invite_when(invite: &Invite, now: DateTime<Utc>) -> String {
    let today = now.with_timezone(&Local).date_naive();
    if invite.all_day {
        let first = invite.start.date_naive();
        let last = invite.end.map_or(first, |end| (end - chrono::TimeDelta::days(1)).date_naive()).max(first);
        let day = |day: NaiveDate| datetime::format_short_date(day, today);
        return if last == first { day(first) } else { format!("{} – {}", day(first), day(last)) };
    }
    let start = datetime::to_local(invite.start);
    let day = datetime::format_short_date(start.date(), today);
    match invite.end.map(datetime::to_local) {
        Some(end) if end.date() == start.date() => {
            format!("{day} · {}–{}", datetime::format_time(start.time()), datetime::format_time(end.time()))
        }
        Some(end) => format!(
            "{day} · {} – {} {}",
            datetime::format_time(start.time()),
            datetime::format_short_date(end.date(), today),
            datetime::format_time(end.time())
        ),
        None => format!("{day} · {}", datetime::format_time(start.time())),
    }
}

/// The words of an answer given: "Accepted", "Maybe", "Declined".
pub fn answer_word(answer: InvitationAnswer) -> &'static str {
    match answer {
        InvitationAnswer::Accept => tr("Accepted"),
        InvitationAnswer::Tentative => tr("Maybe"),
        InvitationAnswer::Decline => tr("Declined"),
    }
}

/// The mark of an answer given: a check, a question, a cross – in `text_3` like every state pill;
/// the word says which.
fn answer_icon(answer: InvitationAnswer) -> Icon {
    match answer {
        InvitationAnswer::Accept => Icon::CircleCheck,
        InvitationAnswer::Tentative => Icon::CircleDashed,
        InvitationAnswer::Decline => Icon::CircleX,
    }
}

/// The buttons that answer an invitation, in their order: Accept, Maybe, Decline – each its icon,
/// its word and the answer. Mail cards, entry cards and rows (task E8.3c) and the invitation's card
/// use the same three.
pub(crate) fn answers() -> [(Icon, &'static str, InvitationAnswer); 3] {
    [
        (Icon::Check, tr("Accept"), InvitationAnswer::Accept),
        (Icon::CircleDashed, tr("Maybe"), InvitationAnswer::Tentative),
        (Icon::X, tr("Decline"), InvitationAnswer::Decline),
    ]
}

/// The chips of an invitation on a card: when it is ([`invite_when`]) with the calendar's icon, and
/// the answer given, if any. Mail cards and entry cards (task E8.3c) alike.
pub(crate) fn invite_chips<'a>(invite: &Invite, now: DateTime<Utc>) -> Vec<Element<'a, Message>> {
    let mut chips = vec![widgets::state_pill(Icon::Calendar, invite_when(invite, now))];
    if let Some(answer) = invite.answered {
        chips.push(widgets::state_pill(answer_icon(answer), answer_word(answer)));
    }
    chips
}

/// The group-header icon and its place in `Palette::category` (task E12.8). Category rows use
/// [`category_symbol`] in this group's colour; the group icon is deliberately not a folder icon
/// ([`folder_icon`]): "Inbox" the folder and "Waiting for me" the group stand in one sidebar.
pub(crate) fn group_mark(group: CategoryGroup) -> (Icon, usize) {
    match group {
        CategoryGroup::WaitingForMe => (Icon::UserCheck, 0),
        CategoryGroup::PaperTrail => (Icon::TextQuote, 1),
        CategoryGroup::Info => (Icon::Info, 2),
        CategoryGroup::Junk => (Icon::ShieldAlert, 3),
        CategoryGroup::Unsorted => (Icon::CircleDashed, 4),
        CategoryGroup::Custom(_) => (Icon::Tag, 0),
    }
}

/// The monochrome mark of one category; its group supplies the colour.
pub(crate) fn category_symbol(icon: torro_mail::CategoryIcon) -> Icon {
    match icon {
        torro_mail::CategoryIcon::MessageCircle => Icon::MessageCircle,
        torro_mail::CategoryIcon::ListTodo => Icon::ListTodo,
        torro_mail::CategoryIcon::CircleCheck => Icon::CircleCheck,
        torro_mail::CategoryIcon::UserCheck => Icon::UserCheck,
        torro_mail::CategoryIcon::ShieldAlert => Icon::ShieldAlert,
        torro_mail::CategoryIcon::User => Icon::User,
        torro_mail::CategoryIcon::CalendarPlus => Icon::CalendarPlus,
        torro_mail::CategoryIcon::TextQuote => Icon::TextQuote,
        torro_mail::CategoryIcon::Paperclip => Icon::Paperclip,
        torro_mail::CategoryIcon::SquareCheck => Icon::SquareCheck,
        torro_mail::CategoryIcon::Send => Icon::Send,
        torro_mail::CategoryIcon::CalendarDays => Icon::CalendarDays,
        torro_mail::CategoryIcon::ChartColumn => Icon::ChartColumn,
        torro_mail::CategoryIcon::AlignLeft => Icon::AlignLeft,
        torro_mail::CategoryIcon::Mail => Icon::Mail,
        torro_mail::CategoryIcon::Flag => Icon::Flag,
        torro_mail::CategoryIcon::Bell => Icon::Bell,
        torro_mail::CategoryIcon::Users => Icon::Users,
        torro_mail::CategoryIcon::Video => Icon::Video,
        torro_mail::CategoryIcon::MailOpen => Icon::MailOpen,
        torro_mail::CategoryIcon::Reply => Icon::Reply,
        torro_mail::CategoryIcon::Trash2 => Icon::Trash2,
        torro_mail::CategoryIcon::Eye => Icon::Eye,
        torro_mail::CategoryIcon::Ellipsis => Icon::Ellipsis,
        torro_mail::CategoryIcon::CircleDashed => Icon::CircleDashed,
        torro_mail::CategoryIcon::Tag => Icon::Tag,
        torro_mail::CategoryIcon::Megaphone => Icon::Megaphone,
        torro_mail::CategoryIcon::Bot => Icon::Bot,
        torro_mail::CategoryIcon::Receipt => Icon::Receipt,
        torro_mail::CategoryIcon::Package => Icon::Package,
        torro_mail::CategoryIcon::Skull => Icon::Skull,
        torro_mail::CategoryIcon::Newspaper => Icon::Newspaper,
        torro_mail::CategoryIcon::Building2 => Icon::Building2,
        torro_mail::CategoryIcon::Landmark => Icon::Landmark,
        torro_mail::CategoryIcon::TriangleAlert => Icon::TriangleAlert,
    }
}

/// What `category` is called and which group it stands in now, from the catalogue the window
/// loaded (`inbox.list_categories`, task E15.2): the person may rename any category and move it.
/// Without an entry – a load still on its way – the suite's word and group, and for a category
/// the person made "Category 7" in "Info".
pub(crate) fn category_look(categories: &[CategoryInfo], category: torro_mail::Category) -> (String, CategoryGroup) {
    match categories.iter().find(|held| held.category == category) {
        Some(held) => (held.label.clone(), held.group),
        None => {
            (torro_core::category::fallback_name(category), category.default_group().unwrap_or(CategoryGroup::Info))
        }
    }
}

/// The icon and the place in `Palette::category` of the main category `group` as the catalogue
/// holds it (issue #343): the person may give any main category its own icon and colour, and one
/// they made has no fixed mark. Without an entry the suite's mark ([`group_mark`]).
pub(crate) fn group_look(categories: &[CategoryInfo], group: CategoryGroup) -> (Icon, usize) {
    match categories.iter().find(|held| held.group == group) {
        Some(held) => (category_symbol(held.group_icon), usize::from(held.group_color)),
        None => group_mark(group),
    }
}

/// What a person reads for `held` beside the pill: the category, and that a model guessed it.
pub(crate) fn category_words(held: MailCategory, categories: &[CategoryInfo]) -> String {
    let (label, _) = category_look(categories, held.category);
    if held.is_suggestion() { trf("{category} · suggested", &[("category", &label)]) } else { label }
}

/// The small mark of a mail's category for a row (task E12.8): the category icon in its group colour,
/// the words in the tooltip. The whole pill goes where there is room – the reader and the card.
pub(crate) fn category_mark<'a>(held: MailCategory, categories: &[CategoryInfo]) -> (Element<'a, Message>, f32) {
    let (_, group) = category_look(categories, held.category);
    let (_, group) = group_look(categories, group);
    let category_icon = categories
        .iter()
        .find(|info| info.category == held.category)
        .map(|info| info.icon)
        .unwrap_or_else(|| held.category.default_icon());
    // `widgets::category_mark`, but `on_accent` inside a chosen row drawn in the accent (issue #291,
    // `list::mark_colour`): the group's colour would not read there.
    let mark = icon::icon(category_symbol(category_icon), icon::SIZE_SM).style(move |t: &Theme, _| {
        let p = palette(t);
        svg::Style { color: Some(list::mark_colour(t, p.category[group.min(p.category.len() - 1)])) }
    });
    (widgets::with_tooltip(mark, category_words(held, categories)), icon::SIZE_SM)
}

/// The field of a mail's category in the slim list (issue #485, [`list::category_field`]): the
/// category's icon on the colour of its main category, the words in the tooltip. It stands in for the
/// pill where a row has no room for it (issue #613).
pub(crate) fn category_field<'a>(held: MailCategory, categories: &[CategoryInfo]) -> (Element<'a, Message>, f32) {
    let (symbol, group, tip) = category_field_look(held, categories);
    list::category_field(symbol, group, tip)
}

/// What the field of `held` shows ([`category_field`]): the category's icon, the place of its main
/// category's colour in `Palette::category`, and the tooltip, which says when a model only suggested it.
fn category_field_look(held: MailCategory, categories: &[CategoryInfo]) -> (Icon, usize, String) {
    let (_, group) = category_look(categories, held.category);
    let (_, group_at) = group_look(categories, group);
    let category_icon = categories
        .iter()
        .find(|info| info.category == held.category)
        .map(|info| info.icon)
        .unwrap_or_else(|| held.category.default_icon());
    (category_symbol(category_icon), group_at, category_words(held, categories))
}

/// The whole pill of a mail's category, for the reader and the card (task E12.8).
pub(crate) fn category_pill<'a>(held: MailCategory, categories: &[CategoryInfo]) -> Element<'a, Message> {
    let (label, group) = category_look(categories, held.category);
    let (_, group_at) = group_look(categories, group);
    let category_icon = categories
        .iter()
        .find(|info| info.category == held.category)
        .map(|info| info.icon)
        .unwrap_or_else(|| held.category.default_icon());
    widgets::category_pill(category_symbol(category_icon), group_at, label, held.is_suggestion())
}

/// The mark of an invitation in a row's first line, with its width: the calendar's icon,
/// "Invitation · Tue 20 Oct · 12:00–13:00" as tooltip. Rows of folder messages and of entries
/// (task E8.3c) alike.
pub(crate) fn invite_mark<'a>(invite: &Invite, now: DateTime<Utc>) -> (Element<'a, Message>, f32) {
    let tip = trf("Invitation · {when}", &[("when", &invite_when(invite, now))]);
    (widgets::with_tooltip(small_icon(Icon::Calendar, None), tip), icon::SIZE_SM)
}

/// The time the event of `invite` takes, to ask what it overlaps (task E8.3c,
/// [`MailSource::list_events`]): a whole day from local midnight of its first day to local midnight
/// after its last (the invitation names its days, [`Invite::start`] is midnight UTC of the first);
/// a timed one from its start to its end, at least a minute (an invitation without an end overlaps
/// what runs at its start).
pub fn invite_span(invite: &Invite) -> (DateTime<Utc>, DateTime<Utc>) {
    if invite.all_day {
        let first = invite.start.date_naive();
        let after = invite.end.map_or(first, |end| end.date_naive()).max(first + chrono::Days::new(1));
        let midnight = |day: NaiveDate| datetime::to_utc(day.and_time(chrono::NaiveTime::MIN));
        return (midnight(first), midnight(after));
    }
    let end = invite.end.unwrap_or(invite.start).max(invite.start + chrono::TimeDelta::minutes(1));
    (invite.start, end)
}

/// The events of `events` the event of `invite` overlaps (task E8.3c): those that make their time
/// busy ([`CalendarEvent::busy`]) and share time with [`invite_span`], the earliest first. Left out
/// is the event the suite made of this invitation when it was answered before – same title, same
/// start and end –: it is the invitation itself, no conflict.
pub fn overlaps<'e>(invite: &Invite, events: &'e [CalendarEvent]) -> Vec<&'e CalendarEvent> {
    let (start, end) = invite_span(invite);
    let copy =
        |event: &CalendarEvent| event.title.trim() == invite.title.trim() && (event.start, event.end) == (start, end);
    let mut found: Vec<&CalendarEvent> =
        events.iter().filter(|event| event.busy && event.start < end && start < event.end && !copy(event)).collect();
    found.sort_by_key(|event| event.start);
    found
}

/// The line under an invitation on what it overlaps (task E8.3c, [`overlaps`]): "Overlaps with Team
/// sync at 12:30", with "and 2 more" for more, or "No conflicts". The time alone when the event
/// starts on the invitation's first day, else with its day ("Sat 17 Oct 09:00"). Titles are text of
/// the calendars, on one line.
pub fn overlap_text(invite: &Invite, events: &[CalendarEvent], now: DateTime<Utc>) -> String {
    let found = overlaps(invite, events);
    let Some(first) = found.first() else { return tr("No conflicts").to_owned() };
    let today = now.with_timezone(&Local).date_naive();
    let day = datetime::to_local(invite_span(invite).0).date();
    let start = datetime::to_local(first.start);
    let time = if start.date() == day {
        datetime::format_time(start.time())
    } else {
        format!("{} {}", datetime::format_short_date(start.date(), today), datetime::format_time(start.time()))
    };
    let title = match list::one_line(&first.title) {
        title if title.is_empty() => tr("(no title)").to_owned(),
        title => title,
    };
    match found.len() - 1 {
        0 => trf("Overlaps with {title} at {time}", &[("title", &title), ("time", &time)]),
        more => {
            trf("Overlaps with {title} at {time} and {n} more", &[("title", &title), ("time", &time), ("n", &more)])
        }
    }
}

/// What the card of a mail's invitation shows besides the invitation (task E8.3c), as the window
/// holds it: the calendars to choose for the event and the events it may overlap. Both only matter
/// while the invitation waits for its answer; once answered, its event is in a calendar already
/// (the core keeps it there) and the card shows neither.
#[derive(Debug, Clone, Copy, Default)]
pub struct InviteSide<'a> {
    /// The calendars the event can go to ([`crate::hub::HubSource::list_calendars`]); `None` while
    /// they load or when they could not be read – the core then chooses.
    pub calendars: Option<&'a [TaskList]>,
    /// The calendar chosen for the answer, one of `calendars` (`App::invite_calendar`).
    pub calendar: Option<&'a TaskList>,
    /// The window's dropdowns of fields (issue #554), where the calendar's dropdown keeps its
    /// anchor; `None` draws its button without one.
    pub menus: Option<&'a torro_gui::widgets::Dropdown<crate::app::Field>>,
    /// The events of the shown calendars around this invitation ([`MailSource::list_events`]);
    /// `None` while they load or when they could not be read: then nothing is said about overlaps.
    pub events: Option<&'a [CalendarEvent]>,
}

/// The invitation of a mail as a card over its text in the reader and the panel (task E8.3b): the
/// calendar's tile, the event's title (the organizer's text, as it is) and when it is, then Accept ·
/// Maybe · Decline as chips to pick – the answer given picked –, which send
/// `mail.respond_to_invitation` ([`Message::AnswerInvitation`]). While an answer is on its way the
/// chips take no click; an event that is over says so instead.
///
/// Before it is answered (task E8.3c, `side`), a line says what it overlaps ([`overlap_text`]: the
/// `attention` colour on the icon, the words say it) once the events are in, and – with calendars to
/// choose – the calendar the event goes to, picked with [`Message::InviteCalendar`].
pub fn invite_card<'a>(
    invite: &Invite,
    summary: &MessageSummary,
    now: DateTime<Utc>,
    answering: bool,
    side: InviteSide<'a>,
    attention: Color,
) -> Element<'a, Message> {
    invite_card_in(invite, summary, now, answering, side, attention, false)
}

/// A resized wide reader may be much narrower than a panel: then the decorative tile must not
/// take the title's last few pixels. No invitation text is hidden to make it fit.
fn invite_card_in<'a>(
    invite: &Invite,
    summary: &MessageSummary,
    now: DateTime<Utc>,
    answering: bool,
    side: InviteSide<'a>,
    attention: Color,
    compact: bool,
) -> Element<'a, Message> {
    let tile = widgets::source_tile(widgets::TileFace::Icon(Icon::Calendar), widgets::TileSize::Large, None);
    let title = match list::one_line(&invite.title) {
        title if title.is_empty() => tr("(no title)").to_owned(),
        title => title,
    };
    let words = column![
        typo::text(typo::body_strong(), title)
            .style(theme::text)
            .width(Fill)
            .align_x(Alignment::Start)
            .wrapping(Wrapping::WordOrGlyph),
        typo::text(typo::meta().tabular(), invite_when(invite, now))
            .style(theme::text_2)
            .width(Fill)
            .align_x(Alignment::Start)
            .wrapping(Wrapping::WordOrGlyph),
    ]
    .width(Fill)
    .align_x(Alignment::Start);
    let head: Element<'a, Message> = if compact {
        column![tile, words].spacing(space::s()).width(Fill).into()
    } else {
        row![tile, words].spacing(space::m()).width(Fill).align_y(Alignment::Start).into()
    };
    let mut parts: Vec<Element<'a, Message>> = vec![head];
    if invite_over(invite, now) {
        parts.push(typo::text(typo::meta(), tr("This event is over.")).style(theme::text_3).into());
        return widgets::card(parts, false, None);
    }
    let open = invite.answered.is_none();
    if let Some(events) = side.events.filter(|_| open) {
        let mark = match overlaps(invite, events).is_empty() {
            true => small_icon(Icon::CircleCheck, None),
            false => small_icon(Icon::CircleAlert, Some(attention)),
        };
        let text = typo::text(typo::meta(), overlap_text(invite, events, now)).style(theme::text_2);
        let line = row![mark, text.width(Fill).align_x(Alignment::Start).wrapping(Wrapping::WordOrGlyph)]
            .spacing(space::s())
            .width(Fill);
        parts.push(line.align_y(Alignment::Start).into());
    }
    if side.calendars.is_some_and(|calendars| open && !calendars.is_empty()) {
        let unanchored = torro_gui::widgets::Dropdown::default();
        let menus = side.menus.unwrap_or(&unanchored);
        let pick = crate::app::choice(menus, crate::app::Field::InviteCalendar, side.calendar);
        let mut field = column![typo::text(typo::caption(), tr("Calendar")).style(theme::text_3), pick]
            .width(Fill)
            .spacing(space::xs())
            .align_x(Alignment::Start);
        // The trigger is compact; the full selected connection is always readable without hovering.
        if let Some(calendar) = side.calendar {
            field = field.push(
                typo::text(typo::meta(), calendar.name.clone())
                    .style(theme::text_2)
                    .width(Fill)
                    .align_x(Alignment::Start)
                    .wrapping(Wrapping::WordOrGlyph),
            );
        }
        parts.push(field.into());
    }
    let chips = answers().into_iter().map(|(icon, word, answer)| {
        let on = invite.answered == Some(answer);
        let send = Message::AnswerInvitation(summary.account.clone(), summary.id.clone(), answer);
        widgets::choice_chip(word, Some(Mark::Icon(icon)), on, (!answering).then_some(send))
    });
    parts.push(widgets::chip_row(chips.collect()));
    widgets::card(parts, false, None)
}

/// The sender of a message for its row: the name (else the address, else "Unknown sender") and the
/// domain of the address when the name is not the address itself – as `list::sender` has it for
/// mail entries.
pub fn sender_parts(from: Option<&MailAddress>) -> (String, Option<String>) {
    let name = sender_name(from);
    let domain = from
        .map(|who| list::one_line(&who.address))
        .filter(|address| !address.is_empty() && *address != name)
        .and_then(|address| torro_inbox::rules::domain_of(&address));
    (name, domain)
}

/// Whether the row of `message` carries the archive's mark (issue #476): in a search that takes the
/// archive with the rest ("With archive", not "Only archive", where every mail is archived), for a
/// mail that lies in a folder of the role Archive.
fn archived(data: &MailList<'_>, message: &MessageSummary) -> bool {
    marks_archived(data.view, data.folders, message)
}

/// [`archived`] for `view` over `folders`, apart from the rest of a list so it can be tested alone.
fn marks_archived(view: &View, folders: &[Folder], message: &MessageSummary) -> bool {
    let Some(search) = view.search() else { return false };
    crate::search::archive(&search.query) == crate::search::Archive::With
        && folders.iter().any(|folder| folder.id == message.folder && folder.role == Some(Role::Archive))
}

/// The archive's mark in a row ([`archived`]): the box (14) in `text_3`, "Archived" as its tooltip.
fn archive_mark<'a>() -> (Element<'a, Message>, f32) {
    (widgets::with_tooltip(small_icon(Icon::Archive, None), tr("Archived")), icon::SIZE_SM)
}

/// A small icon (14) in `text_3`, or in `colour` – `on_accent` inside a chosen row drawn in the accent
/// (issue #291, `list::mark_colour`).
fn small_icon<'a>(which: Icon, colour: Option<Color>) -> Element<'a, Message> {
    icon::icon(which, icon::SIZE_SM)
        .style(move |t: &Theme, _| svg::Style {
            color: Some(colour.map_or(palette(t).text_3, |colour| list::mark_colour(t, colour))),
        })
        .into()
}

/// What the panel shows of a mail.
#[derive(Debug, Clone, Copy)]
pub struct Reading<'a> {
    /// Workflow results are separate from this mail's original attachments.
    pub workflows: Option<&'a crate::workflows::State>,
    /// The message's id.
    pub id: &'a str,
    /// The catalogue of categories (task E15.2), for the name and group of the mail's pill.
    pub categories: &'a [CategoryInfo],
    /// The message from the list, for title and header while the whole of it loads.
    pub summary: Option<&'a MessageSummary>,
    /// The whole message: `None` while it loads, then the answer.
    pub loaded: Option<&'a Result<Mail, String>>,
    pub now: DateTime<Utc>,
    /// The mail's text as the window keeps it to select and copy (issue #119): made from the loaded
    /// mail's text ([`text_of`]); empty while it loads.
    pub text: &'a Selectable,
    /// The attention colour, for the flag.
    pub attention: Color,
    /// The message lies in the trash: it is not deleted again from here.
    pub in_trash: bool,
    /// The message lies in a drafts folder (issue #502): it is written on, not answered.
    pub in_drafts: bool,
    /// A decision model is set up for sorting mail (task E12.8, `inbox.get_categorization`):
    /// only then does the reader offer "Re-categorize". Without an AI the function is simply not
    /// there (`docs/ki.md`, principle 1).
    pub deciding: bool,
    /// Show the date under the sender; an entry's panel says when already ("Properties").
    pub dated: bool,
    /// The text in the reading level (`typo::read()`, task E8.3): the comfortable density of the
    /// mail window; `BODY` otherwise.
    pub read: bool,
    /// The task made of this mail (task E8.7b): the one its entry carries ([`Item::task`]), or the
    /// one "Task" just made of a folder's message. Shown as a card over the text ([`task_card`]).
    pub task: Option<&'a ItemTask>,
    /// An answer to the mail's invitation is on its way (task E8.3b): its card takes no click.
    pub answering: bool,
    /// The calendars and events beside the mail's invitation (task E8.3c, [`InviteSide`]).
    pub invite: InviteSide<'a>,
    /// The mail's HTML and how it shows (task M9.7); `None` for a mail without HTML, which shows
    /// its text without switches.
    pub html: Option<HtmlReading<'a>>,
    /// The save targets and where each of the mail's attachments would go (task M12.6,
    /// `mail.list_save_targets`); `None` while they load or when they could not be read – a click
    /// then opens, the menus offer Open, Downloads and Save as….
    pub saving: Option<&'a SaveTargets>,
    /// What a click on an attachment's name does (`mail_attachments.click`, [`click_act`]).
    pub click: &'a AttachmentClick,
    /// The attachment whose menu is open (its place among the mail's attachments that are not
    /// `inline`, [`files_of`]): its triangle carries the menu's anchor.
    pub file_menu: Option<usize>,
    /// The person in the head whose menu is open (issue #905): their button carries the menu's anchor.
    pub person_menu: Option<HeadPerson>,
    /// The head's line of people is opened by "+N" (issue #905): every recipient shows, broken over
    /// lines. Closed again for the next mail.
    pub people_open: bool,
    /// The senders (addresses in lower case) the window unsubscribed from while it runs (issue #416):
    /// their mail offers "Unsubscribe…" no more.
    pub unsubscribed: &'a HashSet<String>,
    /// The senders' logos the window holds (issue #453), for the circle in the mail's head.
    pub logos: &'a Logos,
    /// The mail is read in "Sent": its circle is one's own, never a logo (issue #453).
    pub sent: bool,
    /// What Torro suggests to make of the mail (issue #603, `mail.list_suggestions`): a card each
    /// over its text ([`suggestion_card`]); empty while they load and for mail without any.
    pub suggestions: &'a [Suggestion],
    /// The kinds of action the rail's group "Torro" offers (`mail.list_action_kinds`); `None` while
    /// they are not in – Task and Event then ([`fallback_kinds`]).
    pub kinds: Option<&'a [ActionKind]>,
    /// There is an address book to write to (issue #727, `MailSource::writable_book`): only then does
    /// the rail's group "Torro" offer "Save as contact" ([`contact_item`]).
    pub contact_book: bool,
    /// A "Save as contact" is on its way: the item takes no click until the core answered.
    pub contact_busy: bool,
    /// What was saved from the mail, newest first (issue #781, `mail.list_save_history`): the note in
    /// the attachments' head and at each attachment, and a line under the sender for the mail itself.
    /// `None` while it loads or when it could not be read: then nothing is shown.
    pub saves: Option<&'a [SaveRecord]>,
}

/// How the mail's HTML shows in the panel or the reader (task M9.7): as HTML or its text, in light
/// or dark colours, sharp at the window's scale. The switches over the mail show what is chosen.
#[derive(Debug, Clone, Copy)]
pub struct HtmlReading<'a> {
    /// The mail's HTML, parsed ([`HtmlMail`]).
    pub content: &'a Content,
    /// HTML or text, as the switch "HTML | Text" (or `v`) stands.
    pub format: MailFormat,
    /// The colours of the mail's content, as the switch "Light | Dark" stands.
    pub scheme: Scheme,
    /// Device pixels per logical pixel: the window's scale factor times the zoom.
    pub scale: f32,
    /// The person chose "Show once" for the mail's pictures (issue #672): the question over it is
    /// answered until another mail opens.
    pub images_once: bool,
}

impl HtmlReading<'_> {
    /// Whether the HTML shows (else the mail's text).
    pub fn shown(&self) -> bool {
        self.format == MailFormat::Html
    }
}

impl<'a> Reading<'a> {
    /// The headers: of the whole message once loaded, else of the list's summary.
    pub fn summary(&self) -> Option<&'a MessageSummary> {
        match self.loaded {
            Some(Ok(mail)) => Some(&mail.summary),
            _ => self.summary,
        }
    }

    /// The mail's flags as they are now (designer review of #899, N2): the list's entry, which follows
    /// every change – "read" comes after the mail loaded –, else the loaded mail's headers, whose
    /// flags are those of the moment it loaded. `None` until either is known.
    pub fn flags(&self) -> Option<&'a [Flag]> {
        let loaded = match self.loaded {
            Some(Ok(mail)) => Some(&mail.summary),
            _ => None,
        };
        self.summary.or(loaded).map(|summary| summary.flags.as_slice())
    }

    /// The title of the panel: the subject.
    pub fn title(&self) -> String {
        self.summary().map_or_else(String::new, subject)
    }

    /// What the panel's footer (task E9.4) and the rail's group "More" (task E14.3) show: for a loaded
    /// mail its switches – "HTML | Text" for a mail with HTML, "Light | Dark" while the HTML shows –
    /// and "Copy text" when it has a text; nothing while it loads or after an error.
    pub fn view_tools(&self) -> ViewTools {
        if !matches!(self.loaded, Some(Ok(_))) {
            return ViewTools::default();
        }
        ViewTools {
            format: self.html.map(|html| html.format),
            scheme: self.html.filter(HtmlReading::shown).map(|html| html.scheme),
            copy: !self.text.text().trim().is_empty(),
        }
    }
}

/// Which bars a mail in the panel has (task E11.4), chosen by the window: the same mail, the same
/// messages and keys, laid out as the window's other parts are.
#[derive(Debug, Clone, Copy)]
pub enum Bars<'a> {
    /// Task E9.4, for the hub and the App Feed: the mail standards at the top of the body
    /// ([`panel_standards`]), Torro's functions and the view's switches in the panel's footer
    /// ([`folder_footer`], `detail::Footer`).
    Split,
    /// Task E14.3, for the mail window in medium and narrow: the reader's head in the panel – the
    /// sender without the subject, which the panel's title says ([`head`]) –, a line, the mail; the
    /// attachments as rows in the panel's footer ([`panel_foot`]). Every action stands in the mail's
    /// action rail, which the window puts at the panel's right (`Panel::side`, collapsed and without
    /// its button, [`action_groups`]).
    Command {
        /// The mail entry the mail belongs to (its properties under the sender, why a rule put it in
        /// its lane); `None` for a folder's message.
        entry: Option<ReaderEntry<'a>>,
        /// How wide the panel is: [`size::panel()`] over the medium window, the whole window in a
        /// narrow one. The body has this less the collapsed rail ([`widgets::RailMode::width`]); the
        /// footer the whole of it.
        width: f32,
    },
}

/// The panel of a folder's message: the account and folder as path, the subject as title, the
/// mail as body ([`body`]) with the `bars` it says. With [`Bars::Split`] the mail standards stand
/// over the mail and the Torro functions in the panel's fixed footer (task E9.4, [`folder_footer`]):
/// Task, then the bell "Mute…" and the view's switches and "Copy text"; with [`Bars::Command`] the
/// attachments in the footer ([`panel_foot`]) and the window adds the action rail (task E14.3,
/// `Panel::side`). `anchors` are where the menus of the footer's buttons open (the app's window,
/// issue #122).
pub fn panel<'a>(
    reading: &Reading<'a>,
    folder: Option<&'a FolderView>,
    anchors: &detail::Anchors,
    bars: Bars<'a>,
    head: Option<Element<'a, Message>>,
) -> panel::Panel<'a, Message> {
    let body = body(reading, bars, anchors);
    let footer = match bars {
        Bars::Split => folder_footer(reading, anchors),
        // The attachments as rows, in the mail window (issue #491).
        Bars::Command { .. } => panel_foot(reading, anchors),
    };
    // The mail window (issue #457): the mail's row – subject, "n of m", ⌃ ⌄, ↗ – is the panel's head,
    // no path and no big title over the mail.
    if let Some(head) = head {
        return panel::panel(head, iced::widget::Space::new(), body, Message::CloseDetail).footer(footer);
    }
    let mark = Some(Mark::Icon(folder_icon(folder.and_then(|folder| folder.role))));
    let parts: Vec<String> = folder.map(|f| vec![address(&f.account).to_owned(), f.name.clone()]).unwrap_or_default();
    panel::panel(panel::path(mark, parts), panel::title(reading.title()), body, Message::CloseDetail).footer(footer)
}

/// The panel of a mail entry in the mail window's medium and narrow layouts (task E11.4): the
/// entry's head as `detail::panel` draws it – source and `view_name` as path, the entry's title, ✕
/// – and its whole mail ([`Bars::Command`] with `entry`, the panel `width` wide): the entry's
/// properties under the sender ([`command_body`]), the attachments in the fixed footer
/// ([`panel_foot`]). The window adds the action rail at its right (task E14.3, `Panel::side`). The
/// hub and the App Feed keep `detail::panel` with [`Bars::Split`].
pub fn entry_panel<'a>(
    reading: &Reading<'a>,
    entry: ReaderEntry<'a>,
    view_name: String,
    width: f32,
    anchors: &detail::Anchors,
    head: Option<Element<'a, Message>>,
) -> panel::Panel<'a, Message> {
    let body = body(reading, Bars::Command { entry: Some(entry), width }, anchors);
    // As [`panel`]: the mail's row as the head once the mail's headers are in (issue #457).
    if let Some(head) = head {
        return panel::panel(head, iced::widget::Space::new(), body, Message::CloseDetail)
            .footer(panel_foot(reading, anchors));
    }
    let (path, title) = (detail::path(entry.item, view_name), detail::heading(entry.item));
    panel::panel(path, title, body, Message::CloseDetail).footer(panel_foot(reading, anchors))
}

/// The fixed footer of a mail's panel in the mail window (task E11.4, [`Bars::Command`]): the mail's
/// attachments as rows with their triangles and "Save all ▾" from two on (task M12.6, design B,
/// [`attachment_rows`]), in the panel's padding – the panel draws the line above it. The view's
/// switches and "Copy text" stand in the rail's group "More" (task E14.3). Empty – no footer – while
/// the mail loads, after an error and for a mail without attachments. `anchors` are the window's, for
/// the menus of the triangles.
pub fn panel_foot<'a>(reading: &Reading<'_>, anchors: &detail::Anchors) -> Vec<Element<'a, Message>> {
    // The AI button stands in the interaction rail since issue #899, beside the panel: the rows take
    // the footer's whole width.
    let rows = attachment_rows(reading, anchors, FOOT_ROWS);
    rows.map(|rows| container(rows).width(Fill).into()).into_iter().collect()
}

/// The footer of a folder's message in the panel (task E9.4), in the panel's style and in the
/// order of the reader's former Torro bar: "Task" (task E8.7b), a line, then the bell
/// "Mute…" (issue #123: the message's own traits) and the view group ([`view_controls`]) – one row
/// that wraps in a narrow panel. "Later" joins "Task" with task E9.2; the AI fills in only the dialogs
/// of entries (the core suggests from entries only).
fn folder_footer<'a>(reading: &Reading<'a>, anchors: &detail::Anchors) -> Vec<Element<'a, Message>> {
    let id = reading.id;
    let task = Some(Message::AskMailTask(id.to_owned()));
    let task = widgets::text_button(Some(Icon::ListTodo), tr("Task"), style::button::secondary, task);
    let bell = widgets::icon_button(Icon::BellOff, tr("Mute…"), Some(Message::AskMuteMail(id.to_owned())));
    let bar = row![widgets::anchored(&anchors.task, task), separator(), widgets::anchored(&anchors.hide, bell)]
        .extend(view_controls(reading.view_tools()))
        .spacing(space::s())
        .align_y(Alignment::Center);
    // One row while it fits; a panel filling a narrow window wraps it.
    vec![bar.wrap().vertical_spacing(space::s()).into()]
}

/// What the view group of the panel's footer (task E9.4) and the rail's group "More" (task E14.3) shows
/// for a mail: the switches of a mail with HTML and "Copy text". Got from [`Reading::view_tools`];
/// while the mail loads or could not be loaded there is nothing to switch or copy, and every field is
/// empty.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ViewTools {
    /// "HTML | Text" (`v`), as it stands; `None` for a mail without HTML (it shows its text).
    pub format: Option<MailFormat>,
    /// "Light | Dark" for the colours of the mail's content, as it stands; only while the HTML
    /// shows.
    pub scheme: Option<Scheme>,
    /// "Copy text" (issue #119): the mail has a text to copy.
    pub copy: bool,
}

/// The view group of [`ViewTools`] in the panel's footer (task E9.4), in the panel's own size:
/// "HTML | Text", "Light | Dark" ([`widgets::segmented`]) and "Copy text" as an icon, each only where
/// `tools` has it. The entry's footer (`detail::Footer::view`) and a folder's message's
/// ([`folder_footer`]) put them after "Move to …" and the bell.
pub fn view_controls<'a>(tools: ViewTools) -> Vec<Element<'a, Message>> {
    let mut controls = Vec::new();
    if let Some(format) = tools.format {
        controls.push(widgets::segmented(formats(), usize::from(format == MailFormat::Text)));
    }
    if let Some(scheme) = tools.scheme {
        controls.push(widgets::segmented(schemes(), usize::from(scheme == Scheme::Dark)));
    }
    if tools.copy {
        controls.push(copy_button());
    }
    controls
}

/// The segments of "HTML | Text" (task M9.7), HTML first.
fn formats() -> [(String, Message); 2] {
    [
        (tr("HTML").to_owned(), Message::ShowMailAs(MailFormat::Html)),
        (tr("Text").to_owned(), Message::ShowMailAs(MailFormat::Text)),
    ]
}

/// The segments of "Light | Dark" (task M9.7), light first.
fn schemes() -> [(String, Message); 2] {
    [
        (tr("Light").to_owned(), Message::FooterMailColors(MailAppearance::Light)),
        (tr("Dark").to_owned(), Message::FooterMailColors(MailAppearance::Dark)),
    ]
}

/// The mail in the panel with the `bars` the window chose ([`Bars`]).
///
/// - [`Bars::Split`] (task E9.4): who wrote it to whom and when, the mail standards
///   ([`panel_standards`]: reply, reply all, forward, archive, delete, flag, read), the attachments,
///   the HTML or the text with its links, and the note that the mail comes from outside. The Torro
///   functions, the switches "HTML | Text" and "Light | Dark" (task M9.7) and "Copy text" stand in
///   the panel's footer: an entry's (`detail::Footer`) or a folder's message's ([`panel()`]).
/// - [`Bars::Command`] (task E11.4, [`command_body`]): the sender, invitation and task, an entry's
///   properties, a line, the mail; the attachments in the footer ([`panel_foot`]), every action in
///   the rail beside it (task E14.3).
pub fn body<'a>(reading: &Reading<'a>, bars: Bars<'a>, anchors: &detail::Anchors) -> Element<'a, Message> {
    match bars {
        Bars::Split => split_body(reading, anchors),
        Bars::Command { entry, width } => command_body(reading, entry, width, anchors),
    }
}

/// The body of the mail window's panel (task E11.4, [`Bars::Command`]) in a panel `width` wide, in
/// the order of the reader (task E11.3): the head without the subject – the panel's title says it –
/// ([`head_with`]: sender, why a rule put the entry in its lane, invitation and task) lined up with
/// the title, an entry's properties, a line from edge to edge and the mail ([`panel_letter`]). The
/// collapsed rail beside it (task E14.3) takes its width from the body.
fn command_body<'a>(
    reading: &Reading<'a>,
    entry: Option<ReaderEntry<'a>>,
    width: f32,
    anchors: &detail::Anchors,
) -> Element<'a, Message> {
    let line = || rule::horizontal(size::HAIRLINE).style(style::rule);
    // The head lines up with the title, 16 from the panel's edges (`panel::inset`); the rail stands
    // beside the panel since issue #899, so nothing covers its end.
    let room = (width - 2.0 * space::l()).max(0.0);
    let head = head_in(reading, entry, room, 0.0, anchors);
    let mut body = column![panel::inset(head)];
    // An entry keeps its properties (status, lane, source, time), as `detail::panel` shows them.
    if let Some(entry) = entry {
        // "Follow up" in the mail window's words (task E19.4).
        let properties = detail::properties(entry.item, reading.now, true);
        body = body.push(widgets::prop_section(tr("Properties"), properties));
    }
    // A HTML mail starts right under the line, so its background meets it (issue #377).
    let gap = if html_filling(reading).is_some() { 0.0 } else { space::l() };
    let documents = reading.workflows.and_then(|state| crate::workflows::documents(state, reading.id));
    // Retrieved files are not MIME attachments. Scrolling this separate block with the mail keeps
    // the fixed original-attachment footer usable in low windows.
    let letter = column(panel_letter(reading)).push(documents);
    body.spacing(space::l()).push(column![panel::bleed(line()), letter].spacing(gap)).into()
}

/// The body of the panel with the split of task E9.4 ([`Bars::Split`], see [`body`]).
fn split_body<'a>(reading: &Reading<'a>, anchors: &detail::Anchors) -> Element<'a, Message> {
    let mut body = column![].spacing(space::l());
    if let Some(summary) = reading.summary() {
        body = body.push(panel::inset(header(reading, summary)));
        body = body.push(panel::inset(panel_standards(reading, summary)));
    }
    if let Some(summary) = reading.summary()
        && let Some(invite) = &summary.invite
    {
        let card = invite_card(invite, summary, reading.now, reading.answering, reading.invite, reading.attention);
        body = body.push(panel::inset(card));
    }
    // What Torro suggests to make of the mail (issue #603), after its invitation.
    if let Some(cards) = reading.summary().and_then(|summary| suggestion_cards(reading, summary, size::panel())) {
        body = body.push(panel::inset(cards));
    }
    if let Some(task) = reading.task {
        body = body.push(panel::inset(task_card(task, reading.now)));
    }
    // The attachments as rows over the mail, each with its triangle (task M12.6).
    if let Some(rows) = attachment_rows(reading, anchors, FILE_ROWS) {
        body = body.push(rows);
    }
    body.extend(panel_letter(reading)).into()
}

/// The mail itself in the panel's body, both [`Bars`] alike: while it loads or after an error a
/// quiet line; once in, the mail in the reading column (issue #291, [`reading_column`]) – a HTML with
/// the note under it, or the text with the note on foreign text and its "Links" –, but every HTML from
/// edge to edge of the panel's body (issues #377, #447, [`html_letter`]).
fn panel_letter<'a>(reading: &Reading<'a>) -> Vec<Element<'a, Message>> {
    match reading.loaded {
        None => vec![panel::inset(note(tr("Loading the message…")))],
        Some(Err(why)) => {
            let what = typo::text(typo::body(), tr("Couldn't load the message.")).style(theme::text_2);
            let why = typo::text(typo::meta(), why.as_str()).style(theme::text_3).wrapping(Wrapping::WordOrGlyph);
            vec![panel::inset(column![what, why].spacing(space::xs()))]
        }
        Some(Ok(_)) => match html_filling(reading) {
            // Out to the panel's edges; the note stays in line with the title (16 from the edge).
            Some(html) => {
                let pad = Padding::ZERO.left(space::l()).right(space::l());
                vec![panel::bleed(html_letter(html, pad, space::l(), !reading.in_drafts))]
            }
            None => vec![reading_column(letter(reading).width(Fill))],
        },
    }
}

/// The loaded mail as the reading column holds it ([`panel_letter`], [`reader_mail`]): the HTML
/// ([`html_view`], no margin of its own – the column's padding is its margin, so its text starts where
/// a plain text does) with the note under it, or the text with the note on foreign text and its
/// "Links". The reader and the panel do not use it for HTML ([`html_filling`]); "Focus & reply" does.
fn letter<'a>(reading: &Reading<'a>) -> iced::widget::Column<'a, Message> {
    let foreign = !reading.in_drafts;
    if let Some(html) = html_edge(reading) {
        let shown = column![html_view(html).margin(0.0)].spacing(space::m());
        return if foreign { shown.push(html_note()) } else { shown };
    }
    let mut text = column![text_block(reading.text, text_level(reading.read), foreign)].spacing(space::l());
    if let Some(links) = text_links(reading.text) {
        text = text.push(links);
    }
    text
}

/// The mail's HTML from edge to edge of its parent (issue #377): no padding around it and no limit to
/// its width, so its background paints up to the edges and its content places itself; the note under
/// it keeps `note_padding`, as the text of a plain mail does. A mail without a background of its own
/// keeps its text off the edge (issue #447): by the note's left side at the sides, in line with the
/// head, and by `top` above and below, as a text mail stands under the line.
///
/// A draft (issue #502, `foreign` false) is the person's own text: no note on mail from outside.
fn html_letter<'a>(html: HtmlReading<'a>, note_padding: Padding, top: f32, foreign: bool) -> Element<'a, Message> {
    let shown = column![html_view(html).margin(note_padding.left).margin_vertical(top)].spacing(space::m()).width(Fill);
    if foreign { shown.push(container(html_note()).padding(note_padding)).into() } else { shown.into() }
}

/// The widest the mail's text or HTML stands in a reader or panel `width` wide (issue #291, the reading
/// column): the width inside [`layout::reading_padding`], at most [`size::reading_max`] – 600 in the
/// standard, 1200 in Console, where the mail fills the reader. Never negative.
fn reading_width(width: f32) -> f32 {
    let pad = layout::reading_padding();
    reading_width_in(width, pad.left + pad.right, size::reading_max())
}

/// [`reading_width`] for a reading padding of `sides` together and a column of at most `max`: apart
/// from the active design, so the tests can check every design.
fn reading_width_in(width: f32, sides: f32, max: f32) -> f32 {
    (width - sides).max(0.0).min(max)
}

/// `content` in the reading column of the panel (issue #291), whose width is not known here: at most
/// [`size::reading_max`] wide, the reading padding above and below it – at the sides the panel's own
/// inset (`panel::inset`), so the mail's text stays in line with the panel's title and head, which the
/// panel draws there. The reading padding's sides would set the text off that line and leave a narrow
/// panel a strip of text (in the standard 64 of 400 at either side).
fn reading_column<'a>(content: impl Into<Element<'a, Message>>) -> Element<'a, Message> {
    let read = layout::reading_padding();
    let column = container(content).width(Fill).max_width(size::reading_max());
    panel::inset(container(column).width(Fill).padding(Padding::ZERO.top(read.top).bottom(read.bottom)))
}

/// The level of a mail's text: the reading level in the comfortable mail window, else `BODY`.
fn text_level(read: bool) -> typo::Level {
    if read { typo::read() } else { typo::body() }
}

/// The entry a mail in the reader belongs to (task E8.3): the rail's Done or Reopen, Later…, "Move
/// to …", Task, Event, Category ▸ and Mute ▸ act on it (task E14.3, [`action_groups`]), as `e`, `s`,
/// `l`, `t`, `c` and `m` do.
#[derive(Debug, Clone, Copy)]
pub struct ReaderEntry<'a> {
    pub item: &'a Item,
    /// The entry can be muted (`App::hidable`): the rail shows its group "Mute" (issue #123).
    pub hide: bool,
}

/// The reader of the wide mail window (task E8.3) beside the list (task E14.3, design D of
/// `docs/prototypes/inbox/mail-aktionsleiste.html`): at its right the mail's action `rail` over its
/// whole height (`widgets::action_rail` of [`action_groups`], as the window draws it in the mode it
/// remembers), at its left from top to bottom:
///
/// 1. scrolling, the **head** ([`head`]: subject, sender, why a rule put the entry in its lane,
///    invitation and task), a line over the reader's whole width and the **mail**
///    ([`reader_mail`]): text or HTML in the reading column (issue #291, [`reader_widths`]);
/// 2. fixed, the mail's **attachments** in their block ([`attachment_line`], task M12.6), whose
///    menus hang at `anchors`.
///
/// The head lines up with the mail's text; attachments use the panel padding to leave names more room.
/// No bar over the mail and no buttons in its head: every action stands in the rail, with its key.
/// `entry` is the mail entry the mail belongs to, `None` for a folder's message.
pub fn reader<'a>(
    reading: Reading<'a>,
    entry: Option<ReaderEntry<'a>>,
    anchors: &detail::Anchors,
) -> Element<'a, Message> {
    let anchors = anchors.clone();
    let page = responsive(move |bounds| {
        let widths = reader_widths(bounds.width);
        let side = layout::panel_padding().left;
        // The interaction rail stands beside the reader since issue #899: head and text keep no room
        // for a rail over them any more.
        let head = container(head_in(&reading, entry, widths.head, 0.0, &anchors)).width(Fill).padding(head_padding());
        let mail = reader_mail(&reading, widths);
        let documents = reading.workflows.and_then(|state| crate::workflows::documents(state, reading.id));
        let page = column![head, rule::horizontal(size::HAIRLINE).style(style::rule), mail].push(documents);
        let page = scrollable(page)
            .direction(scrollable::Direction::Vertical(style::scrollbar()))
            .style(style::scrollable)
            .width(Fill)
            .height(Fill);
        let line = attachment_line(&reading, &anchors, (bounds.width - 2.0 * side).max(0.0), side, 0.0);
        column![page].push(line).into()
    });
    page.into()
}

/// The padding around the reader's head: the page's above, a little less below, where the line under
/// the head follows; at the sides the reading padding (issue #291), so the head lines up with the
/// mail's text.
fn head_padding() -> Padding {
    let read = layout::reading_padding();
    Padding { left: read.left, right: read.right, bottom: space::l(), ..layout::page_padding() }
}

/// How wide the parts of the reader are ([`reader_widths`]).
#[derive(Debug, Clone, Copy, PartialEq)]
struct ReaderWidths {
    /// The head – subject, sender, invitation, task: inside the reading padding's
    /// sides.
    head: f32,
    /// The mail's text: the reading column ([`reading_width`]), at most [`size::reading_max`].
    mail: f32,
    /// The mail's HTML (issue #377): the whole reader, from edge to edge.
    html: f32,
}

/// The widths in a reader `width` wide (issue #291): the head over the whole width inside the reading
/// padding, a text in the reading column, at most [`size::reading_max`] wide, at the left under the
/// head, and a HTML from edge to edge (issue #377: a newsletter centres itself in its background, a
/// mail without a background of its own starts its text where the head does).
fn reader_widths(width: f32) -> ReaderWidths {
    let pad = layout::reading_padding();
    ReaderWidths { head: (width - pad.left - pad.right).max(0.0), mail: reading_width(width), html: width.max(0.0) }
}

/// The mail's HTML when it is loaded and shows as HTML (issues #377, #447): every such mail fills its
/// parent instead of standing in the reading column, with or without a background of its own – as in
/// Apple Mail. Do not narrow this to mail with a background: a mail without one (a narrow invoice
/// table) would sit as a light box in a dark reader.
fn html_filling<'a>(reading: &Reading<'a>) -> Option<HtmlReading<'a>> {
    html_edge(reading)
}

/// The mail's HTML when it is loaded and shows as HTML.
fn html_edge<'a>(reading: &Reading<'a>) -> Option<HtmlReading<'a>> {
    reading.html.filter(|html| html.shown() && matches!(reading.loaded, Some(Ok(_))))
}

/// The mail under the reader's head and its line (task E11.3, issues #291, #377): in the reading
/// column `widths.mail` wide with the reading padding around it ([`letter`]: text with its links and the
/// note on foreign text, or HTML with the note under it), but every HTML
/// `widths.html` wide, without padding ([`html_letter`]; only its note keeps the reading padding). While
/// it loads, or after an error, a quiet line says so.
fn reader_mail<'a>(reading: &Reading<'a>, widths: ReaderWidths) -> Element<'a, Message> {
    let pad = layout::reading_padding();
    match reading.loaded {
        None => container(note(tr("Loading the message…"))).padding(pad).into(),
        Some(Err(why)) => {
            let what = typo::text(typo::body(), tr("Couldn't load the message.")).style(theme::text_2);
            let why = typo::text(typo::meta(), why.as_str()).style(theme::text_3).wrapping(Wrapping::WordOrGlyph);
            container(column![what, why].spacing(space::xs())).padding(pad).into()
        }
        Some(Ok(_)) => match html_filling(reading) {
            Some(html) => {
                let note = Padding { left: pad.left, right: pad.right, bottom: pad.bottom, top: 0.0 };
                container(html_letter(html, note, pad.top, !reading.in_drafts)).width(widths.html).into()
            }
            None => container(letter(reading).width(widths.mail)).padding(pad).into(),
        },
    }
}

/// The head of a mail in the reader and the mail window's panel (task E11.3, issue #457), `room`
/// wide: the sender in two quiet lines ([`sender_block`]: circle, name, date; address to
/// recipients, category), for an entry why a rule put it in its lane (issue #128), the
/// phishing band, and under it the invitation's card (task E8.3b) and the task's (task E8.7b). The
/// subject stands in the top row over the reader, or as the panel's title. No buttons – the
/// actions stand in the rail (task E14.3), the attachments at the mail's bottom (issue #491).
pub fn head<'a>(reading: &Reading<'a>, entry: Option<ReaderEntry<'a>>, room: f32) -> Element<'a, Message> {
    head_in(reading, entry, room, 0.0, &detail::Anchors::default())
}

/// [`head`] with `clearance` kept free at its right for the floating action rail, beyond the caller's
/// own right padding. Every mail keeps it (issue #545: the rail covered the time at the head's end),
/// not only invitations (issue #569).
fn head_in<'a>(
    reading: &Reading<'a>,
    entry: Option<ReaderEntry<'a>>,
    room: f32,
    clearance: f32,
    anchors: &detail::Anchors,
) -> Element<'a, Message> {
    let mut head = column![].spacing(space::l()).width(Fill);
    let summary = reading.summary();
    // Clear of the floating action rail, in a narrow panel and a resized wide reader alike.
    let room = (room - clearance).max(0.0);
    if let Some(summary) = summary {
        let sender = sender_block(reading, summary, room, anchors);
        // Why a rule put the mail's entry in its lane (issue #128), quietly right under who sent it.
        head = head.push(match entry.map(|entry| entry.item).filter(|item| item.reason.is_some()) {
            Some(item) => {
                let why = typo::text(typo::meta(), detail::lane_text(item)).style(theme::text_3);
                let why = if summary.invite.is_some() { why.width(Fill).align_x(Alignment::Start) } else { why };
                let lines = column![sender, why.wrapping(Wrapping::WordOrGlyph)].spacing(space::s());
                if summary.invite.is_some() { lines.width(Fill).align_x(Alignment::Start).into() } else { lines.into() }
            }
            None => sender,
        });
        // Phishing (task E12.9) and mail caught as fraud or spam (issue #506): a band over the
        // message with the warning signs and "Not fraud", and its links ask before they open. Nothing
        // is deleted. A stranger's mail with signs but no verdict gets one quiet line instead.
        let signs = loaded_warnings(reading);
        match fraud_band(summary, signs) {
            Some(band) => head = head.push(band),
            None if !signs.is_empty() => {
                let line = trf(
                    "Warning signs: {signs}",
                    &[("signs", &signs.iter().map(warning_words).collect::<Vec<_>>().join(" · "))],
                );
                head = head.push(typo::text(typo::meta(), line).style(theme::text_3).wrapping(Wrapping::WordOrGlyph));
            }
            None => {}
        }
    }
    // Where the mail itself was saved as PDF, picture or EML (issue #781), quietly under its sender;
    // its attachments say theirs in their own block.
    if let Some(lines) = mail_save_lines(reading) {
        head = head.push(lines);
    }
    // The pictures of other servers not loaded yet (issue #672), while the HTML shows.
    if let Some(question) = images_question(reading) {
        head = head.push(question);
    }
    // What the mail invites to, with its answers (task E8.3b), and the task made of it (task E8.7b).
    if let Some(summary) = summary
        && let Some(invite) = &summary.invite
    {
        head = head.push(invite_card_in(
            invite,
            summary,
            reading.now,
            reading.answering,
            reading.invite,
            reading.attention,
            room < size::props(),
        ));
    }
    // What Torro suggests to make of the mail (issue #603), after its invitation and before the task
    // made of it.
    if let Some(cards) = summary.and_then(|summary| suggestion_cards(reading, summary, room)) {
        head = head.push(cards);
    }
    if let Some(task) = reading.task {
        head = head.push(task_card(task, reading.now));
    }
    if clearance > 0.0 {
        container(head).width(Fill).padding(Padding::ZERO.right(clearance)).into()
    } else {
        head.into()
    }
}

/// The question over a mail whose pictures of other servers wait for the person (issue #672, Settings ›
/// Privacy at "Ask"): which providers, what loading tells them, and "Show once", "Always allow …",
/// "Never for …". `None` while the mail loads, shows as text, has nothing to ask or was shown once.
pub(crate) fn images_question<'a>(reading: &Reading<'a>) -> Option<Element<'a, Message>> {
    reading.html.filter(|html| html.shown() && !html.images_once)?;
    let Some(Ok(mail)) = reading.loaded else { return None };
    let asked = &mail.external.as_ref()?.ask;
    let keys: Vec<String> = asked.iter().map(|provider| provider.key.clone()).collect();
    let decide = |choice: ProviderChoice| Message::DecideImages(mail.summary.id.clone(), keys.clone(), choice);
    let (title, detail, allow, block) = match asked.as_slice() {
        [] => return None,
        [one] => (
            trf("Images from {provider} are not loaded.", &[("provider", &one.name)]),
            tr("Loading them tells the image server when you read this.").to_owned(),
            trf("Always allow {provider}", &[("provider", &one.name)]),
            trf("Never for {provider}", &[("provider", &one.name)]),
        ),
        many => {
            let names = many.iter().map(|provider| provider.name.as_str()).collect::<Vec<_>>().join(", ");
            (
                trf("Images from {count} providers are not loaded.", &[("count", &many.len())]),
                trf("{names}. Loading them tells the image servers when you read this.", &[("names", &names)]),
                tr("Always allow these").to_owned(),
                tr("Never for these").to_owned(),
            )
        }
    };
    let actions = vec![
        widgets::PageAction::new(tr("Show once"), Some(Message::ShowImagesOnce(mail.summary.id.clone())))
            .icon(Icon::Eye),
        widgets::PageAction::new(allow, Some(decide(ProviderChoice::Allowed))).style(style::button::ghost),
        widgets::PageAction::new(block, Some(decide(ProviderChoice::Blocked))).style(style::button::ghost),
    ];
    Some(widgets::question_card(Icon::Image, title, detail, actions))
}

/// The warning signs of the loaded mail (issue #506, `mail.get_message`); none while it loads.
fn loaded_warnings<'a>(reading: &Reading<'a>) -> &'a [torro_mail::WarningSign] {
    match reading.loaded {
        Some(Ok(mail)) => &mail.warnings,
        _ => &[],
    }
}

/// The band over a mail filed as Phishing or caught as fraud or spam (issues #506, E12.9), with the
/// warning signs and the button that brings it back; `None` for every other mail. A caught one says it
/// stays out of the inbox, an unsure one that it looks like an attempt to deceive.
fn fraud_band<'a>(summary: &MessageSummary, signs: &[torro_mail::WarningSign]) -> Option<Element<'a, Message>> {
    let category = summary.category.map(|held| held.category);
    let spam = category == Some(torro_mail::Category::Spam);
    if !summary.caught && category != Some(torro_mail::Category::Phishing) {
        return None;
    }
    let what = match (summary.caught, spam) {
        (true, true) => tr("Caught as spam. It stays out of your inbox."),
        (true, false) => tr("Caught as fraud. It stays out of your inbox."),
        (false, _) => tr("This looks like an attempt to deceive."),
    };
    let why = tr("Links here open only after you confirm, and you see where each one goes. \
                  The mail itself is untouched.");
    let label = if spam { tr("Not spam") } else { tr("Not fraud") };
    let lines = signs.iter().map(warning_words).collect();
    // A person's own Phishing is theirs to change in the category menu; "Not fraud" takes back what
    // the core or a model said.
    let by_person = summary.category.is_some_and(|held| held.source == torro_mail::CategorySource::Person);
    let action = (summary.caught || !by_person).then(|| (label.to_owned(), Message::Release(summary.id.clone())));
    Some(widgets::warning_band_with(what, why, lines, action))
}

/// One warning sign as the reader names it (issue #506): what looks wrong, in a few words.
pub fn warning_words(sign: &torro_mail::WarningSign) -> String {
    use torro_mail::WarningSign as Sign;
    match sign {
        Sign::BrandMismatch { brand } => {
            trf("The name says {brand}, the address does not belong to it", &[("brand", brand)])
        }
        Sign::Lookalike { brand } => trf("The address only looks like one of {brand}", &[("brand", brand)]),
        Sign::FreemailBrand { brand } => trf("A free mail address in the name of {brand}", &[("brand", brand)]),
        Sign::AuthFailed { check } => trf("The sender check ({check}) failed", &[("check", &check.label())]),
        Sign::AuthNone { check } => trf("The sender is not checked ({check})", &[("check", &check.label())]),
        Sign::ReplyToDiffers => tr("Replies go to another address").to_owned(),
        Sign::ReturnPathDiffers => tr("Sent through another domain").to_owned(),
        Sign::ContactNameForeign => tr("A contact's name on a foreign address").to_owned(),
        Sign::LinkMismatch => tr("A link goes elsewhere than it says").to_owned(),
        Sign::LinkIp => tr("A link goes to a bare IP address").to_owned(),
        Sign::LinkShortener => tr("A link hides where it goes").to_owned(),
        Sign::UnusualTld => tr("An unusual domain ending").to_owned(),
        Sign::Punycode => tr("An address with look-alike letters").to_owned(),
        Sign::RiskyAttachment => tr("An attachment that can run code").to_owned(),
        Sign::DoubleExtension => tr("An attachment with two file endings").to_owned(),
        Sign::ArchiveAttachment => tr("A packed attachment").to_owned(),
        Sign::ImageOnly => tr("Only an image, almost no text").to_owned(),
        Sign::Pressure => tr("Pressure to act fast").to_owned(),
        Sign::PaymentChange => tr("Asks for money or new bank details").to_owned(),
        Sign::GenericGreeting => tr("No personal greeting").to_owned(),
        Sign::FirstContact => tr("The first mail from this address").to_owned(),
        Sign::FakeReply => tr("Says it is a reply, but answers nothing").to_owned(),
    }
}

/// The loaded `mail` after "Not fraud" (issue #506): no longer caught, without its signs and without
/// the category Phishing or Spam the core took away – the band goes at once, not with the next load.
pub fn released(mail: &mut Mail) {
    mail.summary.caught = false;
    mail.warnings.clear();
    if mail
        .summary
        .category
        .is_some_and(|held| matches!(held.category, torro_mail::Category::Phishing | torro_mail::Category::Spam))
    {
        mail.summary.category = None;
    }
}

/// Who wrote the mail, in the reader's head `room` wide (issue #457, the draft's head B): two quiet
/// lines beside the circle of the sender (`list::avatar`; none in a design without avatars, `[list]
/// avatar = 0`, issue #291):
///
/// 1. the name in `BODY_STRONG` – with the flag of a flagged mail – and at the right the date
///    (`format_moment`);
/// 2. in `META`, `text_3`, the address to the recipients ("anna@… → Anna Berg, Paul") and the copies
///    once loaded, and at the right, under the date, what the mail is (its category's pill, task E12.8,
///    with the mark of a guess; issue #635): the whole pill where the line keeps its text
///    ([`list::category_fits`]), else the category's field. The attachments stand at the mail's
///    bottom ([`attachment_line`], issue #491).
///
/// Every person in the second line is a target of their own (issue #905, [`person_button`]): a click
/// or right-click opens their menu ([`person_menu`]). Who does not fit stands behind "+N", which opens
/// the line over as many lines as all of them need ([`Reading::people_open`]); an invitation's head
/// shows all of them broken over lines. A sender too wide for the line alone ends in "…".
fn sender_block<'a>(
    reading: &Reading<'a>,
    summary: &'a MessageSummary,
    room: f32,
    anchors: &detail::Anchors,
) -> Element<'a, Message> {
    let name = sender_name(summary.from.as_ref());
    let edge = head_avatar_in(layout::list());
    // The circle of the list's row (issue #458): the same colour and mark for the same mail.
    let address = summary.from.as_ref().map(|from| from.address.as_str()).unwrap_or_default();
    let face = face_of(summary, reading.categories);
    let logo = logo_for(reading.logos, summary, face, reading.sent);
    let circle = |edge| circle_of(face, Some(widgets::sender_hue(address)), logo, edge);
    let face = (edge > 0.0).then(|| circle(edge));
    let words_room = (room - face.as_ref().map_or(0.0, |_| edge + space::m())).max(0.0);
    let date = torro_gui::datetime::format_moment(summary.date, reading.now);
    // Invitation names are Torro's detail text, not a compact list row. Give long names their
    // full column; ordinary mail keeps its two compact, ellipsized lines below.
    if summary.invite.is_some() {
        let compact = room < size::props();
        let date_text = || {
            typo::text(typo::meta().tabular(), date.clone())
                .style(theme::text_3)
                .width(Fill)
                .wrapping(Wrapping::WordOrGlyph)
        };
        if compact {
            let mut words = column![
                typo::text(typo::body_strong(), name)
                    .style(theme::text)
                    .width(Fill)
                    .align_x(Alignment::Start)
                    .wrapping(Wrapping::WordOrGlyph),
            ]
            .width(Fill)
            .spacing(space::xs());
            if let Some(face) = face {
                words = column![face, words].width(Fill).spacing(space::s());
            }
            words = words.push(date_text());
            if reading.flags().unwrap_or(&summary.flags).contains(&Flag::Flagged) {
                words =
                    words.push(widgets::with_tooltip(small_icon(Icon::Flag, Some(reading.attention)), tr("Flagged")));
            }
            if let Some(held) = summary.category {
                let (mark, _) = category_mark(held, reading.categories);
                let label = typo::text(typo::meta(), category_words(held, reading.categories))
                    .style(theme::text_2)
                    .width(Fill)
                    .wrapping(Wrapping::WordOrGlyph);
                words = words.push(row![mark, label].spacing(space::s()).width(Fill).align_y(Alignment::Start));
            }
            // Every person, each with their menu (issue #905), broken over lines as the words were.
            let people = people_wrapped(reading, anchors, head_people(summary, reading.loaded), None);
            return words.push(container(people).width(Fill)).into();
        }
        let mut names = column![
            typo::text(typo::body_strong(), name)
                .style(theme::text)
                .width(Fill)
                .align_x(Alignment::Start)
                .wrapping(Wrapping::WordOrGlyph),
        ]
        .width(Fill)
        .spacing(space::xs());
        if reading.flags().unwrap_or(&summary.flags).contains(&Flag::Flagged) {
            names = names.push(widgets::with_tooltip(small_icon(Icon::Flag, Some(reading.attention)), tr("Flagged")));
        }
        let mut dated = column![typo::text(typo::meta().tabular(), date).style(theme::text_3)]
            .spacing(space::xs())
            .align_x(Alignment::End);
        if let Some(held) = summary.category {
            dated = dated.push(category_pill(held, reading.categories));
        }
        let first = row![names, dated].width(Fill).spacing(space::m()).align_y(Alignment::Start);
        let people = people_wrapped(reading, anchors, head_people(summary, reading.loaded), None);
        let words = column![first, container(people).width(Fill)].width(Fill).spacing(space::xs());
        return row(face).push(words).width(Fill).spacing(space::m()).align_y(Alignment::Start).into();
    }
    let date_room = typo::text_width(&date, typo::meta()) + space::m();
    // A flagged mail says so at its sender: the name leaves room for the flag.
    let flagged = reading.flags().unwrap_or(&summary.flags).contains(&Flag::Flagged);
    let flag_room = if flagged { icon::SIZE_SM + space::s() } else { 0.0 };
    let free = (words_room - date_room - flag_room).max(0.0);
    let name = typo::ellipsize(&name, typo::body_strong(), free);
    let mut first = row![typo::text(typo::body_strong(), name).style(theme::text).wrapping(Wrapping::None)]
        .spacing(space::s())
        .align_y(Alignment::Center);
    if flagged {
        first = first.push(widgets::with_tooltip(small_icon(Icon::Flag, Some(reading.attention)), tr("Flagged")));
    }
    let first = row![
        container(first).width(Fill).clip(true),
        typo::text(typo::meta().tabular(), date).style(theme::text_3).wrapping(Wrapping::None),
    ]
    .spacing(space::m())
    .align_y(Alignment::Center);
    // Who wrote to whom: the address, an arrow, the recipients – and the copies once loaded.
    let mut to = summary.from.as_ref().map(|from| list::one_line(&from.address)).unwrap_or_default();
    if !summary.to.is_empty() {
        to = format!("{to} → {}", names(&summary.to));
    }
    if let Some(Ok(mail)) = reading.loaded
        && !mail.cc.is_empty()
    {
        to = format!("{to} · {}", trf("cc {names}", &[("names", &names(&mail.cc))]));
    }
    // The whole line decides where the category's pill fits, as before (issue #635).
    let line_width = typo::text_width(&to, typo::meta());
    // Each person a target of their own (issue #905). Who does not fit stands behind "+N"; a click
    // on it opens the line over as many lines as all of them need, "Show less" closes it again.
    let people = head_people(summary, reading.loaded);
    let second: Element<'a, Message> = if reading.people_open {
        let less = container(head_toggle(tr("Show less").to_owned())).padding(Padding::ZERO.left(space::xs()));
        container(people_wrapped(reading, anchors, people, Some(less.into()))).width(Fill).into()
    } else {
        let (reading, anchors) = (*reading, anchors.clone());
        let fitted = responsive(move |size| {
            let widths: Vec<f32> = people
                .iter()
                .map(|(lead, _, label)| typo::text_width(lead, typo::meta()) + typo::text_width(label, typo::meta()))
                .collect();
            // Room for "+N" with its gap, at the most it could say.
            let more = typo::text_width(&trf("+{n}", &[("n", &people.len())]), typo::meta()) + space::xs();
            let shown = people_shown(&widths, size.width, more);
            let hidden = people.len() - shown;
            let room = if hidden > 0 { (size.width - more).max(0.0) } else { size.width };
            let mut line = row![].align_y(Alignment::Center);
            for (at, (lead, person, label)) in people.iter().take(shown).cloned().enumerate() {
                // Only the first person too wide for the line alone is cut, with "…" – beside the words in
                // front of them, when the mail names no sender.
                let label = match at == 0 && widths[0] > room {
                    true => {
                        typo::ellipsize(&label, typo::meta(), (room - typo::text_width(&lead, typo::meta())).max(0.0))
                    }
                    false => label,
                };
                line = line.push(person_piece(&reading, &anchors, (lead, person, label)));
            }
            // "+N" follows the last name shown, not the line's far end: it belongs to the names.
            let mut line = row![container(line).max_width(room).clip(true)].align_y(Alignment::Center);
            if hidden > 0 {
                let toggle = head_toggle(trf("+{n}", &[("n", &hidden)]));
                // A person whose menu is open but who slid behind "+N" (a narrower window): their menu
                // hangs at "+N" rather than in the middle of the window.
                let behind = people.iter().skip(shown).any(|(_, person, _)| reading.person_menu == Some(*person));
                let toggle = widgets::anchored_if(behind.then_some(&anchors.person_more), toggle);
                let toggle = widgets::with_tooltip(toggle, tr("Show all recipients"));
                line = line.push(container(toggle).padding(Padding::ZERO.left(space::xs())));
            }
            line.into()
        });
        // As high as a person's click target (design rule 4), so none of it is cut off.
        container(fitted).width(Fill).height(size::target()).into()
    };
    // What the mail is (issue #635): at the right end of the second line, under the date, the whole
    // pill where the line keeps its text, else the field, and nothing where not even that fits.
    let category = summary.category.and_then(|held| {
        let (label, _) = category_look(reading.categories, held.category);
        let pill_width = widgets::category_pill_width(&label);
        if list::category_fits(words_room, line_width, pill_width) {
            return Some(category_pill(held, reading.categories));
        }
        let (field, field_width) = category_field(held, reading.categories);
        (field_width + space::m() <= words_room).then_some(field)
    });
    let mut second = row![second].spacing(space::m()).align_y(Alignment::Center);
    if let Some(category) = category {
        second = second.push(category);
    }
    let words = column![first, second].spacing(space::xs()).width(Fill);
    row(face).push(words).spacing(space::m()).align_y(Alignment::Center).into()
}

/// The edge of the sender's avatar in the reader's head in the list look `look`: [`size::pill()`],
/// none (0) in a design whose mail rows have no avatar (`[list] avatar = 0`, issue #291), so rows and
/// reader agree.
fn head_avatar_in(look: torro_core::design::ListLook) -> f32 {
    if look.avatar > 0.0 { size::pill() } else { 0.0 }
}

/// The groups of the mail's action rail (task E14.3, decision 2 of E14 in `docs/tasks/eingang.md`,
/// design D of `docs/prototypes/inbox/mail-aktionsleiste.html`) for the mail in `reading`, in this
/// order – each item with its icon, word and key and the message its button or key sent before
/// (tasks E9.4, E11.3), so requests and keys stay the same:
///
/// 1. **Reply** (the main group: a red icon collapsed, Reply strong expanded – decision A): Reply
///    (`r`), Reply all, Forward (`f`) – [`Message::Mail`].
/// 2. **File** ([`file_items`], task E19.4): Archive (`e`, task E18.5: in the place of the entry's
///    former Done – mail is archived, never done) where the account has the folder and the mail does
///    not lie in it already, as in rows ([`filing_actions`]; an entry's mail lies in its account's
///    inbox while it loads); Reply later (`w`) and Set aside (`b`, [`Message::Pile`]) but for mail in
///    the trash or spam ([`takes_piles`]) – for a mail on one of them "Remove from Reply later" or
///    "Remove from Set aside" in its place, with the same key, wherever it lies; Follow up ▸ (`s`, `AskSnooze`) for every mail but one in the archive, the trash or spam
///    ([`follows_up`]) – its entry's when it has an open one, else the mail's own id (decision 8 of
///    E19); for an `entry` "Move to Info ▸" or "Move to For me ▸" (`l`,
///    `AskLane`; without "▸" where no rule is possible and it moves at once); Delete (`#`) on the same rule as Archive.
/// 3. **Torro**: Task (`t`; `AskTask` for an entry, `AskMailTask` for a folder's message), for an
///    entry Event (`c`, `AskEvent`) – each kind with "…", as its dialog asks first (issue #906) – and
///    – for a mail entry – Category ▸ (`AskCategory`) and, with a decision model set up
///    ([`Reading::deciding`]), Re-categorize (`Reclassify`, sparkles in the accent). The chat about
///    the mail (`i`) is the AI button at the bottom of the interaction rail (issues #892, #899).
/// 4. **Mark**, once the mail's flags are known: Flag or Unflag, Mark read or Mark unread.
/// 5. **Save** ([`save_items`], issue #501, the floppy disk): "Save as PDF" and "Save as image"
///    (`AskSaveMailAs`, each opening the menu of its ways and save targets), off while the mail loads,
///    and "Save attachments (n)" for a loaded mail with attachments (task M12.6,
///    `AskSaveAttachments`: the menu of "Save all"). The list's context menu shows the two formats as
///    one "Save mail as" ([`context_groups`]).
/// 6. **Mute** (at the foot): Mute ▸ (`m`; `AskHide` for an entry that can be muted, `AskMuteMail`
///    for a folder's message). Its menu offers no popup and "Only Info"; mail is never hidden (issue
///    #339).
/// 7. **More** (at the foot), what [`Reading::view_tools`] offers: Copy text (`CopyText`) first,
///    "Copy sender address" for the loaded mail's sender (issue #905, `CopyAddress`), then Show as
///    text or Show as HTML (`v`, `ShowMailAs`), Light or Dark colours (`MailColors`, while the HTML
///    shows), "Create filter…" for the loaded mail's sender (issue #339,
///    `CreateFilter` with `from:<address>`), and with `close` (the reader; the panel has its ✕)
///    Close (Escape, `CloseDetail`).
///
/// A group without items is left out (Mark and More while the mail loads, Mute for an entry that
/// cannot be muted and whose mail offers no unsubscribing). Every group has its fixed icon, as design D draws it (finding 8): Reply, the
/// check of File, Torro's task, Mark's flag – in the attention colour while the mail is flagged –,
/// the bell and "…". A click on it sends its first item; Delete is marked `danger` and never that
/// click – a File whose first item would be Delete opens its card instead. Each group registers its icon in `anchors.rail`, each item that opens a
/// menu or dialog its row in the matching anchor of `anchors` (Follow up ▸ `snooze`, "Move to …" `lane`,
/// Task `task`, Event `event`, Category ▸ `category`, Mute ▸ `hide`); pass the window's anchors made
/// with [`detail::Anchors::with_rail`], so those menus hang at the group's icon while the row is not
/// on screen. `folders` are every account's folders, for Archive and Delete. The same groups are the
/// context menu of the mail's row (`widgets::rail_context_menu`).
pub fn action_groups<'a>(
    reading: &Reading<'_>,
    entry: Option<ReaderEntry<'_>>,
    folders: &[Folder],
    close: bool,
    anchors: &detail::Anchors,
) -> Vec<RailGroup<'a, Message>> {
    let rail = &anchors.rail;
    let mail = |action: MailAction| Some(Message::Mail(action, reading.id.to_owned()));
    // A draft is written on, not answered (issue #502): one item in the accent group, at Reply's
    // place and with its key.
    let write = if reading.in_drafts {
        let item = RailItem::new(Icon::SquarePen, tr("Continue writing"), "R", mail(MailAction::ContinueDraft));
        RailGroup::new(Icon::SquarePen, tr("Continue writing"), vec![item.lead()])
    } else {
        let reply = vec![
            RailItem::new(Icon::Reply, tr("Reply"), "R", mail(MailAction::Reply)).lead(),
            RailItem::new(Icon::ReplyAll, tr("Reply all"), "", mail(MailAction::ReplyAll)),
            RailItem::new(Icon::Forward, tr("Forward"), "F", mail(MailAction::Forward)),
        ];
        RailGroup::new(Icon::Reply, tr("Reply"), reply)
    };
    // A flagged mail says so at the group's icon (finding 9), in the colour of the flag in its row.
    let flagged = reading.flags().is_some_and(|flags| flags.contains(&Flag::Flagged));
    let mark = RailGroup::new(Icon::Flag, tr("Mark"), mark_items(reading)).at(&rail.mark);
    let groups = [
        write.accent().at(&rail.reply),
        RailGroup::new(Icon::Check, tr("File"), file_items(reading, entry, folders, anchors)).at(&rail.file),
        RailGroup::new(Icon::ListTodo, tr("Torro"), torro_items(reading, entry, anchors)).at(&rail.torro),
        if flagged { mark.tinted(reading.attention) } else { mark },
        RailGroup::new(Icon::Save, tr("Save"), save_items(reading, anchors)).at(&rail.save),
        // One's own draft is nothing to mute (issue #502).
        RailGroup::new(
            Icon::BellOff,
            tr("Mute"),
            if reading.in_drafts { Vec::new() } else { mute_items(reading, entry, anchors) },
        )
        .foot()
        .at(&rail.mute),
        // Issue #456: a click opens the card "Display" (HTML or text, the mail's colours), not a list.
        RailGroup::new(Icon::Contrast, trc("mail", "Display"), display_items(reading)).card().foot().at(&rail.display),
        RailGroup::new(Icon::Ellipsis, tr("More"), more_items(reading.view_tools(), filter_sender(reading), close))
            .foot()
            .at(&rail.more),
    ];
    groups.into_iter().filter(|group| !group.items.is_empty()).collect()
}

/// The app's tools in the interaction rail of the mail window (issue #899, concept section 3): "New
/// email" with the pen (`compose`, off without a mail account) and "Fetch" (`Refresh`), whatever is
/// chosen. "New email" stays longest (priority 1), "Fetch" goes into "More" first (4).
pub fn rail_app_groups<'a>(compose: Option<Message>, fetch: Option<Message>) -> Vec<RailGroup<'a, Message>> {
    // Their keys as the system's preset has them (⌘N on macOS, Ctrl+N elsewhere), shown expanded and
    // in the tooltip (designer review of #899, K4).
    let new = RailItem::new(Icon::SquarePen, tr("New email"), shortcut_hint(ShortcutKey::NewMail), compose);
    let fetch = RailItem::new(Icon::RefreshCw, tr("Fetch"), shortcut_hint(ShortcutKey::Fetch), fetch);
    vec![
        RailGroup::new(Icon::SquarePen, tr("New email"), vec![new]).in_section(RailSection::App).priority(1),
        RailGroup::new(Icon::RefreshCw, tr("Fetch"), vec![fetch]).in_section(RailSection::App).priority(4),
    ]
}

/// The commands of the app group whose key the rail shows ([`shortcut_hint`]).
#[derive(Debug, Clone, Copy)]
enum ShortcutKey {
    NewMail,
    Fetch,
}

/// The key of `which` on this system as the default preset says it ("⌘N", "Ctrl+N"), worked out once:
/// a [`RailItem`]'s key lives as long as the program. Empty where the preset has none.
fn shortcut_hint(which: ShortcutKey) -> &'static str {
    use std::sync::OnceLock;
    use torro_core::shortcuts::{Command, Preset};
    static NEW_MAIL: OnceLock<String> = OnceLock::new();
    static FETCH: OnceLock<String> = OnceLock::new();
    let (cell, command) = match which {
        ShortcutKey::NewMail => (&NEW_MAIL, Command::NewMail),
        ShortcutKey::Fetch => (&FETCH, Command::Fetch),
    };
    cell.get_or_init(|| Preset::default().hint(command, System::current()).unwrap_or_default()).as_str()
}

/// The most cross-references the rail shows as buttons (concept section 5, rule 5); the rest stand in
/// "More".
const RAIL_ELSEWHERE: usize = 4;

/// The groups of the interaction rail for the mail read (issue #899, concept section 3, symbol table
/// "Mail"), each one button, and the rare items for "More":
///
/// - **Context:** Reply ▸ (Reply, Reply all, Forward; for a draft "Continue writing"), Archive ▸
///   (everything of the former "File" but Follow up: Archive, the piles, "Move to …", Delete), Follow
///   up ▸, Mark ▸ (Flagged and Read as check boxes, E11, then Category ▸ and Re-categorize), Save ▸,
///   Mute ▸ – priorities 1, 1, 2, 2, 3, 4.
/// - **In other apps:** each kind of action (issue #603) and "Save as contact", with the create icon
///   and the colour of the app they lead to (E12), at most [`RAIL_ELSEWHERE`]; the first task and the
///   first event priority 2, the others 3.
/// - **More:** Display, Copy text, Copy sender address, Create filter…, the workflows, the
///   cross-references beyond [`RAIL_ELSEWHERE`] and with `close` Close.
///
/// The anchors are those of [`action_groups`], so every menu and dialog hangs where it did; the context
/// menu of the row keeps [`action_groups`].
pub fn rail_groups<'a>(
    reading: &Reading<'_>,
    entry: Option<ReaderEntry<'_>>,
    folders: &[Folder],
    close: bool,
    anchors: &detail::Anchors,
) -> (Vec<RailGroup<'a, Message>>, Vec<RailItem<'a, Message>>) {
    let rail = &anchors.rail;
    let mail = |action: MailAction| Some(Message::Mail(action, reading.id.to_owned()));
    let mut groups = Vec::new();
    let reply = if reading.in_drafts {
        let item = RailItem::new(Icon::SquarePen, tr("Continue writing"), "R", mail(MailAction::ContinueDraft));
        RailGroup::new(Icon::SquarePen, tr("Continue writing"), vec![item.lead()])
    } else {
        let reply = vec![
            RailItem::new(Icon::Reply, tr("Reply"), "R", mail(MailAction::Reply)).lead(),
            RailItem::new(Icon::ReplyAll, tr("Reply all"), "", mail(MailAction::ReplyAll)),
            RailItem::new(Icon::Forward, tr("Forward"), "F", mail(MailAction::Forward)),
        ];
        RailGroup::new(Icon::Reply, tr("Reply"), reply)
    };
    groups.push(reply.priority(1).at(&rail.reply));
    // Follow up is a button of its own (concept section 3); the rest of "File" stands under Archive.
    let (follow, file): (Vec<_>, Vec<_>) = file_items(reading, entry, folders, anchors)
        .into_iter()
        .partition(|item| matches!(item.on_press, Some(Message::AskSnooze(_))));
    // "Move to folder…" before Delete (designer review, K8), for mail that lies in a folder of its
    // account; one's own draft is written on or thrown away (issue #502).
    let mut file = file;
    if reading.summary().is_some() && !reading.in_drafts {
        let at = file.iter().position(|item| item.icon == Icon::Trash2).unwrap_or(file.len());
        let ask = Some(Message::AskMoveMail(reading.id.to_owned()));
        file.insert(at, RailItem::new(Icon::Folder, tr("Move to folder…"), "", ask).at(&anchors.lane));
    }
    let only_delete = file.iter().all(|item| item.icon == Icon::Trash2);
    let (icon, word) =
        if only_delete { (Icon::Trash2, tr("Delete")) } else { (Icon::Archive, trc("action", "Archive")) };
    groups.push(RailGroup::new(icon, word, file).priority(1).at(&rail.file));
    // A follow-up that stood behind Archive as not a click of its own is one here.
    let follow = follow.into_iter().map(|item| RailItem { danger: false, ..item }).collect();
    groups.push(RailGroup::new(Icon::CalendarClock, trc("snooze", "Follow up"), follow).priority(2));
    let flagged = reading.flags().is_some_and(|flags| flags.contains(&Flag::Flagged));
    let mark = RailGroup::new(Icon::Flag, tr("Mark"), rail_mark_items(reading, entry, anchors)).priority(2);
    groups.push(if flagged { mark.tinted(reading.attention) } else { mark }.at(&rail.mark));
    groups.push(RailGroup::new(Icon::Download, tr("Save"), save_items(reading, anchors)).priority(3).at(&rail.save));
    let mute = if reading.in_drafts { Vec::new() } else { mute_items(reading, entry, anchors) };
    groups.push(RailGroup::new(Icon::BellOff, tr("Mute"), mute).priority(4).at(&rail.mute));
    // In other apps: the kinds of action, then "Save as contact".
    let mut elsewhere = rail_elsewhere(reading, entry, anchors);
    let rest = elsewhere.split_off(elsewhere.len().min(RAIL_ELSEWHERE));
    groups.extend(elsewhere);
    let mut more = display_items(reading);
    more.extend(more_items(reading.view_tools(), filter_sender(reading), false));
    more.extend(workflow_items(reading));
    more.extend(rest.into_iter().flat_map(|group| group.items));
    if close {
        more.push(RailItem::new(Icon::X, tr("Close"), "Esc", Some(Message::CloseDetail)));
    }
    (groups, more)
}

/// The items of "Mark ▸" in the interaction rail (E11): "Flagged" and "Read" as check boxes – a click
/// on the flag flags, as the icon says –, then "Category ▸" and, for an entry with a decision model,
/// "Re-categorize". Nothing of the flags until they are known.
fn rail_mark_items<'a>(
    reading: &Reading<'_>,
    entry: Option<ReaderEntry<'_>>,
    anchors: &detail::Anchors,
) -> Vec<RailItem<'a, Message>> {
    let mail = |action: MailAction| Some(Message::Mail(action, reading.id.to_owned()));
    let mut items = Vec::new();
    if let Some(flags) = reading.flags() {
        let flagged = flags.contains(&Flag::Flagged);
        let seen = flags.contains(&Flag::Seen);
        items.push(RailItem::new(Icon::Flag, tr("Flagged"), "", mail(MailAction::Flag(!flagged))).checked(flagged));
        items
            .push(RailItem::new(Icon::MailOpen, trc("state", "Read"), "", mail(MailAction::Read(!seen))).checked(seen));
    }
    items.extend(category_items(reading, entry, anchors));
    items
}

/// The cross-references of the interaction rail (E12, section "In other apps"): each kind of action
/// as a button of its own with the create icon of the app it leads to – a task's list, an event's
/// calendar with a plus – and that app's colour, the first task and event with their keys, then
/// "Save as contact" into Contacts. Only for an open mail; a further kind of a form takes its own icon,
/// so no icon stands twice.
fn rail_elsewhere<'a>(
    reading: &Reading<'_>,
    entry: Option<ReaderEntry<'_>>,
    anchors: &detail::Anchors,
) -> Vec<RailGroup<'a, Message>> {
    let id = entry.map(|entry| entry.item.id.as_str());
    let mut groups: Vec<RailGroup<'a, Message>> = action_entries(reading, id, anchors)
        .into_iter()
        .map(|(form, first, item)| {
            let (form_icon, app) = match form {
                ActionForm::Task => (Icon::ListTodo, AppMark::Tasks),
                ActionForm::Event => (Icon::CalendarPlus, AppMark::Calendar),
            };
            // The first of a form takes the create icon of the app it leads to (E12); a further kind
            // keeps its own, so no icon stands twice.
            let item = if first { RailItem { icon: form_icon, ..item } } else { item };
            let (icon, word) = (item.icon, item.label.to_string());
            RailGroup::new(icon, word, vec![item]).in_section(RailSection::Elsewhere).into_app(app).priority(if first {
                2
            } else {
                3
            })
        })
        .collect();
    if let Some(contact) = contact_item(reading, id) {
        let word = contact.label.to_string();
        groups.push(
            RailGroup::new(Icon::UserPlus, word, vec![RailItem { icon: Icon::UserPlus, ..contact }])
                .in_section(RailSection::Elsewhere)
                .into_app(AppMark::Contacts)
                .priority(3),
        );
    }
    // The dialogs of the kinds without an anchor of their own hang at the first cross-reference –
    // unless that one registers its own (the first task's or event's), which a group anchor would
    // replace (review of #899).
    if let Some(first) = groups.first_mut().filter(|group| group.items.iter().all(|item| item.anchor.is_none())) {
        first.anchor = Some(anchors.rail.torro.clone());
    }
    groups
}

/// The items of the rail's group "File" ([`action_groups`]), in this order (task E19.4): Archive ·
/// Reply later · Set aside · Follow up ▸ · "Move to … ▸" · Delete. The piles
/// follow [`MessageSummary::pile`]: on one, its item is "Remove from …" with the same key, in every
/// view; they wait for the mail's headers, which say its pile. Follow up ▸ stands once the mail's
/// account is known (its headers or its entry), as Archive and Delete.
fn file_items<'a>(
    reading: &Reading<'_>,
    entry: Option<ReaderEntry<'_>>,
    folders: &[Folder],
    anchors: &detail::Anchors,
) -> Vec<RailItem<'a, Message>> {
    let mut items = Vec::new();
    // An entry's mail lies in its account's inbox while it loads, as its row files it.
    let filing = match (reading.summary(), entry) {
        (Some(summary), _) => Some(Filing::of(folders, &summary.account, Some(&summary.folder))),
        (None, Some(ReaderEntry { item, .. })) => Some(Filing::of(folders, &item.source.key(), None)),
        (None, None) => None,
    };
    let mail = |action: MailAction| Some(Message::Mail(action, reading.id.to_owned()));
    // A draft is written on or thrown away (issue #502): no archive, piles, follow-up or lane, so a
    // click on the group's icon opens its card at Delete. Its attachments are saved under "Save".
    if reading.in_drafts {
        if filing.is_some_and(|filing| filing.delete) {
            items.push(RailItem::new(Icon::Trash2, tr("Delete"), "#", mail(MailAction::Delete)).danger());
        }
        return items;
    }
    // First, so a click on the group's icon archives, as it marked an entry done before.
    let archive = filing.is_some_and(|filing| filing.archive);
    if archive {
        items.push(RailItem::new(Icon::Archive, trc("action", "Archive"), "E", mail(MailAction::Archive)));
    }
    // Always in their place, so the rail does not jump once the mail's headers are in; off until then.
    // Without Archive a click on the group's icon opens its card rather than putting the mail on a
    // pile – the pattern of Delete, which is never that click either (`RailGroup::first_press`).
    // Not for mail in the trash or spam (review of PR #327) – but "Remove from …" for one that lies on
    // a pile, wherever it is.
    let takes = filing.is_none_or(|filing| filing.piles);
    let on = reading.summary().and_then(|summary| summary.pile);
    let piles = pile_items(reading).into_iter().zip([MailPile::ReplyLater, MailPile::SetAside]);
    let piles = piles.filter(|(_, pile)| takes || on == Some(*pile)).map(|(item, _)| item);
    items.extend(piles.map(|item| if archive { item } else { item.danger() }));
    // Every mail can be followed up (decision 8 of E19): an open entry by its own id, any other mail –
    // a folder's, a done entry's – by the mail's id, of which the core makes the entry. Not mail in the
    // archive, the trash or spam (decision of #315): the folder of the mail shown decides.
    if filing.is_some_and(|filing| filing.follow_up) {
        let follow = match entry {
            Some(ReaderEntry { item, .. }) if !matches!(item.state, State::Done { .. }) => item.id.clone(),
            _ => reading.id.to_owned(),
        };
        // Issue #906: its times open beside it as a submenu "Follow up ▸".
        let follow =
            RailItem::new(Icon::CalendarClock, trc("snooze", "Follow up"), "S", Some(Message::AskSnooze(follow)))
                .opens_menu();
        // Without Archive not what a click on the group's icon does either, also while the piles are
        // off as the headers load: the click always opens the card (second review of #315).
        let follow = if archive { follow } else { follow.danger() };
        items.push(follow.at(&anchors.snooze));
    }
    if let Some(ReaderEntry { item, .. }) = entry {
        let lane = crate::app::other_lane(item.lane);
        let move_to = Some(Message::AskLane(item.id.clone()));
        let item_of = RailItem::new(crate::app::lane_icon(lane), lane_word(lane), "L", move_to).at(&anchors.lane);
        // Its question "Only this entry" / "Always for …" is a submenu (issue #906); where no rule is
        // possible the entry moves at once and the item has no "▸".
        items.push(if crate::app::rules_allowed(&item.source) { item_of.opens_menu() } else { item_of });
    }
    if filing.is_some_and(|filing| filing.delete) {
        // Never what a click on the group's icon does (finding 8).
        items.push(RailItem::new(Icon::Trash2, tr("Delete"), "#", mail(MailAction::Delete)).danger());
    }
    items
}

/// The items of the rail's group "Save" ([`action_groups`], issue #501): "Save as PDF" and "Save as
/// image" – each opens the menu of its ways and save targets at its row (`AskSaveMailAs`), off while
/// the mail loads –, then "Save attachments (n)" (task M12.6: the menu of "Save all" at this item,
/// from the list's context menu at the row) once the mail shows attachments.
fn save_items<'a>(reading: &Reading<'_>, anchors: &detail::Anchors) -> Vec<RailItem<'a, Message>> {
    let loaded = matches!(reading.loaded, Some(Ok(_)));
    let ask = |format: ExportFormat| {
        (loaded || (format == ExportFormat::Eml && reading.summary().is_some()))
            .then(|| Message::AskSaveMailAs(reading.id.to_owned(), format))
    };
    let mut items = vec![
        RailItem::new(Icon::FileType, tr("Save as PDF"), "", ask(ExportFormat::Pdf)).opens_menu().at(&anchors.save_pdf),
        RailItem::new(Icon::Image, tr("Save as image"), "", ask(ExportFormat::Png))
            .opens_menu()
            .at(&anchors.save_image),
        RailItem::new(Icon::Mail, tr("Save as EML"), "", ask(ExportFormat::Eml)).opens_menu().at(&anchors.save_eml),
    ];
    if let Some(files) = files_of(reading) {
        let words = trf("Save attachments ({n})", &[("n", &files.len())]);
        let save = Some(Message::AskSaveAttachments(reading.id.to_owned()));
        items.push(RailItem::new(Icon::Download, words, "", save).opens_menu().at(&anchors.save_rail));
    }
    items
}

/// `groups` of [`action_groups`] as the context menu of the mail's row shows them (issue #501): in
/// "Save" the two formats become one "Save mail as ▸" ([`Message::AskSaveMailFormat`]), whose formats
/// open beside it as a submenu – each with its ways and targets as a submenu of its own (issue #906).
/// Off as the formats are while the mail loads.
pub fn context_groups<'a>(groups: Vec<RailGroup<'a, Message>>, id: &str) -> Vec<RailGroup<'a, Message>> {
    groups
        .into_iter()
        .map(|mut group| {
            // "Display" holds its choices in a card: beside the context menu as a submenu (issue #906).
            if group.icon == Icon::Contrast {
                group.items = group.items.into_iter().map(RailItem::opens_menu).collect();
            }
            let format = |item: &RailItem<'a, Message>| matches!(item.icon, Icon::FileType | Icon::Image | Icon::Mail);
            let Some(at) = group.items.iter().position(format).filter(|_| group.icon == Icon::Save) else {
                return group;
            };
            let on = group.items.iter().any(|item| matches!(item.on_press, Some(Message::AskSaveMailAs(..))));
            group.items.retain(|item| !format(item));
            let ask = on.then(|| Message::AskSaveMailFormat(id.to_owned()));
            group.items.insert(at, RailItem::new(Icon::Save, tr("Save mail as"), "", ask).opens_menu());
            group
        })
        .collect()
}

/// What the context menu of several marked mails (issue #904, [`selection_groups`]) knows of one of
/// them: where it lies, its flags and its pile, and whether it is a draft.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SelectedMail {
    /// The account it belongs to (`mail:<address>`).
    pub account: String,
    /// The folder it lies in (`None`: its account's inbox, where an entry's mail lies).
    pub folder: Option<String>,
    /// Its flags as listed or loaded; none for mail the window holds neither way (unread, unflagged).
    pub flags: Vec<Flag>,
    /// The pile it lies on.
    pub pile: Option<MailPile>,
    /// It lies in a drafts folder: no archive and no pile for it (issue #502).
    pub draft: bool,
}

/// The context menu of several marked mails (issue #904): what goes for every one of `mails`, each
/// acting on all of them. "File" holds Archive, Reply later, Set aside, "Move to folder…" and Delete;
/// "Torro" "Category…" (issue #992; not for drafts, which have none); "Mark" Mark read or unread and
/// Flag or Unflag. An item is there only when it works for each mail –
/// Archive needs an archive folder for each, "Move to folder…" mail of one account (the server moves
/// within one), a pile mail outside the trash and spam and no draft, "Remove from …" mail that all lie
/// on that pile. "Mark read" while one is unread, else "Mark unread"; "Flag" while one is unflagged,
/// else "Unflag". Empty groups are left out. What only goes for one mail (Reply, Save, Ask AI…) is not
/// offered.
pub fn selection_groups<'a>(mails: &[SelectedMail], folders: &[Folder]) -> Vec<RailGroup<'a, Message>> {
    if mails.is_empty() {
        return Vec::new();
    }
    let filings: Vec<Filing> =
        mails.iter().map(|mail| Filing::of(folders, &mail.account, mail.folder.as_deref())).collect();
    let drafts = mails.iter().any(|mail| mail.draft);
    let mut file = Vec::new();
    if !drafts && filings.iter().all(|filing| filing.archive) {
        file.push(RailItem::new(Icon::Archive, trc("action", "Archive"), "E", Some(Message::ArchiveSelectedMail)));
    }
    let takes = !drafts && filings.iter().all(|filing| filing.piles);
    for (pile, icon, put, remove) in [
        (MailPile::ReplyLater, Icon::MessageSquareReply, tr("Reply later"), tr("Remove from Reply later")),
        (MailPile::SetAside, Icon::Bookmark, tr("Set aside"), tr("Remove from Set aside")),
    ] {
        if mails.iter().all(|mail| mail.pile == Some(pile)) {
            file.push(RailItem::new(icon, remove, "", Some(Message::PileSelectedMail(None))));
        } else if takes {
            file.push(RailItem::new(icon, put, "", Some(Message::PileSelectedMail(Some(pile)))));
        }
    }
    if mails.iter().all(|mail| mail.account == mails[0].account) {
        let ask = Some(Message::AskMoveSelected);
        // It opens its folders in place of this menu, not beside it: "…", no chevron (#906, design
        // review of #992).
        file.push(RailItem::new(Icon::Folder, tr("Move to folder…"), "", ask));
    }
    if filings.iter().all(|filing| filing.delete) {
        file.push(RailItem::new(Icon::Trash2, tr("Delete"), "#", Some(Message::DeleteSelectedMail)).danger());
    }
    let has = |flag: Flag| mails.iter().all(|mail| mail.flags.contains(&flag));
    let read = match has(Flag::Seen) {
        true => {
            RailItem::new(Icon::Mail, tr("Mark unread"), "", Some(Message::MarkSelectedMail(MailAction::Read(false))))
        }
        false => {
            RailItem::new(Icon::MailOpen, tr("Mark read"), "", Some(Message::MarkSelectedMail(MailAction::Read(true))))
        }
    };
    let flagged = has(Flag::Flagged);
    let flag = if flagged { tr("Unflag") } else { tr("Flag") };
    let flag = RailItem::new(Icon::Flag, flag, "", Some(Message::MarkSelectedMail(MailAction::Flag(!flagged))));
    // "Category…" in its own group between File and Mark, as Torro stands for one mail (issue #992,
    // design): without "Always for {sender}", the mails may come from several senders.
    // Like "Move to folder…" it opens its list in place of this menu (design review of #992).
    let category = RailItem::new(Icon::Tag, tr("Category…"), "", Some(Message::AskCategorySelected));
    let torro = if drafts { Vec::new() } else { vec![category] };
    [
        RailGroup::new(Icon::Check, tr("File"), file),
        RailGroup::new(Icon::ListTodo, tr("Torro"), torro),
        RailGroup::new(Icon::Flag, tr("Mark"), vec![read, flag]),
    ]
    .into_iter()
    .filter(|group| !group.items.is_empty())
    .collect()
}

/// "Reply later" (`w`) and "Set aside" (`b`) for the mail in `reading` (task E19.4): each puts it on
/// its pile ([`Message::Pile`]); for the pile it lies on "Remove from Reply later" or "Remove from Set
/// aside" instead, which takes it off. Off, without their keys, while the mail's headers are not in –
/// which pile it lies on is not known yet.
fn pile_items<'a>(reading: &Reading<'_>) -> [RailItem<'a, Message>; 2] {
    let known = reading.summary();
    let on = known.and_then(|summary| summary.pile);
    let pile = |pile: MailPile| known.map(|_| Message::Pile(reading.id.to_owned(), (on != Some(pile)).then_some(pile)));
    let key = |key: &'static str| if known.is_some() { key } else { "" };
    let reply = match on {
        Some(MailPile::ReplyLater) => tr("Remove from Reply later"),
        _ => tr("Reply later"),
    };
    let aside = match on {
        Some(MailPile::SetAside) => tr("Remove from Set aside"),
        _ => tr("Set aside"),
    };
    [
        RailItem::new(Icon::MessageSquareReply, reply, key("W"), pile(MailPile::ReplyLater)),
        RailItem::new(Icon::Bookmark, aside, key("B"), pile(MailPile::SetAside)),
    ]
}

/// The items of the rail's group "Torro" ([`action_groups`]): what Torro adds to the mail, as the
/// reader's pills had it (task E11.3). First the kinds of action (issue #603, [`action_items`]), then
/// "Category ▸" and – for an entry with a decision model – "Re-categorize". The chat about the mail
/// (issue #605, `ask.rs`) has the AI button of the interaction rail (issues #892, #899), no item here.
fn torro_items<'a>(
    reading: &Reading<'_>,
    entry: Option<ReaderEntry<'_>>,
    anchors: &detail::Anchors,
) -> Vec<RailItem<'a, Message>> {
    let mut items = action_items(reading, entry.map(|entry| entry.item.id.as_str()), anchors);
    items.extend(contact_item(reading, entry.map(|entry| entry.item.id.as_str())));
    items.extend(category_items(reading, entry, anchors));
    items.extend(workflow_items(reading));
    items
}

/// "Category ▸" and "Re-categorize" for the mail read: in the Torro group of the context menu and
/// under Mark in the interaction rail (issue #899). Mail without an entry (a folder's, the archive's,
/// older mail) is filed by hand too (issue #500); "Re-categorize" needs an entry, as the model decides
/// for one, and a decision model – without an AI the function is simply not there (`docs/ki.md`,
/// principle 1). Only mail has a category (task E12.8).
fn category_items<'a>(
    reading: &Reading<'_>,
    entry: Option<ReaderEntry<'_>>,
    anchors: &detail::Anchors,
) -> Vec<RailItem<'a, Message>> {
    let mut items = Vec::new();
    let Some(ReaderEntry { item, .. }) = entry else {
        let category = Some(Message::AskMailCategory(reading.id.to_owned()));
        items.push(RailItem::new(Icon::Tag, tr("Category"), "", category).opens_menu().at(&anchors.category));
        return items;
    };
    if item.source.kind == torro_inbox::SourceKind::Mail {
        let category = Some(Message::AskCategory(item.id.clone()));
        items.push(RailItem::new(Icon::Tag, tr("Category"), "", category).opens_menu().at(&anchors.category));
        if reading.deciding {
            let again = Some(Message::Reclassify(item.id.clone()));
            items.push(RailItem::new(Icon::Sparkles, tr("Re-categorize"), "", again).accent());
        }
    }
    items
}

/// "Save as contact" – "Add contact" for a mail with a vCard ([`crate::contact::label`]) – after the
/// kinds of action (issue #727): for the mail's entry `entry` when it has one, else for the mail
/// itself (its `m:…` id). Only with a book to write to ([`Reading::contact_book`]); not for one's own
/// draft or a mail read in "Sent", whose sender is oneself. Off while a save is on its way.
fn contact_item<'a>(reading: &Reading<'_>, entry: Option<&str>) -> Option<RailItem<'a, Message>> {
    if !reading.contact_book || reading.in_drafts || reading.sent {
        return None;
    }
    let vcard = matches!(reading.loaded, Some(Ok(mail)) if crate::contact::has_vcard(mail));
    let id = entry.map_or_else(|| reading.id.to_owned(), str::to_owned);
    let save = (!reading.contact_busy).then_some(Message::SaveContact(id));
    Some(RailItem::new(Icon::UserPlus, crate::contact::label(vcard), "", save))
}

/// Shared by the Torro rail and its context menu; the established Task action stays first.
fn workflow_items<'a>(reading: &Reading<'_>) -> Vec<RailItem<'a, Message>> {
    vec![
        RailItem::new(
            Icon::Sparkles,
            tr("Create workflow with AI…"),
            "",
            Some(Message::WorkflowSetup(reading.id.to_owned())),
        )
        .accent(),
        // It opens the page Automation with its choice (issue #906, decision 3): a window, so "…".
        RailItem::new(Icon::ListChecks, tr("Run workflow…"), "", Some(Message::ChooseWorkflow(reading.id.to_owned()))),
    ]
}

/// The kinds of action of the rail's group "Torro" (issue #603): each kind the core lists
/// ([`Reading::kinds`], else [`fallback_kinds`]) – also one switched off, which only finds nothing by
/// itself any more –, the tasks' first so a click on the group's icon still makes a task. A click
/// opens the dialog of its form, filled from the mail ([`Message::AskAction`]), for the mail's entry
/// `entry` when it has one. The first of each form keeps its key (`T`, `C`) and its dialog's anchor.
fn action_items<'a>(
    reading: &Reading<'_>,
    entry: Option<&str>,
    anchors: &detail::Anchors,
) -> Vec<RailItem<'a, Message>> {
    action_entries(reading, entry, anchors).into_iter().map(|(_, _, item)| item).collect()
}

/// [`action_items`] with the form of each kind and whether it is the first of its form (which keeps
/// the key and the anchor), for the cross-references of the interaction rail ([`rail_elsewhere`]).
fn action_entries<'a>(
    reading: &Reading<'_>,
    entry: Option<&str>,
    anchors: &detail::Anchors,
) -> Vec<(ActionForm, bool, RailItem<'a, Message>)> {
    let mut kinds = kinds_or_fallback(reading.kinds);
    kinds.sort_by_key(|kind| kind.form != ActionForm::Task);
    let (mut task, mut event) = (true, true);
    kinds
        .iter()
        .map(|kind| {
            let first = match kind.form {
                ActionForm::Task => std::mem::take(&mut task),
                ActionForm::Event => std::mem::take(&mut event),
            };
            let (key, anchor) = match kind.form {
                ActionForm::Task => ("T", &anchors.task),
                ActionForm::Event => ("C", &anchors.event),
            };
            let ask = Message::AskAction(entry.map(str::to_owned), reading.id.to_owned(), kind.id.clone());
            // Its dialog asks before anything is made (issue #906): "Task…".
            let item =
                RailItem::new(kind_icon(&kind.icon), asks(&kind_label(kind)), if first { key } else { "" }, Some(ask));
            (kind.form, first, if first { item.at(anchor) } else { item })
        })
        .collect()
}

/// The items of the rail's group "Mark" ([`action_groups`]): Flag or Unflag, Mark read or Mark
/// unread – nothing until the mail's flags are known.
fn mark_items<'a>(reading: &Reading<'_>) -> Vec<RailItem<'a, Message>> {
    let Some(flags) = reading.flags() else { return Vec::new() };
    let mail = |action: MailAction| Some(Message::Mail(action, reading.id.to_owned()));
    let flagged = flags.contains(&Flag::Flagged);
    let flag = if flagged { tr("Unflag") } else { tr("Flag") };
    let seen = match flags.contains(&Flag::Seen) {
        true => RailItem::new(Icon::Mail, tr("Mark unread"), "", mail(MailAction::Read(false))),
        false => RailItem::new(Icon::MailOpen, tr("Mark read"), "", mail(MailAction::Read(true))),
    };
    vec![RailItem::new(Icon::Flag, flag, "", mail(MailAction::Flag(!flagged))), seen]
}

/// The items of the rail's group "Mute" ([`action_groups`]): the bell of the entry where it can be
/// muted, else none; the bell of a folder's message on its own traits (issue #123); then
/// "Unsubscribe…" where the mail offers it ([`unsubscribe_ask`], issue #416), also for an entry that
/// cannot be muted.
fn mute_items<'a>(
    reading: &Reading<'_>,
    entry: Option<ReaderEntry<'_>>,
    anchors: &detail::Anchors,
) -> Vec<RailItem<'a, Message>> {
    let bell = match entry {
        Some(ReaderEntry { item, hide: true }) => Some(Message::AskHide(item.id.clone())),
        Some(ReaderEntry { hide: false, .. }) => None,
        None => Some(Message::AskMuteMail(reading.id.to_owned())),
    };
    let mut items: Vec<RailItem<'a, Message>> = bell
        // Its ways to mute are a submenu "Mute ▸" (issue #906).
        .map(|bell| RailItem::new(Icon::BellOff, tr("Mute"), "M", Some(bell)).opens_menu().at(&anchors.hide))
        .into_iter()
        .collect();
    // Issue #416: after the bell. It cannot be taken back, so a click on the group's icon never
    // sends it (`RailItem::danger`); it asks first anyway.
    if let Some(ask) = unsubscribe_ask(reading) {
        items.push(RailItem::new(Icon::MailX, tr("Unsubscribe…"), "", Some(Message::AskUnsubscribe(ask))).danger());
    }
    items
}

/// What "Unsubscribe…" asks about for the mail read (issue #416): only once it is loaded, carries
/// `List-Unsubscribe`, is not sorted as phishing, has a sender and the window has not unsubscribed
/// from that sender in this run. The core checks all of it again.
pub fn unsubscribe_ask(reading: &Reading<'_>) -> Option<UnsubscribeAsk> {
    let Some(Ok(mail)) = reading.loaded else { return None };
    let phishing = mail.summary.category.as_ref().is_some_and(|held| held.category == torro_mail::Category::Phishing);
    if !mail.traits.list_unsubscribe || phishing {
        return None;
    }
    let from = mail.summary.from.as_ref()?;
    let address = from.address.trim().to_lowercase();
    if address.is_empty() || reading.unsubscribed.contains(&address) {
        return None;
    }
    let sender = from.name.clone().filter(|name| !name.trim().is_empty()).unwrap_or_else(|| from.address.clone());
    Some(UnsubscribeAsk { account: mail.summary.account.clone(), id: mail.summary.id.clone(), sender, address })
}

/// The sender a filter of "Create filter…" (issue #339) is made for: the address of the loaded mail's
/// `From:`; `None` while it loads and for a mail without one.
fn filter_sender<'r>(reading: &Reading<'r>) -> Option<&'r str> {
    let Some(Ok(mail)) = reading.loaded else { return None };
    mail.summary.from.as_ref().map(|from| from.address.as_str()).filter(|address| !address.is_empty())
}

/// The items of the rail's group "More" ([`action_groups`]) for `tools`: the other view of a mail
/// with HTML, the other colours while its HTML shows, "Copy text", "Copy sender address" (issue #905)
/// and "Create filter…" for the mail's `sender` (issue #339: a new filter's dialog with `from:<address>` over Settings › Categorization,
/// issues #454 and #481), and with `close` Close.
fn more_items<'a>(tools: ViewTools, sender: Option<&str>, close: bool) -> Vec<RailItem<'a, Message>> {
    let mut items = Vec::new();
    // First, so a click on "…" copies the text (decision D): the safest of the group. HTML or text
    // and the mail's colours stand in "Display" since issue #456.
    if tools.copy {
        items.push(RailItem::new(Icon::Copy, tr("Copy text"), "", Some(Message::CopyText)));
    }
    // The sender's address without the mouse (issue #905): the rail and the list's context menu.
    if let Some(address) = sender {
        let copy = Message::CopyAddress(list::one_line(address));
        items.push(RailItem::new(Icon::Copy, tr("Copy sender address"), "", Some(copy)));
    }
    if let Some(address) = sender {
        let create = Message::CreateFilter { query: format!("from:{address}"), account: None };
        items.push(RailItem::new(Icon::Filter, tr("Create filter…"), "", Some(create)));
    }
    if close {
        items.push(RailItem::new(Icon::X, tr("Close"), "Esc", Some(Message::CloseDetail)));
    }
    items
}

/// The one item of the rail's group "Display" (issue #456): a click on the group's icon opens its card
/// ([`Message::ToggleMailDisplay`]); `v` switches HTML and text also while the card is closed. There
/// once the mail is loaded.
fn display_items<'a>(reading: &Reading<'_>) -> Vec<RailItem<'a, Message>> {
    if !matches!(reading.loaded, Some(Ok(_))) {
        return Vec::new();
    }
    vec![RailItem::new(Icon::Contrast, trc("mail", "Display"), "", Some(Message::ToggleMailDisplay))]
}

/// The mail's attachments at the reader's bottom (task M12.6, design A of
/// `docs/prototypes/inbox/mail-anhaenge.html`): a framed block (`widgets::file_block`) whose head
/// says "Attachments" and "{n} files · {size}" ([`files_meta`]), with "Save all ▾" at its right
/// from two attachments on ([`save_all_control`]), and under it each attachment as a full-width row
/// ([`attachment_row`]), which scroll inside the block beyond two lines. [`space::s()`] above it,
/// [`space::l()`] below and `side` at the sides, at the right `clear` more (the floating rail's room,
/// issue #491); the rows use all of `room`. The triangles' menus hang at `anchors`. `None`
/// while the mail loads, after an error and for a mail without attachments (inline pictures are
/// none).
pub fn attachment_line<'a>(
    reading: &Reading<'_>,
    anchors: &detail::Anchors,
    room: f32,
    side: f32,
    clear: f32,
) -> Option<Element<'a, Message>> {
    let files = files_of(reading)?;
    let action = save_all_control(reading, &files, anchors, false);
    // A block narrower than the reading column (the reader beside the list in a smaller wide window)
    // keeps the names readable: no note in its head, the rows' notes as their icon (issue #781).
    let compact = room < size::reading_max();
    let note =
        reading.saves.filter(|_| !compact).and_then(|saves| files_saved(saves, &files, reading.now)).map(|saved| {
            row![
                save_icon(true),
                typo::text(typo::meta().tabular(), saved).style(theme::text_2).wrapping(Wrapping::None)
            ]
            .spacing(space::xs())
            .align_y(Alignment::Center)
            .into()
        });
    let head = widgets::file_block_head_noted(tr("Attachments"), files_meta(&files), note, action);
    let rows = files.iter().enumerate().map(|(at, file)| attachment_row(reading, at, file, anchors, compact));
    let rows = container(bounded_scroll(column(rows))).max_height(rows_max_height(FOOT_ROWS));
    let block = container(widgets::file_block(head, rows)).max_width(room);
    Some(
        container(block)
            .width(Fill)
            .padding(Padding { top: space::s(), bottom: space::l(), left: side, right: side + clear })
            .into(),
    )
}

/// The attachments of the loaded mail that are not `inline`, in its order – what the block, the rows
/// and the menus list, and what [`Reading::file_menu`] counts in. `None` while the mail loads, after
/// an error and when it has none.
pub fn files_of<'r>(reading: &Reading<'r>) -> Option<Vec<&'r AttachmentInfo>> {
    let Some(Ok(mail)) = reading.loaded else { return None };
    let files: Vec<&AttachmentInfo> = mail.attachments.iter().filter(|file| !file.inline).collect();
    (!files.is_empty()).then_some(files)
}

/// "1 file · 3 KB", "3 files · 1 MB": how many attachments and how large they are together.
fn files_meta(files: &[&AttachmentInfo]) -> String {
    let count = match files.len() {
        1 => tr("1 file").to_owned(),
        n => trf("{n} files", &[("n", &n)]),
    };
    format!("{count} · {}", size_text(files.iter().map(|file| file.size).sum()))
}

/// "Save all ▾" from two attachments on, `None` for one: the click does what the setting says for all
/// of them ([`Message::SaveAll`], [`all_act`]), the triangle ("More ways to save all") opens their menu
/// ([`Message::AskSaveAll`]) at `anchors.save_all`. In the reader's block a ghost
/// (`widgets::split_action`), whose head frames it; `framed` (`widgets::split_action_framed`) over the
/// panel's rows, where nothing else does.
fn save_all_control<'a>(
    reading: &Reading<'_>,
    files: &[&AttachmentInfo],
    anchors: &detail::Anchors,
    framed: bool,
) -> Option<Element<'a, Message>> {
    (files.len() >= 2).then(|| {
        let id = reading.id.to_owned();
        let control = if framed { widgets::split_action_framed } else { widgets::split_action };
        // No tooltip on the action: its triangle has one, and two would stand over each other.
        control(
            Icon::Download,
            tr("Save all"),
            tr("More ways to save all"),
            Some(Message::SaveAll(id.clone())),
            Some(Message::AskSaveAll(id)),
            Some(&anchors.save_all),
        )
    })
}

/// How many attachment rows the panel shows before they scroll.
const FILE_ROWS: f32 = 4.0;

/// How many attachment rows the mail window's reader and footer show before they scroll: the floating action rail
/// stands over the panel's body only, so a taller footer would cut it off in a low window (issue #491).
const FOOT_ROWS: f32 = 2.0;

/// The most `rows` attachment rows take: `rows` of `size::control()`.
fn rows_max_height(rows: f32) -> f32 {
    rows * size::control()
}

/// `content` in a vertical scrollable as high as it is, up to what its parent allows: the suite's
/// scroll bar, which takes its room beside the content only while there is something to scroll, so
/// it never covers an attachment row's triangle.
fn bounded_scroll<'a>(content: impl Into<Element<'a, Message>>) -> Element<'a, Message> {
    scrollable(content)
        .direction(scrollable::Direction::Vertical(style::scrollbar().spacing(space::xs())))
        .style(style::scrollable)
        .width(Fill)
        .into()
}

/// The name of an attachment on one line, else "Attachment".
fn attachment_name(file: &AttachmentInfo) -> String {
    let name = file.filename.as_deref().map(list::one_line).filter(|name| !name.is_empty());
    name.unwrap_or_else(|| tr("Attachment").to_owned())
}

/// "Open: invoice.pdf", "Save to Invoices: invoice.pdf": what a click on the attachment's name does
/// ([`click_act`]) and its whole name, the tooltip of its row.
fn click_tooltip(reading: &Reading<'_>, file: &AttachmentInfo) -> String {
    let act = click_act(reading.click, reading.saving, &file.part);
    trf("{action}: {name}", &[("action", &act_words(&act, reading.saving, false)), ("name", &attachment_name(file))])
}

/// One button of the panel's mail standards ([`panel_standards`]).
#[derive(Clone)]
struct ReaderButton {
    icon: Icon,
    label: String,
    message: Option<Message>,
}

impl ReaderButton {
    fn new(icon: Icon, label: impl Into<String>, message: Option<Message>) -> Self {
        ReaderButton { icon, label: label.into(), message }
    }

    /// The button, [`size::control()`] high (`widgets::bar_button`): with its word in `style`, or
    /// its icon alone with the word as tooltip.
    fn view<'a>(self, words: bool, style: widgets::ButtonStyle) -> Element<'a, Message> {
        widgets::bar_button(self.icon, self.label, words, style, self.message)
    }
}

/// The mail standards of a mail in the panel (task E9.4, [`panel_standards`]): what every mail app
/// has, and nothing of Torro's. The mail window has its action rail instead (task E14.3,
/// [`action_groups`]).
struct Standards {
    /// Reply, Reply all, Forward (the first `write`; for a draft Continue writing alone, issue
    /// #502), then Archive and Delete – Delete off in the trash.
    lead: Vec<ReaderButton>,
    /// How many of `lead` write: a line follows them.
    write: usize,
    /// Flag or Unflag, Mark read or Mark unread: quiet icons after a line.
    tools: Vec<ReaderButton>,
}

/// The [`Standards`] of the mail in `reading` with its flags in `summary`; the panel has its ✕ in its
/// head. Each sends what its key sends ([`MailAction`]).
fn standards(reading: &Reading<'_>, summary: &MessageSummary) -> Standards {
    let id = reading.id;
    let mail = |action: MailAction| Some(Message::Mail(action, id.to_owned()));
    let flagged = reading.flags().unwrap_or(&summary.flags).contains(&Flag::Flagged);
    let read = reading.flags().unwrap_or(&summary.flags).contains(&Flag::Seen);
    let delete = (!reading.in_trash).then(|| Message::Mail(MailAction::Delete, id.to_owned()));
    let mut lead = if reading.in_drafts {
        vec![ReaderButton::new(Icon::SquarePen, tr("Continue writing"), mail(MailAction::ContinueDraft))]
    } else {
        vec![
            ReaderButton::new(Icon::Reply, tr("Reply"), mail(MailAction::Reply)),
            ReaderButton::new(Icon::ReplyAll, tr("Reply all"), mail(MailAction::ReplyAll)),
            ReaderButton::new(Icon::Forward, tr("Forward"), mail(MailAction::Forward)),
        ]
    };
    let write = lead.len();
    // A draft is written on or thrown away (issue #502): archived it would be no draft any more.
    if !reading.in_drafts {
        lead.push(ReaderButton::new(Icon::Archive, trc("action", "Archive"), mail(MailAction::Archive)));
    }
    lead.push(ReaderButton::new(Icon::Trash2, tr("Delete"), delete));
    let tools = vec![
        ReaderButton::new(
            Icon::Flag,
            if flagged { tr("Unflag") } else { tr("Flag") },
            mail(MailAction::Flag(!flagged)),
        ),
        if read {
            ReaderButton::new(Icon::Mail, tr("Mark unread"), mail(MailAction::Read(false)))
        } else {
            ReaderButton::new(Icon::MailOpen, tr("Mark read"), mail(MailAction::Read(true)))
        },
    ];
    Standards { lead, write, tools }
}

/// The mail standards at the top of the panel (task E9.4), in the reader's form – buttons
/// [`size::control()`] high, Reply primary with its word, the others `secondary` as icons, Flag and
/// read as quiet icons – in one row that wraps where the panel is narrower than its 400.
fn panel_standards<'a>(reading: &Reading<'a>, summary: &MessageSummary) -> Element<'a, Message> {
    let Standards { lead, write, tools } = standards(reading, summary);
    let mut bar = row![].spacing(space::xs()).align_y(Alignment::Center);
    for (i, button) in lead.into_iter().enumerate() {
        if i == write {
            bar = bar.push(separator());
        }
        let style = if i == 0 { style::button::primary } else { style::button::secondary };
        bar = bar.push(button.view(i == 0, style));
    }
    bar = bar.push(separator());
    for button in tools {
        bar = bar.push(button.view(false, style::button::icon));
    }
    bar.wrap().vertical_spacing(space::xs()).into()
}

/// The line between groups of buttons in a bar, as high as a line of text, `space::xs()` beside it.
fn separator<'a>() -> Element<'a, Message> {
    let line = container(rule::vertical(size::HAIRLINE).style(style::rule)).height(typo::line_height(typo::body()));
    container(line).padding(Padding::new(0.0).left(space::xs()).right(space::xs())).into()
}

/// "Move to Info" or "Move to For me": the reader's button that moves the entry to `lane`.
fn lane_word(lane: Lane) -> String {
    let name = match lane {
        Lane::ForMe => tr("For me"),
        Lane::Info => tr("Info"),
    };
    trf("Move to {lane}", &[("lane", &name)])
}

/// Sender, recipients and date, as mail apps show them: the sender's name and address, "to …",
/// "cc …", and the moment with how long ago it was; a flagged mail says so.
fn header<'a>(reading: &Reading<'a>, summary: &'a MessageSummary) -> Element<'a, Message> {
    let mut lines = column![].spacing(space::xs());
    let from = summary.from.as_ref().map_or_else(|| tr("Unknown sender").to_owned(), person);
    lines = lines.push(typo::text(typo::body_strong(), from).style(theme::text).wrapping(Wrapping::WordOrGlyph));
    if !summary.to.is_empty() {
        let to = trf("to {names}", &[("names", &names(&summary.to))]);
        lines = lines.push(typo::text(typo::meta(), to).style(theme::text_2).wrapping(Wrapping::WordOrGlyph));
    }
    if let Some(Ok(mail)) = reading.loaded
        && !mail.cc.is_empty()
    {
        let cc = trf("cc {names}", &[("names", &names(&mail.cc))]);
        lines = lines.push(typo::text(typo::meta(), cc).style(theme::text_2).wrapping(Wrapping::WordOrGlyph));
    }
    let mut meta = row![].spacing(space::s()).align_y(Alignment::Center);
    if reading.dated {
        meta = meta.push(typo::text(typo::meta().tabular(), when(summary.date, reading.now)).style(theme::text_3));
    }
    if reading.flags().unwrap_or(&summary.flags).contains(&Flag::Flagged) {
        let flagged = row![small_icon(Icon::Flag, Some(reading.attention)), typo::text(typo::meta(), tr("Flagged"))]
            .spacing(space::xs())
            .align_y(Alignment::Center);
        meta = meta.push(flagged);
    }
    lines.push(meta).into()
}

/// "Sat, 3 Oct · 10:26 · 4 min ago": the moment in local time and how long ago it was.
pub fn when(at: DateTime<Utc>, now: DateTime<Utc>) -> String {
    let (local, today) = (at.with_timezone(&Local), now.with_timezone(&Local).date_naive());
    format!(
        "{} · {} · {}",
        datetime::format_short_date(local.date_naive(), today),
        datetime::format_time(local.time()),
        list::ago_long(at, now)
    )
}

/// The mail's attachments as rows (task M12.6, design B of `docs/prototypes/inbox/mail-anhaenge.html`):
/// "Attachments" and "{n} files · {size}" ([`files_meta`]) over them with "Save all ▾" at its right
/// from two on ([`save_all_control`], framed), then one row each ([`attachment_row`]); beyond
/// `rows` rows they scroll ([`FILE_ROWS`] in the hub, [`FOOT_ROWS`] in the mail window's footer), so
/// the footer never pushes the mail out of a low panel. For the
/// panel – its footer in the mail window ([`panel_foot`]), over the mail in the hub and the App Feed
/// ([`Bars::Split`]). `None` where [`files_of`] has none.
fn attachment_rows<'a>(reading: &Reading<'_>, anchors: &detail::Anchors, rows: f32) -> Option<Element<'a, Message>> {
    let files = files_of(reading)?;
    let title = typo::text(typo::caption(), tr("Attachments")).style(theme::text_3).wrapping(Wrapping::None);
    // The count of saved files stays in the reader's block (issue #781): in the panel's narrow footer it
    // would push out "Attachments" and break "Save all"; the rows say it at each file.
    let meta = typo::text(typo::meta().tabular(), files_meta(&files)).style(theme::text_3).wrapping(Wrapping::None);
    let mut head = row![container(title).width(Fill).clip(true), meta].spacing(space::s()).align_y(Alignment::Center);
    if let Some(all) = save_all_control(reading, &files, anchors, true) {
        head = head.push(all);
    }
    let head = container(head).padding(Padding { bottom: space::xs(), ..style::ITEM_PADDING });
    let list = files.iter().enumerate().map(|(at, file)| attachment_row(reading, at, file, anchors, false));
    let list = container(bounded_scroll(column(list))).max_height(rows_max_height(rows));
    Some(column![head, list].into())
}

/// The attachment `file`, the `at`-th of the mail's, as a row: the paperclip, its name and size – a
/// click does what the setting says ([`Message::OpenAttachment`], tooltip [`click_tooltip`]) – and at
/// the right its triangle, which opens its menu ([`Message::AskAttachment`]) and carries the menu's
/// anchor while it is open (`anchors.attachment`). Before the triangle where it was saved
/// ([`saved_badge`], issue #781), `compact` as its icon alone.
fn attachment_row<'a>(
    reading: &Reading<'_>,
    at: usize,
    file: &AttachmentInfo,
    anchors: &detail::Anchors,
    compact: bool,
) -> Element<'a, Message> {
    let line = row![
        container(widgets::prop_value(attachment_name(file))).width(Fill),
        typo::text(typo::meta().tabular(), size_text(file.size)).style(theme::text_3).wrapping(Wrapping::None),
    ]
    .spacing(space::s())
    .align_y(Alignment::Center);
    let open = Message::OpenAttachment(reading.id.to_owned(), file.part.clone());
    let name = widgets::with_tooltip(
        widgets::prop_row(Some(Mark::Icon(Icon::Paperclip)), line, Some(open)),
        click_tooltip(reading, file),
    );
    let menu = Some(Message::AskAttachment(reading.id.to_owned(), at));
    let triangle = widgets::icon_button(Icon::ChevronDown, tr("More ways to open or save"), menu);
    let triangle = widgets::anchored_if((reading.file_menu == Some(at)).then_some(&anchors.attachment), triangle);
    // The triangle stands on the axis of "Save all ▾" above: that frame's hairline takes 1 from the edge
    // (measured in the design review of #491, the chevrons' centres then agree).
    let axis = Padding::new(0.0).right(size::HAIRLINE);
    // Where it was saved (issue #781) stands beside the name, outside its button: its tooltip names
    // every save, the name's says what a click does.
    let badge = reading.saves.and_then(|saves| saved_badge(&saves_of(saves, file), compact));
    container(
        row![container(name).width(Fill)].push(badge).push(triangle).spacing(space::xs()).align_y(Alignment::Center),
    )
    .padding(axis)
    .into()
}

// ----- the save history (issue #781, mockup `docs/prototypes/mail-ablage/`, variant 2) -----

/// The saves of the attachment `file` among `saves`, newest first as the core answers them: those of
/// its part under its name. A mail is known by its Message-ID, which the sender sets; a mail with
/// another's Message-ID and other files does not show that mail's saves at its own (issue #781).
pub fn saves_of<'r>(saves: &'r [SaveRecord], file: &AttachmentInfo) -> Vec<&'r SaveRecord> {
    let name = file.filename.as_deref().unwrap_or_default();
    saves
        .iter()
        .filter(|save| {
            matches!(&save.what, SavedWhat::Attachment { part, name: saved } if *part == file.part && saved == name)
        })
        .collect()
}

/// The saves of the mail itself (as PDF, picture or EML), newest first.
fn mail_saves(saves: &[SaveRecord]) -> Vec<&SaveRecord> {
    saves.iter().filter(|save| matches!(save.what, SavedWhat::Mail { .. })).collect()
}

/// "Invoices › 11", "Invoices", "Downloads", "Rechnungen": where a save went, short – the target with
/// the last subfolder the core noted below its folder (the target alone for a file right in it),
/// Downloads, else the name of the folder the file lies in. Names are data from outside, on one line.
pub fn saved_where(save: &SaveRecord) -> String {
    let folder = Path::new(&save.path)
        .parent()
        .and_then(Path::file_name)
        .map(|name| list::one_line(&name.to_string_lossy()))
        .unwrap_or_default();
    match (save.via, save.target_name.as_deref().map(list::one_line)) {
        (SavedVia::Downloads, _) => tr("Downloads").to_owned(),
        (SavedVia::Target, Some(name)) => match save.folders.last() {
            Some(last) => format!("{name} › {}", list::one_line(last)),
            None => name,
        },
        _ => folder,
    }
}

/// "Saved to /home/anna/Invoices/2026/11/Rechnung.pdf · 14 Nov 10:32", one line per save, with
/// "File no longer there" for one that is gone: the tooltip of an attachment's note.
fn saves_tooltip(saves: &[&SaveRecord]) -> String {
    saves
        .iter()
        .map(|save| {
            let line =
                trf("Saved to {path} · {when}", &[("path", &save.path), ("when", &datetime::format_exact(save.at))]);
            if save.present { line } else { format!("{line} · {}", tr("File no longer there")) }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// The icon of a save: a check in the colour of success while the file is there, a warning in the
/// attention colour when it is gone – never the colour alone, the words beside it say it too.
fn save_icon<'a>(present: bool) -> Element<'a, Message> {
    let which = if present { Icon::CircleCheck } else { Icon::TriangleAlert };
    icon::icon(which, icon::SIZE_SM)
        .style(move |t: &Theme, _| {
            let colours = palette(t);
            svg::Style { color: Some(if present { colours.ok } else { colours.attention_text }) }
        })
        .into()
}

/// The note at an attachment saved before (issue #781): the check and where the newest save went
/// ([`saved_where`]), or "File no longer there" when that file is gone; every save in the tooltip.
/// `None` for an attachment never saved, which looks as it always did.
fn saved_badge<'a>(saves: &[&SaveRecord], compact: bool) -> Option<Element<'a, Message>> {
    let newest = saves.first()?;
    if compact {
        // The icon alone, its shape says saved or gone; the words stand in the tooltip.
        let words = if newest.present { saved_where(newest) } else { tr("File no longer there").to_owned() };
        return Some(widgets::with_tooltip(save_icon(newest.present), format!("{words}\n{}", saves_tooltip(saves))));
    }
    let (words, style): (String, fn(&Theme) -> iced::widget::text::Style) = if newest.present {
        (saved_where(newest), theme::text_2)
    } else {
        (tr("File no longer there").to_owned(), theme::text_3)
    };
    let note = row![save_icon(newest.present), typo::text(typo::meta(), words).style(style).wrapping(Wrapping::None)]
        .spacing(space::xs())
        .align_y(Alignment::Center);
    Some(widgets::with_tooltip(note, saves_tooltip(saves)))
}

/// "1 of 3 saved · 14 Nov 10:32": how many of `files` were saved, and when the newest save was;
/// `None` when none was.
fn files_saved(saves: &[SaveRecord], files: &[&AttachmentInfo], now: DateTime<Utc>) -> Option<String> {
    // Only files still there count: the head's check would say "saved" while the rows below say
    // "File no longer there" (review of #811). The newest save of each file decides, as at its row.
    let newest: Vec<DateTime<Utc>> = files
        .iter()
        .filter_map(|file| saves_of(saves, file).first().copied())
        .filter(|save| save.present)
        .map(|save| save.at)
        .collect();
    let when = newest.iter().max()?;
    Some(trf(
        "{n} of {total} saved · {when}",
        &[("n", &newest.len()), ("total", &files.len()), ("when", &datetime::format_moment(*when, now))],
    ))
}

/// "Saved as PDF · 12 Nov 08:05": the words of a save of the mail itself.
fn mail_save_words(save: &SaveRecord, now: DateTime<Utc>) -> String {
    let when = datetime::format_moment(save.at, now);
    let args: [(&str, &dyn std::fmt::Display); 1] = [("when", &when)];
    match save.what {
        SavedWhat::Mail { format: ExportFormat::Pdf } => trf("Saved as PDF · {when}", &args),
        SavedWhat::Mail { format: ExportFormat::Png } => trf("Saved as picture · {when}", &args),
        SavedWhat::Mail { format: ExportFormat::Eml } => trf("Saved as EML · {when}", &args),
        SavedWhat::Attachment { .. } => String::new(),
    }
}

/// How many saves of the mail itself the head names; older ones are in the history all the same.
const MAIL_SAVE_LINES: usize = 3;

/// The saves of the mail itself under its sender (issue #781, variant 2): a quiet line each, newest
/// first – "Saved as PDF · 12 Nov 08:05 · Downloads", or "File no longer there" – with the path in
/// its tooltip. `None` when the mail itself was never saved.
fn mail_save_lines<'a>(reading: &Reading<'_>) -> Option<Element<'a, Message>> {
    let saves = mail_saves(reading.saves?);
    if saves.is_empty() {
        return None;
    }
    let lines = saves.iter().take(MAIL_SAVE_LINES).map(|save| {
        let place = if save.present { saved_where(save) } else { tr("File no longer there").to_owned() };
        let words = format!("{} · {place}", mail_save_words(save, reading.now));
        let line = row![save_icon(save.present), typo::text(typo::meta(), words).style(theme::text_2)]
            .spacing(space::xs())
            .align_y(Alignment::Center);
        widgets::with_tooltip(line, saves_tooltip(&[save]))
    });
    Some(column(lines).spacing(space::xs()).into())
}

/// The section "Saved" of an attachment's menu (issue #781): "Show in folder" while the newest file is
/// there, then each save with its time and path, which opens the folder it went to. `None` for an
/// attachment never saved.
pub fn saved_menu_section<'a>(saves: &[&SaveRecord]) -> Option<MenuSection<'a, Message>> {
    let newest = saves.first()?;
    let folder = |save: &SaveRecord| Path::new(&save.path).parent().map(Path::to_path_buf);
    let mut items = Vec::new();
    if newest.present
        && let Some(dir) = folder(newest)
    {
        items.push(MenuItem::new(Icon::Folder, tr("Show in folder"), Message::ShowSavedFolder(dir)));
    }
    for save in saves {
        let Some(dir) = folder(save) else { continue };
        let when = datetime::format_exact(save.at);
        let label = if save.present { when } else { format!("{when} · {}", tr("File no longer there")) };
        let mark = if save.present { Icon::CircleCheck } else { Icon::TriangleAlert };
        items.push(MenuItem::new(mark, label, Message::ShowSavedFolder(dir)).detail(save.path.clone()));
    }
    Some(MenuSection::titled(tr("Saved"), items))
}

/// What the demo says was saved of `mail` (issue #781): nothing for a mail without attachments; else
/// its first attachment to Downloads, its second to the first save target – that file gone since –
/// and the mail as PDF, each an hour after the mail came, so a look at the window shows every state.
fn demo_history(mail: &Mail) -> Vec<SaveRecord> {
    let files: Vec<&AttachmentInfo> = mail.attachments.iter().filter(|file| !file.inline).collect();
    let Some(first) = files.first() else { return Vec::new() };
    let at = mail.summary.date + chrono::TimeDelta::hours(1);
    let downloads = torro_inbox::demo::DEMO_DOWNLOADS;
    // As the core notes it: the file name from the message, empty without one.
    let name = |file: &AttachmentInfo| file.filename.clone().unwrap_or_default();
    let record = |what, via, target: Option<&torro_mail::SaveTarget>, path: String, present| SaveRecord {
        at,
        what,
        via,
        target: target.map(|target| target.id.clone()),
        target_name: target.map(|target| target.spec.name.clone()),
        path,
        folders: Vec::new(),
        skipped: false,
        present,
    };
    let mut saves = vec![record(
        SavedWhat::Mail { format: ExportFormat::Pdf },
        SavedVia::Downloads,
        None,
        format!("{downloads}/{}.pdf", subject(&mail.summary)),
        true,
    )];
    if let Some(second) = files.get(1) {
        let targets = torro_inbox::demo::save_targets();
        if let Some(target) = targets.first() {
            let year = mail.summary.date.format("%Y").to_string();
            let path = format!("{}/{year}/{}", target.spec.folder, name(second));
            saves.push(SaveRecord {
                folders: vec![year],
                ..record(
                    SavedWhat::Attachment { part: second.part.clone(), name: name(second) },
                    SavedVia::Target,
                    Some(target),
                    path,
                    false,
                )
            });
        }
    }
    saves.push(record(
        SavedWhat::Attachment { part: first.part.clone(), name: name(first) },
        SavedVia::Downloads,
        None,
        format!("{downloads}/{}", name(first)),
        true,
    ));
    saves
}

/// The text of `mail` as the window shows, selects and copies it (issue #119): plain, without
/// control characters ([`list::plain`]); empty for a mail without text.
pub fn text_of(mail: &Mail) -> String {
    mail.text.as_deref().map(list::plain).unwrap_or_default()
}

/// The mail's HTML ([`HtmlReading`]) as wide as its parent gives, links reported as
/// [`Message::HtmlLink`]. The mail paints its background up to the view's edges, so the caller
/// places it without padding and sets the margin of a mail without a background of its own.
fn html_view<'a>(html: HtmlReading<'a>) -> HtmlView<'a, Message> {
    HtmlView::new(html.content).scheme(html.scheme).scale(html.scale).on_link(Message::HtmlLink)
}

/// The note under a mail shown as HTML: it comes from outside, no scripts run, its pictures from the web load as
/// Settings › Privacy allows (issue #672). "Copy text" stands in
/// the rail's "More" (task E14.3) and the panel's footer (task E9.4), not beside it.
fn html_note<'a>() -> Element<'a, Message> {
    note(tr("Mail from outside the suite: no scripts run, pictures from the web load as Settings › Privacy allows."))
}

/// The text in `level`, to select with the mouse and copy (issue #119, [`Selectable`]), then the
/// note on foreign text (`foreign`; a draft is the person's own text, issue #502). "Copy text" stands in the rail's "More" (task E14.3) and the panel's footer (task E9.4). The
/// web addresses in the text follow as "Links" ([`text_links`]), which the caller places.
fn text_block<'a>(text: &'a Selectable, level: typo::Level, foreign: bool) -> Element<'a, Message> {
    let mut block = column![].spacing(space::s());
    if !text.text().trim().is_empty() {
        block = block.push(text.view(level, theme::text_2, Message::Text));
    }
    // No title over the text: the headers above already say whose mail it is (and "Message" reads
    // as a notice in German, the entries' word).
    if foreign { block.push(note(detail::foreign_note())).into() } else { block.into() }
}

/// "Links": the web addresses in the mail's text (`torro_gui::selectable::web_links`), each a row
/// that opens it ([`Message::OpenMailLink`]); `None` without any. The text itself is selectable and
/// cannot hold clickable links, so they stand here.
fn text_links<'a>(text: &Selectable) -> Option<Element<'a, Message>> {
    selectable::links_section(selectable::web_links(text.text()), Message::OpenMailLink)
}

/// "Copy text": puts the whole text shown on the clipboard ([`Message::CopyText`]), as an icon
/// with its words as tooltip.
pub fn copy_button<'a>() -> Element<'a, Message> {
    widgets::icon_button(Icon::Copy, tr("Copy text"), Some(Message::CopyText))
}

/// A quiet sentence (`META`, `text_3`).
fn note<'a>(text: &'a str) -> Element<'a, Message> {
    typo::text(typo::meta(), text).style(theme::text_3).wrapping(Wrapping::WordOrGlyph).into()
}

/// The day a task is due ([`ItemTask::due`]), in local time.
pub fn due_day(due: TaskDue) -> NaiveDate {
    match due {
        TaskDue::Date(day) => day,
        TaskDue::DateTime(at) => at.with_timezone(&Local).date_naive(),
    }
}

/// The line under a task's title on its card as a whole, as [`task_card`] shows it where there is
/// room.
#[cfg(test)]
fn task_meta(task: &ItemTask, now: DateTime<Utc>) -> String {
    task_meta_parts(task, now).join(" · ")
}

/// The parts of the line under a task's title on its card (task E8.7b): "Task · Work · due Fri, 17
/// Oct · open" – the list when the core knows its name, the due day when there is one, and whether
/// it is open or done (in words, never by colour alone). A narrow card leaves some out
/// ([`task_meta_drop`]).
fn task_meta_parts(task: &ItemTask, now: DateTime<Utc>) -> Vec<String> {
    let today = now.with_timezone(&Local).date_naive();
    let mut parts = vec![tr("Task").to_owned()];
    let list = list::one_line(&task.list);
    if !list.is_empty() {
        parts.push(list);
    }
    if let Some(due) = task.due {
        let day = datetime::format_short_date(due_day(due), today);
        parts.push(trf("due {day}", &[("day", &day)]));
    }
    parts.push(if task.completed { tr("done") } else { tr("open") }.to_owned());
    parts
}

/// Which parts of [`task_meta_parts`] (`count` of them) a narrow task card leaves out, in this order
/// (task E8.12, finding 2): first "Task" – the ring and "Open task" say it –, then "open" or "done",
/// which the ring or the check shows by its form; the list and the due day stay longest.
fn task_meta_drop(count: usize) -> Vec<usize> {
    if count < 2 { Vec::new() } else { vec![0, count - 1] }
}

/// The task made of a mail, as a card over the mail's text (task E8.7b, `docs/eingang.md`, "Aufgabe
/// mit Rückbezug"): a ring for an open task, a check in the colour for "OK" for a done one, its title
/// and its meta line ([`task_meta_parts`]) on one line each, and "Open task", which opens it in the
/// tasks app through the core (`apps.open_app` with `task:<uid>`). The title is foreign text like
/// the mail's and shows as it is.
///
/// Laid out at its width (task E8.12, finding 2, `widgets::card_line`): where the meta line does
/// not fit it leaves out "Task", then the state ([`task_meta_drop`]), and cuts the rest with "…"
/// and a tooltip; "Open task" becomes its icon before it pushes the title away.
pub fn task_card<'a>(task: &ItemTask, now: DateTime<Utc>) -> Element<'a, Message> {
    let completed = task.completed;
    let mark = move || -> Element<'a, Message> {
        if completed {
            icon::icon(Icon::CircleCheck, icon::SIZE)
                .style(|t: &Theme, _| svg::Style { color: Some(palette(t).ok) })
                .into()
        } else {
            task_ring()
        }
    };
    let meta = task_meta_parts(task, now);
    let drop = task_meta_drop(meta.len());
    let open = open_task(task, torro_gui::installed::is_installed);
    let line = widgets::card_line(mark, icon::SIZE, list::one_line(&task.title), meta, drop, open);
    widgets::card(vec![line], false, None)
}

/// "Open task" on a task's card, while the tasks app is `installed` (issue #408): without it the card
/// shows the task and leads nowhere.
fn open_task<'a>(task: &ItemTask, installed: impl Fn(AppId) -> bool) -> Option<widgets::RowAction<'a, Message>> {
    installed(AppId::TASKS)
        .then(|| widgets::RowAction::new(Icon::ArrowUpRight, tr("Open task"), "", Message::OpenTask(task.uid.clone())))
}

/// The open task's ring: the tasks app's check before it is ticked, as large as an icon.
fn task_ring<'a>() -> Element<'a, Message> {
    let edge = icon::SIZE;
    container(iced::widget::Space::new())
        .width(edge)
        .height(edge)
        .style(move |t: &Theme| container::Style {
            border: iced::border::rounded(edge / 2.0).color(palette(t).text_3).width(style::CHECK_BORDER),
            ..container::Style::default()
        })
        .into()
}

// ----- Suggestions (issue #603) ----------------------------------------------------------------

/// The kinds of action the rail offers while the core's list (`mail.list_action_kinds`) is not in
/// or could not be read: Task and Event, as the rail had them before.
pub fn fallback_kinds() -> Vec<ActionKind> {
    let kind = |id: &str, label: &str, icon: &str, form| ActionKind {
        id: id.to_owned(),
        label: label.to_owned(),
        icon: icon.to_owned(),
        form,
        enabled: true,
    };
    vec![
        kind("task", "Task", "list-todo", ActionForm::Task),
        kind("event", "Event", "calendar-plus", ActionForm::Event),
    ]
}

/// The kinds `kinds` names, else the fallback ([`fallback_kinds`]); a list that came empty counts as
/// not in, so the rail never loses Task and Event.
pub fn kinds_or_fallback(kinds: Option<&[ActionKind]>) -> Vec<ActionKind> {
    match kinds {
        Some(kinds) if !kinds.is_empty() => kinds.to_vec(),
        _ => fallback_kinds(),
    }
}

/// The kind of action `id` among `kinds` ([`kinds_or_fallback`]).
pub fn find_kind(kinds: Option<&[ActionKind]>, id: &str) -> Option<ActionKind> {
    kinds_or_fallback(kinds).into_iter().find(|kind| kind.id == id)
}

/// The icon of a kind of action by its Lucide name: the two the suite knows, else the sparkles.
pub fn kind_icon(name: &str) -> Icon {
    match name {
        "calendar-plus" => Icon::CalendarPlus,
        "list-todo" => Icon::ListTodo,
        _ => Icon::Sparkles,
    }
}

/// `word` as the label of a menu entry that asks before it acts – a dialog or a window follows
/// (issue #906, "…" only for those): "Task…".
pub fn asks(word: &str) -> String {
    format!("{word}…")
}

/// What a person reads for `kind`: the core sends its label in English, the two known ones are
/// translated here; another kind (an extension's) shows as it came, on one line.
pub fn kind_label(kind: &ActionKind) -> String {
    label_word(&kind.label)
}

/// [`kind_label`] for a label alone.
fn label_word(label: &str) -> String {
    match label {
        "Event" => tr("Event").to_owned(),
        "Task" => tr("Task").to_owned(),
        other => list::one_line(other),
    }
}

/// The word of the kind `id` a mail's row names in its mark ([`suggestion_mark`]): the row holds only
/// the ids ([`MessageSummary::suggested`]), so the two known ones are named, another by its id.
fn suggested_word(id: &str) -> String {
    match id {
        "event" => tr("Event").to_owned(),
        "task" => tr("Task").to_owned(),
        other => list::one_line(other),
    }
}

/// The tooltip of a row's mark: "Suggestion: Event, Task".
fn suggestion_words(kinds: &[String]) -> String {
    let words: Vec<String> = kinds.iter().map(|kind| suggested_word(kind)).collect();
    trf("Suggestion: {kind}", &[("kind", &words.join(", "))])
}

/// The mark of a mail with open suggestions in its row (issue #603): the light bulb (14) in `text_3`,
/// which kinds as its tooltip ([`suggestion_words`]); `None` without any.
fn suggestion_mark<'a>(message: &MessageSummary) -> Option<(Element<'a, Message>, f32)> {
    (!message.suggested.is_empty()).then(|| {
        (widgets::with_tooltip(small_icon(Icon::Lightbulb, None), suggestion_words(&message.suggested)), icon::SIZE_SM)
    })
}

/// The title of a suggestion's card: what the model read out, else the mail's subject – the dialog
/// starts with it too while the suggestion reads or when it could not be read out.
pub fn suggestion_title(suggestion: &Suggestion, summary: &MessageSummary) -> String {
    let read = match (&suggestion.task, &suggestion.event) {
        (Some(task), _) => list::one_line(&task.title),
        (None, Some(event)) => list::one_line(&event.title),
        (None, None) => String::new(),
    };
    if read.is_empty() || suggestion.state != SuggestionState::Ready { subject(summary) } else { read }
}

/// When a suggested event is, as an invitation's card says it ([`invite_when`]), with its place:
/// "Thu 14 Nov · 14:00–15:00 · Room 2". `None` without a start.
fn event_when(event: &EventSuggestion, now: DateTime<Utc>) -> Option<String> {
    use torro_pim::EventTime;
    let today = now.with_timezone(&Local).date_naive();
    let when = match (event.start?, event.end) {
        (EventTime::Date(day), _) => datetime::format_short_date(day, today),
        (EventTime::DateTime(start), end) => {
            let start = datetime::to_local(start);
            let day = datetime::format_short_date(start.date(), today);
            match end {
                Some(EventTime::DateTime(end)) if datetime::to_local(end).date() == start.date() => format!(
                    "{day} · {}–{}",
                    datetime::format_time(start.time()),
                    datetime::format_time(datetime::to_local(end).time())
                ),
                _ => format!("{day} · {}", datetime::format_time(start.time())),
            }
        }
    };
    let place = event.location.as_deref().map(list::one_line).filter(|place| !place.is_empty());
    Some(place.map_or_else(|| when.clone(), |place| format!("{when} · {place}")))
}

/// What a suggested task says besides its title: "List: Work · due Fri 15 Nov"; `None` without both.
fn task_when(task: &TaskSuggestion, now: DateTime<Utc>) -> Option<String> {
    let today = now.with_timezone(&Local).date_naive();
    let mut parts = Vec::new();
    if let Some(list) = task.list.as_deref().map(list::one_line).filter(|list| !list.is_empty()) {
        parts.push(trf("List: {list}", &[("list", &list)]));
    }
    if let Some(day) = crate::suggest::due_of(task.due) {
        parts.push(trf("due {day}", &[("day", &datetime::format_short_date(day, today))]));
    }
    (!parts.is_empty()).then(|| parts.join(" · "))
}

/// The meta line of a suggestion's card: while it reads "Reading the mail…", once read out when and
/// where the event is or the task's list and due day ([`event_when`], [`task_when`]), else the
/// kind's word.
pub fn suggestion_meta(suggestion: &Suggestion, kind: Option<&ActionKind>, now: DateTime<Utc>) -> String {
    let word = || kind.map_or_else(|| suggested_word(&suggestion.kind), kind_label);
    match suggestion.state {
        SuggestionState::Reading => tr("Reading the mail…").to_owned(),
        SuggestionState::Unfilled => word(),
        SuggestionState::Ready => {
            let event = suggestion.event.as_ref().and_then(|event| event_when(event, now));
            let task = suggestion.task.as_ref().and_then(|task| task_when(task, now));
            event.or(task).unwrap_or_else(word)
        }
    }
}

/// A suggestion of the mail `summary` as a card over its text (issue #603), after the invitation's.
/// Its head is built as [`widgets::card_head`] is – the kind's tile, the title ([`suggestion_title`])
/// and the meta line ([`suggestion_meta`]) in `text_3`, each on one line with "…" and the whole as
/// tooltip –, but with the sparkles in the accent before the meta line: the model found it
/// (`docs/ki.md`), which `card_head`'s plain text line cannot hold.
///
/// Roomy (one suggestion, a head at least [`size::props`] wide) why the mail asks for it follows in
/// `text_3`, then "Accept" (`secondary`), which opens the filled dialog of its form – nothing is made
/// before the person saves there –, and "Dismiss" (`ghost`). `compact` (two or more, or a narrow head)
/// keeps the card to its head: Accept and the ✕ of Dismiss as icon buttons with their words as
/// tooltips at its end, no reason – so the mail's text stays in sight. A card still reading says so
/// and stands still; it can be accepted already.
pub fn suggestion_card<'a>(
    suggestion: &Suggestion,
    summary: &MessageSummary,
    kinds: Option<&[ActionKind]>,
    now: DateTime<Utc>,
    compact: bool,
) -> Element<'a, Message> {
    let kind = find_kind(kinds, &suggestion.kind);
    let face = kind.as_ref().map_or(Icon::Sparkles, |kind| kind_icon(&kind.icon));
    let tile = widgets::source_tile(widgets::TileFace::Icon(face), widgets::TileSize::Large, None);
    let sparkles =
        icon::icon(Icon::Sparkles, icon::SIZE_SM).style(|t: &Theme, _| svg::Style { color: Some(palette(t).accent) });
    let meta =
        widgets::ellipsized(typo::meta().tabular(), suggestion_meta(suggestion, kind.as_ref(), now), theme::text_3);
    let words = column![
        widgets::ellipsized(typo::body_strong(), suggestion_title(suggestion, summary), theme::text),
        row![sparkles, meta].spacing(space::s()).align_y(Alignment::Center),
    ];
    let ids = || (summary.account.clone(), summary.id.clone(), suggestion.kind.clone());
    let (account, id, kind_id) = ids();
    let accept = Message::AcceptSuggestion(account, id, kind_id);
    let (account, id, kind_id) = ids();
    let dismiss = Message::DismissSuggestion(account, id, kind_id);
    let mut head = row![tile, container(words).width(Fill)].spacing(space::m()).align_y(Alignment::Center);
    if compact {
        head = head.push(widgets::icon_button(Icon::Check, tr("Accept"), Some(accept))).push(widgets::icon_button(
            Icon::X,
            tr("Dismiss"),
            Some(dismiss),
        ));
        return widgets::card(vec![head.into()], false, None);
    }
    let mut parts: Vec<Element<'a, Message>> = vec![head.into()];
    // The model's words, as they came: foreign text like the mail's, shown, never followed.
    if let Some(reason) = suggestion.reason.as_deref().map(list::one_line).filter(|reason| !reason.is_empty()) {
        parts.push(
            typo::text(typo::meta(), reason)
                .style(theme::text_3)
                .width(Fill)
                .align_x(Alignment::Start)
                .wrapping(Wrapping::WordOrGlyph)
                .into(),
        );
    }
    let buttons = row![
        widgets::text_button(Some(Icon::Check), tr("Accept"), style::button::secondary, Some(accept)),
        widgets::text_button(None, tr("Dismiss"), style::button::ghost, Some(dismiss)),
    ]
    .spacing(space::s())
    .align_y(Alignment::Center);
    parts.push(buttons.into());
    widgets::card(parts, false, None)
}

/// The suggestions' cards of `reading` in their own column, [`size::card_gap`] apart (issue #603);
/// compact ([`suggestion_card`]) when there are two or more or the head is narrower than
/// [`size::props`]. `None` without any.
fn suggestion_cards<'a>(reading: &Reading<'_>, summary: &MessageSummary, room: f32) -> Option<Element<'a, Message>> {
    if reading.suggestions.is_empty() {
        return None;
    }
    let compact = reading.suggestions.len() > 1 || room < size::props();
    let cards = reading
        .suggestions
        .iter()
        .map(|suggestion| suggestion_card(suggestion, summary, reading.kinds, reading.now, compact));
    Some(column(cards).spacing(size::card_gap()).width(Fill).into())
}

/// The demo's suggestion of `kind` for `mail` (issue #603), read out at once: the design review an
/// event on the Thursday after it at 14:00 for an hour and a task to look at the drafts, the budget
/// mail a task due that Thursday – both in "Work" –, any other mail its subject the next day at 10:00
/// or as a task without a day. Made-up model text, like the demo's mail, so it stays untranslated
/// but the list's name, which must match the demo's lists.
pub fn demo_suggestion(mail: &Mail, kind: &str) -> Suggestion {
    use chrono::{Datelike, Days, NaiveTime, Weekday};
    use torro_pim::EventTime;
    let day = datetime::to_local(mail.summary.date).date();
    let ahead = (Weekday::Thu.num_days_from_monday() + 7 - day.weekday().num_days_from_monday()) % 7;
    let thursday = day + Days::new(if ahead == 0 { 7 } else { u64::from(ahead) });
    let at = |day: NaiveDate, hour: u32| {
        NaiveTime::from_hms_opt(hour, 0, 0).map(|time| EventTime::DateTime(datetime::to_utc(day.and_time(time))))
    };
    let (engine, model) = ("ai:ollama@localhost:11434".to_owned(), "qwen3:8b".to_owned());
    let form = find_kind(None, kind).map_or(ActionForm::Task, |known| known.form);
    let id = mail.summary.id.as_str();
    let (task, event, reason) = match form {
        ActionForm::Event => {
            let (title, start, reason) = match id {
                "m:w2" => ("Design review", thursday, Some("Lena confirms Thursday at 14:00.")),
                _ => ("", day + Days::new(1), None),
            };
            let title = if title.is_empty() { subject(&mail.summary) } else { title.to_owned() };
            let hour = if id == "m:w2" { 14 } else { 10 };
            let event = EventSuggestion {
                title,
                start: at(start, hour),
                end: at(start, hour + 1),
                location: (id == "m:w2").then(|| "Room 2".to_owned()),
                attendees: Vec::new(),
                engine,
                model,
            };
            (None, Some(event), reason)
        }
        ActionForm::Task => {
            let (title, reason) = match id {
                "m:w1" => ("Look at the travel budget", Some("Jonas asks for it before Thursday.")),
                "m:w2" => ("Give feedback on the sidebar drafts", Some("Lena brings the drafts on Thursday.")),
                _ => ("", None),
            };
            let known = !title.is_empty();
            let task = TaskSuggestion {
                title: if known { title.to_owned() } else { subject(&mail.summary) },
                notes: None,
                due: known.then_some(EventTime::Date(thursday)),
                list: known.then(|| tr("Work").to_owned()),
                engine,
                model,
            };
            (Some(task), None, reason)
        }
    };
    Suggestion { kind: kind.to_owned(), state: SuggestionState::Ready, task, event, reason: reason.map(str::to_owned) }
}

// ----- Saving attachments (task M12.6, issue #290) --------------------------------------------

/// One way to open or save attachments (task M12.6): what a click on an attachment's name or on
/// "Save all" does by the setting `mail_attachments.click` ([`click_act`], [`all_act`]), and every
/// entry of their menus ([`file_menu`]). The window carries it out (`Message::FileAct`); every save is
/// one `mail.save_attachments`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FileAct {
    /// Fetch the attachment and open it with the system ([`open_attachment`]); one attachment only.
    Open,
    /// Save to the Downloads folder (`to: downloads`).
    Downloads,
    /// Ask where first: the system's save dialog for one attachment (`to: file`), its folder dialog
    /// for all of them (`to: folder`). Cancelled, nothing is sent.
    Choose,
    /// Save to the save target with this id (`to: {"target": id}`).
    Target(String),
}

/// What a click on the name of the attachment `part` does (task M12.6) with the setting `click` and
/// the mail's plans `saving` (`None` while they load or when they could not be loaded): Open, Save to
/// Downloads and Save as… as set; a target while `saving` lists it – one that is gone opens –, and
/// without plans the target all the same: the core knows its targets and answers for one that is
/// gone, where opening instead would do something else unasked. "Suggested target, else open" the
/// plan's `sure` target – one whose conditions hold without a category the model only guessed
/// (decision 4 of issue #290) –, else it opens.
pub fn click_act(click: &AttachmentClick, saving: Option<&SaveTargets>, part: &str) -> FileAct {
    match click {
        AttachmentClick::Open => FileAct::Open,
        AttachmentClick::Downloads => FileAct::Downloads,
        AttachmentClick::SaveAs => FileAct::Choose,
        AttachmentClick::Target(id) => set_target(saving, id, FileAct::Open),
        AttachmentClick::Suggested => saving
            .and_then(|saving| saving.plan(part)?.sure.as_deref())
            .and_then(|id| listed(saving, id))
            .unwrap_or(FileAct::Open),
    }
}

/// What a click on "Save all" does (task M12.6): Open and "Suggested target, else open" save to
/// Downloads – there is nothing to open for several files, and each file has its own suggestion –,
/// Save as… asks for a folder, a target saves there while `saving` lists it or without plans (as in
/// [`click_act`]), one that is gone to Downloads.
pub fn all_act(click: &AttachmentClick, saving: Option<&SaveTargets>) -> FileAct {
    match click {
        AttachmentClick::Open | AttachmentClick::Suggested | AttachmentClick::Downloads => FileAct::Downloads,
        AttachmentClick::SaveAs => FileAct::Choose,
        AttachmentClick::Target(id) => set_target(saving, id, FileAct::Downloads),
    }
}

/// The target `id` of the setting: while `saving` lists it, `gone` when it lists it no longer, and
/// the target unchecked without plans – the core says when it is gone.
fn set_target(saving: Option<&SaveTargets>, id: &str, gone: FileAct) -> FileAct {
    match saving {
        Some(_) => listed(saving, id).unwrap_or(gone),
        None => FileAct::Target(id.to_owned()),
    }
}

/// [`FileAct::Target`] for the target `id` while `saving` lists it.
fn listed(saving: Option<&SaveTargets>, id: &str) -> Option<FileAct> {
    saving?.target(id).map(|target| FileAct::Target(target.id.clone()))
}

/// The words of `act` – for "Save all" (`all`) or one attachment: "Open", "Save to Downloads" / "Save
/// all to Downloads", "Save as…" / "Save all to folder…", "Save to Invoices" with the target's name
/// from `saving` ("Save to Unknown target" for one it does not list: the setting's target while the
/// plans are not in, [`click_act`]).
pub fn act_words(act: &FileAct, saving: Option<&SaveTargets>, all: bool) -> String {
    match (act, all) {
        (FileAct::Open, _) => tr("Open").to_owned(),
        (FileAct::Downloads, false) => tr("Save to Downloads").to_owned(),
        (FileAct::Downloads, true) => tr("Save all to Downloads").to_owned(),
        (FileAct::Choose, false) => tr("Save as…").to_owned(),
        (FileAct::Choose, true) => tr("Save all to folder…").to_owned(),
        (FileAct::Target(id), _) => {
            let name = saving.and_then(|saving| saving.target(id)).map(|target| list::one_line(&target.spec.name));
            trf("Save to {target}", &[("target", &name.unwrap_or_else(|| tr("Unknown target").to_owned()))])
        }
    }
}

/// "Invoices › 2026 › 03": the target and the subfolders the attachment `part` would go to in it, as
/// its plan in `saving` says – the menu's detail and the hint after saving. The target's name alone
/// without a plan (`part` `None`: "Save all", each file by its own date).
pub fn place_words(saving: &SaveTargets, target: &str, part: Option<&str>) -> String {
    let place =
        part.and_then(|part| saving.plan(part)).and_then(|plan| plan.places.iter().find(|p| p.target == target));
    target_words(saving, target, place)
}

/// "Invoices › 2026 › 03": the target `target` and the subfolders of `place` in it; the target's name
/// alone without a place.
fn target_words(saving: &SaveTargets, target: &str, place: Option<&PlannedPlace>) -> String {
    let name =
        saving.target(target).map_or_else(|| tr("Unknown target").to_owned(), |found| list::one_line(&found.spec.name));
    match place {
        Some(place) => std::iter::once(name)
            .chain(place.folders.iter().map(|folder| list::one_line(folder)))
            .collect::<Vec<_>>()
            .join(" › "),
        None => name,
    }
}

/// Whether "Suggested" at the target carries the AI's sparkles (decision 7 of issue #290's plan): its
/// suggestion rests on a category the model guessed – the target asks for categories and the mail's
/// `category` is a guess. A suggestion by sender or file type is no AI and has none.
fn suggested_by_model(target: &torro_mail::SaveTarget, category: Option<MailCategory>) -> bool {
    !target.spec.suggest.categories.is_empty() && category.is_some_and(MailCategory::is_suggestion)
}

/// What the menu of an attachment's triangle or of "Save all ▾" shows (task M12.6, [`file_menu`]).
#[derive(Debug, Clone, Copy)]
pub struct FileMenu<'a> {
    /// The message's id.
    pub id: &'a str,
    /// The attachment's part; `None` for "Save all".
    pub part: Option<&'a str>,
    /// The save targets and plans of the mail; `None` while they load or when they failed.
    pub saving: Option<&'a SaveTargets>,
    /// What a click on the attachment's name does: its entry carries "Click".
    pub click: &'a AttachmentClick,
    /// The mail's category, for the sparkles of "Suggested".
    pub category: Option<MailCategory>,
}

/// The sections of the menu of an attachment or of "Save all" (task M12.6, design A):
///
/// 1. Open (`ArrowUpRight`, one attachment only), Save to Downloads (`Download`) and Save as…
///    (`Save`) – for all of them "Save all to Downloads" and "Save all to folder…";
/// 2. "Save to": the save targets (`Folder`), those suggested for the attachment first in the plan's
///    order, the others in the person's; for one attachment with where it would go as detail
///    ([`place_words`]) and "Suggested" – with the sparkles where it rests on a guessed category –,
///    for all of them "by each file's date";
/// 3. "Manage save targets" ([`Message::ManageSaveTargets`]).
///
/// The entry a click on the attachment's name does ([`click_act`]) carries "Click"; "Save all" has
/// none. Every entry sends [`Message::FileAct`] for the attachment, or for all with `part` `None`.
/// Without targets – none set up, or still loading – section 2 is left out.
pub fn file_menu<'a>(menu: FileMenu<'_>) -> Vec<MenuSection<'a, Message>> {
    let all = menu.part.is_none();
    let click = menu.part.map(|part| click_act(menu.click, menu.saving, part));
    let entry = |icon: Icon, act: FileAct| {
        let words = act_words(&act, menu.saving, all);
        let clicked = click.as_ref() == Some(&act);
        let item = MenuItem::new(icon, words, Message::FileAct(menu.id.to_owned(), menu.part.map(str::to_owned), act));
        if clicked { item.tag(tr("Click"), false) } else { item }
    };
    let mut ways = Vec::new();
    if !all {
        ways.push(entry(Icon::ArrowUpRight, FileAct::Open));
    }
    ways.push(entry(Icon::Download, FileAct::Downloads));
    ways.push(entry(Icon::Save, FileAct::Choose));
    let mut sections = vec![MenuSection::new(ways)];
    if let Some(saving) = menu.saving.filter(|saving| !saving.targets.is_empty()) {
        let plan = menu.part.and_then(|part| saving.plan(part));
        let suggested: Vec<&str> =
            plan.map(|plan| plan.suggested.iter().map(String::as_str).collect()).unwrap_or_default();
        let mut targets: Vec<&torro_mail::SaveTarget> = suggested.iter().filter_map(|id| saving.target(id)).collect();
        targets.extend(saving.targets.iter().filter(|target| !suggested.contains(&target.id.as_str())));
        let items = targets
            .into_iter()
            .map(|target| {
                let act = FileAct::Target(target.id.clone());
                let detail = match menu.part {
                    Some(part) => place_words(saving, &target.id, Some(part)),
                    None => tr("by each file's date").to_owned(),
                };
                let clicked = click.as_ref() == Some(&act);
                let message = Message::FileAct(menu.id.to_owned(), menu.part.map(str::to_owned), act);
                let mut item = MenuItem::new(Icon::Folder, list::one_line(&target.spec.name), message).detail(detail);
                if suggested.contains(&target.id.as_str()) {
                    item = item.tag(tr("Suggested"), suggested_by_model(target, menu.category));
                }
                if clicked { item.tag(tr("Click"), false) } else { item }
            })
            .collect();
        sections.push(MenuSection::titled(tr("Save to"), items));
    }
    let manage = MenuItem::new(torro_gui::shell::SETTINGS_ICON, tr("Manage save targets"), Message::ManageSaveTargets);
    sections.push(MenuSection::new(vec![manage]));
    sections
}

/// The menu card of [`file_menu`]'s `sections`, `width` wide and at most `tallest` high – it scrolls
/// beyond: the card of `widgets::menu`, wider, so the path and the two words of an entry stay
/// readable (`widgets::menu_width` cut "Invoices › 2026 › 03" beside "Suggested" and "Click"). With
/// opt-in, action-scoped `feedback` (paths, suggestions and anchors stay put) and the entry at `lit`
/// (counted across the sections) drawn as under the hover: where the keys of the context menu's
/// submenu stand (issue #906).
pub fn file_menu_card_lit<'a>(
    sections: Vec<MenuSection<'a, Message>>,
    width: f32,
    tallest: f32,
    feedback: impl Fn(&Message) -> Option<widgets::MenuFeedback>,
    lit: Option<usize>,
) -> Element<'a, Message> {
    let mut list = column![];
    let mut entry = 0;
    for (at, section) in sections.into_iter().enumerate() {
        if at > 0 {
            list = list.push(crate::app::menu_line());
        }
        if let Some(title) = section.title {
            let title = typo::text(typo::caption(), title).style(theme::text_3).wrapping(Wrapping::WordOrGlyph);
            list = list.push(container(title).width(Fill).padding(style::ITEM_PADDING));
        }
        for item in section.items {
            let state = feedback(&item.on_press);
            list = list.push(widgets::menu_item_lit(item, state, lit == Some(entry)));
            entry += 1;
        }
    }
    let body = scrollable(list).height(iced::Length::Shrink).width(Fill);
    container(container(body).max_height(tallest))
        .width(width)
        .padding(style::MENU_INSET)
        .style(style::container::menu)
        .into()
}

/// What the hint says after `mail.save_attachments` answered `saved` (task M12.6) for a save to
/// `place` – the words of where ("Downloads", "Invoices › 2026 › 03", a folder's name): one file
/// "Saved to {where}", several "{n} attachments saved to {where}"; when some failed "{n} saved,
/// {name} failed" with the names of those. A file found there already with the same content counts as
/// saved: it is there.
pub fn saved_text(saved: &SavedAttachments, place: &str) -> String {
    let there = saved.saved.len() + saved.skipped.len();
    if !saved.failed.is_empty() {
        let names: Vec<String> = saved.failed.iter().map(|failed| list::one_line(&failed.name)).collect();
        return trf("{n} saved, {name} failed", &[("n", &there), ("name", &names.join(", "))]);
    }
    match there {
        1 => trf("Saved to {where}", &[("where", &place)]),
        n => trf("{n} attachments saved to {where}", &[("n", &n), ("where", &place)]),
    }
}

/// The folder "Show in folder" opens after a save (task M12.6): the one of the first file saved –
/// or found there with the same content –, as `open_attachment` opens the folder of a file that could
/// run programs. `None` when nothing lies anywhere.
pub fn saved_folder(saved: &SavedAttachments) -> Option<PathBuf> {
    let first = saved.saved.first().or_else(|| saved.skipped.first())?;
    Path::new(&first.path).parent().map(Path::to_path_buf)
}

/// Opens `folder` in the system's file manager ("Show in folder", task M12.6).
pub async fn show_folder(folder: PathBuf) -> Result<(), String> {
    start(opener(&folder))
}

/// The words of where a save to `to` goes, for its hint ([`saved_text`]), taken when it is sent – the
/// person may open another mail before the answer: "Downloads", the target with the subfolders of the
/// attachment `part` ([`place_words`]; for all of them the target alone), the name of the folder
/// chosen, or of the file's folder for "Save as…". `None` for a target `saving` does not list (no
/// plans yet): the hint then names the folder the file went to ([`saved_place`]).
pub fn save_place(to: &SaveTo, saving: Option<&SaveTargets>, part: Option<&str>) -> Option<String> {
    let named = |path: &Path| path.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
    match to {
        SaveTo::Downloads => Some(tr("Downloads").to_owned()),
        SaveTo::Target(id) => {
            saving.filter(|saving| saving.target(id).is_some()).map(|saving| place_words(saving, id, part))
        }
        SaveTo::File(file) => Some(Path::new(file).parent().map(named).unwrap_or_default()),
        SaveTo::Folder(folder) => Some(named(Path::new(folder))),
    }
}

/// The words of where a save went for its hint: `place` as [`save_place`] took it, else the name of
/// the folder the first file went to ([`saved_folder`]).
pub fn saved_place(place: Option<String>, saved: &SavedAttachments) -> String {
    place
        .or_else(|| saved_folder(saved)?.file_name().map(|name| name.to_string_lossy().into_owned()))
        .unwrap_or_default()
}

/// The name the save dialog of "Save as…" starts with (task M12.6): the plan's cleaned name, else the
/// attachment's own, else "attachment".
pub fn dialog_name(saving: Option<&SaveTargets>, file: &AttachmentInfo) -> String {
    match saving.and_then(|saving| saving.plan(&file.part)) {
        Some(plan) => plan.file_name.clone(),
        None => file
            .filename
            .as_deref()
            .map(torro_mail::save_target::clean_segment)
            .filter(|name| !name.is_empty())
            .unwrap_or_else(|| "attachment".to_owned()),
    }
}

// ----- Saving the mail as PDF or picture (issue #501) -----------------------------------------

/// "Invoices › 2026 › 03": where the mail saved as `format` would go in the target `target`, as the
/// plan in `saving` says; the target's name alone without one.
pub fn export_place_words(saving: &SaveTargets, target: &str, format: ExportFormat) -> String {
    let place = saving.export(format).and_then(|plan| plan.places.iter().find(|place| place.target == target));
    target_words(saving, target, place)
}

/// What the menu of "Save as PDF" or "Save as image" shows ([`export_menu`]).
#[derive(Debug, Clone, Copy)]
pub struct ExportMenu<'a> {
    /// The message's id.
    pub id: &'a str,
    pub format: ExportFormat,
    /// The save targets and plans of the mail; `None` while they load or when they failed.
    pub saving: Option<&'a SaveTargets>,
    /// The mail's category, for the sparkles of "Suggested".
    pub category: Option<MailCategory>,
}

/// The sections of the menu of "Save as PDF" or "Save as image" (issue #501), as an attachment's
/// ([`file_menu`]) without Open and without "Click":
///
/// 1. titled with the format ("Save as PDF", "Save as image"): Save to Downloads (`Download`) and
///    Save as… (`Save`);
/// 2. "Save to": the save targets (`Folder`), those suggested for the format first, each with where
///    the file would go ([`export_place_words`]) and "Suggested";
/// 3. "Manage save targets".
///
/// Every entry sends [`Message::SaveMail`]. Without targets – none set up, or still loading – section
/// 2 is left out.
pub fn export_menu<'a>(menu: ExportMenu<'_>) -> Vec<MenuSection<'a, Message>> {
    let send = |act: FileAct| Message::SaveMail(menu.id.to_owned(), menu.format, act);
    let entry = |icon: Icon, act: FileAct| MenuItem::new(icon, act_words(&act, menu.saving, false), send(act));
    let title = match menu.format {
        ExportFormat::Pdf => tr("Save as PDF"),
        ExportFormat::Png => tr("Save as image"),
        ExportFormat::Eml => tr("Save as EML"),
    };
    let ways = vec![entry(Icon::Download, FileAct::Downloads), entry(Icon::Save, FileAct::Choose)];
    let mut sections = vec![MenuSection::titled(title, ways)];
    if let Some(saving) = menu.saving.filter(|saving| !saving.targets.is_empty()) {
        let suggested: Vec<&str> = saving
            .export(menu.format)
            .map(|plan| plan.suggested.iter().map(String::as_str).collect())
            .unwrap_or_default();
        let mut targets: Vec<&torro_mail::SaveTarget> = suggested.iter().filter_map(|id| saving.target(id)).collect();
        targets.extend(saving.targets.iter().filter(|target| !suggested.contains(&target.id.as_str())));
        let items = targets
            .into_iter()
            .map(|target| {
                let detail = export_place_words(saving, &target.id, menu.format);
                let message = send(FileAct::Target(target.id.clone()));
                let item = MenuItem::new(Icon::Folder, list::one_line(&target.spec.name), message).detail(detail);
                match suggested.contains(&target.id.as_str()) {
                    true => item.tag(tr("Suggested"), suggested_by_model(target, menu.category)),
                    false => item,
                }
            })
            .collect();
        sections.push(MenuSection::titled(tr("Save to"), items));
    }
    let manage = MenuItem::new(torro_gui::shell::SETTINGS_ICON, tr("Manage save targets"), Message::ManageSaveTargets);
    sections.push(MenuSection::new(vec![manage]));
    sections
}

/// The words of where saving the mail as `format` to `to` goes, for its hint, taken when it is sent:
/// "Downloads", the target with its subfolders ([`export_place_words`]), the name of the folder chosen
/// (`to: folder`) or of the file's folder ("Save as…"). `None` for a target `saving` does not list:
/// the hint then names the folder the file went to ([`saved_mail_place`]).
pub fn save_mail_place(to: &SaveTo, saving: Option<&SaveTargets>, format: ExportFormat) -> Option<String> {
    match to {
        SaveTo::Target(id) => {
            saving.filter(|saving| saving.target(id).is_some()).map(|saving| export_place_words(saving, id, format))
        }
        other => save_place(other, None, None),
    }
}

/// The words of where the mail went for its hint: `place` as [`save_mail_place`] took it, else the
/// name of the folder the file lies in.
pub fn saved_mail_place(place: Option<String>, saved: &SavedMail) -> String {
    place
        .or_else(|| Path::new(&saved.path).parent()?.file_name().map(|name| name.to_string_lossy().into_owned()))
        .unwrap_or_default()
}

/// What the hint says after `mail.save_message_as` answered (issue #501): "Saved to {where}", and when
/// the mail was too long for the file that its end is cut off.
pub fn saved_mail_text(saved: &SavedMail, place: &str) -> String {
    match saved.shortened {
        false => trf("Saved to {where}", &[("where", &place)]),
        true => trf("Saved to {where}, shortened: the mail is too long", &[("where", &place)]),
    }
}

/// The name the save dialog of "Save as…" starts with for the mail `summary` as `format`: the plan's,
/// else made as the core makes it – "<YYYY-MM-DD> <subject>.<ext>" ([`export_file_name`]) –, "Mail"
/// without the mail's headers.
pub fn export_dialog_name(
    saving: Option<&SaveTargets>,
    format: ExportFormat,
    summary: Option<&MessageSummary>,
) -> String {
    match (saving.and_then(|saving| saving.export(format)), summary) {
        (Some(plan), _) => plan.file_name.clone(),
        (None, Some(summary)) => export_file_name(summary, format),
        (None, None) => format!("{}.{}", tr("Mail"), format.extension()),
    }
}

/// The subject as a file name takes it, as the core cuts it: one line, at most 60 characters, "Mail"
/// for none.
fn export_subject(subject: &str) -> String {
    let one_line: String = subject.split_whitespace().collect::<Vec<_>>().join(" ");
    let short: String = one_line.chars().take(60).collect();
    match short.trim() {
        "" => tr("Mail").to_owned(),
        short => short.to_owned(),
    }
}

/// "<YYYY-MM-DD> <subject>.<ext>" for the mail `summary` as `format`, by its day on this computer's
/// clock, cleaned as the core cleans it (`export_plan` in the core's `mail/save.rs`).
fn export_file_name(summary: &MessageSummary, format: ExportFormat) -> String {
    let day = summary.date.with_timezone(&Local).format("%Y-%m-%d");
    let name = format!("{day} {}.{}", export_subject(&summary.subject), format.extension());
    torro_mail::save_target::clean_file_name(&name)
}

/// The demo's plans of `mail` itself in `targets` (issue #501), made as the core makes them
/// (`export_plan` in the core's `mail/save.rs`): "<date> <subject>.<ext>", the subject for `{name}`.
fn demo_exports(mail: &Mail, targets: &[torro_mail::SaveTarget]) -> Vec<ExportPlan> {
    let summary = &mail.summary;
    let months: [String; 12] = std::array::from_fn(|at| datetime::month_name(at as u32 + 1).to_owned());
    let sender = summary.from.as_ref();
    let subject = export_subject(&summary.subject);
    let day = summary.date.with_timezone(&Local);
    ExportFormat::ALL
        .iter()
        .map(|&format| {
            let ext = format.extension();
            let facts = torro_mail::FileFacts {
                mail_date: day.date_naive(),
                file_name: Some(format!("{subject}.{ext}")),
                content_type: format.content_type().to_owned(),
                sender_name: sender.and_then(|from| from.name.clone()),
                sender_address: sender.map(|from| from.address.clone()).unwrap_or_default(),
                account: address(&summary.account).to_owned(),
                subject: summary.subject.clone(),
                month_names: months.clone(),
            };
            let kind = match format {
                ExportFormat::Pdf => Some(torro_mail::FileKind::Pdf),
                ExportFormat::Png => Some(torro_mail::FileKind::Image),
                ExportFormat::Eml => None,
            };
            let file_name = export_file_name(summary, format);
            let mut plan = ExportPlan { format, file_name, places: Vec::new(), suggested: Vec::new() };
            for target in targets {
                if let Ok(resolved) = torro_mail::save_target::resolve(&target.spec, &facts) {
                    let (folders, file) = (resolved.folders, resolved.file);
                    plan.places.push(PlannedPlace { target: target.id.clone(), folders, file });
                }
                let suggest = &target.spec.suggest;
                if torro_mail::save_target::suggestion(suggest, summary.category, kind, &facts.sender_address).is_some()
                {
                    plan.suggested.push(target.id.clone());
                }
            }
            plan
        })
        .collect()
}

/// What the demo answers to `mail.save_message_as` (issue #501): where the core would have put the
/// file, without drawing or writing one. [`InboxError::NotFound`] for an unknown target.
fn demo_saved_mail(mail: &Mail, format: ExportFormat, to: &SaveTo) -> Result<SavedMail, InboxError> {
    let targets = torro_inbox::demo::save_targets();
    let plans = demo_exports(mail, &targets);
    let plan = plans.iter().find(|plan| plan.format == format).ok_or(InboxError::NotFound)?;
    let path = match to {
        SaveTo::Downloads => Path::new(torro_inbox::demo::DEMO_DOWNLOADS).join(&plan.file_name),
        SaveTo::File(file) => PathBuf::from(file),
        SaveTo::Folder(folder) => Path::new(folder).join(&plan.file_name),
        SaveTo::Target(id) => {
            let target = targets.iter().find(|target| target.id == *id).ok_or(InboxError::NotFound)?;
            let place = plan.places.iter().find(|place| place.target == *id).ok_or(InboxError::NotFound)?;
            place
                .folders
                .iter()
                .fold(PathBuf::from(&target.spec.folder), |path, folder| path.join(folder))
                .join(&place.file)
        }
    };
    Ok(SavedMail { path: path.to_string_lossy().into_owned(), ..SavedMail::default() })
}

/// The demo's plans of `mail`'s attachments in `targets` (issue #290), made as the core makes them
/// (`plan` in the core's `mail/save.rs`): the facts of the mail – its local day, sender, subject, the
/// account's address –, a place in each target whose schemes resolve, the targets suggested in their
/// order and the first sure one.
fn demo_plans(mail: &Mail, targets: &[torro_mail::SaveTarget]) -> Vec<AttachmentPlan> {
    let summary = &mail.summary;
    let months: [String; 12] = std::array::from_fn(|at| datetime::month_name(at as u32 + 1).to_owned());
    let sender = summary.from.as_ref();
    mail.attachments
        .iter()
        .filter(|file| !file.inline)
        .map(|file| {
            let facts = torro_mail::FileFacts {
                mail_date: summary.date.with_timezone(&Local).date_naive(),
                file_name: file.filename.clone(),
                content_type: file.content_type.clone(),
                sender_name: sender.and_then(|from| from.name.clone()),
                sender_address: sender.map(|from| from.address.clone()).unwrap_or_default(),
                account: address(&summary.account).to_owned(),
                subject: summary.subject.clone(),
                month_names: months.clone(),
            };
            let kind = torro_mail::FileKind::of(&file.content_type, file.filename.as_deref());
            let mut plan = AttachmentPlan {
                part: file.part.clone(),
                file_name: dialog_name(None, file),
                places: Vec::new(),
                suggested: Vec::new(),
                sure: None,
            };
            for target in targets {
                if let Ok(resolved) = torro_mail::save_target::resolve(&target.spec, &facts) {
                    let (folders, file) = (resolved.folders, resolved.file);
                    plan.places.push(PlannedPlace { target: target.id.clone(), folders, file });
                }
                let found = torro_mail::save_target::suggestion(
                    &target.spec.suggest,
                    summary.category,
                    kind,
                    &facts.sender_address,
                );
                if let Some(found) = found {
                    plan.suggested.push(target.id.clone());
                    if found.sure && plan.sure.is_none() {
                        plan.sure = Some(target.id.clone());
                    }
                }
            }
            plan
        })
        .collect()
}

/// What the demo answers to `mail.save_attachments` (issue #290): where the core would have put each
/// of `parts` of `mail` (none: every attachment that is not `inline`) for `to`, without writing a
/// file. [`InboxError::NotFound`] for an unknown part or target, [`InboxError::Other`] for "Save
/// as…" with more than one file, as the core answers.
fn demo_saved(mail: &Mail, parts: &[String], to: &SaveTo) -> Result<SavedAttachments, InboxError> {
    let targets = torro_inbox::demo::save_targets();
    let plans = demo_plans(mail, &targets);
    let wanted: Vec<&AttachmentPlan> = if parts.is_empty() {
        plans.iter().collect()
    } else {
        parts
            .iter()
            .map(|part| plans.iter().find(|plan| plan.part == *part).ok_or(InboxError::NotFound))
            .collect::<Result<_, _>>()?
    };
    if matches!(to, SaveTo::File(_)) && wanted.len() != 1 {
        return Err(InboxError::Other("one file at a time".to_owned()));
    }
    let mut saved = Vec::new();
    for plan in wanted {
        let path = match to {
            SaveTo::Downloads => Path::new(torro_inbox::demo::DEMO_DOWNLOADS).join(&plan.file_name),
            SaveTo::File(file) => PathBuf::from(file),
            SaveTo::Folder(folder) => Path::new(folder).join(&plan.file_name),
            SaveTo::Target(id) => {
                let target = targets.iter().find(|target| target.id == *id).ok_or(InboxError::NotFound)?;
                let place = plan.places.iter().find(|place| place.target == *id).ok_or(InboxError::NotFound)?;
                place
                    .folders
                    .iter()
                    .fold(PathBuf::from(&target.spec.folder), |path, folder| path.join(folder))
                    .join(&place.file)
            }
        };
        saved.push(SavedFile { part: plan.part.clone(), path: path.to_string_lossy().into_owned() });
    }
    Ok(SavedAttachments { saved, ..SavedAttachments::default() })
}

/// The hint after opening an attachment.
pub fn opened_text(opened: &Opened) -> String {
    match opened {
        Opened::File(path) => trf("Opened {file}", &[("file", &file_name(path))]),
        Opened::Folder(path) => {
            trf("{file} can run programs, so only its folder was opened.", &[("file", &file_name(path))])
        }
    }
}

fn file_name(path: &Path) -> String {
    path.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default()
}

// ----- "Focus & reply" (task E19.5) -------------------------------------------------------------

/// The id of the reply field of "Focus & reply" (task E19.5): the window puts the keyboard there
/// when a round starts, so the first reply can be typed at once.
pub const FOCUS_FIELD: &str = "focus-reply";

/// The id of the scrolling mail of "Focus & reply": the window scrolls it back to the top when
/// another mail shows.
pub const FOCUS_MAIL: &str = "focus-mail";

/// How many lines the reply field of "Focus & reply" shows empty, and how many it grows to before
/// it scrolls – never more than [`FIELD_SHARE`] of the page, so the mail above keeps its room.
const FIELD_LINES: f32 = 4.0;
const FIELD_MAX_LINES: f32 = 10.0;
const FIELD_SHARE: f32 = 0.4;

/// "Focus & reply" (task E19.5, decision 10 of E19): one round through the pile "Reply later", a
/// mail at a time with a field to answer it under the mail.
///
/// [`FocusReply::ids`] are the pile's mail as the view listed it when the round started, in its
/// order. A mail answered ([`FocusReply::answered`]) or taken off the pile
/// ([`FocusReply::take_current`]) leaves the round, so [`FocusReply::at`] then already points at the
/// next one; a skipped one stays on the pile and in the round ([`FocusReply::step`]), the arrows go
/// back to it. `at == ids.len()` is the end of the round: nothing left to reply to in it.
///
/// What is typed belongs to its mail: [`FocusReply::reply`] is the field of the mail shown, the
/// replies typed to the others wait until their mail shows again – skipping and ↑/↓ lose nothing.
/// While a reply is on its way ([`FocusReply::sending`]) nothing moves, so the answer always
/// belongs to the mail shown. [`FocusReply::keep`] and [`FocusReply::restore`] carry a round over
/// the hint "Reply discarded." and its undo.
#[derive(Debug, Clone, Default)]
pub struct FocusReply {
    /// The mail of the round (`m:…`), in the order of the pile when it started.
    pub ids: Vec<String>,
    /// The place of the mail shown in [`FocusReply::ids`]; `ids.len()` at the end.
    pub at: usize,
    /// What is typed into the field for the mail shown.
    pub reply: text_editor::Content,
    /// The steps back of that field (issue #992): Ctrl + Z there takes the text back. Only for the
    /// mail shown; another mail starts without.
    reply_steps: crate::app::TextBack,
    /// What was typed for the other mails of the round, by id; only replies with text.
    kept: HashMap<String, text_editor::Content>,
    /// The reply is on its way (`MailSource::send_reply`): "Sending…", the field and the buttons
    /// take nothing until the answer.
    pub sending: bool,
    /// Why the last send failed (the core's words); the text stays in the field to send again.
    pub error: Option<String>,
    /// When the reply now on its way went out, for the window's time limit (`App` gives up after
    /// `SEND_TIMEOUT`, fifth review of #315); `None` while nothing is on its way.
    pub sending_since: Option<std::time::Instant>,
    /// The number of the send on its way (the window counts its sends, review of PR #327): only its
    /// answer counts for the round; `None` while nothing is on its way.
    pub send: Option<u64>,
    /// The last send had no answer in time ([`FocusReply::give_up`]): under the field "No answer yet
    /// – check Sent before sending again.", the text stays.
    pub timed_out: bool,
    /// Every mail that was ever in the round – answered, taken off or skipped –, so the next page
    /// of the pile adds only mail the round has not had ([`FocusReply::extend`], decision of #315).
    seen: HashSet<String>,
    /// The pile may hold more than the round has: at its end the window loads the next page
    /// ([`FocusReply::wants_more`]); `false` once the pile had nothing new.
    pub more: bool,
    /// The next page is on its way; the end of the round shows loading until it is in.
    pub loading: bool,
    /// Why the next page could not be loaded; the end of the round says so with "Retry".
    pub load_error: Option<String>,
    /// How much mail lay on the pile when the round started (`count_in_pile`, the sidebar's number),
    /// less what left it since: the `{total}` of "{n} of {total}"; `None` when not known.
    pub total: Option<usize>,
    /// Which round this is, set by the window for every round it starts or brings back: the answer
    /// of a next page carries it and counts only for its own round (third review of #315).
    pub round: u64,
    /// The pile and since when of the mail the round loaded itself ([`FocusReply::extend`]), which the
    /// window lists nowhere: "Remove" and its undo find them here (third review of #315).
    piles: HashMap<String, (Option<MailPile>, Option<DateTime<Utc>>)>,
}

/// A round of "Focus & reply" as the undo of "Reply discarded." keeps it ([`FocusReply::keep`]):
/// its mail, the place and the text typed for each mail.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FocusKept {
    pub ids: Vec<String>,
    pub at: usize,
    /// The replies with text, by the id of their mail.
    pub texts: Vec<(String, String)>,
    /// Why the reply to the mail at `at` could not be sent, when the round comes back for it
    /// (a send that failed after its round was closed, second review of #315).
    pub error: Option<String>,
    /// Every mail the round had – the one on its way too –, so the round that comes back never takes
    /// one of them in again (third review of #315: no second send).
    pub seen: Vec<String>,
    /// The pile's number as the round counted it ([`FocusReply::total`]).
    pub total: Option<usize>,
    /// The piles of the mail the round loaded itself ([`FocusReply::pile_of`]).
    pub piles: Vec<(String, Option<MailPile>, Option<DateTime<Utc>>)>,
}

impl FocusReply {
    /// A round through `ids`, at the first, with an empty field.
    pub fn new(ids: Vec<String>) -> FocusReply {
        let seen = ids.iter().cloned().collect();
        FocusReply { ids, seen, ..FocusReply::default() }
    }

    /// A round through the pile (decision of #315): `ids` as loaded, `more` when the pile has
    /// further pages, `total` the pile's number when it is known.
    pub fn of_pile(ids: Vec<String>, more: bool, total: Option<usize>) -> FocusReply {
        FocusReply { more, total, ..FocusReply::new(ids) }
    }

    /// Whether the window should load the next page now: at the end of the round, with more on the
    /// pile, nothing on its way and no error waiting for "Retry".
    pub fn wants_more(&self) -> bool {
        self.current().is_none() && self.more && !self.loading && self.load_error.is_none()
    }

    /// The mail the round has had, for the next page ([`FocusReply::extend`]).
    pub fn seen(&self) -> &HashSet<String> {
        &self.seen
    }

    /// The next page is in: `found` – the pile's mail the round has not had yet, in the pile's order
    /// – go at the end of the round with their piles ([`FocusReply::pile_of`]), and the first of them
    /// shows when the round stood at its end; `more` says whether the pile has still further pages.
    pub fn extend(&mut self, found: Vec<MessageSummary>, more: bool) {
        let at_end = self.current().is_none();
        for message in found {
            if self.seen.insert(message.id.clone()) {
                self.piles.insert(message.id.clone(), (message.pile, message.pile_since));
                self.ids.push(message.id);
            }
        }
        self.more = more;
        self.loading = false;
        self.load_error = None;
        if at_end {
            self.arrive();
        }
    }

    /// The pile and since when of `id`, when the round loaded it itself ([`FocusReply::extend`]);
    /// `None` for mail the window lists.
    pub fn pile_of(&self, id: &str) -> Option<(Option<MailPile>, Option<DateTime<Utc>>)> {
        self.piles.get(id).copied()
    }

    /// `id` now lies on `pile` since `since`, where the round keeps its pile.
    pub fn set_pile(&mut self, id: &str, pile: Option<MailPile>, since: Option<DateTime<Utc>>) {
        if let Some(held) = self.piles.get_mut(id) {
            *held = (pile, since);
        }
    }

    /// The mail shown; `None` at the end of the round.
    pub fn current(&self) -> Option<&str> {
        self.ids.get(self.at).map(String::as_str)
    }

    /// "{n} of {total}" of the mail shown, from 1; `None` at the end. The total is the pile's, as far
    /// as it is known – never less than the round holds.
    pub fn position(&self) -> Option<(usize, usize)> {
        let total = self.total.unwrap_or(0).max(self.ids.len());
        self.current().map(|_| (self.at + 1, total))
    }

    /// One mail less on the pile, for the total.
    fn left_pile(&mut self) {
        self.total = self.total.map(|total| total.saturating_sub(1));
    }

    /// Whether [`FocusReply::step`] can go that way: forward from every mail – after the last one to
    /// the end –, back from any place after the first, also from the end. Never while sending.
    pub fn can_step(&self, forward: bool) -> bool {
        match (self.sending, forward) {
            (true, _) => false,
            (false, true) => self.at < self.ids.len(),
            (false, false) => self.at > 0 && !self.ids.is_empty(),
        }
    }

    /// The next (`forward`: "Skip", ↓, `j`) or the previous mail; `false` when it could not go there
    /// ([`FocusReply::can_step`]). The mail left stays on the pile with what was typed for it; the
    /// field shows what was typed for the next one, empty at first.
    pub fn step(&mut self, forward: bool) -> bool {
        if !self.can_step(forward) {
            return false;
        }
        self.leave();
        self.at = if forward { self.at + 1 } else { (self.at - 1).min(self.ids.len() - 1) };
        self.arrive();
        true
    }

    /// "Remove from Reply later": the mail shown leaves the round with what was typed for it, the
    /// next one shows; its id for the window to take it off the pile. `None` at the end and while
    /// sending.
    ///
    /// Returns the mail's id and what was typed for it, so its undo can put both back
    /// ([`FocusReply::put_back`], second review of #315).
    pub fn take_current(&mut self) -> Option<(String, String)> {
        if self.sending || self.current().is_none() {
            return None;
        }
        let text = self.reply.text();
        let id = self.ids.remove(self.at);
        self.left_pile();
        self.arrive();
        Some((id, text))
    }

    /// The undo of "Remove from Reply later": `id` back into the round at `place` (as far as the
    /// round still reaches), shown, with `text` in its field, back on "Reply later" since `since`
    /// ([`FocusReply::pile_of`], fourth review of #315). Nothing while sending.
    pub fn put_back(&mut self, id: String, place: usize, text: &str, since: Option<DateTime<Utc>>) {
        if self.sending || self.ids.contains(&id) {
            return;
        }
        self.leave();
        let place = place.min(self.ids.len());
        self.seen.insert(id.clone());
        self.piles.insert(id.clone(), (Some(MailPile::ReplyLater), since));
        self.total = self.total.map(|total| total + 1);
        self.ids.insert(place, id);
        self.at = place;
        self.reply = text_editor::Content::with_text(text);
        self.reply_steps = crate::app::TextBack::default();
        self.error = None;
    }

    /// The reply to `id` was sent: it leaves the round, and the mail after it shows with its own
    /// field. Only for the mail shown, the one whose reply is on its way (fourth review of #315: the
    /// round stays while it is, `App::close_focus`); any other id changes nothing.
    pub fn answered(&mut self, id: &str) {
        if self.current() != Some(id) {
            return;
        }
        self.sending = false;
        self.sending_since = None;
        self.send = None;
        self.ids.remove(self.at);
        self.kept.remove(id);
        self.left_pile();
        self.arrive();
    }

    /// The reply to `id` could not be sent, for `why`: it stays in the field, "Send" tries again.
    /// Only for the mail shown, as [`FocusReply::answered`].
    pub fn failed(&mut self, id: &str, why: String) {
        if self.current() != Some(id) {
            return;
        }
        self.sending = false;
        self.sending_since = None;
        self.send = None;
        self.error = Some(why);
    }

    /// The reply on its way had no answer in time (fifth review of #315): the round lets go – nothing
    /// on its way, the text stays in the field, a note says to look in Sent before sending again.
    /// Nothing while nothing is on its way.
    pub fn give_up(&mut self) {
        if !self.sending {
            return;
        }
        self.sending = false;
        self.sending_since = None;
        self.send = None;
        self.timed_out = true;
        self.error = None;
    }

    /// Whether "Send" goes: a mail shown, something typed, nothing on its way.
    pub fn can_send(&self) -> bool {
        !self.sending && self.current().is_some() && !self.reply.text().trim().is_empty()
    }

    /// Whether anything typed would be lost with the round: the field or a reply kept for another mail.
    pub fn has_text(&self) -> bool {
        !self.keep().texts.is_empty()
    }

    /// The round as the undo of "Reply discarded." keeps it: mail, place, every reply with text, what
    /// it had, its count and its piles. A round is never left while a reply is on its way (fourth
    /// review of #315), so nothing kept is on its way.
    pub fn keep(&self) -> FocusKept {
        let shown = self.current().map(|id| (id.to_owned(), self.reply.text()));
        let kept = self.kept.iter().map(|(id, reply)| (id.clone(), reply.text()));
        let mut texts: Vec<(String, String)> =
            shown.into_iter().chain(kept).filter(|(_, text)| !text.trim().is_empty()).collect();
        texts.sort();
        let ids = self.ids.clone();
        let mut seen: Vec<String> = self.seen.iter().cloned().collect();
        seen.sort();
        let mut piles: Vec<_> = self.piles.iter().map(|(id, (pile, since))| (id.clone(), *pile, *since)).collect();
        piles.sort_by(|a, b| a.0.cmp(&b.0));
        FocusKept { ids, at: self.at, texts, error: None, seen, total: self.total, piles }
    }

    /// The round `kept` back, at its place with its replies, its count, the piles it loaded and the
    /// error it came back for; nothing on its way. What lies on the pile beyond it shows up again at
    /// its end (`more`) – never mail it had before (third review of #315).
    pub fn restore(kept: FocusKept) -> FocusReply {
        let kept_texts = kept.texts.into_iter().map(|(id, text)| (id, text_editor::Content::with_text(&text)));
        let piles = kept.piles.into_iter().map(|(id, pile, since)| (id, (pile, since))).collect();
        let mut focus = FocusReply {
            at: kept.at,
            kept: kept_texts.collect(),
            more: true,
            total: kept.total,
            piles,
            ..FocusReply::new(kept.ids)
        };
        focus.seen.extend(kept.seen);
        focus.at = focus.at.min(focus.ids.len());
        focus.arrive();
        focus.error = kept.error;
        focus
    }

    /// Keeps what was typed for the mail shown before another one shows.
    fn leave(&mut self) {
        let reply = std::mem::take(&mut self.reply);
        if let Some(id) = self.current().map(str::to_owned)
            && !reply.text().trim().is_empty()
        {
            self.kept.insert(id, reply);
        }
    }

    /// Performs `action` in the reply field at `now`; a change of its text is a step Ctrl + Z can take
    /// back (issue #992, [`FocusReply::reply_back`]).
    pub fn edit(&mut self, action: text_editor::Action, now: std::time::Instant) {
        if action.is_edit() {
            self.reply_steps.note(&self.reply.text(), now);
        }
        self.reply.perform(action);
    }

    /// Ctrl + Z in the reply field (issue #992): the text a step back, the cursor at its end. Nothing
    /// without a step.
    pub fn reply_back(&mut self) {
        if let Some(text) = self.reply_steps.back() {
            self.reply = text_editor::Content::with_text(&text);
            self.reply.perform(text_editor::Action::Move(text_editor::Motion::DocumentEnd));
        }
    }

    /// The field of the mail now shown: what was typed for it, else empty; no error of another mail.
    fn arrive(&mut self) {
        let id = self.current().map(str::to_owned);
        self.reply = id.and_then(|id| self.kept.remove(&id)).unwrap_or_default();
        self.reply_steps = crate::app::TextBack::default();
        self.error = None;
        self.timed_out = false;
    }
}

/// What [`focus_page`] draws.
#[derive(Debug, Clone)]
pub struct FocusPage<'a> {
    /// The round.
    pub focus: &'a FocusReply,
    /// The mail shown, as the reader reads it (`App::reading`): its head while the whole of it loads,
    /// then its text or HTML. `None` while the window holds none yet.
    pub reading: Option<Reading<'a>>,
    /// A narrow window: the page's padding at the sides instead of the reading padding, which would
    /// leave the mail a strip there.
    pub narrow: bool,
}

/// "Focus & reply" (task E19.5) in place of list and reader, in every layout from narrow to wide
/// alike: in the reading column ([`size::reading_max`], at the left under the header as the reader's
/// mail stands)
///
/// 1. scrolling, the mail as the reader shows it: its head ([`head`]: subject, sender, invitation,
///    task), a line and its text or HTML ([`letter`]);
/// 2. fixed under a line from edge to edge, so it is at hand however long the mail is: the field
///    ("Write a reply…", the shortcut "send" of the compose window sends, Escape leaves the field),
///    why the last send failed, and the row Send (primary; "Sending…" while on its way) · Skip
///    (secondary) · Remove from Reply later (ghost; only its icon when the words do not fit) · at
///    the right the compose window for this reply ("Open in compose window": Cc, attachments,
///    format).
///
/// No action rail: the round does one thing. At the end of what is loaded the page shows loading
/// while the next page of the pile comes (or its error with "Retry", decision of #315); at the end
/// of the round it says "Nothing left
/// to reply to." with the way back ([`focus_done`]).
pub fn focus_page<'a>(page: FocusPage<'a>) -> Element<'a, Message> {
    let Some(id) = page.focus.current() else {
        // The end of what is loaded: the next page while the pile has more (decision of #315), its
        // error with "Retry", and only then the end of the round.
        return match &page.focus.load_error {
            Some(_) => widgets::error_state(tr("Couldn't load more messages."), Message::FocusLoad),
            None if page.focus.more => widgets::loading(),
            None => focus_done(),
        };
    };
    responsive(move |bounds| {
        let pad = focus_padding(page.narrow);
        let width = (bounds.width - pad.left - pad.right).max(0.0).min(size::reading_max());
        let line = || rule::horizontal(size::HAIRLINE).style(style::rule);
        let mut mail = column![].spacing(layout::section_gap()).width(width);
        if let Some(reading) = &page.reading {
            // "Focus & reply" has no reader's head in the top row: the subject stands over the mail.
            if let Some(summary) = reading.summary() {
                let title = typo::text(typo::headline(), subject(summary)).style(theme::text);
                mail = mail.push(title.wrapping(Wrapping::WordOrGlyph));
            }
            mail = mail.push(head(reading, None, width)).push(line());
        }
        mail = mail.push(focus_letter(page.reading, width));
        let mail = scrollable(container(mail).padding(Padding { bottom: layout::section_gap(), ..pad }))
            .id(FOCUS_MAIL)
            .direction(scrollable::Direction::Vertical(style::scrollbar()))
            .style(style::scrollable)
            .width(Fill)
            .height(Fill);
        let reply = container(focus_reply(page.focus, id, width, bounds.height)).padding(Padding {
            top: space::l(),
            bottom: space::l(),
            ..pad
        });
        column![mail, line(), reply].height(Fill).into()
    })
    .into()
}

/// The padding around the page of "Focus & reply": the page's above and below, at the sides the
/// reading padding as in the reader – the page's in a narrow window.
fn focus_padding(narrow: bool) -> Padding {
    let sides = if narrow { layout::page_padding().left } else { layout::reading_padding().left };
    Padding { left: sides, right: sides, ..layout::page_padding() }
}

/// The mail under its head in "Focus & reply", `width` wide: its text or HTML ([`letter`]); while
/// it loads, or after an error, a quiet line says so, as in the reader.
fn focus_letter<'a>(reading: Option<Reading<'a>>, width: f32) -> Element<'a, Message> {
    let Some(reading) = reading else { return note(tr("Loading the message…")) };
    match reading.loaded {
        None => note(tr("Loading the message…")),
        Some(Err(why)) => {
            let what = typo::text(typo::body(), tr("Couldn't load the message.")).style(theme::text_2);
            let why = typo::text(typo::meta(), why.as_str()).style(theme::text_3).wrapping(Wrapping::WordOrGlyph);
            column![what, why].spacing(space::xs()).into()
        }
        Some(Ok(_)) => letter(&reading).width(width).into(),
    }
}

/// The field, why the last send failed and the buttons of "Focus & reply" ([`focus_page`]) for the
/// mail `id`, `width` wide on a page `height` high: the field grows with the reply up to
/// [`FIELD_MAX_LINES`], never over [`FIELD_SHARE`] of the page. While sending the field takes no
/// typing, so what goes is what shows.
fn focus_reply<'a>(focus: &'a FocusReply, id: &'a str, width: f32, height: f32) -> Element<'a, Message> {
    let most = field_height(FIELD_MAX_LINES).min(height * FIELD_SHARE);
    let mut field = text_editor(&focus.reply)
        .id(FOCUS_FIELD)
        .placeholder(tr("Write a reply…"))
        .size(typo::body().size)
        .line_height(typo::body().line_height)
        .font(typo::body().font)
        .padding(style::INPUT_PADDING)
        .min_height(field_height(FIELD_LINES).min(most))
        .max_height(most)
        .wrapping(Wrapping::WordOrGlyph)
        .style(style::text_editor)
        .key_binding(focus_binding);
    if !focus.sending {
        field = field.on_action(Message::FocusEdit);
    }
    let mut block = column![field].spacing(space::m()).width(width);
    if let Some(why) = &focus.error {
        block = block.push(send_failure(Some(tr("Couldn't send the message.")), why));
    } else if focus.timed_out {
        block = block.push(send_failure(None, tr("No answer yet – check Sent before sending again.")));
    }
    block.push(focus_buttons(focus, id, width)).into()
}

/// The height of the reply field for `lines` lines of `typo::body()` inside its padding.
pub(crate) fn field_height(lines: f32) -> f32 {
    let body = typo::body();
    lines * body.line_height.to_absolute(body.size).0 + style::INPUT_PADDING.top + style::INPUT_PADDING.bottom
}

/// The keys of the reply field: the shortcut "send" of the compose window sends
/// (`compose::is_send`: Ctrl + Enter, on macOS also ⌘ + Enter and ⇧⌘D) instead of starting a new
/// line. Escape leaves the field – captured, as a sequence is (Iced passes a lone `Unfocus` on), so
/// the window's Escape does not also end the round with the text typed: a second Escape does, and
/// `j`/`k` walk the round meanwhile. Everything else as in any field.
fn focus_binding(press: text_editor::KeyPress) -> Option<text_editor::Binding<Message>> {
    if !matches!(press.status, text_editor::Status::Focused { .. }) {
        return text_editor::Binding::from_key_press(press);
    }
    if compose::is_send(System::current(), &press.key, press.physical_key, press.modifiers) {
        return Some(text_editor::Binding::Custom(Message::FocusSend));
    }
    if matches!(press.key.as_ref(), keyboard::Key::Named(keyboard::key::Named::Escape)) {
        return Some(text_editor::Binding::Sequence(vec![text_editor::Binding::Unfocus]));
    }
    text_editor::Binding::from_key_press(press)
}

/// Why the reply could not be sent, under the field: the alert in the error colour, what happened
/// (`what`, when there is a headline) and the core's words or the note, as the window's error line
/// says it.
fn send_failure<'a>(what: Option<&'a str>, why: &'a str) -> Element<'a, Message> {
    let alert = icon::icon(Icon::CircleAlert, icon::SIZE)
        .style(|t: &Theme, _| svg::Style { color: Some(palette(t).error_text) });
    let what = what.map(|what| typo::text(typo::meta(), what).style(theme::text_2));
    let why = typo::text(typo::meta(), why).style(theme::text_3).wrapping(Wrapping::WordOrGlyph);
    row![alert, column(what.map(Element::from)).push(why).spacing(space::xs()).width(Fill)]
        .spacing(space::s())
        .align_y(Alignment::Start)
        .into()
}

/// The row under the reply field: Send (primary, the shortcut in its tooltip; off while nothing is
/// typed, "Sending…" while on its way), Skip (secondary, `J`), Remove from Reply later (ghost, `W`)
/// and at the right "Open in compose window" (`SquarePen`) for the mail `id`. In a row narrower than
/// all words – the wider of "Send" and "Sending…", four gaps – Remove shows its icon with the words
/// as tooltip. Nothing takes a click while sending.
///
/// The compose window starts from the mail alone (`--reply <id>`, no text of its own): the reply typed
/// here stays here, and the tooltip says so, rather than putting mail text on a command line.
fn focus_buttons<'a>(focus: &'a FocusReply, id: &'a str, width: f32) -> Element<'a, Message> {
    let idle = !focus.sending;
    let send = if focus.sending {
        widgets::busy_button(tr("Sending…"), style::button::primary)
    } else {
        let send = focus.can_send().then_some(Message::FocusSend);
        let button = widgets::text_button(Some(Icon::Send), tr("Send"), style::button::primary, send);
        key_tip(button, tr("Send"), compose::send_keys())
    };
    let skip = widgets::text_button(None, tr("Skip"), style::button::secondary, idle.then_some(Message::FocusSkip));
    let skip = key_tip(skip, tr("Skip"), "J");
    let words = tr("Remove from Reply later");
    let remove = idle.then_some(Message::FocusRemove);
    let send_width = widgets::text_button_width(true, tr("Send")).max(widgets::text_button_width(true, tr("Sending…")));
    let all = send_width
        + widgets::text_button_width(false, tr("Skip"))
        + widgets::text_button_width(true, words)
        + size::control_sm()
        + 4.0 * space::s();
    let remove = if all <= width {
        widgets::text_button(Some(Icon::X), words, style::button::ghost, remove)
    } else {
        widgets::compact_button(Icon::X, words, style::button::ghost, remove)
    };
    let remove = key_tip(remove, words, "W");
    let compose = idle.then(|| Message::Mail(MailAction::Reply, id.to_owned()));
    let compose = widgets::icon_button(Icon::SquarePen, tr("Open in compose window (your text stays here)"), compose);
    row![send, skip, remove, iced::widget::space::horizontal(), compose]
        .spacing(space::s())
        .align_y(Alignment::Center)
        .into()
}

/// `content` with a tooltip below it: `label` and its key as [`widgets::kbd`], on the card the
/// suite's tooltips have (menu surface, after a short delay) – as the buttons of a row's action bar
/// name their key. `widgets::with_tooltip` takes words only.
fn key_tip<'a>(
    content: impl Into<Element<'a, Message>>,
    label: &'a str,
    key: impl iced::widget::text::IntoFragment<'a>,
) -> Element<'a, Message> {
    let words =
        row![typo::text(typo::caption(), label).style(theme::text_2).wrapping(Wrapping::None), widgets::kbd(key)]
            .spacing(space::s())
            .align_y(Alignment::Center);
    let card = container(words)
        .padding([style::KBD_PADDING.top + style::KBD_PADDING.bottom, space::s()])
        .style(style::container::menu);
    iced::widget::tooltip(content, card, iced::widget::tooltip::Position::Bottom)
        .gap(space::xs())
        .delay(std::time::Duration::from_millis(TIP_DELAY_MS))
        .into()
}

/// The delay of the suite's tooltips (`widgets::with_tooltip`), for [`key_tip`].
const TIP_DELAY_MS: u64 = 500;

/// The end of a round of "Focus & reply", built as an empty state (`list::empty_state`): the check in
/// `text_3`, "Nothing left to reply to." and – `space::l()` under it – the way back to the pile
/// ("Back to Reply later", as Escape and the header's "‹ Reply later").
fn focus_done<'a>() -> Element<'a, Message> {
    let mark =
        icon::icon(Icon::CircleCheck, icon::SIZE).style(|t: &Theme, _| svg::Style { color: Some(palette(t).text_3) });
    let back = widgets::text_button(
        Some(Icon::ChevronLeft),
        tr("Back to Reply later"),
        style::button::secondary,
        Some(Message::FocusClose),
    );
    let title = typo::text(typo::body_strong(), tr("Nothing left to reply to.")).align_x(Alignment::Center);
    let words = column![title, back].spacing(space::l()).align_x(Alignment::Center);
    let content = column![mark, words].spacing(space::m()).align_x(Alignment::Center).max_width(size::form_max() / 2.0);
    center(content).padding(space::xl()).into()
}

#[cfg(test)]
mod tests {
    use chrono::TimeZone;
    use torro_inbox::{SourceKind, demo};

    use super::*;

    fn now() -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 10, 13, 10, 30, 0).single().expect("valid time")
    }

    /// A category whose mail all lies on a pile shows what is left, not "Loading …" (#873).
    #[test]
    fn a_category_without_listed_mail_says_so() {
        let def = torro_mail::CategoryDef::built_in(torro_mail::Category::Document).expect("built in");
        let categories = vec![CategoryInfo::of(&def, 0, 0)];
        let shown = CategoryView {
            group: categories[0].group,
            only: Some(torro_mail::Category::Document),
            categories: vec![torro_mail::Category::Document],
            label: "Document".into(),
        };
        let (icon, title, hint) = category_empty(&shown, &categories);
        assert_eq!(icon, category_symbol(categories[0].icon));
        assert_eq!(title, tr("Nothing left here."));
        assert_eq!(hint, tr("New mail of this category shows up here."));
    }

    /// A save of issue #781's history, made at `now()`.
    fn save(what: SavedWhat, via: SavedVia, target: Option<&str>, path: &str, present: bool) -> SaveRecord {
        SaveRecord {
            at: now(),
            what,
            via,
            target: target.map(|_| "t1".to_owned()),
            target_name: target.map(str::to_owned),
            path: path.into(),
            folders: Vec::new(),
            skipped: false,
            present,
        }
    }

    fn attachment(part: &str) -> SavedWhat {
        SavedWhat::Attachment { part: part.into(), name: format!("{part}.pdf") }
    }

    /// Issue #781: where a save went in short words, the head's count of saved attachments with the
    /// time of the newest, the words of a save of the mail itself, and the tooltip naming each file.
    #[test]
    fn the_save_note_says_what_was_saved_when_and_where() {
        let invoices = SaveRecord {
            folders: vec!["2026".into(), "11".into()],
            ..save(attachment("2"), SavedVia::Target, Some("Invoices"), "/home/anna/Inv/2026/11/a.pdf", true)
        };
        let downloads = save(attachment("2"), SavedVia::Downloads, None, "/home/anna/Downloads/a.pdf", true);
        let chosen = save(attachment("3"), SavedVia::Folder, None, "/home/anna/Ablage/b.pdf", false);
        // Right in the target's folder, whatever that folder is called (no subfolders noted).
        let right_in = save(attachment("3"), SavedVia::Target, Some("Invoices"), "/home/anna/Rechnungen/b.pdf", true);
        assert_eq!(saved_where(&invoices), "Invoices › 11", "the last subfolder the core noted");
        assert_eq!(saved_where(&downloads), tr("Downloads"));
        assert_eq!(saved_where(&chosen), "Ablage");
        assert_eq!(saved_where(&right_in), "Invoices", "not \"Invoices › Rechnungen\"");

        let when = datetime::format_moment(now(), now());
        let file = |part: &str| AttachmentInfo {
            part: part.into(),
            filename: Some(format!("{part}.pdf")),
            content_type: "application/pdf".into(),
            size: 1,
            inline: false,
            content_id: None,
        };
        let files = [file("2"), file("3"), file("4")];
        let files: Vec<&AttachmentInfo> = files.iter().collect();
        let saves = vec![invoices.clone(), downloads.clone()];
        let args: [(&str, &dyn std::fmt::Display); 3] = [("n", &1), ("total", &3), ("when", &when)];
        assert_eq!(files_saved(&saves, &files, now()), Some(trf("{n} of {total} saved · {when}", &args)));
        assert_eq!(files_saved(&[], &files, now()), None, "nothing saved: no note");
        // A file that is gone is not counted; with none left the head has no note.
        let gone = SaveRecord { present: false, ..invoices.clone() };
        assert_eq!(files_saved(&[gone.clone(), downloads.clone()], &files, now()), None, "the newest save decides");
        let still = SaveRecord { what: attachment("3"), ..downloads.clone() };
        let args: [(&str, &dyn std::fmt::Display); 3] = [("n", &1), ("total", &3), ("when", &when)];
        let counted = files_saved(&[gone, still], &files, now());
        assert_eq!(counted, Some(trf("{n} of {total} saved · {when}", &args)), "only the file that is there");
        assert_eq!(saves_of(&saves, files[0]).len(), 2);
        assert!(saves_of(&saves, files[1]).is_empty());
        // Another mail with the same Message-ID but another file at that part shows none of its saves.
        let other = AttachmentInfo { filename: Some("Fake.pdf".into()), ..files[0].clone() };
        assert!(saves_of(&saves, &other).is_empty(), "the name must match too");

        let pdf = save(SavedWhat::Mail { format: ExportFormat::Pdf }, SavedVia::Downloads, None, "/d/m.pdf", true);
        assert_eq!(mail_save_words(&pdf, now()), trf("Saved as PDF · {when}", &[("when", &when)]));
        let png = SaveRecord { what: SavedWhat::Mail { format: ExportFormat::Png }, ..pdf.clone() };
        assert_eq!(mail_save_words(&png, now()), trf("Saved as picture · {when}", &[("when", &when)]));
        let eml = SaveRecord { what: SavedWhat::Mail { format: ExportFormat::Eml }, ..pdf.clone() };
        assert_eq!(mail_save_words(&eml, now()), trf("Saved as EML · {when}", &[("when", &when)]));
        assert_eq!(mail_saves(&[pdf.clone(), invoices.clone()]), [&pdf]);

        // The tooltip names the exact moment, also of a save days ago.
        let tip = saves_tooltip(&[&invoices, &chosen]);
        let lines: Vec<&str> = tip.lines().collect();
        let exact = datetime::format_exact(now());
        let saved_to = |path: &str| trf("Saved to {path} · {when}", &[("path", &path), ("when", &exact)]);
        assert_eq!(lines[0], saved_to("/home/anna/Inv/2026/11/a.pdf"));
        assert_eq!(lines[1], format!("{} · {}", saved_to("/home/anna/Ablage/b.pdf"), tr("File no longer there")));
        assert!(saved_badge(&[], false).is_none(), "an attachment never saved looks as before");
        assert!(saved_badge(&[&chosen], false).is_some());
        assert!(saved_badge(&[&chosen], true).is_some(), "the icon alone in a narrow block");
    }

    /// Issue #781: an attachment's section "Saved" offers "Show in folder" only while its newest file
    /// is there, and lists every save with its path, each opening its folder.
    #[test]
    fn the_saved_section_shows_the_folder_only_while_the_file_is_there() {
        let there = save(attachment("2"), SavedVia::Downloads, None, "/home/anna/Downloads/a.pdf", true);
        let gone = save(attachment("2"), SavedVia::Downloads, None, "/home/anna/Old/a.pdf", false);
        let section = saved_menu_section(&[&there, &gone]).expect("saved");
        assert_eq!(section.title.as_deref(), Some(tr("Saved")));
        assert_eq!(section.items.len(), 3);
        assert_eq!(section.items[0].label.as_ref(), tr("Show in folder"));
        assert!(
            matches!(&section.items[0].on_press, Message::ShowSavedFolder(dir) if dir == Path::new("/home/anna/Downloads"))
        );
        assert_eq!(section.items[2].detail.as_deref(), Some("/home/anna/Old/a.pdf"));
        let section = saved_menu_section(&[&gone]).expect("saved");
        assert_eq!(section.items.len(), 1, "no Show in folder for a file that is gone");
        assert!(saved_menu_section(&[]).is_none());
    }

    /// Issue #781: the demo's invoice shows every state of the note – the mail as PDF, an attachment
    /// there and one gone –, a mail without attachments none.
    #[test]
    fn the_demo_history_shows_every_state() {
        let source = DemoSource::new(now());
        let invoice = DemoSource::get_mail(&source, "m:p3").expect("the invoice");
        let history = demo_history(&invoice);
        assert_eq!(history.len(), 3);
        assert!(matches!(history[0].what, SavedWhat::Mail { format: ExportFormat::Pdf }));
        assert_eq!(history.iter().filter(|save| !save.present).count(), 1, "one file gone");
        let plain = Mail { attachments: Vec::new(), ..invoice };
        assert!(demo_history(&plain).is_empty());
    }

    /// Issue #397: a main category's mark comes from the catalogue – one the person made in the icon
    /// and colour they chose –, the suite's without an entry (Unsorted: the fifth colour).
    #[test]
    fn a_main_category_is_marked_as_the_catalogue_holds_it() {
        use torro_mail::{Category, CategoryDef, CategoryGroupDef, CategoryIcon, CustomCategory};

        let own = CategoryGroup::Custom(6);
        let group = CategoryGroupDef { group: own, name: Some("Club".into()), icon: CategoryIcon::Users, color: 4 };
        let mut def = CategoryDef::built_in(Category::Invoice).expect("built in");
        def.category = Category::Custom(CustomCategory::new(1).expect("a number"));
        def.group = own;
        let info = torro_ipc::inbox::CategoryGroupInfo::of(&group);
        let categories = vec![CategoryInfo::of_with_group(&def, 0, 0, Some(&info))];
        assert_eq!(group_look(&categories, own), (Icon::Users, 4));
        assert_eq!(group_look(&[], CategoryGroup::Unsorted), (Icon::CircleDashed, 4));
    }

    /// Issue #476: an archived mail carries the archive's mark in a search that takes the archive with
    /// the rest – with words, or "With archive" alone –, not in "Only archive" (every mail there is),
    /// not outside a search, and a mail of the inbox never.
    #[test]
    fn archived_mail_is_marked_in_a_search_with_the_archive() {
        use crate::search::{Scope, SearchView, Sort};
        let demo = DemoSource::new(now());
        let folders = demo.mail_folders().expect("folders");
        let archived = demo.by_role(Role::Archive, None, None, Order::NewestFirst);
        let inbox = demo.by_role(Role::Inbox, None, None, Order::NewestFirst);
        let (archived, inbox) = (archived.first().expect("archived mail"), inbox.first().expect("inbox mail"));
        let search = |query: &str| View::Search(SearchView::new(query, Scope::All, Sort::Relevance));
        for query in ["in:inbox OR in:archive", "budget", "is:flagged"] {
            assert!(marks_archived(&search(query), &folders, archived), "{query}");
            assert!(!marks_archived(&search(query), &folders, inbox), "{query}: not the inbox's");
        }
        assert!(!marks_archived(&search("in:archive"), &folders, archived), "only the archive: no mark");
        assert!(!marks_archived(&search("budget -in:archive"), &folders, archived));
        assert!(!marks_archived(&View::All, &folders, archived), "no search");
    }

    /// Issue #445: a row of "Sent" names the first recipient ("+2" from three on) and the mailbox
    /// with its whole address, and the avatar takes the recipient's initials; without a recipient
    /// the name says so and the avatar shows "?".
    #[test]
    fn a_sent_row_names_the_recipient_and_the_mailbox() {
        let sample = demo::mail_sample(now());
        let summary =
            |id: &str| sample.iter().find(|message| message.summary.id == id).expect("in the sample").summary.clone();
        let (name, mailbox, face) = sent_lines(&summary("m:w15"));
        assert_eq!(name, trf("To: {recipient} +{more}", &[("recipient", &"Maria Schulz"), ("more", &2)]));
        assert_eq!(mailbox, Some(trf("via {account}", &[("account", &"anna@work.example.org")])));
        assert_eq!(list::initials(&face), "MS");
        let (name, mailbox, face) = sent_lines(&summary("m:p8"));
        assert_eq!(name, trf("To: {recipient}", &[("recipient", &"Clara Berg")]));
        assert_eq!(mailbox, Some(trf("via {account}", &[("account", &"anna@example.org")])));
        assert_eq!(list::initials(&face), "CB");
        let mut nobody = summary("m:p8");
        nobody.to.clear();
        let (name, _, face) = sent_lines(&nobody);
        assert_eq!(name, trf("To: {recipient}", &[("recipient", &tr("No recipient"))]));
        assert_eq!(list::initials(&face), "?");
    }

    /// The click of a reading in the tests: open, the default.
    static OPEN: AttachmentClick = AttachmentClick::Open;

    /// Task E19.5 and its review: a round of "Focus & reply" – skipping keeps a mail in the round and
    /// what was typed for it, taking it off or answering it drops it and shows the next; an answer to a
    /// mail before the one shown keeps the one shown; nothing moves while sending; ↑ comes back from
    /// the end; `keep` and `restore` carry the round with every reply.
    #[test]
    fn a_round_of_focus_and_reply() {
        let ids = |focus: &FocusReply| focus.ids.join(" ");
        let mut focus = FocusReply::new(["a", "b", "c", "d"].map(String::from).to_vec());
        assert_eq!((focus.current(), focus.position()), (Some("a"), Some((1, 4))));
        assert!(!focus.can_send() && !focus.has_text(), "nothing typed");
        focus.reply = text_editor::Content::with_text("Thanks!");
        assert!(focus.can_send() && focus.has_text());
        assert!(focus.step(true));
        assert_eq!((focus.current(), focus.reply.text().trim()), (Some("b"), ""), "b has its own field");
        assert!(focus.has_text(), "a's reply is kept");
        assert!(focus.step(false));
        assert_eq!(focus.reply.text().trim(), "Thanks!", "back at a, its reply is there");
        assert!(focus.step(true));
        focus.reply = text_editor::Content::with_text("Maybe");
        assert_eq!(focus.take_current(), Some(("b".to_owned(), "Maybe".to_owned())), "with its text");
        assert_eq!((focus.current(), ids(&focus)), (Some("c"), "a c d".to_owned()));
        // Its undo puts it back at its place with its text (second review of #315).
        focus.put_back("b".into(), 1, "Maybe", None);
        assert_eq!(
            (focus.current(), focus.reply.text().trim(), ids(&focus)),
            (Some("b"), "Maybe", "a b c d".to_owned())
        );
        // Back on "Reply later" for the round (fourth review of #315).
        assert_eq!(focus.pile_of("b"), Some((Some(MailPile::ReplyLater), None)));
        assert!(focus.take_current().is_some());
        // An answer or an error counts only for the mail shown (fourth review of #315).
        focus.answered("a");
        assert_eq!((focus.current(), ids(&focus)), (Some("c"), "a c d".to_owned()), "a is not shown");
        focus.reply = text_editor::Content::with_text("On it");
        let kept = focus.keep();
        assert_eq!(
            kept,
            FocusKept {
                ids: vec!["a".into(), "c".into(), "d".into()],
                at: 1,
                texts: vec![("a".into(), "Thanks!".into()), ("c".into(), "On it".into())],
                error: None,
                seen: ["a", "b", "c", "d"].map(String::from).to_vec(),
                total: None,
                piles: vec![("b".into(), Some(MailPile::ReplyLater), None)],
            }
        );
        focus.sending = true;
        assert!(!focus.step(true) && !focus.step(false) && focus.take_current().is_none(), "nothing moves");
        focus.failed("a", "elsewhere".into());
        assert!(focus.sending && focus.error.is_none(), "another mail's error changes nothing");
        focus.answered("c");
        assert_eq!((focus.current(), focus.sending, ids(&focus)), (Some("d"), false, "a d".to_owned()));
        focus.failed("d", "offline".into());
        assert_eq!(focus.error.as_deref(), Some("offline"));
        assert!(focus.step(true));
        assert_eq!((focus.current(), focus.position(), focus.error.as_deref()), (None, None, None), "the end");
        assert!(!focus.can_step(true) && focus.step(false));
        assert_eq!(focus.current(), Some("d"), "back from the end");
        let back = FocusReply::restore(kept);
        assert_eq!((back.current(), back.reply.text().trim(), back.sending), (Some("c"), "On it", false));
    }

    fn folders() -> Vec<Folder> {
        DemoSource::new(now()).mail_folders().expect("folders")
    }

    /// Issue #291 (task L.35): the text stands in the reading column – at most `size::reading_max()`
    /// wide inside the reading padding, at the left –, the head over the whole width inside the
    /// padding's sides; a HTML fills the whole reader (issue #377); in every built-in design.
    #[test]
    fn the_mail_stands_in_the_reading_column() {
        let pad = layout::reading_padding();
        let sides = pad.left + pad.right;
        assert_eq!((size::reading_max(), sides), (600.0, 128.0), "the standard's column and margins");
        for width in [3000.0, 1400.0, 900.0, 728.0] {
            let widths = ReaderWidths { head: width - sides, mail: 600.0, html: width };
            assert_eq!(reader_widths(width), widths, "at {width}");
        }
        // Narrower than the column with its margins: the room inside them.
        assert_eq!(reader_widths(500.0), ReaderWidths { head: 372.0, mail: 372.0, html: 500.0 });
        assert_eq!(reader_widths(10.0), ReaderWidths { head: 0.0, mail: 0.0, html: 10.0 }, "a HTML fills it");
        assert_eq!(reader_widths(-5.0).html, 0.0, "never below nothing");
        // Comfort and Dense from their files (issue #484): the column stays, the margins follow the level.
        for (id, column, margins) in [("comfort", 600.0, 160.0), ("dense", 600.0, 80.0)] {
            let design = torro_core::design::load(id).expect("built in");
            let sides = 2.0 * design.layout.reading_padding.horizontal;
            assert_eq!((design.size.reading_max, sides), (column, margins), "{id}");
            assert_eq!(reading_width_in(2000.0, sides, column), column, "{id}: the column at most");
            assert_eq!(reading_width_in(900.0, sides, column), (900.0 - sides).min(column), "{id}: narrower");
        }
    }

    /// Issues #377, #447: every loaded HTML mail fills the reader and the panel edge to edge, with or
    /// without a background of its own (as in Apple Mail); the text of a mail, a HTML shown as text and
    /// one still loading stay in the reading column. Do not narrow this to mail with a background.
    #[test]
    fn every_html_mail_fills_the_reader() {
        let fills = |id, format, loaded| reading_of(id, format, loaded, |reading| html_filling(reading).is_some());
        assert!(fills("m:p2", MailFormat::Html, true), "the newsletter paints its own background");
        assert!(fills("m:w2", MailFormat::Html, true), "a plain mail fills it too");
        assert!(fills("m:p3", MailFormat::Html, true), "the invoice: a narrow table, no background on the body");
        assert!(!fills("m:p2", MailFormat::Text, true), "shown as text");
        assert!(!fills("m:p2", MailFormat::Html, false), "still loading");
    }

    /// Issue #291 (task L.35): the reader's head has the sender's avatar only where the mail rows
    /// have one (`[list] avatar`), so a design without avatars has none in the head either.
    #[test]
    fn the_readers_avatar_follows_the_rows() {
        assert_eq!(head_avatar_in(layout::list()), size::pill(), "the standard shows it");
        for id in torro_core::design::BUILT_IN_IDS {
            let level = torro_core::design::load(id).expect("built in");
            assert_eq!(head_avatar_in(level.list), size::pill(), "{id}: every level has avatars");
        }
        let none = torro_core::design::ListLook { avatar: 0.0, ..layout::list() };
        assert_eq!(head_avatar_in(none), 0.0, "a list without avatars: none in the head either");
    }

    #[test]
    fn folders_group_by_account_with_the_roles_first() {
        let folders = folders();
        let groups = by_account(&folders);
        assert_eq!(groups.iter().map(|g| g.account).collect::<Vec<_>>(), demo::MAIL_ACCOUNTS);
        let names: Vec<String> = groups[0].folders.iter().map(|f| folder_name(f)).collect();
        let roles = [tr("Inbox"), tr("Drafts"), tr("Sent"), tr("Archive"), tr("Junk"), tr("Trash"), "Projects"];
        assert_eq!(names, roles);
        assert_eq!(first_inbox(&folders).map(|f| f.id.as_str()), Some("f:work-inbox"));
        assert_eq!(address("mail:anna@example.org"), "anna@example.org");
    }

    #[test]
    fn folders_have_icons_and_quiet_counts() {
        assert_eq!(folder_icon(Some(Role::Inbox)), Icon::Inbox);
        assert_eq!(folder_icon(Some(Role::Trash)), Icon::Trash2);
        assert_eq!(folder_icon(None), Icon::Folder);
        assert!(counts_unread(Some(Role::Inbox)) && counts_unread(None) && counts_unread(Some(Role::Archive)));
        assert!(!counts_unread(Some(Role::Trash)) && !counts_unread(Some(Role::Junk)));
    }

    #[test]
    fn the_compose_window_gets_the_message_and_the_kind() {
        assert_eq!(compose_args(Compose::Reply, "m:1", false), ["--compose", "--reply", "m:1"]);
        assert_eq!(compose_args(Compose::ReplyAll, "m:1", false), ["--compose", "--reply-all", "m:1"]);
        assert_eq!(compose_args(Compose::Forward, "m:1", true), ["--compose", "--forward", "m:1", "--demo"]);
        let command = compose_command(Compose::Reply, "m:7", false);
        let program = Path::new(command.get_program());
        assert_eq!(program.file_name().and_then(|name| name.to_str()), Some(INBOX.binary), "this app again");
        let args: Vec<&std::ffi::OsStr> = command.get_args().collect();
        assert_eq!(args, ["--compose", "--reply", "m:7"]);
        assert_eq!(Compose::of(MailAction::Forward), Some(Compose::Forward));
        assert_eq!(Compose::of(MailAction::Archive), None);
    }

    #[test]
    fn actions_become_edits() {
        let ids = vec!["m:1".to_owned()];
        let archive = MailEdit::Move { ids: ids.clone(), to: MoveTarget::Role(MoveRole::Archive) };
        assert_eq!(edit_of(MailAction::Archive, "m:1"), Some(archive));
        assert_eq!(edit_of(MailAction::Delete, "m:1"), Some(MailEdit::Delete { ids: ids.clone() }));
        let flag = MailEdit::Flags { ids: ids.clone(), add: vec![Flag::Flagged], remove: Vec::new() };
        assert_eq!(edit_of(MailAction::Flag(true), "m:1"), Some(flag.clone()));
        let unread = MailEdit::Flags { ids, add: Vec::new(), remove: vec![Flag::Seen] };
        assert_eq!(edit_of(MailAction::Read(false), "m:1"), Some(unread.clone()));
        assert_eq!(edit_of(MailAction::Reply, "m:1"), None);
        assert_eq!(flags_after(&[Flag::Seen], &flag), [Flag::Seen, Flag::Flagged]);
        assert_eq!(flags_after(&[Flag::Seen, Flag::Flagged], &unread), [Flag::Flagged]);
    }

    /// Issue #119: the text is selectable, so its web addresses stand under it as "Links" – the same
    /// cut as the calendar's (`torro_gui::links`); nothing but `http` and `https` opens.
    #[test]
    fn web_addresses_are_links_and_nothing_else_is() {
        let text = "See https://intranet.example.org/budget/q4. Or (http://a.example/x), mailto:me@x.example, \
                    xhttps://no.example and https:// alone.";
        let links = selectable::web_links(text);
        assert_eq!(links, ["https://intranet.example.org/budget/q4", "http://a.example/x"]);
        assert!(text_links(&Selectable::new(text)).is_some());
        assert!(text_links(&Selectable::new("no address")).is_none(), "no section without links");
    }

    /// No logos held (issue #453): what every view of these tests draws with.
    fn no_logos() -> &'static Logos {
        static NONE: std::sync::OnceLock<Logos> = std::sync::OnceLock::new();
        NONE.get_or_init(Logos::new)
    }

    /// The demo's mail `id` loaded, its text and – for a mail with HTML – its HTML shown as `format`,
    /// handed to `check` as the reader would read it (`loaded` false: still loading).
    fn reading_of<R>(id: &str, format: MailFormat, loaded: bool, check: impl FnOnce(&Reading<'_>) -> R) -> R {
        let demo = Arc::new(DemoSource::new(now()));
        let mail = Ok(DemoSource::get_mail(&demo, id).expect("a demo mail"));
        let text = Selectable::new(&mail.as_ref().map(text_of).unwrap_or_default());
        let html = mail.as_ref().ok().and_then(|mail| HtmlMail::new(mail, &demo, true, false));
        let summary = mail.as_ref().ok().map(|mail| mail.summary.clone());
        let unsubscribed = HashSet::new();
        let reading = Reading {
            workflows: None,
            logos: no_logos(),
            sent: false,
            categories: &[],
            id,
            summary: summary.as_ref(),
            loaded: loaded.then_some(&mail),
            now: now(),
            text: &text,
            attention: Color::BLACK,
            in_trash: false,
            in_drafts: false,
            deciding: false,
            dated: true,
            read: true,
            task: None,
            answering: false,
            invite: InviteSide::default(),
            html: html.as_ref().map(|html| HtmlReading {
                content: &html.content,
                format,
                scheme: Scheme::Light,
                scale: 1.0,
                images_once: false,
            }),
            saving: None,
            click: &OPEN,
            file_menu: None,
            person_menu: None,
            people_open: false,
            unsubscribed: &unsubscribed,
            suggestions: &[],
            kinds: None,
            contact_book: false,
            contact_busy: false,
            saves: None,
        };
        check(&reading)
    }

    /// A mail entry of the demo, new and for the user, for the rail's groups and the panels.
    fn mail_entry() -> Item {
        let all = iced::futures::executor::block_on(torro_inbox::InboxSource::list_items(
            &DemoSource::new(now()),
            Default::default(),
        ))
        .expect("the demo answers");
        let mut item = all.into_iter().find(|item| item.source.kind == SourceKind::Mail).expect("a mail entry");
        item.state = State::New;
        item.lane = Lane::ForMe;
        item
    }

    /// The groups of the rail as words: each group's title with its items' words.
    fn rail_words(groups: &[RailGroup<'_, Message>]) -> Vec<(String, Vec<String>)> {
        let words = |group: &RailGroup<'_, Message>| group.items.iter().map(|item| item.label.to_string()).collect();
        groups.iter().map(|group| (group.label.to_string(), words(group))).collect()
    }

    /// The group titled `label` (in the user's language).
    fn group<'g, 'a>(groups: &'g [RailGroup<'a, Message>], label: &str) -> &'g RailGroup<'a, Message> {
        groups.iter().find(|group| group.label == label).expect("the group")
    }

    /// What the item `word` of the group `label` sends, `None` when it is off.
    fn sends(groups: &[RailGroup<'_, Message>], label: &str, word: &str) -> Option<Message> {
        let item = group(groups, label).items.iter().find(|item| item.label == word).expect("the item");
        item.press()
    }

    /// The flags' words of the mail in `reading`: Flag or Unflag, Mark read or Mark unread.
    fn mark_words(reading: &Reading<'_>) -> Vec<String> {
        let flags = &reading.summary().expect("headers").flags;
        let flag = if flags.contains(&Flag::Flagged) { tr("Unflag") } else { tr("Flag") };
        let read = if flags.contains(&Flag::Seen) { tr("Mark unread") } else { tr("Mark read") };
        vec![flag.to_owned(), read.to_owned()]
    }

    fn strings(words: &[&str]) -> Vec<String> {
        words.iter().map(|word| (*word).to_owned()).collect()
    }

    /// Issue #416: "Unsubscribe…" stands in Mute after the bell, only for a loaded mail with
    /// `List-Unsubscribe` that is not sorted as phishing and whose sender this run did not leave yet;
    /// it never is the click on the bell and asks first.
    #[test]
    fn unsubscribe_stands_in_mute_only_where_it_can_be_done() {
        let folders = folders();
        let anchors = detail::Anchors::default().with_rail();
        let mute_words = |reading: &Reading<'_>| {
            let groups = action_groups(reading, None, &folders, true, &anchors);
            groups
                .iter()
                .find(|group| group.label == tr("Mute"))
                .map(|group| group.items.iter().map(|item| item.label.to_string()).collect::<Vec<_>>())
                .unwrap_or_default()
        };
        reading_of("m:p2", MailFormat::Text, true, |reading| {
            assert_eq!(mute_words(reading), strings(&[tr("Mute"), tr("Unsubscribe…")]));
            let groups = action_groups(reading, None, &folders, true, &anchors);
            let mute = group(&groups, tr("Mute"));
            assert!(mute.items[1].danger, "never the click on the bell");
            assert!(matches!(mute.first_press(), Some(Message::AskMuteMail(_))));
            let Some(Message::AskUnsubscribe(ask)) = sends(&groups, tr("Mute"), tr("Unsubscribe…")) else {
                panic!("it asks")
            };
            assert_eq!(
                (ask.id.as_str(), ask.sender.as_str(), ask.address.as_str()),
                ("m:p2", "Shop", "news@shop.example")
            );
            let left = HashSet::from(["news@shop.example".to_string()]);
            assert_eq!(mute_words(&Reading { unsubscribed: &left, ..*reading }), strings(&[tr("Mute")]));
            let Some(Ok(mail)) = reading.loaded else { panic!("loaded") };
            let mut fake = mail.clone();
            fake.summary.category = Some(MailCategory::by_rule(torro_mail::Category::Phishing));
            let fake = Ok(fake);
            assert_eq!(mute_words(&Reading { loaded: Some(&fake), ..*reading }), strings(&[tr("Mute")]));
        });
        reading_of("m:p2", MailFormat::Text, false, |reading| {
            assert_eq!(mute_words(reading), strings(&[tr("Mute")]), "not before it is loaded");
        });
        reading_of("m:w1", MailFormat::Html, true, |reading| {
            assert_eq!(mute_words(reading), strings(&[tr("Mute")]), "no List-Unsubscribe");
        });
    }

    /// Issue #502: a draft is written on, not answered – the accent group is "Continue writing" with
    /// one item and the key R, and the panel's standards have one button where three wrote.
    #[test]
    fn a_draft_offers_continue_writing_instead_of_reply() {
        let folders = folders();
        reading_of("m:w8", MailFormat::Text, true, |reading| {
            let draft = Reading { in_drafts: true, ..*reading };
            let anchors = detail::Anchors::default().with_rail();
            let groups = action_groups(&draft, None, &folders, true, &anchors);
            let first = rail_words(&groups).into_iter().next().expect("a group");
            assert_eq!(first, (tr("Continue writing").to_owned(), strings(&[tr("Continue writing")])));
            assert_eq!(groups[0].items[0].key, "R");
            let continued = sends(&groups, tr("Continue writing"), tr("Continue writing"));
            assert!(matches!(continued, Some(Message::Mail(MailAction::ContinueDraft, id)) if id == "m:w8"));
            assert!(rail_words(&groups).iter().all(|(group, _)| group != tr("Reply")), "no Reply on a draft");
            assert!(rail_words(&groups).iter().all(|(group, _)| group != tr("Mute")), "nothing to mute");
            let file = rail_words(&groups).into_iter().find(|(group, _)| group == tr("File")).expect("File");
            assert_eq!(file.1, strings(&[tr("Delete")]), "attachments are saved under Save");
            let summary = draft.summary().expect("headers").clone();
            let panel = standards(&draft, &summary);
            assert_eq!(panel.write, 1);
            assert_eq!(panel.lead[0].label, tr("Continue writing"));
            assert_eq!(panel.lead.len(), 2, "Continue writing and Delete, no Archive");
            let answer = standards(reading, &summary);
            assert_eq!(answer.write, 3, "a mail is answered as before");
        });
        assert_eq!(Compose::of(MailAction::ContinueDraft), Some(Compose::Draft));
        assert_eq!(compose_args(Compose::Draft, "m:w8", true), ["--compose", "--draft", "m:w8", "--demo"]);
    }

    /// Task E14.3: for a mail entry the rail holds Reply, File, Torro, Mark, Mute and More in this
    /// order, Mute and More at the foot, Reply in the accent; every item sends what its button or key
    /// sent before and shows its key; a click on a group's icon sends its first item. Task E18.5: File
    /// has no Done – Archive (`e`) stands in its place. Task E19.4: Reply later (`w`), Set aside (`b`)
    /// and Follow up ▸ (`s`) after Archive, in the place of Later….
    #[test]
    fn an_entrys_rail_holds_every_group_with_the_messages_of_before() {
        let item = mail_entry();
        let folders = folders();
        reading_of("m:w1", MailFormat::Html, true, |reading| {
            let anchors = detail::Anchors::default().with_rail();
            let groups =
                action_groups(reading, Some(ReaderEntry { item: &item, hide: true }), &folders, true, &anchors);
            let move_to = lane_word(Lane::Info);
            assert_eq!(
                rail_words(&groups),
                [
                    (tr("Reply").to_owned(), strings(&[tr("Reply"), tr("Reply all"), tr("Forward")])),
                    (
                        tr("File").to_owned(),
                        vec![
                            trc("action", "Archive").to_owned(),
                            tr("Reply later").to_owned(),
                            tr("Set aside").to_owned(),
                            trc("snooze", "Follow up").to_owned(),
                            move_to.clone(),
                            tr("Delete").to_owned(),
                        ]
                    ),
                    (
                        tr("Torro").to_owned(),
                        strings(&[
                            &asks(tr("Task")),
                            &asks(tr("Event")),
                            tr("Category"),
                            tr("Create workflow with AI…"),
                            tr("Run workflow…")
                        ])
                    ),
                    (tr("Mark").to_owned(), mark_words(reading)),
                    // Issue #501: the mail as PDF or picture, and the budget's sheet (task M12.6).
                    (
                        tr("Save").to_owned(),
                        vec![
                            tr("Save as PDF").to_owned(),
                            tr("Save as image").to_owned(),
                            tr("Save as EML").to_owned(),
                            trf("Save attachments ({n})", &[("n", &1)]),
                        ]
                    ),
                    (tr("Mute").to_owned(), strings(&[tr("Mute")])),
                    (trc("mail", "Display").to_owned(), strings(&[trc("mail", "Display")])),
                    (
                        tr("More").to_owned(),
                        strings(&[tr("Copy text"), tr("Copy sender address"), tr("Create filter…"), tr("Close")])
                    ),
                ]
            );
            let feet: Vec<bool> = groups.iter().map(|group| group.foot).collect();
            assert_eq!(
                feet,
                [false, false, false, false, false, true, true, true],
                "Mute, Display and More at the foot"
            );
            assert!(groups[0].accent && groups[0].items[0].lead, "Reply the main group, its row strong");
            assert!(groups[1..].iter().all(|group| !group.accent));
            let mail = |sent: Option<Message>, action: MailAction| matches!(sent, Some(Message::Mail(sent, id)) if sent == action && id == "m:w1");
            let (reply, file, torro) = (tr("Reply"), tr("File"), tr("Torro"));
            assert!(mail(sends(&groups, reply, tr("Reply")), MailAction::Reply));
            assert!(mail(sends(&groups, reply, tr("Reply all")), MailAction::ReplyAll));
            assert!(mail(sends(&groups, reply, tr("Forward")), MailAction::Forward));
            let entry = |sent: Option<Message>| match sent {
                Some(Message::AskSnooze(id) | Message::AskLane(id)) => id == item.id,
                Some(Message::AskTask(id) | Message::AskEvent(id) | Message::AskCategory(id)) => id == item.id,
                Some(Message::AskHide(id)) => id == item.id,
                _ => false,
            };
            assert!(matches!(sends(&groups, file, trc("snooze", "Follow up")), Some(Message::AskSnooze(_))));
            assert!(entry(sends(&groups, file, trc("snooze", "Follow up"))), "the entry's follow-up");
            let pile = |sent: Option<Message>, wanted| matches!(sent, Some(Message::Pile(id, pile)) if id == "m:w1" && pile == wanted);
            assert!(pile(sends(&groups, file, tr("Reply later")), Some(MailPile::ReplyLater)));
            assert!(pile(sends(&groups, file, tr("Set aside")), Some(MailPile::SetAside)));
            assert!(
                matches!(sends(&groups, file, &move_to), Some(Message::AskLane(_)))
                    && entry(sends(&groups, file, &move_to))
            );
            assert!(mail(sends(&groups, file, trc("action", "Archive")), MailAction::Archive));
            assert!(mail(sends(&groups, file, tr("Delete")), MailAction::Delete));
            // Issue #603: the kinds of action, for the entry and its mail.
            let action = |sent: Option<Message>, wanted: &str| matches!(sent, Some(Message::AskAction(Some(entry), mail, kind)) if entry == item.id && mail == "m:w1" && kind == wanted);
            assert!(action(sends(&groups, torro, &asks(tr("Task"))), "task"));
            assert!(action(sends(&groups, torro, &asks(tr("Event"))), "event"));
            // Issue #339: a filter for the sender, in Settings › Categorization (issue #454).
            let sender = &reading.summary().and_then(|summary| summary.from.as_ref()).expect("a sender").address;
            assert!(matches!(
                sends(&groups, tr("More"), tr("Create filter…")),
                Some(Message::CreateFilter { query, account: None }) if query == format!("from:{sender}")
            ));
            assert!(matches!(sends(&groups, torro, tr("Category")), Some(Message::AskCategory(_))));
            assert!(entry(sends(&groups, torro, tr("Category"))));
            assert!(matches!(sends(&groups, tr("Mute"), tr("Mute")), Some(Message::AskHide(id)) if id == item.id));
            assert!(matches!(sends(&groups, tr("More"), tr("Copy text")), Some(Message::CopyText)));
            // Issue #905: the sender's address without the mouse.
            assert!(matches!(
                sends(&groups, tr("More"), tr("Copy sender address")),
                Some(Message::CopyAddress(address)) if address == *sender
            ));
            assert!(matches!(sends(&groups, tr("More"), tr("Close")), Some(Message::CloseDetail)));
            let marks = &group(&groups, tr("Mark")).items;
            let flagged = reading.summary().expect("headers").flags.contains(&Flag::Flagged);
            assert!(mail(marks[0].press(), MailAction::Flag(!flagged)));
            assert!(matches!(marks[1].press(), Some(Message::Mail(MailAction::Read(_), id)) if id == "m:w1"));
            // `e` archives (task E18.5); Reply all has no single-key shortcut here.
            let keys: Vec<Vec<&str>> = groups.iter().map(|g| g.items.iter().map(|i| i.key).collect()).collect();
            assert_eq!(
                keys,
                [
                    vec!["R", "", "F"],
                    vec!["E", "W", "B", "S", "L", "#"],
                    vec!["T", "C", "", "", ""],
                    vec!["", ""],
                    vec!["", "", "", ""],
                    vec!["M"],
                    vec![""],
                    vec!["", "", "", "Esc"]
                ]
            );
            // A click on a group's icon does its first item; its icon is that item's.
            for group in &groups {
                assert_eq!(format!("{:?}", group.first_press()), format!("{:?}", group.items[0].press()));
                assert!(group.anchor.is_some(), "{}: the open group hangs at its icon", group.label);
            }
            // Fixed icons, whatever the first item (finding 8).
            let icons: Vec<Icon> = groups.iter().map(|group| group.icon).collect();
            let fixed = [
                Icon::Reply,
                Icon::Check,
                Icon::ListTodo,
                Icon::Flag,
                Icon::Save,
                Icon::BellOff,
                Icon::Contrast,
                Icon::Ellipsis,
            ];
            assert_eq!(icons, fixed);
            assert!(group(&groups, tr("File")).items.iter().filter(|i| i.danger).all(|i| i.label == tr("Delete")));
            let flagged = reading.summary().expect("headers").flags.contains(&Flag::Flagged);
            assert_eq!(group(&groups, tr("Mark")).tint.is_some(), flagged, "a flagged mail shows at Mark");
            // The items that open a menu or dialog hang it at their row; the others need no anchor.
            let anchored: Vec<String> = groups
                .iter()
                .flat_map(|group| {
                    group.items.iter().filter(|item| item.anchor.is_some()).map(|item| item.label.to_string())
                })
                .collect();
            assert_eq!(
                anchored,
                [
                    trc("snooze", "Follow up").to_owned(),
                    move_to.clone(),
                    asks(tr("Task")),
                    asks(tr("Event")),
                    tr("Category").to_owned(),
                    tr("Save as PDF").to_owned(),
                    tr("Save as image").to_owned(),
                    tr("Save as EML").to_owned(),
                    trf("Save attachments ({n})", &[("n", &1)]),
                    tr("Mute").to_owned()
                ]
            );
            // Issue #899: the interaction rail holds the same actions, regrouped after draft v3.
            let entry = Some(ReaderEntry { item: &item, hide: true });
            let (rail, more) = rail_groups(reading, entry, &folders, true, &anchors);
            let icons: Vec<Icon> = rail.iter().map(|group| group.icon).collect();
            assert_eq!(
                icons,
                [
                    Icon::Reply,
                    Icon::Archive,
                    Icon::CalendarClock,
                    Icon::Flag,
                    Icon::Download,
                    Icon::BellOff,
                    Icon::ListTodo,
                    Icon::CalendarPlus
                ],
                "Context, then In other apps"
            );
            let sections: Vec<RailSection> = rail.iter().map(|group| group.section).collect();
            assert_eq!(sections[..6], [RailSection::Context; 6]);
            assert_eq!(sections[6..], [RailSection::Elsewhere; 2]);
            let priorities: Vec<u8> = rail.iter().map(|group| group.priority).collect();
            assert_eq!(priorities, [1, 1, 2, 2, 3, 4, 2, 2], "concept section 3");
            assert_eq!(rail[6].app, Some(AppMark::Tasks));
            assert_eq!(rail[7].app, Some(AppMark::Calendar));
            assert!(rail.iter().all(|group| !group.accent), "the AI is the rail's one red place");
            // Archive ▸ keeps the rest of "File"; Follow up stands alone and is its own click.
            let words = |at: usize| -> Vec<String> { rail[at].items.iter().map(|i| i.label.to_string()).collect() };
            assert_eq!(
                words(1),
                [
                    trc("action", "Archive").to_owned(),
                    tr("Reply later").to_owned(),
                    tr("Set aside").to_owned(),
                    move_to.clone(),
                    // Designer review of #899, K8: the folders of the mail's account.
                    tr("Move to folder…").to_owned(),
                    tr("Delete").to_owned()
                ]
            );
            let folder = rail[1].items.iter().find(|i| i.icon == Icon::Folder).expect("Move to folder…");
            assert!(matches!(folder.press(), Some(Message::AskMoveMail(id)) if id == "m:w1"));
            assert!(matches!(rail[2].first_press(), Some(Message::AskSnooze(id)) if id == item.id));
            // Mark ▸: Flagged and Read as check boxes (E11) showing the mail's state, each switching it
            // (a click on the flag flags), then the category.
            let marks = &rail[3].items;
            assert_eq!(marks.iter().map(|i| i.checked.is_some()).collect::<Vec<_>>(), [true, true, false]);
            let flags = reading.flags().expect("headers");
            let (flagged, seen) = (flags.contains(&Flag::Flagged), flags.contains(&Flag::Seen));
            assert_eq!((marks[0].checked, marks[1].checked), (Some(flagged), Some(seen)));
            assert!(mail(marks[0].press(), MailAction::Flag(!flagged)), "the flag switches Flagged");
            assert!(mail(marks[1].press(), MailAction::Read(!seen)), "Read switches read");
            assert!(mail(rail[3].first_press(), MailAction::Flag(!flagged)), "a click on Mark flags");
            assert_eq!(marks[2].label, tr("Category"));
            // Designer review of #899, N2: the boxes show the list's flags, which follow every change –
            // the mail is marked read only after it loaded –, not those the loaded mail came with.
            for now in [vec![Flag::Seen], vec![Flag::Flagged], Vec::new()] {
                let mut listed = reading.summary().expect("headers").clone();
                listed.flags = now.clone();
                let current = Reading { summary: Some(&listed), ..*reading };
                let marks = rail_mark_items(&current, entry, &anchors);
                let state = (marks[0].checked, marks[1].checked);
                assert_eq!(state, (Some(now.contains(&Flag::Flagged)), Some(now.contains(&Flag::Seen))), "{now:?}");
            }
            // At most four cross-references (concept section 5, rule 5): the rest stand in More.
            let kind = |id: &str, form| ActionKind {
                id: id.to_owned(),
                label: id.to_owned(),
                icon: "list-todo".to_owned(),
                form,
                enabled: true,
            };
            let kinds: Vec<_> = ["task", "event", "bug", "note", "idea"]
                .into_iter()
                .map(|id| kind(id, if id == "event" { ActionForm::Event } else { ActionForm::Task }))
                .collect();
            let many = Reading { kinds: Some(&kinds), ..*reading };
            let (many_rail, many_more) = rail_groups(&many, entry, &folders, true, &anchors);
            let elsewhere = many_rail.iter().filter(|group| group.section == RailSection::Elsewhere).count();
            assert_eq!(elsewhere, 4, "four as buttons");
            // The tasks' kinds come first, so the event is the fifth and stands in More.
            let event = |item: &RailItem<'_, Message>| matches!(&item.on_press, Some(Message::AskAction(_, _, kind)) if kind == "event");
            assert!(many_more.iter().any(event), "the fifth in More");
            // A draft is written on, not answered (issue #502): "Continue writing", and Archive ▸ holds
            // Delete alone, as a button whose click opens its card.
            let draft = Reading { in_drafts: true, ..*reading };
            let (draft_rail, _) = rail_groups(&draft, None, &folders, true, &anchors);
            assert_eq!(draft_rail[0].label, tr("Continue writing"));
            let delete = draft_rail.iter().find(|group| group.icon == Icon::Trash2).expect("Delete");
            assert!(delete.items.iter().all(|item| item.danger) && delete.first_press().is_none());
            // More: Display first, the workflows, Close last; nothing of the old rail is lost.
            let rare: Vec<String> = more.iter().map(|i| i.label.to_string()).collect();
            assert_eq!(
                rare,
                [
                    trc("mail", "Display").to_owned(),
                    tr("Copy text").to_owned(),
                    tr("Copy sender address").to_owned(),
                    tr("Create filter…").to_owned(),
                    tr("Create workflow with AI…").to_owned(),
                    tr("Run workflow…").to_owned(),
                    tr("Close").to_owned()
                ]
            );
            let old: Vec<String> =
                groups.iter().flat_map(|group| group.items.iter().map(|i| i.label.to_string())).collect();
            let new: Vec<String> =
                rail.iter().flat_map(|group| group.items.iter().map(|i| i.label.to_string())).chain(rare).collect();
            let renamed = [tr("Flag"), tr("Unflag"), tr("Mark read"), tr("Mark unread")];
            for word in old.iter().filter(|word| !renamed.contains(&word.as_str())) {
                assert!(new.contains(word), "{word} is still in the rail");
            }
        });
    }

    /// Task E14.3: a done entry is not put off – and, mail being archived (task E18.5), neither done nor
    /// opened again from the rail; "Re-categorize" only with a decision model; an entry that cannot be
    /// muted has no group "Mute". Task E19.4: its mail is followed up by the mail's own id.
    #[test]
    fn a_done_entry_reopens_and_the_model_adds_recategorize() {
        let item = Item { state: State::Done { at: now() }, ..mail_entry() };
        let folders = folders();
        reading_of("m:w1", MailFormat::Html, true, |reading| {
            let anchors = detail::Anchors::default();
            let entry = Some(ReaderEntry { item: &item, hide: false });
            let groups = action_groups(reading, entry, &folders, false, &anchors);
            let file = &group(&groups, tr("File")).items;
            let words: Vec<&str> = file.iter().map(|i| i.label.as_ref()).collect();
            let lane = lane_word(Lane::Info);
            assert_eq!(
                words,
                [
                    trc("action", "Archive"),
                    tr("Reply later"),
                    tr("Set aside"),
                    trc("snooze", "Follow up"),
                    lane.as_str(),
                    tr("Delete"),
                ]
            );
            assert!(file.iter().all(|i| i.label != tr("Reopen") && i.label != tr("Done")), "no Done, no Reopen");
            let follow = sends(&groups, tr("File"), trc("snooze", "Follow up"));
            assert!(matches!(follow, Some(Message::AskSnooze(id)) if id == "m:w1"), "the mail, not the done entry");
            assert!(groups.iter().all(|g| g.label != tr("Mute")), "nothing to mute: no group");
            let more = &group(&groups, tr("More")).items;
            assert!(more.iter().all(|i| i.label != tr("Close")), "the panel has its ✕");
            assert!(group(&groups, tr("Torro")).items.iter().all(|i| i.label != tr("Re-categorize")), "no model");
            let deciding = Reading { deciding: true, ..*reading };
            let groups = action_groups(&deciding, entry, &folders, false, &anchors);
            let torro = &group(&groups, tr("Torro")).items;
            let recategorize = torro.iter().find(|item| item.label == tr("Re-categorize")).expect("re-categorize");
            assert!(
                recategorize.accent && matches!(recategorize.press(), Some(Message::Reclassify(id)) if id == item.id)
            );
        });
    }

    #[test]
    fn workflow_entry_points_are_identical_in_the_rail_and_context_menu() {
        reading_of("m:w1", MailFormat::Text, true, |reading| {
            let groups = action_groups(reading, None, &folders(), true, &detail::Anchors::default());
            let context = context_groups(groups.clone(), reading.id);
            for groups in [&groups, &context] {
                let items = &group(groups, tr("Torro")).items;
                assert!(
                    matches!(items.first().and_then(|i| i.press()), Some(Message::AskAction(None, id, kind)) if id == reading.id && kind == "task")
                );
                assert!(
                    matches!(items.get(1).and_then(|i| i.press()), Some(Message::AskAction(None, id, kind)) if id == reading.id && kind == "event")
                );
                assert!(
                    matches!(sends(groups, tr("Torro"), tr("Create workflow with AI…")), Some(Message::WorkflowSetup(id)) if id == reading.id)
                );
                assert!(
                    matches!(sends(groups, tr("Torro"), tr("Run workflow…")), Some(Message::ChooseWorkflow(id)) if id == reading.id)
                );
            }
        });
    }

    /// Issue #892: the chat about the mail has its own round button over it; "Ask AI…" is gone from the
    /// group "Torro" of the rail and of the context menu.
    #[test]
    fn ask_ai_is_no_item_of_the_rail() {
        reading_of("m:w1", MailFormat::Text, true, |reading| {
            let groups = action_groups(reading, None, &folders(), true, &detail::Anchors::default());
            let context = context_groups(groups.clone(), reading.id);
            for groups in [&groups, &context] {
                let items = &group(groups, tr("Torro")).items;
                assert!(items.iter().all(|item| item.label != tr("Ask AI…")), "no Ask AI…");
                assert!(items.iter().all(|item| !matches!(item.press(), Some(Message::AskAi(_)))));
            }
        });
    }

    /// Task E14.3: a folder's message has no Done or "Move to …" – Task makes a task
    /// of the message, the bell mutes its own traits, `e` archives it; in the trash it has no Delete, in
    /// an account without an archive folder no Archive. Task E19.4: it goes on the piles and is followed
    /// up by its own id.
    #[test]
    fn a_folders_message_files_as_its_account_allows() {
        let folders = folders();
        reading_of("m:w1", MailFormat::Html, true, |reading| {
            let groups = action_groups(reading, None, &folders, true, &detail::Anchors::default());
            let titles: Vec<String> = rail_words(&groups).into_iter().map(|(title, _)| title).collect();
            assert_eq!(
                titles,
                strings(&[
                    tr("Reply"),
                    tr("File"),
                    tr("Torro"),
                    tr("Mark"),
                    tr("Save"),
                    tr("Mute"),
                    trc("mail", "Display"),
                    tr("More")
                ])
            );
            let file = &group(&groups, tr("File")).items;
            assert_eq!(
                file.iter().map(|i| i.label.to_string()).collect::<Vec<_>>(),
                strings(&[
                    trc("action", "Archive"),
                    tr("Reply later"),
                    tr("Set aside"),
                    trc("snooze", "Follow up"),
                    tr("Delete"),
                ])
            );
            let keys: Vec<&str> = file.iter().map(|i| i.key).collect();
            assert_eq!(keys, ["E", "W", "B", "S", "#"], "`e` archives in a folder (task E18.5)");
            assert!(matches!(file[3].press(), Some(Message::AskSnooze(id)) if id == "m:w1"), "by the mail's id");
            // Issue #501: the attachments are saved from the group Save, a click on whose icon asks for
            // the PDF's menu.
            let save = &group(&groups, tr("Save"));
            assert!(matches!(save.items[3].press(), Some(Message::AskSaveAttachments(id)) if id == "m:w1"));
            assert!(matches!(save.first_press(), Some(Message::AskSaveMailAs(id, ExportFormat::Pdf)) if id == "m:w1"));
            assert_eq!(save.icon, Icon::Save);
            assert_eq!(group(&groups, tr("File")).icon, Icon::Check, "the group's fixed icon");
            assert!(group(&groups, tr("File")).first_press().is_some(), "a click archives");
            let torro = &group(&groups, tr("Torro")).items;
            assert_eq!(torro.len(), 5, "Task, Event and Category stay first; workflow setup and reuse follow");
            let action = |item: &RailItem<'_, Message>, wanted: &str| matches!(item.press(), Some(Message::AskAction(None, id, kind)) if id == "m:w1" && kind == wanted);
            assert!(action(&torro[0], "task") && action(&torro[1], "event"));
            assert_eq!((torro[0].key, torro[1].key), ("T", "C"));
            assert!(matches!(torro[2].press(), Some(Message::AskMailCategory(id)) if id == "m:w1"), "issue #892");
            let mute = sends(&groups, tr("Mute"), tr("Mute"));
            assert!(matches!(mute, Some(Message::AskMuteMail(id)) if id == "m:w1"), "the message's own traits");
            // An account without an archive folder: no Archive.
            let no_archive: Vec<Folder> = folders.iter().filter(|f| f.role != Some(Role::Archive)).cloned().collect();
            let groups = action_groups(reading, None, &no_archive, true, &detail::Anchors::default());
            let file: Vec<String> = group(&groups, tr("File")).items.iter().map(|i| i.label.to_string()).collect();
            assert_eq!(file, strings(&[tr("Reply later"), tr("Set aside"), trc("snooze", "Follow up"), tr("Delete")]));
            // Review of #315: the click opens the card rather than putting the mail on a pile.
            assert!(group(&groups, tr("File")).first_press().is_none(), "no pile and never Delete by a click");
        });
        // Without the archive and the piles' items the click never deletes (finding 8).
        reading_of("m:w1", MailFormat::Html, false, |reading| {
            let no_archive: Vec<Folder> = folders.iter().filter(|f| f.role != Some(Role::Archive)).cloned().collect();
            let loading = Reading { summary: None, ..*reading };
            let item = mail_entry();
            let entry = Some(ReaderEntry { item: &item, hide: true });
            let groups = action_groups(&loading, entry, &no_archive, true, &detail::Anchors::default());
            let file = group(&groups, tr("File"));
            // Review of #315: in their place but off, without keys, until the headers say the pile.
            let piles: Vec<_> =
                file.items.iter().filter(|i| [tr("Reply later"), tr("Set aside")].contains(&&*i.label)).collect();
            assert_eq!(piles.len(), 2, "the piles keep their place");
            assert!(piles.iter().all(|i| i.press().is_none() && i.key.is_empty()), "off while the headers load");
            // Second review of #315: nor does the click open "Follow up" – it opens the card.
            assert!(file.items.iter().any(|i| i.label == trc("snooze", "Follow up") && i.press().is_some()));
            assert!(file.first_press().is_none(), "the click opens the card");
        });
        // The trash's message (`m:w12`) is not deleted again.
        reading_of("m:w12", MailFormat::Html, true, |reading| {
            let groups = action_groups(reading, None, &folders, true, &detail::Anchors::default());
            let file: Vec<String> = group(&groups, tr("File")).items.iter().map(|i| i.label.to_string()).collect();
            // No follow-up in the trash (decision of #315), and no piles (review of PR #327).
            assert_eq!(file, strings(&[trc("action", "Archive")]));
        });
    }

    /// Decision of #315: no "Follow up ▸" for mail in the archive, the trash or spam – archived counts as
    /// done (decision 6 of E19), a follow-up there would never come back; in the inbox and in Sent it
    /// stands. The folder of the mail shown decides.
    #[test]
    fn no_follow_up_on_archived_deleted_or_spam_mail() {
        let folders = folders();
        for (id, offered) in [("m:w9", false), ("m:w12", false), ("m:w11", false), ("m:w1", true), ("m:w7", true)] {
            reading_of(id, MailFormat::Html, true, |reading| {
                let groups = action_groups(reading, None, &folders, true, &detail::Anchors::default());
                let file = group(&groups, tr("File"));
                let follow = file.items.iter().any(|item| item.label == trc("snooze", "Follow up"));
                assert_eq!(follow, offered, "{id}");
                assert_eq!(follows_up(&folders, &reading.summary().expect("headers").folder), offered, "{id}");
            });
        }
    }

    /// Review of PR #327: no "Reply later" or "Set aside" for mail in the trash or spam; in the archive,
    /// the inbox and Sent they stand ("Set aside" for archived mail is the main case). A mail in the
    /// trash that lies on a pile still offers "Remove from …".
    #[test]
    fn no_piles_for_deleted_or_spam_mail() {
        let folders = folders();
        let piles = |groups: &[RailGroup<'_, Message>]| -> Vec<String> {
            group(groups, tr("File"))
                .items
                .iter()
                .map(|item| item.label.to_string())
                .filter(|label| {
                    label.contains(tr("Reply later"))
                        || label.contains(trc("pile", "Set aside"))
                        || label == tr("Set aside")
                })
                .collect()
        };
        for (id, offered) in [("m:w12", false), ("m:w11", false), ("m:w9", true), ("m:w1", true), ("m:w7", true)] {
            reading_of(id, MailFormat::Html, true, |reading| {
                let groups = action_groups(reading, None, &folders, true, &detail::Anchors::default());
                let expected = if offered { strings(&[tr("Reply later"), tr("Set aside")]) } else { Vec::new() };
                assert_eq!(piles(&groups), expected, "{id}");
                assert_eq!(takes_piles(&folders, &reading.summary().expect("headers").folder), offered, "{id}");
            });
        }
        // In the trash, but on "Set aside": only its "Remove from Set aside".
        reading_of("m:w12", MailFormat::Html, true, |reading| {
            let Some(Ok(mail)) = reading.loaded else { panic!("loaded") };
            let mut mail = mail.clone();
            mail.summary.pile = Some(MailPile::SetAside);
            let loaded = Ok(mail.clone());
            let piled = Reading { summary: Some(&mail.summary), loaded: Some(&loaded), ..*reading };
            let groups = action_groups(&piled, None, &folders, true, &detail::Anchors::default());
            assert_eq!(piles(&groups), strings(&[tr("Remove from Set aside")]));
            assert!(matches!(sends(&groups, tr("File"), tr("Remove from Set aside")), Some(Message::Pile(_, None))));
        });
    }

    /// Task E19.4 (decision 4 of E19): a mail on a pile says so in File – "Remove from Reply later"
    /// (the demo's `m:p7`) or "Remove from Set aside" (`m:w5`) with the same key takes it off; the
    /// other pile's item moves it there.
    #[test]
    fn a_mail_on_a_pile_is_taken_off_with_its_key() {
        let folders = folders();
        for (id, on, off, other, moved) in [
            ("m:p7", tr("Remove from Reply later"), "W", tr("Set aside"), MailPile::SetAside),
            ("m:w5", tr("Remove from Set aside"), "B", tr("Reply later"), MailPile::ReplyLater),
        ] {
            reading_of(id, MailFormat::Text, true, |reading| {
                let groups = action_groups(reading, None, &folders, true, &detail::Anchors::default());
                let file = &group(&groups, tr("File")).items;
                let item = file.iter().find(|i| i.label == on).expect("Remove from …");
                assert_eq!(item.key, off, "{id}: the pile's own key");
                assert!(matches!(item.press(), Some(Message::Pile(sent, None)) if sent == id), "{id}: off the pile");
                let move_to = sends(&groups, tr("File"), other);
                assert!(
                    matches!(move_to, Some(Message::Pile(sent, Some(pile))) if sent == id && pile == moved),
                    "{id}"
                );
            });
        }
    }

    /// Task E14.3: "More" offers "Copy text", "Create filter…" and – in the reader – Close; the view of
    /// the mail and its colours stand in "Display" since issue #456. While the mail loads Mark, Display
    /// and More wait for it.
    #[test]
    fn more_offers_the_view_of_the_mail_as_it_stands() {
        let folders = folders();
        let more = |reading: &Reading<'_>, close| {
            let groups = action_groups(reading, None, &folders, close, &detail::Anchors::default());
            groups.iter().find(|group| group.label == tr("More")).map(|group| {
                group
                    .items
                    .iter()
                    .map(|item| (item.label.to_string(), item.key, format!("{:?}", item.press())))
                    .collect::<Vec<_>>()
            })
        };
        let item = |word: &str, key, message: Message| (word.to_owned(), key, format!("{:?}", Some(message)));
        // Issue #339: "Create filter…" for the loaded mail's sender, before Close.
        let create = |reading: &Reading<'_>| {
            let sender = &reading.summary().and_then(|summary| summary.from.as_ref()).expect("a sender").address;
            let message = Message::CreateFilter { query: format!("from:{sender}"), account: None };
            item(tr("Create filter…"), "", message)
        };
        // Issue #905: the sender's address, also without the mouse.
        let copy = |reading: &Reading<'_>| {
            let sender = &reading.summary().and_then(|summary| summary.from.as_ref()).expect("a sender").address;
            item(tr("Copy sender address"), "", Message::CopyAddress(list::one_line(sender)))
        };
        reading_of("m:p2", MailFormat::Html, true, |reading| {
            assert_eq!(
                more(reading, true),
                Some(vec![
                    item(tr("Copy text"), "", Message::CopyText),
                    copy(reading),
                    create(reading),
                    item(tr("Close"), "Esc", Message::CloseDetail),
                ])
            );
            let groups = action_groups(reading, None, &folders, false, &detail::Anchors::default());
            let display = groups.iter().find(|group| group.label == trc("mail", "Display")).expect("Display");
            assert!(matches!(display.first_press(), Some(Message::ToggleMailDisplay)), "a click opens its card");
        });
        reading_of("m:p2", MailFormat::Text, true, |reading| {
            assert_eq!(
                more(reading, false),
                Some(vec![item(tr("Copy text"), "", Message::CopyText), copy(reading), create(reading)]),
                "no colours for the text"
            );
        });
        reading_of("m:w1", MailFormat::Html, true, |reading| {
            assert_eq!(
                more(reading, false),
                Some(vec![item(tr("Copy text"), "", Message::CopyText), copy(reading), create(reading)]),
                "a text mail"
            );
        });
        reading_of("m:w1", MailFormat::Html, false, |reading| {
            assert_eq!(more(reading, false), None, "nothing to show while it loads");
            assert_eq!(more(reading, true).map(|items| items.len()), Some(1), "but Close");
            let loading = Reading { summary: None, ..*reading };
            let groups = action_groups(&loading, None, &folders, false, &detail::Anchors::default());
            let titles: Vec<String> = rail_words(&groups).into_iter().map(|(title, _)| title).collect();
            // File keeps its piles' places, off (review of #315), and Save its formats, off (issue
            // #501); the rest needs the headers.
            assert_eq!(
                titles,
                strings(&[tr("Reply"), tr("File"), tr("Torro"), tr("Save"), tr("Mute")]),
                "only what needs no headers"
            );
            let save = &group(&groups, tr("Save")).items;
            assert!(save.iter().all(|item| item.on_press.is_none()), "off while the mail loads");
            assert!(group(&groups, tr("File")).items.iter().all(|i| i.press().is_none()), "File is off");
        });
    }

    /// Attachments stand as full-width rows at the reader's bottom once the mail is loaded (#572),
    /// never while loading or for inline pictures; the head holds none.
    #[test]
    fn attachments_are_rows_at_the_bottom() {
        let anchors = detail::Anchors::default();
        reading_of("m:w1", MailFormat::Html, true, |reading| {
            assert!(attachment_line(reading, &anchors, 800.0, 24.0, 0.0).is_some(), "the budget's sheet");
            let _ = head(reading, None, 600.0);
        });
        reading_of("m:w1", MailFormat::Html, false, |reading| {
            assert!(attachment_line(reading, &anchors, 800.0, 24.0, 0.0).is_none(), "nothing while it loads");
        });
        reading_of("m:p2", MailFormat::Html, true, |reading| {
            let line = attachment_line(reading, &anchors, 800.0, 24.0, 0.0);
            assert!(line.is_none(), "the newsletter's pictures are inline");
        });
        // The head says who wrote to whom and nothing about files (issue #491).
        let source = include_str!("mail.rs");
        assert!(!function_source(source, "sender_block").contains("attachment"), "no attachments in the head");
    }

    /// Real layout, not a text-width estimate: long names must never squeeze the menu trigger (#572).
    #[tokio::test]
    async fn attachment_rows_reserve_the_menu_button_for_long_names() {
        use iced::Size;
        use iced::advanced::{layout::Limits, renderer::Headless, widget::Tree};

        {
            let mut fonts = iced_test::renderer::graphics::text::font_system().write().expect("font system");
            for font in torro_gui::fonts() {
                fonts.load_font(font.into());
            }
        }
        let renderer =
            iced::Renderer::new(theme::font(), typo::body().size, Some("tiny-skia")).await.expect("headless renderer");
        reading_of("m:p3", MailFormat::Text, true, |reading| {
            let Some(Ok(mail)) = reading.loaded else { panic!("loaded invoice") };
            for name in ["W".repeat(100) + ".pdf", "attachment_".repeat(30) + ".pdf"] {
                let mut mail = mail.clone();
                for file in &mut mail.attachments {
                    file.filename = Some(name.clone());
                }
                let loaded = Ok(mail);
                let reading = Reading { loaded: Some(&loaded), ..*reading };
                for width in [190.0, 250.0, 400.0, 800.0] {
                    let mut element = attachment_line(&reading, &detail::Anchors::default(), width, 0.0, 0.0)
                        .expect("attachment block");
                    let mut tree = Tree::new(&element);
                    let node = element.as_widget_mut().layout(
                        &mut tree,
                        &renderer,
                        &Limits::new(Size::ZERO, Size::new(width, 400.0)),
                    );
                    // Outer padding, width cap, frame, block column, body padding, height cap,
                    // scrollable, then the column containing one full-width row per attachment.
                    let block = &node.children()[0].children()[0].children()[0];
                    let rows = &block.children()[2].children()[0].children()[0].children()[0];
                    assert_eq!(rows.children().len(), 2, "one row per invoice attachment");
                    for row in rows.children() {
                        let parts = row.children()[0].children();
                        let triangle = &parts[1];
                        assert_eq!(triangle.size(), Size::new(size::control_sm(), size::control_sm()), "at {width}");
                        let mut chevron = triangle;
                        while let [child] = chevron.children() {
                            chevron = child;
                        }
                        assert_eq!(chevron.size().width, icon::SIZE, "the chevron stays whole at {width}");
                        assert!(triangle.bounds().x + triangle.size().width <= width, "menu stays in the row");
                        assert!(parts[0].size().width > width / 2.0, "the filename action gets most of the row");
                    }
                }
            }
        });
    }

    /// Design review of #290 (state "full"): a mail with many attachments (the demo's minutes,
    /// `m:w6`) keeps its block and footer to two full-width rows; the rest
    /// scrolls inside them, so the mail keeps its room in a low window.
    #[test]
    fn many_attachments_scroll_inside_their_block_and_rows() {
        let anchors = detail::Anchors::default();
        assert_eq!(rows_max_height(FILE_ROWS), 4.0 * size::control());
        assert!(rows_max_height(FOOT_ROWS) < rows_max_height(FILE_ROWS), "the footer leaves the rail its height");
        reading_of("m:w6", MailFormat::Text, true, |reading| {
            let files = files_of(reading).expect("the minutes and the slides");
            assert!(files.len() > 2 * FILE_ROWS as usize, "more than fit: {}", files.len());
            assert!(files.len() as f32 * size::control() > rows_max_height(FOOT_ROWS), "the rows would not fit");
            assert!(attachment_line(reading, &anchors, 800.0, 24.0, 0.0).is_some());
            assert!(attachment_rows(reading, &anchors, FOOT_ROWS).is_some());
        });
    }

    /// The demo's plans for the mail `id` (task M12.6), as `mail.list_save_targets` answers them.
    fn saving_of(id: &str) -> SaveTargets {
        let demo = DemoSource::new(now());
        iced::futures::executor::block_on(MailSource::save_targets(&demo, Some(id.to_owned()))).expect("planned")
    }

    /// Task M12.6: "Save all ▾" stands over two attachments and more, not over one; the rail's Save
    /// (issue #501) has "Save attachments (n)" only once the mail shows attachments; the panel lists
    /// them as rows.
    #[test]
    fn save_all_shows_from_two_attachments_on() {
        let anchors = detail::Anchors::default();
        let file_words = |reading: &Reading<'_>| -> Vec<String> {
            let groups = action_groups(reading, None, &folders(), true, &anchors);
            let file = groups.into_iter().find(|group| group.label == tr("Save")).expect("Save");
            file.items.iter().map(|item| item.label.to_string()).collect()
        };
        let two = trf("Save attachments ({n})", &[("n", &2)]);
        reading_of("m:p3", MailFormat::Text, true, |reading| {
            let files = files_of(reading).expect("two files");
            assert_eq!(files.len(), 2);
            assert!(save_all_control(reading, &files, &anchors, true).is_some(), "two: Save all");
            assert!(file_words(reading).contains(&two));
            assert_eq!(files_meta(&files), format!("{} · {}", trf("{n} files", &[("n", &2)]), size_text(144_690)));
            assert!(
                attachment_rows(reading, &anchors, FOOT_ROWS).is_some() && !panel_foot(reading, &anchors).is_empty()
            );
        });
        reading_of("m:w1", MailFormat::Text, true, |reading| {
            let files = files_of(reading).expect("one file");
            assert!(save_all_control(reading, &files, &anchors, false).is_none(), "one: no Save all");
            let one = trf("Save attachments ({n})", &[("n", &1)]);
            assert!(file_words(reading).contains(&one));
        });
        reading_of("m:p3", MailFormat::Text, false, |reading| {
            assert!(files_of(reading).is_none(), "nothing while it loads");
            assert!(!file_words(reading).iter().any(|words| words.contains("(")), "no item while it loads");
        });
    }

    /// Task M12.6: the click by every setting – a target that is gone and a suggestion on a guessed
    /// category open (decision 4 of issue #290) –, and "Save all" never opens.
    #[test]
    fn the_click_follows_the_setting() {
        let mut saving = saving_of("m:p3");
        let invoices = || FileAct::Target("demo-invoices".into());
        assert_eq!(click_act(&AttachmentClick::Open, Some(&saving), "2"), FileAct::Open);
        assert_eq!(click_act(&AttachmentClick::Downloads, None, "2"), FileAct::Downloads);
        assert_eq!(click_act(&AttachmentClick::SaveAs, None, "2"), FileAct::Choose);
        let target = AttachmentClick::Target("demo-invoices".into());
        assert_eq!(click_act(&target, Some(&saving), "2"), invoices());
        assert_eq!(click_act(&target, None, "2"), invoices(), "no plans: the core decides");
        assert_eq!(click_act(&AttachmentClick::Target("gone".into()), Some(&saving), "2"), FileAct::Open);
        assert_eq!(click_act(&AttachmentClick::Suggested, Some(&saving), "2"), FileAct::Open, "a guessed category");
        saving.files[0].sure = Some("demo-invoices".into());
        assert_eq!(click_act(&AttachmentClick::Suggested, Some(&saving), "2"), invoices(), "a sure one saves");
        assert_eq!(click_act(&AttachmentClick::Suggested, Some(&saving), "3"), FileAct::Open, "the other file's plan");
        for (click, act) in [
            (AttachmentClick::Open, FileAct::Downloads),
            (AttachmentClick::Suggested, FileAct::Downloads),
            (AttachmentClick::Downloads, FileAct::Downloads),
            (AttachmentClick::SaveAs, FileAct::Choose),
            (target, invoices()),
            (AttachmentClick::Target("gone".into()), FileAct::Downloads),
        ] {
            assert_eq!(all_act(&click, Some(&saving)), act, "{click:?}");
        }
        let target = AttachmentClick::Target("demo-invoices".into());
        assert_eq!(all_act(&target, None), invoices(), "no plans: not silently to Downloads");
        assert_eq!(act_words(&invoices(), Some(&saving), false), trf("Save to {target}", &[("target", &"Invoices")]));
        assert_eq!(act_words(&FileAct::Choose, None, true), tr("Save all to folder…"));
    }

    /// The words of the tags of `item`, with whether each has the sparkles.
    fn tags_of(item: &MenuItem<'_, Message>) -> Vec<(String, bool)> {
        item.tags.iter().map(|tag| (tag.label.to_string(), tag.sparkles)).collect()
    }

    /// Task M12.6: the menu of an attachment – Open, Downloads, Save as…, the targets suggested first
    /// with where the file would go, "Suggested" with the sparkles only for a guessed category
    /// (decision 7), "Click" at what a click does – and the menu of "Save all" without Open and "Click".
    #[test]
    fn the_menu_marks_the_click_and_the_suggestion() {
        let saving = saving_of("m:p3");
        let guessed = Some(MailCategory::by_model(torro_mail::Category::Invoice, 0.9));
        let click = AttachmentClick::Target("demo-invoices".into());
        let menu = FileMenu { id: "m:p3", part: Some("2"), saving: Some(&saving), click: &click, category: guessed };
        let sections = file_menu(menu);
        assert_eq!(sections.len(), 3, "ways, targets, manage");
        let ways: Vec<String> = sections[0].items.iter().map(|item| item.label.to_string()).collect();
        assert_eq!(ways, [tr("Open"), tr("Save to Downloads"), tr("Save as…")]);
        assert!(sections[0].items.iter().all(|item| item.tags.is_empty()), "the click is the target");
        assert_eq!(sections[1].title.as_deref(), Some(tr("Save to")));
        let invoices = &sections[1].items[0];
        assert_eq!(invoices.label, "Invoices");
        assert_eq!(invoices.detail.as_deref(), Some("Invoices › 2026 › 09"), "by the date in its name");
        assert_eq!(tags_of(invoices), [(tr("Suggested").to_owned(), true), (tr("Click").to_owned(), false)]);
        let contracts = &sections[1].items[1];
        assert!(tags_of(contracts).is_empty(), "not suggested for an invoice");
        assert!(
            matches!(&invoices.on_press, Message::FileAct(id, Some(part), FileAct::Target(t)) if id == "m:p3" && part == "2" && t == "demo-invoices")
        );
        assert_eq!(sections[2].items[0].label, tr("Manage save targets"));

        // Filed by a person: still suggested, without the sparkles; the click on Open marks Open.
        let by_hand = Some(MailCategory::by_person(torro_mail::Category::Invoice));
        let menu = FileMenu { click: &OPEN, category: by_hand, ..menu };
        let sections = file_menu(menu);
        assert_eq!(tags_of(&sections[0].items[0]), [(tr("Click").to_owned(), false)]);
        assert_eq!(tags_of(&sections[1].items[0]), [(tr("Suggested").to_owned(), false)]);

        // "Save all": no Open, no "Click", each file by its own date.
        let sections = file_menu(FileMenu { part: None, ..menu });
        let ways: Vec<String> = sections[0].items.iter().map(|item| item.label.to_string()).collect();
        assert_eq!(ways, [tr("Save all to Downloads"), tr("Save all to folder…")]);
        assert!(sections.iter().flat_map(|section| &section.items).all(|item| item.tags.is_empty()));
        assert_eq!(sections[1].items[0].detail.as_deref(), Some(tr("by each file's date")));
        // Without targets – still loading – only the ways and "Manage save targets".
        assert_eq!(file_menu(FileMenu { saving: None, ..menu }).len(), 2);
        let _ = file_menu_card_lit(file_menu(menu), size::panel(), 600.0, |_| None, Some(0));
    }

    /// Task M12.6: what the hint says after saving and which folder "Show in folder" opens; the demo
    /// answers where the core would put the files, without writing one.
    #[test]
    fn the_hint_says_where_the_files_went() {
        let saving = saving_of("m:p3");
        let mail = DemoSource::new(now()).get_mail("m:p3").expect("the invoice");
        let one = demo_saved(&mail, &["2".into()], &SaveTo::Target("demo-invoices".into())).expect("planned");
        let path = "/home/anna/Documents/Invoices/2026/09/invoice-2026-09-30.pdf";
        assert_eq!(one.saved.iter().map(|file| file.path.as_str()).collect::<Vec<_>>(), [path]);
        assert!(!Path::new(path).exists(), "nothing written");
        let place = saved_place(save_place(&SaveTo::Target("demo-invoices".into()), Some(&saving), Some("2")), &one);
        assert_eq!(place, "Invoices › 2026 › 09");
        assert_eq!(saved_text(&one, &place), trf("Saved to {where}", &[("where", &place)]));
        assert_eq!(saved_folder(&one), Some(PathBuf::from("/home/anna/Documents/Invoices/2026/09")));

        let all = demo_saved(&mail, &[], &SaveTo::Downloads).expect("planned");
        assert_eq!(all.saved.len(), 2);
        let place = saved_place(save_place(&SaveTo::Downloads, Some(&saving), None), &all);
        assert_eq!(
            saved_text(&all, &place),
            trf("{n} attachments saved to {where}", &[("n", &2), ("where", &tr("Downloads"))])
        );
        assert_eq!(
            save_place(&SaveTo::Target("demo-invoices".into()), Some(&saving), None).as_deref(),
            Some("Invoices"),
            "all: the target"
        );
        assert_eq!(save_place(&SaveTo::Folder("/home/anna/Bills".into()), None, None).as_deref(), Some("Bills"));
        assert_eq!(
            save_place(&SaveTo::File("/home/anna/Bills/a.pdf".into()), None, Some("2")).as_deref(),
            Some("Bills")
        );
        // No plans when it was sent (the mail's targets could not be loaded): the folder it went to.
        let unplanned = save_place(&SaveTo::Target("demo-invoices".into()), None, Some("2"));
        assert_eq!((unplanned.as_deref(), saved_place(unplanned.clone(), &one).as_str()), (None, "09"));
        assert_eq!(demo_saved(&mail, &["9".into()], &SaveTo::Downloads), Err(InboxError::NotFound));
        assert!(demo_saved(&mail, &[], &SaveTo::File("/tmp/a.pdf".into())).is_err(), "one file at a time");
        assert_eq!(saved_folder(&SavedAttachments::default()), None);
    }

    /// Issue #501: the demo plans the mail itself as the core does – "<date> <subject>.<ext>", the
    /// subject for a target's name, the invoice suggested where a target asks for invoices – and
    /// answers where it would have put the file; the menu shows Downloads, Save as… and the targets
    /// with their paths, suggested ones first.
    #[test]
    fn the_mail_is_planned_and_saved_as_pdf_or_image() {
        let saving = saving_of("m:p3");
        let mail = DemoSource::new(now()).get_mail("m:p3").expect("the invoice");
        let day = mail.summary.date.with_timezone(&Local).format("%Y-%m-%d").to_string();
        let pdf = saving.export(ExportFormat::Pdf).expect("a PDF plan");
        let subject = mail.summary.subject.trim();
        assert_eq!(pdf.file_name, torro_mail::save_target::clean_file_name(&format!("{day} {subject}.pdf")));
        assert!(saving.export(ExportFormat::Png).is_some_and(|png| png.file_name.ends_with(".png")));
        assert!(pdf.suggested.contains(&"demo-invoices".to_owned()), "the invoice: {:?}", pdf.suggested);

        let to_target = SaveTo::Target("demo-invoices".into());
        let saved = demo_saved_mail(&mail, ExportFormat::Pdf, &to_target).expect("planned");
        let place = pdf.places.iter().find(|place| place.target == "demo-invoices").expect("a place");
        assert!(saved.path.starts_with("/home/anna/Documents/Invoices/") && saved.path.ends_with(&place.file));
        assert!(!Path::new(&saved.path).exists(), "nothing written");
        let words = save_mail_place(&to_target, Some(&saving), ExportFormat::Pdf).expect("the target's words");
        assert!(words.starts_with("Invoices"), "{words}");
        assert_eq!(saved_mail_text(&saved, &words), trf("Saved to {where}", &[("where", &words)]));
        let downloads = demo_saved_mail(&mail, ExportFormat::Png, &SaveTo::Downloads).expect("planned");
        assert!(downloads.path.ends_with(".png"));
        assert_eq!(saved_mail_place(None, &downloads), "Downloads");
        assert_eq!(
            demo_saved_mail(&mail, ExportFormat::Pdf, &SaveTo::Target("gone".into())),
            Err(InboxError::NotFound)
        );
        let odd = MessageSummary { subject: " a/b ".into(), ..mail.summary.clone() };
        assert_eq!(export_dialog_name(None, ExportFormat::Png, Some(&odd)), format!("{day} a_b.png"), "dated");
        assert_eq!(export_dialog_name(None, ExportFormat::Pdf, None), format!("{}.pdf", tr("Mail")));
        assert_eq!(export_dialog_name(Some(&saving), ExportFormat::Pdf, Some(&odd)), pdf.file_name);

        let menu = ExportMenu { id: "m:p3", format: ExportFormat::Pdf, saving: Some(&saving), category: None };
        let sections = export_menu(menu);
        let ways: Vec<String> = sections[0].items.iter().map(|item| item.label.to_string()).collect();
        assert_eq!(ways, [tr("Save to Downloads"), tr("Save as…")]);
        let first = &sections[1].items[0];
        assert_eq!((first.label.as_ref(), first.tags.len()), ("Invoices", 1), "suggested first");
        assert_eq!(
            first.detail.as_deref(),
            Some(export_place_words(&saving, "demo-invoices", ExportFormat::Pdf).as_str())
        );
        assert_eq!(export_menu(ExportMenu { saving: None, ..menu }).len(), 2, "without targets");
        let _ = file_menu_card_lit(export_menu(menu), size::panel(), 600.0, |_| None, None);
    }

    /// Some of the demo's mail, newest first, for the tests of the slim list.
    fn demo_messages() -> Vec<MessageSummary> {
        let demo = DemoSource::new(now());
        ["m:w1", "m:w2", "m:p1"]
            .into_iter()
            .map(|id| DemoSource::get_mail(&demo, id).expect("a demo mail").summary)
            .collect()
    }

    /// Issue #458: the slim list's rows are two lines of `BODY` with `space::m()` above and below and
    /// the hairline, its days head it ("Today", "Yesterday", the weekday, then the date), only where it
    /// stands by date, and the span of a row counts the heads above it and its own day's.
    #[test]
    fn the_slim_list_has_two_lines_a_mail_under_the_heads_of_its_days() {
        assert_eq!(list::slim_air(), space::m() + size::HAIRLINE, "13 in the standard, as #458 asks");
        assert_eq!(
            list::slim_message_height(),
            2.0 * typo::line_height(typo::body()) + 2.0 * list::slim_air() + size::HAIRLINE
        );
        let today = NaiveDate::from_ymd_opt(2026, 11, 5).expect("a day");
        let day = |back: u64| today - chrono::Days::new(back);
        assert_eq!(day_label(today, today), tr("Today"));
        assert_eq!(day_label(day(1), today), tr("Yesterday"));
        assert_eq!(day_label(day(3), today), datetime::weekday_name(day(3), false));
        assert_eq!(day_label(day(7), today), datetime::format_day_month(day(7)));
        let old = NaiveDate::from_ymd_opt(2025, 12, 24).expect("a day");
        assert!(day_label(old, today).contains("2025") || day_label(old, today).contains("25"), "the year");
        assert!(day_heads(&View::All), "All stands by date");
        let relevance =
            View::Search(crate::search::SearchView::new("x", crate::search::Scope::All, MailSort::Relevance));
        assert!(!day_heads(&relevance), "no heads by relevance");
        let mut messages = demo_messages();
        messages.truncate(3);
        let (row, head) = (list::slim_message_height(), list::day_head_height());
        let first = slim_span(&messages, 0, true).expect("a row");
        assert_eq!(first, (0.0, head + row), "the first row with its day's head");
        let flat = slim_span(&messages, 2, false).expect("a row");
        assert_eq!(flat, (2.0 * row, 3.0 * row), "without heads every row as high as the next");
        assert!(slim_span(&messages, 3, true).is_none());
    }

    /// Issue #458: the circle shows the skull for unwanted mail, the portrait for a person's category,
    /// the category's own mark otherwise and the envelope without one.
    #[test]
    fn the_circle_shows_who_or_what_wrote() {
        use torro_mail::Category;
        let message = |category: Option<Category>| MessageSummary {
            category: category.map(MailCategory::by_rule),
            ..demo_messages().remove(0)
        };
        assert_eq!(face_of(&message(None), &[]), widgets::Face::Icon(Icon::Mail));
        assert_eq!(face_of(&message(Some(Category::Spam)), &[]), widgets::Face::Junk);
        assert_eq!(face_of(&message(Some(Category::Phishing)), &[]), widgets::Face::Junk);
        assert_eq!(face_of(&message(Some(Category::Personal)), &[]), widgets::Face::Portrait);
        assert_eq!(face_of(&message(Some(Category::Newsletter)), &[]), widgets::Face::Icon(Icon::Newspaper));
        assert_eq!(face_of(&message(Some(Category::Receipt)), &[]), widgets::Face::Icon(Icon::Receipt));
    }

    /// Issues #485, #613 and #635: a mail's category stands at the right end of a slim row's second
    /// line, after the marks, as a pill or as a square field as high as the pill, with the category's
    /// icon on its main category's colour; the field's tooltip names it and says when a model only
    /// suggested it. A row without a category gets none; the reader's head puts it under the date.
    #[test]
    fn the_category_stands_at_the_end_of_a_slim_rows_second_line() {
        use torro_mail::Category;
        let confirmed = MailCategory::by_rule(Category::Newsletter);
        let (symbol, group, tip) = category_field_look(confirmed, &[]);
        assert_eq!(symbol, Icon::Newspaper);
        assert_eq!(group, group_mark(CategoryGroup::Info).1, "the colour of its main category");
        assert_eq!(tip, category_look(&[], Category::Newsletter).0);
        assert_eq!(category_field(confirmed, &[]).1, widgets::category_pill_height(), "as high as the pill");
        let guessed = MailCategory { source: torro_mail::CategorySource::Model, ..confirmed };
        let (_, _, tip) = category_field_look(guessed, &[]);
        assert_eq!(tip, category_words(guessed, &[]), "the tooltip says it is a suggestion");
        let source = function_source(include_str!("mail.rs"), "slim_row");
        assert!(!source.contains("marks.extend(message.category"), "not a mark of the second line");
        assert!(source.contains("let category = message.category.map("), "only with a category");
        assert!(source.contains("        category,\n"), "handed to the slim row");
        let rows = function_source(include_str!("list.rs"), "slim_mail_content");
        assert!(!rows.contains("first.push(category"), "not in the first line");
        let marks = rows.find("for (mark, _) in marks").expect("the marks");
        assert!(rows[marks..].contains("second.push(category)"), "after the marks of the second line");
        let head = function_source(include_str!("mail.rs"), "sender_block");
        assert!(!head.contains("first.push(pill)"), "not at the sender's name in the head");
    }

    fn addressee(name: Option<&str>, address: &str) -> MailAddress {
        MailAddress { name: name.map(String::from), address: address.into() }
    }

    /// Issue #905, decision 4: "Copy name and address" writes what an address field takes.
    #[test]
    fn name_and_address_is_what_an_address_field_takes() {
        assert_eq!(name_and_address(&addressee(Some("Anna Berg"), "anna@firma.de")), "Anna Berg <anna@firma.de>");
        assert_eq!(name_and_address(&addressee(None, "anna@firma.de")), "anna@firma.de", "no name: the address");
        assert_eq!(name_and_address(&addressee(Some("  "), "anna@firma.de")), "anna@firma.de", "an empty name");
        assert_eq!(
            name_and_address(&addressee(Some("ANNA@firma.de"), "anna@firma.de")),
            "anna@firma.de",
            "the address again"
        );
        assert_eq!(name_and_address(&addressee(Some("Berg, Anna"), "anna@firma.de")), "\"Berg, Anna\" <anna@firma.de>");
        assert_eq!(
            name_and_address(&addressee(Some("Anna \"AB\" Berg"), "anna@firma.de")),
            "\"Anna \\\"AB\\\" Berg\" <anna@firma.de>",
            "quotes escaped"
        );
        assert_eq!(name_and_address(&addressee(Some("Anna\nBerg"), "anna@firma.de")), "Anna Berg <anna@firma.de>");
    }

    /// Issue #905: who fits in the head's line; the rest stands behind "+N", the sender always shows.
    #[test]
    fn people_shown_keeps_room_for_the_rest() {
        assert_eq!(people_shown(&[100.0, 50.0, 50.0], 200.0, 30.0), 3, "all fit, no +N");
        assert_eq!(people_shown(&[100.0, 50.0, 50.0], 170.0, 40.0), 1, "room for +N: one");
        assert_eq!(people_shown(&[100.0, 50.0, 50.0], 190.0, 20.0), 2);
        assert_eq!(people_shown(&[300.0, 50.0], 100.0, 30.0), 1, "the sender always");
        assert_eq!(people_shown(&[], 100.0, 30.0), 0);
    }

    /// Issue #905: the menu of a person copies exactly their address, or name and address; without a
    /// name only the address.
    #[test]
    fn a_persons_menu_copies_the_address_or_name_and_address() {
        let copies = |sections: Vec<MenuSection<'_, Message>>| -> Vec<(String, String)> {
            sections
                .into_iter()
                .flat_map(|section| section.items)
                .map(|item| match item.on_press {
                    Message::CopyAddress(text) => (item.label.to_string(), text),
                    other => panic!("only copies: {other:?}"),
                })
                .collect()
        };
        let menu = person_menu(&addressee(Some("Paul Kern"), "paul@kern.de"));
        assert_eq!(menu[0].title.as_deref(), Some("Paul Kern"));
        assert_eq!(
            copies(menu),
            [
                (tr("Copy address").to_owned(), "paul@kern.de".to_owned()),
                (tr("Copy name and address").to_owned(), "Paul Kern <paul@kern.de>".to_owned()),
            ]
        );
        let bare = person_menu(&addressee(None, "it@x.example"));
        assert_eq!(bare[0].title.as_deref(), Some("it@x.example"));
        assert_eq!(copies(bare), [(tr("Copy address").to_owned(), "it@x.example".to_owned())]);
        let _ = widgets::menu(person_menu(&addressee(Some("Paul Kern"), "paul@kern.de")));
    }

    /// Issue #905: the people in the head – the sender, To and, once loaded, Cc – by their place.
    #[test]
    fn a_head_person_is_found_in_its_mail() {
        reading_of("m:p3", MailFormat::Text, true, |reading| {
            let summary = reading.summary().expect("a summary");
            let from = HeadPerson::From.who(summary, reading.loaded);
            assert_eq!(from, summary.from.as_ref());
            assert_eq!(HeadPerson::To(0).who(summary, reading.loaded), summary.to.first());
            assert_eq!(HeadPerson::To(99).who(summary, reading.loaded), None);
            assert_eq!(HeadPerson::Cc(0).who(summary, None), None, "no copies before the mail is loaded");
        });
    }

    /// Issue #905: in a narrow head the recipients who do not fit stand behind "+N", with "+N" they all
    /// show; a click or a right-click on a person asks for their menu.
    #[test]
    fn the_head_shows_every_person_as_a_target() {
        use iced_test::selector::Candidate;
        reading_of("m:p3", MailFormat::Text, false, |reading| {
            let mut summary = reading.summary().expect("a summary").clone();
            summary.category = None;
            summary.to = vec![
                addressee(Some("Paul Kern"), "paul@kern.de"),
                addressee(Some("Lea Roth"), "lea@roth.de"),
                addressee(Some("Jan Wolf"), "jan@wolf.de"),
                addressee(Some("Eva Lind"), "eva@lind.de"),
            ];
            let reading = Reading { summary: Some(&summary), loaded: None, ..*reading };
            let has = |ui: &mut iced_test::Simulator<'_, Message>, text: &str| {
                ui.find(|candidate: Candidate<'_>| match candidate {
                    Candidate::Text { content, .. } if content == text => Some(()),
                    _ => None,
                })
                .is_ok()
            };
            let anchors = detail::Anchors::default();
            let (_one, mut wide) =
                crate::simulator(iced::Size::new(900.0, 200.0), sender_block(&reading, &summary, 900.0, &anchors));
            assert!(["Paul Kern", "Lea Roth", "Jan Wolf", "Eva Lind"].iter().all(|name| has(&mut wide, name)));
            assert!(!has(&mut wide, "+1") && !has(&mut wide, "+2") && !has(&mut wide, "+3"), "all fit");
            drop(wide);
            drop(_one);
            let (_one, mut narrow) =
                crate::simulator(iced::Size::new(260.0, 200.0), sender_block(&reading, &summary, 260.0, &anchors));
            assert!(!has(&mut narrow, "Eva Lind"), "the last one is behind +N");
            assert!((1..=4).any(|n| has(&mut narrow, &format!("+{n}"))), "+N says how many more");
            drop(narrow);
            drop(_one);
            let open = Reading { people_open: true, ..reading };
            let (_one, mut opened) =
                crate::simulator(iced::Size::new(260.0, 400.0), sender_block(&open, &summary, 260.0, &anchors));
            assert!(["Paul Kern", "Lea Roth", "Jan Wolf", "Eva Lind"].iter().all(|name| has(&mut opened, name)));
            assert!(has(&mut opened, tr("Show less")));
            let _ = opened.click("Lea Roth").expect("Lea Roth is a button");
            let right = iced::Event::Mouse(iced::mouse::Event::ButtonPressed(iced::mouse::Button::Right));
            let _ = opened.simulate([right]);
            let asked: Vec<_> = opened
                .into_messages()
                .filter_map(|message| match message {
                    Message::ContextPerson(person, point) => Some((person, point.is_some())),
                    _ => None,
                })
                .collect();
            assert_eq!(asked, [(HeadPerson::To(1), false), (HeadPerson::To(1), true)], "click, then right-click");
        });
    }

    /// Issue #635: in the reader's head the category ends on the date's right edge, under it – the
    /// whole pill where the address line keeps its text, else only the field.
    #[test]
    fn the_head_puts_the_category_under_the_date() {
        use iced_test::selector::Candidate;
        use torro_mail::Category;
        reading_of("m:p3", MailFormat::Text, true, |reading| {
            let mut summary = reading.summary.expect("a summary").clone();
            summary.category = Some(MailCategory::by_rule(Category::Newsletter));
            let reading = Reading { summary: Some(&summary), ..*reading };
            let label = category_look(&[], Category::Newsletter).0;
            let pill = widgets::category_pill_width(&label);
            let field = widgets::category_pill_height();
            let date = torro_gui::datetime::format_moment(summary.date, reading.now);
            // (room, expected width of the category's box)
            for (room, expected) in [(900.0, pill), (190.0, field)] {
                let (_one, mut ui) = crate::simulator(
                    iced::Size::new(room, 400.0),
                    sender_block(&reading, &summary, room, &detail::Anchors::default()),
                );
                let date_box = ui
                    .find(|candidate: Candidate<'_>| match candidate {
                        Candidate::Text { content, bounds, .. } if content == date => Some(bounds),
                        _ => None,
                    })
                    .expect("the date");
                let category = ui
                    .find(|candidate: Candidate<'_>| match candidate {
                        Candidate::Container { bounds, .. }
                            // Under the date and ending with it: the "+N" of the names (issue #905) can be
                            // as wide, but never ends at the date's right edge.
                            if (bounds.width - expected).abs() < 3.0
                                && bounds.y > date_box.y
                                && (bounds.x + bounds.width - (date_box.x + date_box.width)).abs() < 0.5 =>
                        {
                            Some(bounds)
                        }
                        _ => None,
                    })
                    .expect("the category under the date");
                assert!(
                    (category.x + category.width - (date_box.x + date_box.width)).abs() < 0.5,
                    "at {room}: category {category:?}, date {date_box:?}"
                );
            }
        });
    }

    /// Issue #453: a held logo stands in the circle, but unwanted mail keeps the skull and "Sent"
    /// the recipient's mark; a logo asked for or missing leaves the mark.
    #[test]
    fn the_logo_comes_after_unwanted_and_never_in_sent() {
        let handle = iced::widget::image::Handle::from_bytes(demo_logo());
        let mut logos = Logos::from([("github.example".to_string(), Logo::Here(handle))]);
        let mut message = demo::mail_sample(now()).remove(0).summary;
        message.logo = Some("github.example".into());
        let mail = widgets::Face::Icon(Icon::Mail);
        assert!(logo_for(&logos, &message, mail, false).is_some());
        assert!(logo_for(&logos, &message, widgets::Face::Junk, false).is_none(), "unwanted keeps the skull");
        assert!(logo_for(&logos, &message, mail, true).is_none(), "Sent shows the recipient");
        logos.insert("github.example".into(), Logo::Asked);
        assert!(logo_for(&logos, &message, mail, false).is_none(), "not in yet");
        logos.insert("github.example".into(), Logo::Failed(std::time::Instant::now()));
        assert!(logo_for(&logos, &message, mail, false).is_none(), "could not be asked");
        logos.insert("github.example".into(), Logo::Missing);
        assert!(logo_for(&logos, &message, mail, false).is_none(), "missing leaves the same circle");
        logos.clear();
        assert!(logo_for(&logos, &message, widgets::Face::Portrait, false).is_none(), "not asked yet");
        message.logo = None;
        assert!(logo_for(&logos, &message, mail, false).is_none(), "the core named none");
        assert!(image::load_from_memory(&demo_logo()).is_ok(), "the demo's mark is a picture");
    }

    #[tokio::test]
    async fn demo_has_round_and_rectangular_logos_but_no_logo_without_a_domain() {
        let demo = DemoSource::new(now());
        let round = demo.sender_logo("m:w3".into()).await.expect("round sender").expect("a logo");
        let rectangle = demo.sender_logo("m:w1".into()).await.expect("rectangular sender").expect("a logo");
        assert_ne!(round, rectangle);
        for bytes in [round, rectangle] {
            let image = image::load_from_memory(&bytes).expect("PNG").to_rgba8();
            assert_eq!(image.dimensions(), (128, 128));
            assert_eq!(image.get_pixel(0, 0)[3], 0);
        }
        assert!(demo.sender_logo("m:p1".into()).await.expect("other sender").is_none());
    }

    /// Opt-in integration proof: PNGs emitted by the core's processing_proofs test pass through
    /// the real circle_of widget, not a synthetic demo substitute. Each source is shown at the
    /// list and reader sizes. Run with WGPU_BACKEND=gl for synchronous headless image loading.
    #[test]
    fn published_pipeline_logos_draw_in_the_real_circle_widget() {
        use iced::widget::image::Handle;
        use torro_gui::shots::{Shots, write};
        let Some(dir) = std::env::var_os("TORRO_LOGO_INPUTS").map(std::path::PathBuf::from) else { return };
        let handles = ["github-mark-result.png", "published-black-tile-result.png"].map(|name| {
            let bytes = std::fs::read(dir.join(name)).expect("fresh core pipeline result");
            assert_eq!(image::load_from_memory(&bytes).expect("core PNG").width(), 128);
            Handle::from_bytes(bytes)
        });
        fn view(handles: &[Handle; 2]) -> Element<'_, ()> {
            let [github, tile] = handles;
            let face = widgets::Face::Icon(Icon::Mail);
            container(
                row![
                    circle_of(face, None, Some(github), layout::list().avatar),
                    circle_of(face, None, Some(github), size::avatar_lg()),
                    circle_of(face, None, Some(tile), layout::list().avatar),
                    circle_of(face, None, Some(tile), size::avatar_lg())
                ]
                .spacing(space::l()),
            )
            .padding(space::m())
            .width(Fill)
            .height(Fill)
            .style(style::container::panel)
            .into()
        }
        for (name, theme) in [("light", Theme::Light), ("dark", Theme::Dark)] {
            let handles = handles.clone();
            let app = iced::application(move || handles.clone(), |_: &mut [Handle; 2], _: ()| iced::Task::none(), view)
                .theme(move |_: &[Handle; 2]| theme.clone())
                .settings(torro_gui::settings());
            let args = [
                "--demo".to_string(),
                "--shots".into(),
                dir.join("widgets").to_str().expect("path").into(),
                "--shot-size".into(),
                "320x120".into(),
                "--appearance".into(),
                name.into(),
            ];
            let shots = Shots::from_args("published-sender-logos", &args).expect("valid shots").expect("requested");
            let files = write(&app, &shots).expect("real widget rendered");
            assert_eq!(files.len(), 1);
            let proof = image::open(&files[0]).expect("widget PNG").to_rgb8();
            let scale = proof.width() as f32 / 320.0;
            let mut x = space::m();
            for (index, edge) in [layout::list().avatar, size::avatar_lg(), layout::list().avatar, size::avatar_lg()]
                .into_iter()
                .enumerate()
            {
                let (left, top, side) = ((x * scale) as u32, (space::m() * scale) as u32, (edge * scale) as u32);
                let (mut dark, mut bright, mut green) = (0, 0, 0);
                for y in top..top + side {
                    for x in left..left + side {
                        let p = proof.get_pixel(x, y);
                        dark += usize::from(p.0.iter().all(|c| *c < 90));
                        bright += usize::from(p.0.iter().all(|c| *c > 200));
                        green += usize::from(p[1] > p[0].saturating_add(25) && p[1] > p[2].saturating_add(5));
                    }
                }
                let area = (side * side) as usize;
                assert!(dark > area / 6, "{name} avatar {index}: the dark mark/carrier is loaded");
                assert!(
                    bright > area / if index < 2 { 8 } else { 40 },
                    "{name} avatar {index}: the cat/globe is visible"
                );
                if index >= 2 {
                    assert!(green > area / 200, "{name} avatar {index}: the coloured ring is visible");
                }
                x += edge + space::l();
            }
        }
    }

    /// The source of the function `name` in this file, up to its closing brace.
    fn function_source<'s>(source: &'s str, name: &str) -> &'s str {
        let start = [format!("fn {name}<"), format!("fn {name}(")]
            .iter()
            .find_map(|head| source.find(head.as_str()))
            .expect("the function");
        let rest = &source[start..];
        &rest[..rest.find("\n}\n").expect("its end")]
    }

    /// Task E11.3: the reader has no red button – no part of it draws `style::button::primary`; Reply
    /// stands in the rail in the accent (task E14.3).
    #[test]
    fn the_reader_has_no_red_button() {
        let source = include_str!("mail.rs");
        let parts = [
            "reader",
            "reader_mail",
            "head",
            "sender_block",
            "attachment_line",
            "attachment_row",
            "action_groups",
            // The mail window's panel (task E11.4).
            "entry_panel",
            "command_body",
            "sender_block",
            "panel_letter",
            "panel_foot",
            "attachment_rows",
        ];
        for name in parts {
            assert!(!function_source(source, name).contains(concat!("button::", "primary")), "{name}");
        }
        // The check sees the panel's Reply, which stays primary in the hub (task E9.4).
        assert!(function_source(source, "panel_standards").contains(concat!("button::", "primary")));
    }

    /// Task E14.3: the reader and the mail window's panel have no bar over the mail and no buttons in
    /// the head – the rail beside the reader, the window's `Panel::side` beside the panel –, and the
    /// panel's footer holds only the attachments; the split of task E9.4 stays for the hub and the
    /// App Feed.
    #[test]
    fn the_mail_windows_reader_and_panel_leave_the_actions_to_the_rail() {
        let source = include_str!("mail.rs");
        let reader = function_source(source, "reader");
        // Issue #899: the interaction rail stands at the window's edge, nothing lies over the reader.
        assert!(!reader.contains("floating_rail"), "no rail floats over the reader any more");
        for name in ["reader", "sender_block", "command_body", "panel", "entry_panel", "panel_foot"] {
            let body = function_source(source, name);
            for part in [".bar(", "_button(", "segmented(", "view_controls("] {
                assert!(!body.contains(part), "{name}: {part}");
            }
        }
        let command = function_source(source, "command_body");
        for part in ["head_in(", "detail::properties(", "panel_letter("] {
            assert!(command.contains(part), "{part}");
        }
        assert!(!command.contains("floating_rail_room()"), "no room for a floating rail (#899)");
        assert!(
            command.contains("head_in(reading, entry, room, 0.0, anchors)"),
            "the head, which has no subject (#457)"
        );
        // Issue #899: no head keeps room for a floating rail any more, in the panel and in the reader.
        assert!(reader.contains("head_in(&reading, entry, widths.head, 0.0, &anchors)"), "the reader's head too");
        let head_in = function_source(source, "head_in");
        assert!(!head_in.contains("{ clearance } else { 0.0 }"), "not only invitations keep clear");
        assert!(!command.contains("panel_standards") && !command.contains("header("), "none of the split");
        let split = function_source(source, "split_body");
        assert!(split.contains("panel_standards(") && split.contains("header("), "the hub's panel as in E9.4");
        let width = size::panel();
        let anchors = detail::Anchors::default();
        reading_of("m:w1", MailFormat::Html, true, |reading| {
            assert_eq!(panel_foot(reading, &anchors).len(), 1, "the sheet's row");
        });
        reading_of("m:p2", MailFormat::Html, true, |reading| {
            assert!(panel_foot(reading, &anchors).is_empty(), "no attachments, no footer: the switches are in More");
        });
        reading_of("m:w1", MailFormat::Html, false, |reading| {
            assert!(panel_foot(reading, &anchors).is_empty(), "no footer while the mail loads");
        });
        let item = mail_entry();
        let entry = ReaderEntry { item: &item, hide: true };
        reading_of("m:w1", MailFormat::Html, true, |reading| {
            let anchors = detail::Anchors::default();
            for width in [width, 480.0, 0.0] {
                let _ = entry_panel(reading, entry, tr("For me").to_owned(), width, &anchors, None);
                let _ = panel(reading, None, &anchors, Bars::Command { entry: None, width }, None);
                // The mail window's panels take the mail's row as their head (issue #457).
                let head = || Some(iced::widget::Space::new().into());
                let _ = entry_panel(reading, entry, tr("For me").to_owned(), width, &anchors, head());
                let _ = panel(reading, None, &anchors, Bars::Command { entry: None, width }, head());
            }
        });
    }

    #[test]
    fn files_that_run_programs_are_not_opened() {
        for risky in ["setup.exe", "install.SH", "x.desktop", "Report.pdf.js", "tool.app", "no-extension"] {
            assert!(runs_programs(risky), "{risky}");
        }
        for safe in ["budget-q4.csv", "Invoice.PDF", "photo.jpg", "minutes.txt"] {
            assert!(!runs_programs(safe), "{safe}");
        }
    }

    #[test]
    fn people_and_sizes_read_well() {
        let jonas = MailAddress { name: Some("Jonas\nWeber".into()), address: "jonas@x.example".into() };
        assert_eq!(person(&jonas), "Jonas Weber <jonas@x.example>");
        let bare = MailAddress { name: Some("  ".into()), address: "it@x.example".into() };
        assert_eq!((person(&bare), sender_name(Some(&bare))), ("it@x.example".into(), "it@x.example".into()));
        assert_eq!(sender_name(None), tr("Unknown sender"));
        assert_eq!(size_text(860), trf("{n} B", &[("n", &860)]));
        assert_eq!(size_text(2_340), trf("{n} KB", &[("n", &3)]));
        assert_eq!(size_text(5 * 1024 * 1024), trf("{n} MB", &[("n", &5)]));
    }

    #[test]
    fn a_message_row_names_its_sender_and_domain_like_an_entry() {
        let who =
            |name: Option<&str>, address: &str| MailAddress { name: name.map(String::from), address: address.into() };
        let jonas = who(Some("Jonas Weber"), "jonas.weber@Work.Example.org");
        assert_eq!(sender_parts(Some(&jonas)), ("Jonas Weber".into(), Some("work.example.org".into())));
        let bare = who(None, "paul@example.org");
        assert_eq!(sender_parts(Some(&bare)), ("paul@example.org".into(), None), "no domain beside the address");
        assert_eq!(sender_parts(None), (tr("Unknown sender").to_owned(), None));
    }

    #[test]
    fn the_hint_names_what_was_opened() {
        let file = opened_text(&Opened::File(PathBuf::from("/tmp/a/budget.csv")));
        assert_eq!(file, trf("Opened {file}", &[("file", &"budget.csv")]));
        let folder = opened_text(&Opened::Folder(PathBuf::from("/tmp/a/setup.exe")));
        assert!(folder.contains("setup.exe"), "{folder}");
    }

    #[test]
    fn every_demo_mail_builds_a_list_and_a_panel() {
        let mail = demo::mail_sample(now());
        let summaries: Vec<MessageSummary> = mail.iter().map(|m| m.summary.clone()).collect();
        let folders = folders();
        let folder = FolderView::of(first_inbox(&folders).expect("an inbox"));
        let search = crate::search::SearchView::new("budget", crate::search::Scope::All, MailSort::Relevance);
        let views = [View::Folder(folder.clone()), View::Mail, View::Search(search)];
        // A search's matches in the subject and the passage of the first message (issue #136).
        let hit = |text: &str, hit| torro_ipc::mail::HighlightSpan { text: text.into(), hit };
        let highlights = [MailHighlight {
            id: summaries[0].id.clone(),
            subject: vec![hit("Budget", true), hit(" review", false)],
            snippet: vec![hit("the travel ", false), hit("budget", true), hit(" before Thursday", false)],
        }];
        let looks = [Look::Rows, Look::Cards];
        let all = iced::futures::executor::block_on(torro_inbox::InboxSource::list_items(
            &DemoSource::new(now()),
            Default::default(),
        ))
        .expect("the demo answers");
        for accounts in [Vec::new(), vec!["anna@work.example.org", "anna@example.org"]] {
            for (view, look) in views.iter().flat_map(|view| looks.map(|look| (view, look))) {
                for (messages, bare) in [(&summaries[..], false), (&summaries[..], true), (&[], true)] {
                    let data = MailList {
                        logos: no_logos(),
                        categories: &[],
                        messages,
                        view,
                        no_accounts: false,
                        selected: Some("m:w1"),
                        selected_ids: &[],
                        now: now(),
                        anchors: detail::Anchors::default(),
                        accounts: accounts.clone(),
                        more: true,
                        more_failed: false,
                        more_round: 0,
                        attention: Color::BLACK,
                        look,
                        entries: &all,
                        folders: &folders,
                        highlights: &highlights,
                        text: Color::BLACK,
                        bare,
                    };
                    let _ = list(data);
                }
            }
        }
        let entry = all.iter().find(|item| item.source.kind == SourceKind::Mail).cloned().expect("mail");
        let open = task(false);
        let done = ItemTask { due: Some(TaskDue::Date(now().date_naive())), ..task(true) };
        for (message, task) in mail.iter().zip([None, Some(&open), Some(&done)].into_iter().cycle()) {
            let loaded = Ok(message.clone());
            let text = Selectable::new(&text_of(message));
            // The HTML of a mail that has it (task M9.7), as HTML once and as text once.
            let html = HtmlMail::new(message, &Arc::new(DemoSource::new(now())), true, false);
            for loaded in [None, Some(&loaded)] {
                for read in [false, true] {
                    let format = if read { MailFormat::Text } else { MailFormat::Html };
                    let html = html.as_ref().map(|html| HtmlReading {
                        content: &html.content,
                        format,
                        scheme: Scheme::Dark,
                        scale: 1.0,
                        images_once: false,
                    });
                    let saving = iced::futures::executor::block_on(MailSource::save_targets(
                        &DemoSource::new(now()),
                        Some(message.summary.id.clone()),
                    ))
                    .expect("the demo plans");
                    let none_left = HashSet::new();
                    let reading = Reading {
                        workflows: None,
                        logos: no_logos(),
                        sent: false,
                        categories: &[],
                        task,
                        id: &message.summary.id,
                        summary: Some(&message.summary),
                        loaded,
                        now: now(),
                        text: &text,
                        attention: Color::BLACK,
                        in_trash: false,
                        in_drafts: false,
                        deciding: false,
                        dated: true,
                        read,
                        answering: false,
                        invite: InviteSide::default(),
                        html,
                        saving: Some(&saving),
                        click: &OPEN,
                        file_menu: Some(0),
                        person_menu: None,
                        people_open: false,
                        unsubscribed: &none_left,
                        suggestions: &[],
                        kinds: None,
                        contact_book: false,
                        contact_busy: false,
                        saves: None,
                    };
                    let anchors = detail::Anchors::default();
                    let _ = panel(&reading, Some(&folder), &anchors, Bars::Split, None);
                    for entry in [None, Some(ReaderEntry { item: &entry, hide: true })] {
                        // The mail window's panel (task E11.4), over the medium window and filling a
                        // narrow one.
                        for width in [size::panel(), 480.0] {
                            let _ = panel(&reading, Some(&folder), &anchors, Bars::Command { entry, width }, None);
                            let _ = body(&reading, Bars::Command { entry, width }, &anchors);
                            if let Some(entry) = entry {
                                let _ = entry_panel(&reading, entry, tr("For me").to_owned(), width, &anchors, None);
                            }
                        }
                        let _ = body(&reading, Bars::Split, &anchors);
                        let _ = action_groups(&reading, entry, &folders, true, &anchors);
                        let _ = rail_groups(&reading, entry, &folders, true, &anchors);
                        let _ = reader(reading, entry, &anchors);
                        // The reader's head, which it lays out only once it knows its width.
                        let _ = head(&reading, entry, 900.0);
                    }
                    let _ = reader_mail(&reading, reader_widths(900.0));
                    let _ = attachment_line(&reading, &anchors, 900.0, layout::page_padding().left, 0.0);
                }
            }
        }
    }

    /// Task E8.11 (finding 3): an invitation's row in a search of the hub offers Later and the bell
    /// for its entry, as the same mail does under "For me"; without an open entry only the answers and
    /// Task; a message as any has Archive · Delete · Task (issue #118).
    #[test]
    fn an_invitation_row_offers_later_and_more_for_its_entry() {
        let mut message = demo::mail_sample(now()).remove(0).summary;
        let start = now() + chrono::TimeDelta::days(1);
        message.invite = Some(Invite { title: "Planning".into(), start, end: None, all_day: false, answered: None });
        let all = iced::futures::executor::block_on(torro_inbox::InboxSource::list_items(
            &DemoSource::new(now()),
            Default::default(),
        ))
        .expect("the demo answers");
        let mail = all.iter().find(|item| item.source.kind == SourceKind::Mail).expect("a mail entry");
        let entry = Item { link: Some(Link::Mail { message: message.id.clone() }), state: State::New, ..mail.clone() };
        let entries = [entry.clone()];
        let words =
            |buttons: &[RowAction<'_, Message>]| buttons.iter().map(|b| b.label.to_string()).collect::<Vec<_>>();
        let folders = folders();
        let (buttons, more) = message_buttons(&message, &entries, &folders, now());
        assert_eq!(words(&buttons), [tr("Accept"), tr("Maybe"), tr("Decline"), tr("Later"), tr("Task")]);
        assert!(matches!(&buttons[3].on_press, Message::Act(id, Key::Snooze) if *id == entry.id));
        assert!(matches!(more.map(|more| more.on_press), Some(Message::Act(id, Key::Hide)) if id == entry.id));
        let (alone, more) = message_buttons(&message, &[], &folders, now());
        assert_eq!(words(&alone), [tr("Accept"), tr("Maybe"), tr("Decline"), tr("Task")], "no entry: no Later");
        let more = more.expect("the bell (issue #123)");
        assert_eq!((more.icon, more.label.to_string()), (Icon::BellOff, tr("Mute…").to_owned()));
        assert!(matches!(more.on_press, Message::Act(id, Key::Hide) if id == message.id), "the message's own");
        let done = Item { state: State::Done { at: now() }, ..entry.clone() };
        assert_eq!(message_buttons(&message, &[done], &folders, now()).0.len(), 4, "a done entry is put away");
        let plain = MessageSummary { invite: None, ..message.clone() };
        let words_of = words(&message_buttons(&plain, &entries, &folders, now()).0);
        assert_eq!(words_of, [trc("action", "Archive"), tr("Delete"), tr("Task")]);
    }

    /// Task E14.2: in the mail window (bare rows) the selected message's row holds no buttons – a
    /// plain message and an invitation alike – and stays as high as any row; outside it (a search of
    /// mail in the hub) the selected row keeps its strip: the buttons and the bell last.
    #[test]
    fn a_messages_row_in_the_mail_window_has_no_buttons() {
        let folders = folders();
        let view = View::Mail;
        let mut invitation = demo::mail_sample(now()).remove(0).summary;
        let start = now() + chrono::TimeDelta::days(1);
        invitation.invite = Some(Invite { title: "Planning".into(), start, end: None, all_day: false, answered: None });
        let plain = MessageSummary { invite: None, ..invitation.clone() };
        let messages = [plain.clone(), invitation.clone()];
        let data = |bare, selected: &'static str| MailList {
            logos: no_logos(),
            categories: &[],
            messages: &messages,
            view: &view,
            no_accounts: false,
            selected: Some(selected),
            selected_ids: &[],
            now: now(),
            anchors: detail::Anchors::default(),
            accounts: Vec::new(),
            more: false,
            more_failed: false,
            more_round: 0,
            attention: Color::BLACK,
            look: Look::Rows,
            entries: &[],
            folders: &folders,
            highlights: &[],
            text: Color::BLACK,
            bare,
        };
        for message in &messages {
            let bare = MailList { selected: Some(message.id.as_str()), ..data(true, "") };
            assert!(row_buttons(&bare, message).is_empty(), "{}: no buttons in the mail window", message.id);
            let hub = MailList { selected: Some(message.id.as_str()), ..data(false, "") };
            let (mut buttons, more) = message_buttons(message, &[], &folders, now());
            buttons.extend(more);
            let words =
                |actions: &[RowAction<'_, Message>]| actions.iter().map(|a| a.label.to_string()).collect::<Vec<_>>();
            assert_eq!(words(&row_buttons(&hub, message)), words(&buttons), "the hub's strip, the bell last");
            assert!(row_buttons(&data(false, "someone-else"), message).is_empty(), "only the cursor's row");
            for width in [0.0, 240.0, 480.0] {
                let _ = message_row(&bare, message, width);
            }
        }
    }

    /// Issue #118: a message's row and card file it – Archive (`e`) and Delete (`#`) send what the
    /// keys send – and never offer Reply, which stands in the reader only. A button the account
    /// cannot carry out is not there: no archive folder, no Archive; in the trash, no Delete.
    #[test]
    fn a_message_is_archived_and_deleted_from_its_row_never_replied_to() {
        let message = MessageSummary { invite: None, ..demo::mail_sample(now()).remove(0).summary };
        let folders = folders();
        let (buttons, more) = message_buttons(&message, &[], &folders, now());
        let sent: Vec<&Message> = buttons.iter().map(|button| &button.on_press).collect();
        assert!(matches!(sent[0], Message::Mail(MailAction::Archive, id) if *id == message.id), "{sent:?}");
        assert!(matches!(sent[1], Message::Mail(MailAction::Delete, id) if *id == message.id), "{sent:?}");
        assert!(matches!(sent[2], Message::Act(id, Key::MakeTask) if *id == message.id), "{sent:?}");
        assert_eq!(buttons.iter().map(|button| button.key).collect::<Vec<_>>(), ["E", "#", "T"]);
        let bell = more.map(|more| more.on_press);
        assert!(matches!(bell, Some(Message::Act(id, Key::Hide)) if id == message.id), "the bell (issue #123)");
        assert!(!sent.iter().any(|message| matches!(message, Message::Mail(MailAction::Reply, _))));

        let words =
            |actions: Vec<RowAction<'_, Message>>| actions.iter().map(|a| a.label.to_string()).collect::<Vec<_>>();
        let without = |role| folders.iter().filter(|f| f.role != Some(role)).cloned().collect::<Vec<_>>();
        let filed = |folders: &[Folder], folder: Option<&str>| {
            words(filing_actions(folders, &message.account, folder, &message.id, "E"))
        };
        assert_eq!(filed(&without(Role::Archive), None), [tr("Delete")], "no archive folder");
        assert_eq!(filed(&without(Role::Trash), None), [trc("action", "Archive")], "no trash");
        let of =
            |role| folders.iter().find(|f| f.account == message.account && f.role == Some(role)).map(|f| f.id.as_str());
        assert_eq!(filed(&folders, of(Role::Trash)), [trc("action", "Archive")], "in the trash already");
        assert_eq!(filed(&folders, of(Role::Archive)), [tr("Delete")], "archived already");
        assert!(filed(&[], None).is_empty(), "folders not known yet");
    }

    /// Task E8.11 (finding 5): a message's card is as high as the lines its preview takes.
    #[test]
    fn a_message_card_is_as_high_as_its_preview() {
        let message = demo::mail_sample(now()).remove(0).summary;
        let short = MessageSummary { snippet: "Short.".into(), ..message.clone() };
        let long = MessageSummary { snippet: "word ".repeat(80), ..message.clone() };
        let line = typo::line_height(typo::body());
        assert_eq!(message_card_height(&long, 480.0) - message_card_height(&short, 480.0), line);
    }

    /// A task made of a mail, open or `completed`, in the list "Work", without a due day.
    fn task(completed: bool) -> ItemTask {
        ItemTask {
            uid: "budget@demo".into(),
            collection: "demo/work".into(),
            list: "Work".into(),
            title: "Check the travel budget".into(),
            due: None,
            completed,
            link: "mail:anna@work.example.org:budget@work.example.org".into(),
            mail_entry: None,
        }
    }

    /// Task E8.7b: the card says what the task is, where it is, when it is due and whether it is open
    /// – all in words.
    #[test]
    fn the_task_card_names_list_due_day_and_state() {
        let today = now().with_timezone(&Local).date_naive();
        assert_eq!(task_meta(&task(false), now()), format!("{} · Work · {}", tr("Task"), tr("open")));
        let due = ItemTask { due: Some(TaskDue::Date(today)), list: String::new(), ..task(true) };
        let day = datetime::format_short_date(today, today);
        assert_eq!(
            task_meta(&due, now()),
            format!("{} · {} · {}", tr("Task"), trf("due {day}", &[("day", &day)]), tr("done"))
        );
        let _ = task_card(&task(false), now());
        // Issue #408: "Open task" only while the tasks app is installed.
        assert!(open_task(&task(false), |_| true).is_some());
        assert!(open_task(&task(false), |app| app != AppId::TASKS).is_none());
    }

    /// Task E8.12 (finding 2): a narrow task card leaves out "Task", then the state, before it cuts
    /// the line – never "… · ope".
    #[test]
    fn a_narrow_task_card_leaves_out_task_then_the_state() {
        let parts = task_meta_parts(&task(false), now());
        assert_eq!(parts, [tr("Task"), "Work", tr("open")]);
        let drop = task_meta_drop(parts.len());
        let level = typo::meta();
        let fit = |room| widgets::meta_fit(&parts, &drop, level, room);
        assert_eq!(fit(1000.0), task_meta(&task(false), now()));
        let shorter = format!("Work · {}", tr("open"));
        assert_eq!(fit(typo::text_width(&shorter, level)), shorter, "\"Task\" goes first");
        assert_eq!(fit(typo::text_width(&shorter, level) - 1.0), "Work", "then the state");
        assert!(task_meta_drop(1).is_empty());
    }

    /// Task E8.7b: "Task" on a folder's message makes a task of it in the demo, titled by its subject;
    /// task E8.1b: with the day asked for as due date.
    #[test]
    fn a_folder_message_becomes_a_task() {
        let demo = DemoSource::new(now());
        let list = TaskList { id: "demo/work".into(), name: "Work".into() };
        let day = NaiveDate::from_ymd_opt(2026, 10, 16).expect("valid date");
        let made = iced::futures::executor::block_on(MailSource::create_todo_from_mail(
            &demo,
            demo::MAIL_ACCOUNTS[0].into(),
            "m:w1".into(),
            list.clone(),
            None,
            Some(day),
        ))
        .expect("the demo makes it");
        assert_eq!((made.title.as_str(), made.list.as_str(), made.completed), ("Budget review for Q4", "Work", false));
        assert_eq!(made.due, Some(TaskDue::Date(day)));
        assert!(made.link.starts_with(demo::MAIL_ACCOUNTS[0]), "{}", made.link);
        let unknown = iced::futures::executor::block_on(MailSource::create_todo_from_mail(
            &demo,
            demo::MAIL_ACCOUNTS[0].into(),
            "m:nope".into(),
            list,
            Some("x".into()),
            None,
        ));
        assert!(unknown.is_err());
    }

    /// Task E18.3: the demo lists the mail of a role a page at a time and counts the unread mail of
    /// "All"; nothing is hidden (issue #339), the work account's newsletter is in "All" too.
    #[test]
    fn the_demo_lists_mail_by_role_and_counts_all() {
        let demo = DemoSource::new(now());
        let by_role = |role, limit, cursor: Option<String>| {
            let find = MailByRole {
                role,
                account: None,
                snoozed: (role == Role::Inbox).then_some(false),
                pile: (role == Role::Inbox).then_some(PileFilter::Without),
                order: Order::NewestFirst,
                limit,
                cursor,
            };
            iced::futures::executor::block_on(MailSource::mail_by_role(&demo, find)).expect("a page")
        };
        let first = by_role(Role::Archive, 1, None);
        assert_eq!((first.messages[0].id.as_str(), first.next.as_deref()), ("m:w9", Some("1")));
        let last = by_role(Role::Archive, 1, first.next);
        assert_eq!((last.messages[0].id.as_str(), last.next), ("m:p6", None), "the archives of both accounts");
        let all = by_role(Role::Inbox, 50, None).messages;
        assert!(all.iter().any(|message| message.id == "m:w14"), "the newsletter is in All");
        let bad = MailByRole {
            role: Role::Inbox,
            account: None,
            snoozed: None,
            pile: None,
            order: Order::NewestFirst,
            limit: 1,
            cursor: Some("x".into()),
        };
        assert!(matches!(
            iced::futures::executor::block_on(MailSource::mail_by_role(&demo, bad)),
            Err(InboxError::Other(_))
        ));

        let unread = |account: Option<&str>| {
            iced::futures::executor::block_on(MailSource::unread_in_all(&demo, account.map(str::to_owned)))
                .expect("a number")
        };
        let unread_shown = all.iter().filter(|message| !message.flags.contains(&Flag::Seen)).count() as u64;
        assert_eq!(unread(None), unread_shown, "the unread mail of All");
        assert_eq!(unread(Some(demo::MAIL_ACCOUNTS[0])) + unread(Some(demo::MAIL_ACCOUNTS[1])), unread(None));
    }

    /// Task E19.3: the demo's piles are listed a page at a time and counted, "All" and its number
    /// leave them out, putting mail on the other pile moves it and taking it off brings it back.
    #[test]
    fn the_demo_lists_and_counts_its_piles_and_all_leaves_them_out() {
        use iced::futures::executor::block_on;
        let demo = DemoSource::new(now());
        let pile = |pile, account: Option<&str>, limit, cursor: Option<String>| {
            let find =
                MailInPile { pile, account: account.map(str::to_owned), order: Order::NewestFirst, limit, cursor };
            block_on(MailSource::mail_in_pile(&demo, find)).expect("a page")
        };
        let ids = |page: MailPage| page.messages.into_iter().map(|message| message.id).collect::<Vec<_>>();
        let count = |which, account: Option<&str>| {
            block_on(MailSource::count_in_pile(&demo, which, account.map(str::to_owned))).expect("a number")
        };
        let all = || {
            let find = MailByRole {
                role: Role::Inbox,
                account: None,
                snoozed: Some(false),
                pile: Some(PileFilter::Without),
                order: Order::NewestFirst,
                limit: 50,
                cursor: None,
            };
            ids(block_on(MailSource::mail_by_role(&demo, find)).expect("a page"))
        };
        let unread = || block_on(MailSource::unread_in_all(&demo, None)).expect("a number");

        let first = pile(MailPile::ReplyLater, None, 1, None);
        assert_eq!(first.next.as_deref(), Some("1"), "a page at a time");
        assert!(first.messages.iter().all(|message| message.pile == Some(MailPile::ReplyLater)), "named");
        assert_eq!(ids(first), ["m:w13"]);
        assert_eq!(ids(pile(MailPile::ReplyLater, None, 1, Some("1".into()))), ["m:p7"]);
        assert_eq!(ids(pile(MailPile::SetAside, Some(demo::MAIL_ACCOUNTS[0]), 50, None)), [demo::SET_ASIDE_MAIL]);
        assert!(ids(pile(MailPile::SetAside, Some(demo::MAIL_ACCOUNTS[1]), 50, None)).is_empty(), "one account");
        assert_eq!((count(MailPile::ReplyLater, None), count(MailPile::SetAside, None)), (2, 1));
        assert_eq!(count(MailPile::ReplyLater, Some(demo::MAIL_ACCOUNTS[1])), 1);
        let on_piles = [demo::REPLY_LATER_MAIL[0], demo::REPLY_LATER_MAIL[1], demo::SET_ASIDE_MAIL];
        assert!(!all().iter().any(|id| on_piles.contains(&id.as_str())), "not in All");
        let unread_before = unread();

        // Moved to the other pile, taken off: back in "All", its unread mail counted again.
        let put = |ids: &[&str], to| {
            block_on(MailSource::set_mail_pile(&demo, ids.iter().map(|id| (*id).to_owned()).collect(), to, None))
        };
        put(&["m:p7"], Some(MailPile::SetAside)).expect("moved");
        assert_eq!((count(MailPile::ReplyLater, None), count(MailPile::SetAside, None)), (1, 2));
        put(&["m:p7"], None).expect("taken off");
        assert!(all().iter().any(|id| id == "m:p7"), "in All again");
        assert_eq!(unread(), unread_before + 1, "Clara's unread mail counts again");
        put(&["m:w1"], Some(MailPile::ReplyLater)).expect("put on");
        assert!(!all().iter().any(|id| id == "m:w1"));
        assert_eq!(put(&["m:nope"], None), Err(InboxError::NotFound));
    }

    /// Task E19.3: "Focus & reply" sends what the compose window would – to the sender, from the
    /// account the mail came to, `Re:`, the text above the quote, formatted for the demo's accounts –
    /// and the demo takes the conversation off "Reply later" as the core does.
    #[test]
    fn the_demo_sends_a_reply_as_the_compose_window_builds_it() {
        use iced::futures::executor::block_on;
        let demo = DemoSource::new(now());
        block_on(MailSource::send_reply(&demo, "m:p7".into(), "  Yes, book it!\n".into())).expect("sent");
        let sent = demo.sent();
        assert_eq!(sent.len(), 1, "saved and sent, no draft left: {:?}", demo.drafts());
        let reply = &sent[0];
        assert_eq!(reply.account, demo::MAIL_ACCOUNTS[1], "from the account it came to");
        assert_eq!(reply.to.iter().map(|to| to.address.as_str()).collect::<Vec<_>>(), ["clara@example.org"]);
        assert_eq!(
            (reply.subject.as_str(), reply.in_reply_to.as_deref()),
            ("Re: Birthday dinner on the 24th", Some("m:p7"))
        );
        assert!(reply.body.starts_with("Yes, book it!\n"), "the text first: {}", reply.body);
        assert!(reply.body.contains("> Dinner for Mum’s birthday"), "then the quote: {}", reply.body);
        assert!(reply.html.is_some(), "the demo writes formatted mail");
        let left = block_on(MailSource::count_in_pile(&demo, MailPile::ReplyLater, None)).expect("a number");
        assert_eq!(left, 1, "answered, off the pile");
        assert_eq!(block_on(MailSource::send_reply(&demo, "m:nope".into(), "Hi".into())), Err(InboxError::NotFound));
    }

    /// Task E8.3b: the demo's two invitations say when their events are and are answered as sent,
    /// any other mail is none. (The smart view "Invitations" that listed them is gone with issue #337.)
    #[test]
    fn the_demos_invitations_say_when_and_are_answered() {
        let demo = DemoSource::new(now());
        let page = |folder: &str| {
            iced::futures::executor::block_on(MailSource::search_mail(
                &demo,
                folder.into(),
                None,
                50,
                None,
                Order::NewestFirst,
            ))
            .expect("a page")
            .messages
        };
        let folders = iced::futures::executor::block_on(MailSource::mail_folders(&demo)).expect("folders");
        let inboxes: Vec<_> =
            folders.iter().filter(|folder| folder.role == Some(Role::Inbox)).map(|f| page(&f.id)).collect();
        let mut found: Vec<MessageSummary> =
            inboxes.into_iter().flatten().filter(|message| message.invite.is_some()).collect();
        found.sort_by_key(|message| message.invite.as_ref().map(|invite| invite.start));
        let ids: Vec<&str> = found.iter().map(|message| message.id.as_str()).collect();
        assert_eq!(ids, ["m:p1", "m:w4"], "the hike this Saturday before lunch next week");
        let hike = found[0].invite.clone().expect("an invite");
        assert!(hike.all_day && !invite_when(&hike, now()).contains(':'), "a whole day has no time");
        let lunch = found[1].invite.clone().expect("an invite");
        assert!(invite_when(&lunch, now()).contains("12:00"), "{}", invite_when(&lunch, now()));
        assert!(invite_over(&lunch, lunch.end.expect("an end")) && !invite_over(&lunch, now()));
        assert!(
            found
                .iter()
                .filter_map(|message| message.invite.as_ref())
                .all(|invite| invite_over(invite, lunch.end.expect("an end")))
        );

        let answer = |id: &str| {
            iced::futures::executor::block_on(MailSource::respond_to_invitation(
                &demo,
                "mail:anna@work.example.org".into(),
                id.into(),
                InvitationAnswer::Accept,
                None,
            ))
        };
        assert_eq!(answer("m:w4"), Ok(Delivery::Accepted));
        assert!(matches!(answer("m:w1"), Err(InboxError::Other(_))), "no invitation");
        assert_eq!(answer("m:nope"), Err(InboxError::NotFound));
        let height = |invite| message_card_height(&MessageSummary { invite, ..found[1].clone() }, 480.0);
        assert!(height(Some(lunch.clone())) >= height(None), "the chips' row");
        let full = iced::futures::executor::block_on(MailSource::get_mail(&demo, "m:w4".into())).expect("the mail");
        assert!(full.invitation && full.summary.invite.is_some());
    }

    /// Task E8.3c: an invitation overlaps the busy events that share its time – not free ones, not
    /// what only touches it, not its own copy –; the line names the first with its time and counts
    /// the rest, or says "No conflicts". A whole day asks from local midnight to local midnight.
    #[test]
    fn an_invitation_names_what_it_overlaps() {
        let demo = DemoSource::new(now());
        let invite = |id: &str| {
            let mail = iced::futures::executor::block_on(MailSource::get_mail(&demo, id.into())).expect("the mail");
            mail.summary.invite.expect("an invitation")
        };
        let events = |(start, end)| {
            iced::futures::executor::block_on(MailSource::list_events(&demo, start, end)).expect("the events")
        };
        let lunch = invite("m:w4");
        let span = invite_span(&lunch);
        assert_eq!(span, (lunch.start, lunch.end.expect("an end")));
        let around = events(span);
        let titles: Vec<&str> = overlaps(&lunch, &around).iter().map(|event| event.title.as_str()).collect();
        assert_eq!(titles, [tr("Team sync")], "the free focus time before it is none");
        let sync = datetime::format_time(datetime::to_local(lunch.start + chrono::TimeDelta::minutes(30)).time());
        let one = trf("Overlaps with {title} at {time}", &[("title", &tr("Team sync")), ("time", &sync)]);
        assert_eq!(overlap_text(&lunch, &around, now()), one);

        let (start, end) = span;
        let copy = CalendarEvent { title: lunch.title.clone(), start, end, busy: true };
        let touching = CalendarEvent {
            title: "Before".into(),
            start: start - chrono::TimeDelta::hours(1),
            end: start,
            busy: true,
        };
        let late = CalendarEvent { title: "Call".into(), start: end - chrono::TimeDelta::minutes(10), end, busy: true };
        let more = [around.clone(), vec![copy, touching, late]].concat();
        let two = trf(
            "Overlaps with {title} at {time} and {n} more",
            &[("title", &tr("Team sync")), ("time", &sync), ("n", &1)],
        );
        assert_eq!(overlap_text(&lunch, &more, now()), two, "the copy and what only touches it are none");

        let hike = invite("m:p1");
        let (first, after) = invite_span(&hike);
        let day = datetime::to_local(first);
        assert_eq!(
            (day.time(), datetime::to_local(after).date()),
            (chrono::NaiveTime::MIN, day.date() + chrono::Days::new(1))
        );
        assert_eq!(overlap_text(&hike, &events((first, after)), now()), tr("No conflicts"));
        let morning = CalendarEvent {
            title: "Climbing".into(),
            start: first + chrono::TimeDelta::hours(9),
            end: after,
            busy: true,
        };
        let at = datetime::format_time(datetime::to_local(morning.start).time());
        let named = trf("Overlaps with {title} at {time}", &[("title", &"Climbing".to_owned()), ("time", &at)]);
        assert_eq!(overlap_text(&hike, &[morning], now()), named, "the hike's day has the time alone");
    }

    /// Issue #569: the invitation's title and selected connection wrap over the whole card, while
    /// the calendar's trigger takes the width below its label, even in a narrow panel.
    #[test]
    fn invitation_text_and_calendar_use_the_card_width_and_wrap() {
        use iced_test::selector::Candidate;
        let summary = demo::mail_sample(now()).remove(0).summary;
        let title = "Planning the shared calendar migration and the next steps for everyone in the distributed team";
        let invite = Invite {
            title: title.into(),
            start: now() + chrono::TimeDelta::days(1),
            end: None,
            all_day: false,
            answered: None,
        };
        let calendars = [TaskList {
            id: "a/c".into(),
            name: "Personal — Nextcloud · https://cloud.example.org/nextcloud/remote.php/dav/calendars · anna.very.long.account@example.org".into(),
        }];
        let side = InviteSide { calendars: Some(&calendars), calendar: calendars.first(), ..InviteSide::default() };
        for width in [280.0, 480.0, 800.0] {
            let card = invite_card(&invite, &summary, now(), false, side, palette(&Theme::Dark).attention);
            let (_one, mut ui) = crate::simulator(iced::Size::new(width, 1000.0), card);
            let bounds = |ui: &mut iced_test::Simulator<'_, Message, Theme, iced::Renderer>, value: &str| {
                ui.find(|candidate: Candidate<'_>| match candidate {
                    Candidate::Text { content, bounds, .. } if content == value => Some(bounds),
                    _ => None,
                })
                .expect("the full text is present")
            };
            let title_box = bounds(&mut ui, title);
            let calendar_box = bounds(&mut ui, &calendars[0].name);
            assert!(calendar_box.width > width - 2.0 * layout::panel_padding().left - space::m(), "{calendar_box:?}");
            if width < 500.0 {
                assert!(
                    calendar_box.height > typo::line_height(typo::meta()),
                    "long connection wraps: {calendar_box:?}"
                );
                assert!(title_box.height > typo::line_height(typo::body_strong()), "long title wraps: {title_box:?}");
            }
            assert!(title_box.x >= calendar_box.x && title_box.x < calendar_box.x + size::tile_lg() + space::l());
        }
    }

    #[test]
    fn invitation_sender_and_torro_explanation_are_left_aligned_and_full_width() {
        use iced_test::selector::Candidate;
        reading_of("m:w4", MailFormat::Text, true, |reading| {
            let mut summary = reading.summary().expect("summary").clone();
            summary.invite = demo_invite("m:w4", summary.date);
            let name = "Maria Berg — Calendar coordination for the entire distributed product development team";
            summary.from.as_mut().expect("sender").name = Some(name.into());
            let reading = Reading { summary: Some(&summary), loaded: None, ..*reading };
            let mut item = mail_entry();
            item.reason = Some(torro_inbox::LaneReason::Automated);
            let why = detail::lane_text(&item);
            let width = 280.0;
            let (_one, mut ui) = crate::simulator(
                iced::Size::new(width, 1800.0),
                head_in(
                    &reading,
                    Some(ReaderEntry { item: &item, hide: true }),
                    width,
                    widgets::floating_rail_room(),
                    &detail::Anchors::default(),
                ),
            );
            let sender = ui
                .find(|candidate: Candidate<'_>| match candidate {
                    Candidate::Text { content, bounds, .. } if content == name => Some(bounds),
                    _ => None,
                })
                .expect("full sender name, not an ellipsis");
            assert!(sender.height > typo::line_height(typo::body_strong()), "{sender:?}");
            assert_eq!(sender.width, width - widgets::floating_rail_room(), "compact names keep their whole column");
            let date = torro_gui::datetime::format_moment(summary.date, reading.now);
            let date_box = ui
                .find(|candidate: Candidate<'_>| match candidate {
                    Candidate::Text { content, bounds, .. } if content == date => Some(bounds),
                    _ => None,
                })
                .expect("the complete date");
            assert_eq!(date_box.width, sender.width, "the avatar never takes width from a compact date");
            let explanation = ui
                .find(|candidate: Candidate<'_>| match candidate {
                    Candidate::Text { content, bounds, .. } if content == why => Some(bounds),
                    _ => None,
                })
                .expect("Torro's explanation");
            assert_eq!(explanation.x, 0.0);
            assert_eq!(explanation.width, width - widgets::floating_rail_room());
        });
    }

    #[test]
    fn a_very_narrow_invitation_card_gives_the_title_its_own_row() {
        use iced_test::selector::Candidate;
        let summary = demo::mail_sample(now()).remove(0).summary;
        let title = "Calendar migration planning";
        let invite = Invite {
            title: title.into(),
            start: now() + chrono::TimeDelta::days(1),
            end: None,
            all_day: false,
            answered: None,
        };
        let width = 140.0;
        let card = invite_card_in(&invite, &summary, now(), false, InviteSide::default(), Color::BLACK, true);
        let (_one, mut ui) = crate::simulator(iced::Size::new(width, 1000.0), card);
        let bounds = ui
            .find(|candidate: Candidate<'_>| match candidate {
                Candidate::Text { content, bounds, .. } if content == title => Some(bounds),
                _ => None,
            })
            .expect("complete title");
        assert_eq!(bounds.width, width - layout::panel_padding().left - layout::panel_padding().right);
        assert!(bounds.y >= layout::panel_padding().top + size::tile_lg(), "the tile is above the title: {bounds:?}");
    }

    /// Task E8.3: a message's card answers and archives (`r`, `e`), and is as high as its parts.
    #[test]
    fn a_message_card_is_as_high_as_what_it_shows() {
        let mut message = demo::mail_sample(now()).remove(0).summary;
        message.has_attachments = false;
        message.flags.clear();
        // Issue #603: the sample's first mail carries a suggestion, whose chip would take the row.
        message.suggested.clear();
        message.snippet = "Short".into();
        let plain = message_card_height(&message, 480.0);
        message.has_attachments = true;
        let row = size::card_gap() + size::control_sm();
        assert_eq!(message_card_height(&message, 480.0), plain + row, "the chips get a row of their own");
        message.has_attachments = false;
        message.snippet.clear();
        assert!(message_card_height(&message, 480.0) < plain, "no preview, no preview lines");
    }

    /// A mail's `cid:` pictures come from its own parts with that Content-ID, through
    /// `mail.get_attachment` (task M9.7); other ids and other mails give nothing.
    #[test]
    fn pictures_come_from_the_parts_of_this_mail() {
        let demo = Arc::new(DemoSource::new(now()));
        let sale = DemoSource::get_mail(&demo, "m:p2").expect("the newsletter");
        let pictures = MailPictures::of(&sale, &demo).expect("parts with a Content-ID");
        let logo = pictures.picture("logo@shop.example").expect("the logo");
        assert!(logo.starts_with(b"\x89PNG"), "the part's bytes");
        assert_eq!(pictures.picture("logo@other.example"), None, "not a part of this mail");
        let plain = DemoSource::get_mail(&demo, "m:w1").expect("a text mail");
        assert!(MailPictures::of(&plain, &demo).is_none(), "no part with a Content-ID");
        assert!(HtmlMail::new(&plain, &demo, true, false).is_none(), "no HTML, nothing to parse");
        let parsed = HtmlMail::new(&sale, &demo, true, false).expect("parsed");
        assert_eq!(parsed.id, "m:p2");
        assert!(parsed.content.height(480.0, 1.0, Scheme::Light) > 0.0, "it lays out");
    }

    /// Review of M9.7: a part larger than a picture may be is not read at all.
    #[test]
    fn a_picture_file_over_the_limit_is_not_read() {
        let dir = tempfile::tempdir().expect("temp dir");
        let small = dir.path().join("small.png");
        std::fs::write(&small, b"\x89PNG").expect("write");
        assert_eq!(read_picture(&small).as_deref(), Some(b"\x89PNG".as_slice()));
        let edge = dir.path().join("edge.png");
        std::fs::File::create(&edge).and_then(|file| file.set_len(MAX_PICTURE_BYTES)).expect("sparse file");
        assert_eq!(read_picture(&edge).map(|bytes| bytes.len() as u64), Some(MAX_PICTURE_BYTES), "the limit itself");
        let big = dir.path().join("big.png");
        std::fs::File::create(&big).and_then(|file| file.set_len(MAX_PICTURE_BYTES + 1)).expect("sparse file");
        assert_eq!(read_picture(&big), None);
        assert_eq!(read_picture(&dir.path().join("missing.png")), None);
    }

    #[test]
    fn only_web_and_mail_links_open_and_like_the_app_follows_the_window() {
        for url in ["https://shop.example", "http://shop.example", "HTTPS://shop.example", "mailto:a@b.example"] {
            assert!(opens_in_browser(url), "{url}");
        }
        for url in ["javascript:alert(1)", "file:///etc/passwd", "cid:logo@shop.example", "shop.example", ""] {
            assert!(!opens_in_browser(url), "{url}");
        }
        assert_eq!(scheme_for(MailAppearance::App, true), Scheme::Dark);
        assert_eq!(scheme_for(MailAppearance::App, false), Scheme::Light);
        assert_eq!(scheme_for(MailAppearance::Light, true), Scheme::Light);
        assert_eq!(scheme_for(MailAppearance::Dark, false), Scheme::Dark);
        assert_eq!(
            MailLook::default(),
            MailLook { format: MailFormat::Html, colors: MailAppearance::App, ..MailLook::default() }
        );
    }

    // ----- Suggestions (issue #603) ------------------------------------------------------------

    /// A card read out says what was found and why; one still reading says so instead of a time, and
    /// keeps the subject as its title. Every card draws, narrow and wide.
    #[test]
    fn a_suggestion_card_shows_what_was_read_out() {
        let demo = DemoSource::new(now());
        let mail = DemoSource::get_mail(&demo, "m:w2").expect("the design review");
        let suggestions: Vec<Suggestion> = iced::futures::executor::block_on(MailSource::list_suggestions(
            &demo,
            mail.summary.account.clone(),
            "m:w2".into(),
        ))
        .expect("the demo suggests");
        assert_eq!(suggestions.iter().map(|s| s.kind.as_str()).collect::<Vec<_>>(), ["event", "task"]);
        let event = &suggestions[0];
        assert_eq!(suggestion_title(event, &mail.summary), "Design review");
        let meta = suggestion_meta(event, None, now());
        assert!(meta.contains("14:00") && meta.ends_with("Room 2"), "{meta}");
        assert_eq!(event.reason.as_deref(), Some("Lena confirms Thursday at 14:00."));
        let task = &suggestions[1];
        let meta = suggestion_meta(task, None, now());
        assert!(meta.starts_with(&trf("List: {list}", &[("list", &tr("Work"))])), "{meta}");
        let reading = Suggestion { state: SuggestionState::Reading, ..event.clone() };
        assert_eq!(suggestion_meta(&reading, None, now()), tr("Reading the mail…"));
        assert_eq!(suggestion_title(&reading, &mail.summary), subject(&mail.summary), "the subject while it reads");
        let unfilled = Suggestion { state: SuggestionState::Unfilled, task: None, event: None, ..event.clone() };
        assert_eq!(suggestion_meta(&unfilled, None, now()), tr("Event"), "the kind's word");
        for suggestion in [event, task, &reading, &unfilled] {
            for compact in [false, true] {
                let _ = suggestion_card(suggestion, &mail.summary, None, now(), compact);
            }
        }
        // Over the mail in the reader and the panel, after the invitation's card.
        reading_of("m:w2", MailFormat::Text, true, |reading| {
            let reading = Reading { suggestions: &suggestions, ..*reading };
            let _ = head(&reading, None, 600.0);
            let _ = body(&reading, Bars::Split, &detail::Anchors::default());
            let _ = body(&reading, Bars::Command { entry: None, width: size::panel() }, &detail::Anchors::default());
        });
    }

    /// Erledigt-Punkt 5: a kind the core lists stands in the rail's group "Torro" with its icon and
    /// label – one it does not know with the sparkles –, a click asks for it; the first of each form
    /// keeps its key. Without the core's list, Task and Event.
    #[test]
    fn every_kind_of_action_stands_in_the_rail() {
        let kind = |id: &str, label: &str, icon: &str, form| ActionKind {
            id: id.into(),
            label: label.into(),
            icon: icon.into(),
            form,
            enabled: id != "probe",
        };
        let kinds = vec![
            kind("event", "Event", "calendar-plus", ActionForm::Event),
            kind("task", "Task", "list-todo", ActionForm::Task),
            kind("probe", "Probe", "sparkles", ActionForm::Task),
        ];
        let folders = folders();
        reading_of("m:w1", MailFormat::Text, true, |reading| {
            let with = Reading { kinds: Some(&kinds), ..*reading };
            let groups = action_groups(&with, None, &folders, true, &detail::Anchors::default());
            let torro = &group(&groups, tr("Torro")).items;
            let words: Vec<String> = torro.iter().map(|item| item.label.to_string()).collect();
            assert_eq!(
                words,
                strings(&[
                    &asks(tr("Task")),
                    "Probe…",
                    &asks(tr("Event")),
                    tr("Category"),
                    tr("Create workflow with AI…"),
                    tr("Run workflow…")
                ]),
                "the tasks' first, Category after the kinds, workflows appended"
            );
            assert_eq!(torro[1].icon, Icon::Sparkles);
            assert_eq!((torro[0].key, torro[1].key, torro[2].key), ("T", "", "C"));
            assert!(
                matches!(torro[1].press(), Some(Message::AskAction(None, id, kind)) if id == "m:w1" && kind == "probe")
            );
            // Not in yet, or empty: Task and Event as before.
            for kinds in [None, Some(&[][..])] {
                let without = Reading { kinds, ..*reading };
                let groups = action_groups(&without, None, &folders, true, &detail::Anchors::default());
                let icons: Vec<Icon> = group(&groups, tr("Torro")).items.iter().map(|item| item.icon).collect();
                assert_eq!(icons, [Icon::ListTodo, Icon::CalendarPlus, Icon::Tag, Icon::Sparkles, Icon::ListChecks]);
            }
        });
        assert_eq!(kind_icon("calendar-plus"), Icon::CalendarPlus);
        assert_eq!(kind_icon("rocket"), Icon::Sparkles);
        assert_eq!(kind_label(&kinds[0]), tr("Event"));
    }

    /// The item "Save as contact" of the group "Torro" (issue #727) in `groups`, if there is one –
    /// under either of its names.
    fn contact_of<'g, 'a>(groups: &'g [RailGroup<'a, Message>]) -> Option<&'g RailItem<'a, Message>> {
        let torro = &group(groups, tr("Torro")).items;
        torro.iter().find(|item| item.icon == Icon::UserPlus)
    }

    /// Issue #727: with a book to write to, "Save as contact" follows the kinds of action, before
    /// "Category ▸" (before "Ask AI…" until issue #892); a mail without an entry sends its own id, an entry's mail the entry's. Without a book,
    /// in a draft and in "Sent" it is missing; while a save runs it takes no click.
    #[test]
    fn save_as_contact_stands_in_the_rail_with_a_book() {
        let folders = folders();
        let anchors = detail::Anchors::default();
        reading_of("m:w1", MailFormat::Text, true, |reading| {
            assert!(contact_of(&action_groups(reading, None, &folders, true, &anchors)).is_none(), "no book");
            let with = Reading { contact_book: true, ..*reading };
            let groups = action_groups(&with, None, &folders, true, &anchors);
            let words = &rail_words(&groups);
            let torro = &words.iter().find(|(label, _)| label == tr("Torro")).expect("Torro").1;
            let at = torro.iter().position(|word| word == tr("Save as contact")).expect("the action");
            assert_eq!(torro.get(at + 1).map(String::as_str), Some(tr("Category")), "{torro:?}");
            let item = contact_of(&groups).expect("the action");
            assert!(matches!(item.press(), Some(Message::SaveContact(id)) if id == "m:w1"), "the mail's own id");

            let entry = mail_entry();
            let held = Some(ReaderEntry { item: &entry, hide: true });
            let groups = action_groups(&with, held, &folders, true, &anchors);
            let item = contact_of(&groups).expect("the action for an entry");
            assert!(matches!(item.press(), Some(Message::SaveContact(id)) if *id == entry.id), "the entry's id");

            let busy = Reading { contact_busy: true, ..with };
            let groups = action_groups(&busy, None, &folders, true, &anchors);
            assert!(contact_of(&groups).expect("still there").press().is_none(), "off while a save runs");
            for own in [Reading { in_drafts: true, ..with }, Reading { sent: true, ..with }] {
                assert!(contact_of(&action_groups(&own, None, &folders, true, &anchors)).is_none(), "one's own mail");
            }
        });
    }

    /// Issue #727: a mail with a vCard names the action "Add contact" (the demo's card on
    /// [`DEMO_VCARD_MAIL`], as `MailSource::get_mail` of the demo lays it over the mail).
    #[test]
    fn a_mail_with_a_vcard_offers_add_contact() {
        let folders = folders();
        let demo = DemoSource::new(now());
        let carded = iced::futures::executor::block_on(MailSource::get_mail(&demo, DEMO_VCARD_MAIL.to_owned()));
        assert!(carded.as_ref().is_ok_and(crate::contact::has_vcard), "the demo's mail carries a card");
        let carded = carded.map_err(|err| err.to_string());
        reading_of(DEMO_VCARD_MAIL, MailFormat::Text, true, |reading| {
            let plain = Reading { contact_book: true, ..*reading };
            let groups = action_groups(&plain, None, &folders, true, &detail::Anchors::default());
            assert_eq!(contact_of(&groups).map(|item| item.label.to_string()), Some(tr("Save as contact").to_owned()));
            let with = Reading { loaded: Some(&carded), ..plain };
            let groups = action_groups(&with, None, &folders, true, &detail::Anchors::default());
            assert_eq!(contact_of(&groups).map(|item| item.label.to_string()), Some(tr("Add contact").to_owned()));
        });
    }

    /// A mail with open suggestions carries the light bulb in its row, which kinds as its tooltip;
    /// one without none.
    #[test]
    fn a_suggested_mail_has_its_mark() {
        let demo = DemoSource::new(now());
        let mail = DemoSource::get_mail(&demo, "m:w2").expect("the design review");
        assert!(suggestion_mark(&mail.summary).is_some());
        let words = suggestion_words(&mail.summary.suggested);
        assert_eq!(words, trf("Suggestion: {kind}", &[("kind", &format!("{}, {}", tr("Event"), tr("Task")))]));
        let plain = DemoSource::get_mail(&demo, "m:w3").expect("a mail without");
        assert!(suggestion_mark(&plain.summary).is_none());
        assert!(message_card_height(&mail.summary, 400.0) >= message_card_height(&plain.summary, 400.0));
    }

    /// Issue #992: Ctrl + Z in the reply of "Focus & reply" takes the text a step back; another mail
    /// starts without steps.
    #[test]
    fn the_reply_field_takes_its_text_back() {
        use text_editor::{Action, Edit};
        let mut focus = FocusReply::new(vec!["m:1".into(), "m:2".into()]);
        let start = std::time::Instant::now();
        for (at, c) in [(0, 'O'), (200, 'k')] {
            focus.edit(Action::Edit(Edit::Insert(c)), start + std::time::Duration::from_millis(at));
        }
        focus.edit(Action::Edit(Edit::Insert('!')), start + std::time::Duration::from_secs(3));
        assert_eq!(focus.reply.text().trim_end(), "Ok!");
        focus.reply_back();
        assert_eq!(focus.reply.text().trim_end(), "Ok");
        focus.reply_back();
        assert_eq!(focus.reply.text().trim_end(), "");
        focus.reply_back();
        assert_eq!(focus.reply.text().trim_end(), "", "nothing more to take back");
    }

    /// Issue #992: the hints of marking say how many mails there were when there were several.
    #[test]
    fn marking_hints_count_several_mails() {
        assert_eq!(marked_text(MailAction::Read(true), 1), tr("Marked as read"));
        assert_eq!(marked_text(MailAction::Read(false), 3), trf("{n} messages marked as unread", &[("n", &3)]));
        assert_eq!(marked_text(MailAction::Flag(false), 1), tr("Unflagged"));
        assert_eq!(trashed_text(1), tr("Moved to Trash"));
        assert_eq!(filed_several_text(None, 2), trf("{n} messages archived", &[("n", &2)]));
        assert_eq!(filed_several_text(Some(MailPile::SetAside), 2), tr("Archived and removed from Set aside."));
        assert_eq!(categorized_text("Invoice", 1), trf("Filed under {category}", &[("category", &"Invoice")]));
    }
}
