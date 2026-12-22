//! The page "File previews" below MCP servers › Built-in (issue #791, `docs/inhaltskarten.md`, "Vorschau-Anbieter je
//! Dateiart"): which provider draws the picture on a file's card, per kind of file.
//!
//! ```text
//! image/png                                              [Remove]
//!   ▣ Torro       Built into Torro                 [↑] [↓] Remove
//!   ☁ Nextcloud   Your Nextcloud server            [↑] [↓] Remove
//!   + Add provider…   (a dropdown: the providers that can show the kind and are not on it yet)
//! …
//! All other file types   (the kind `*`: no Remove, the page's footer below it)
//! ```
//!
//! The core holds the list: the shell loads it (`extensions.list_preview_providers`, [`Previews`]) only while MCP
//! servers is open, as it does the catalog. Every change is one `extensions.set_preview_provider` ([`Change`]), sent
//! as [`super::Asked::Previews`]; its answer comes back to [`answered`], and the page shows the core's list as reloaded,
//! never a guess of its own. While a change runs, every button that changes the list waits ([`State::busy`], #560).
//! Own renderers always stand before servers: the core keeps them there, and the page does not offer a move across
//! that line ([`moves`]). What is removed stays as a row with "Undo" until the page is left ([`Removed`]), a whole
//! kind too, so nothing asks first. "Add file type…" opens a dialog with the kind and its first provider
//! ([`kind_problem`]), since the core adds a kind only together with a provider. Only this window (the app key)
//! changes the list; no agent can (point 16 of "Was nie nach außen geht" in `docs/api.md`).

use iced::alignment::{Horizontal, Vertical};
use iced::widget::text::Wrapping;
use iced::widget::{Space, column, container, responsive, row, stack, svg};
use iced::{Alignment, Element, Fill, Theme};

use torro_core::i18n::{tr, trf};
use torro_core::previews::{ANY, MAX_KINDS, MAX_PROVIDERS, NEXTCLOUD, normalized};
use torro_gui::icon::{self, Icon};
use torro_gui::layout::{self, SizeClass};
use torro_gui::theme::{self, palette, size, space};
use torro_gui::widgets::{self, Align, DROPDOWN_SEARCH, Dropdown, DropdownEvent, MenuItem, MenuSection, Status as Dot};
use torro_gui::{style, typo};
use torro_ipc::extensions::{PreviewKind, PreviewProvider};
use torro_ipc::{Request, Response};

use super::{Action, Data, Problem, chevron, dialog, dialog_head, error_text, failed_row, field};
use super::{notice, pressable, said, setting_row};

/// The id of the dialog's field of the kind: it takes the focus when the dialog opens.
const KIND_FIELD: &str = "file-previews-kind";

/// The preview providers as the core listed them (`extensions.list_preview_providers`), or why it could not. The
/// shell fills it with each load while MCP servers is open; [`Previews::Reading`] until the first answer.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum Previews {
    /// Asked for, no answer yet: the page and the row on Built-in say "Reading…".
    #[default]
    Reading,
    /// The core's answer: each kind with its providers in the order they are asked (`*` last), and every provider
    /// that can be entered.
    Listed { kinds: Vec<PreviewKind>, providers: Vec<PreviewProvider> },
    /// The list could not be read: why, shown with "Retry".
    Failed(Why),
}

/// Why the list could not be read. The two are told apart, because only one of them is the service's own fault:
/// a person reads "The service did not answer" when nothing came back, and the core's own words when it answered
/// and refused (review of #791, round 3).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Why {
    /// Nothing came back: the service was not reached, or it stayed silent. The transport's words, English and
    /// technical, stand behind a translated sentence.
    Silent(String),
    /// The service answered: what it said, as it said it. The core writes those sentences for people.
    Said(String),
}

impl Previews {
    /// The core's answer to `extensions.list_preview_providers`, or why none came: a transport failure is
    /// [`Why::Silent`], every answer of the service is [`Why::Said`].
    pub fn from_answer(answer: Result<Response, String>) -> Self {
        match answer {
            Ok(Response::PreviewProviders { kinds, providers }) => Previews::Listed { kinds, providers },
            Ok(Response::Error { message, .. }) => Previews::Failed(Why::Said(message)),
            // The service is there and answered, only with something this page cannot read.
            Ok(_) => Previews::Failed(Why::Said(tr(UNREADABLE).to_string())),
            Err(why) => Previews::Failed(Why::Silent(why)),
        }
    }

    /// The kinds listed; none while reading or after a failure.
    pub fn kinds(&self) -> &[PreviewKind] {
        match self {
            Previews::Listed { kinds, .. } => kinds,
            _ => &[],
        }
    }

    /// The providers that can be entered; none while reading or after a failure.
    pub fn providers(&self) -> &[PreviewProvider] {
        match self {
            Previews::Listed { providers, .. } => providers,
            _ => &[],
        }
    }

    /// The entry of `kind`, if it is listed.
    pub fn kind(&self, kind: &str) -> Option<&PreviewKind> {
        self.kinds().iter().find(|entry| entry.kind == kind)
    }
}

/// A dropdown of the page: "Add provider…" of a kind, or the provider of the dialog "Add file type".
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Menu {
    Add(String),
    Dialog,
}

/// One `extensions.set_preview_provider` ([`Change::request`]): enter or move `provider` on `kind` at `position`,
/// take it off (`remove`), or without a provider take the kind off.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Change {
    kind: String,
    provider: Option<String>,
    position: Option<u32>,
    remove: bool,
}

impl Change {
    /// Enters `provider` on `kind` at `position` (0 first, `None` last) or moves it there.
    fn put(kind: &str, provider: &str, position: Option<u32>) -> Change {
        Change { kind: kind.into(), provider: Some(provider.into()), position, remove: false }
    }

    /// Takes `provider` off `kind`.
    fn remove(kind: &str, provider: &str) -> Change {
        Change { kind: kind.into(), provider: Some(provider.into()), position: None, remove: true }
    }

    /// Takes `kind` off the list.
    fn remove_kind(kind: &str) -> Change {
        Change { kind: kind.into(), provider: None, position: None, remove: true }
    }

    /// The request that makes this change.
    pub fn request(&self) -> Request {
        Request::SetPreviewProvider {
            kind: self.kind.clone(),
            provider: self.provider.clone(),
            position: self.position,
            remove: self.remove,
        }
    }

    /// Whether this enters an MCP server, whose `not-found` means it is not installed any more.
    fn puts_server(&self) -> bool {
        !self.remove && self.provider.as_deref().is_some_and(|id| torro_core::previews::extension_of(id).is_some())
    }
}

/// What a change on its way is for ([`super::Asked::Previews`]): the change sent, the changes that follow once the
/// core took it (an "Undo" of a whole kind puts its providers back one by one, in order), and whether the dialog
/// "Add file type" waits for it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Asked {
    change: Change,
    then: Vec<Change>,
    dialog: bool,
}

/// What was removed while the page is open, newest last: each stays as a row with "Undo" until the page is left. A
/// row shows only while the core's list lacks it, so one put back in any way disappears by itself.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Removed {
    /// A provider of a kind, with its place there for "Undo".
    Provider { kind: String, provider: PreviewProvider, position: u32 },
    /// A whole kind with its providers' ids in order.
    Kind { kind: String, providers: Vec<String> },
}

impl Removed {
    /// Whether `change` is the removal that put this entry here.
    fn is_of(&self, change: &Change) -> bool {
        match self {
            Removed::Provider { kind, provider, .. } => {
                change.remove && change.kind == *kind && change.provider.as_deref() == Some(provider.id.as_str())
            }
            Removed::Kind { kind, .. } => change.remove && change.kind == *kind && change.provider.is_none(),
        }
    }
}

/// The dialog "Add file type": the kind typed, the provider chosen, and how its request stands.
#[derive(Debug, Default)]
struct Adding {
    kind: String,
    /// The provider chosen; `None` until one is, when the first that can show every kind is meant
    /// ([`first_provider`]).
    provider: Option<String>,
    /// "Add" was pressed once: from now on the field says what is wrong with it.
    tried: bool,
    busy: bool,
    /// Why the core refused it.
    problem: Option<Problem>,
    /// The provider the choice was reset from, because it cannot show the kind typed since (K3 of the designer's
    /// texts for issue #1054); the line under the choice names it until another is chosen.
    dropped: Option<String>,
}

/// The page's state besides the core's list; new each time the page opens ([`leave`]).
#[derive(Debug, Default)]
pub struct State {
    /// The dropdown open: "Add provider…" of a kind, or the dialog's provider.
    menus: Dropdown<Menu>,
    /// A change is on its way: ↑, ↓, Remove, Undo and "Add provider…" wait for its answer.
    busy: bool,
    /// The kind whose "Add provider…" runs, which then says "Adding…".
    adding: Option<String>,
    /// Why the last change did not go through, above the page.
    problem: Option<String>,
    removed: Vec<Removed>,
    dialog: Option<Adding>,
    /// The kind "Go to {type}" jumped to: its "Add provider…" carries the focus ring until the next action of the page
    /// (issue #1054; a row of buttons takes no keyboard focus in Iced, so the ring marks where to go on).
    marked: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Message {
    /// ↑ at the provider (its id) of a kind.
    Up(String, String),
    /// ↓ at the provider of a kind.
    Down(String, String),
    /// "Remove" at the provider of a kind.
    Remove(String, String),
    /// "Remove" at a kind (never `*`).
    RemoveKind(String),
    /// "Undo" at what was removed, by its place in the page's list of removed things.
    Undo(usize),
    /// A provider of a kind's "Add provider…" menu: entered last among its side (own or server).
    Add(String, String),
    /// The trigger or the menu of a dropdown.
    Menus(DropdownEvent<Menu>),
    /// "Add file type…" in the header: the dialog.
    OpenAdd,
    /// What is typed into the dialog's kind.
    KindText(String),
    /// A provider of the dialog's dropdown.
    Provider(String),
    /// "Add" in the dialog, or Enter in its field.
    SubmitAdd,
    /// "Cancel", the ✕, a click next to the dialog or Escape.
    CloseAdd,
    /// "Go to {type}" under the dialog's "listed already": closes the dialog and scrolls to that kind's group.
    GoTo(String),
}

pub fn update(state: &mut State, message: Message, data: &Data) -> Action {
    // The ring of "Go to" marks where to go on, until the page is used.
    if !matches!(message, Message::GoTo(_)) {
        state.marked = None;
    }
    match message {
        Message::Up(kind, id) => moved(state, data, &kind, &id, true),
        Message::Down(kind, id) => moved(state, data, &kind, &id, false),
        Message::Remove(kind, id) => {
            let Some(entry) = data.previews.kind(&kind) else { return Action::None };
            let Some(at) = entry.providers.iter().position(|provider| provider.id == id) else { return Action::None };
            let removed =
                Removed::Provider { kind: kind.clone(), provider: entry.providers[at].clone(), position: at as u32 };
            send(state, Change::remove(&kind, &id), Vec::new(), false, Some(removed))
        }
        Message::RemoveKind(kind) => {
            let Some(entry) = data.previews.kind(&kind).filter(|entry| entry.kind != ANY) else { return Action::None };
            let providers = entry.providers.iter().map(|provider| provider.id.clone()).collect();
            let removed = Removed::Kind { kind: kind.clone(), providers };
            send(state, Change::remove_kind(&kind), Vec::new(), false, Some(removed))
        }
        Message::Undo(at) => match state.removed.get(at).cloned() {
            Some(Removed::Provider { kind, provider, position }) => {
                send(state, Change::put(&kind, &provider.id, Some(position)), Vec::new(), false, None)
            }
            Some(Removed::Kind { kind, providers }) => {
                let mut steps = undo_kind(&kind, &providers, data.previews.providers());
                let first = steps.remove(0);
                send(state, first, steps, false, None)
            }
            None => Action::None,
        },
        Message::Add(kind, id) => {
            state.menus.close();
            let full = data.previews.kind(&kind).is_some_and(|entry| entry.providers.len() >= MAX_PROVIDERS);
            if full {
                state.problem = Some(providers_limit());
                return Action::None;
            }
            let action = send(state, Change::put(&kind, &id, None), Vec::new(), false, None);
            if matches!(action, Action::AskConnections(..)) {
                state.adding = Some(kind);
            }
            action
        }
        Message::Menus(event) => match state.menus.update(event) {
            true => Action::Focus(DROPDOWN_SEARCH.into()),
            false => Action::None,
        },
        Message::OpenAdd => {
            state.menus.close();
            state.dialog = Some(Adding::default());
            Action::Focus(KIND_FIELD.into())
        }
        Message::KindText(text) => {
            if let Some(dialog) = state.dialog.as_mut() {
                dialog.kind = text;
                drop_unfit(dialog, data.previews.providers());
            }
            Action::None
        }
        Message::Provider(id) => {
            state.menus.close();
            if let Some(dialog) = state.dialog.as_mut() {
                dialog.provider = Some(id);
                dialog.dropped = None;
            }
            Action::None
        }
        Message::SubmitAdd => submit(state, data),
        Message::CloseAdd => {
            state.menus.close();
            state.dialog = None;
            Action::None
        }
        Message::GoTo(kind) => {
            state.menus.close();
            state.dialog = None;
            match data.previews.kind(&kind) {
                Some(_) => {
                    state.marked = Some(kind.clone());
                    Action::ScrollTo(group_id(&kind))
                }
                None => Action::None,
            }
        }
    }
}

/// K3 of the designer's texts for issue #1054: the kind typed now is one the chosen provider cannot show, so the
/// choice goes back to empty and remembers whom it dropped. A kind that is not written right yet drops nothing.
fn drop_unfit(adding: &mut Adding, offered: &[PreviewProvider]) {
    let Some(kind) = normalized(&as_kind(&adding.kind)).filter(|kind| kind != ANY) else { return };
    let find = |id: &String| offered.iter().find(|provider| provider.id == *id);
    // A half typed kind ("image/web" on the way to "image/jpeg") may drop the choice for a moment: once the kind
    // fits the provider again, the choice comes back (review of #1054).
    if adding.provider.is_none() && adding.dropped.as_ref().and_then(find).is_some_and(|p| shows(p, &kind)) {
        adding.provider = adding.dropped.take();
        return;
    }
    if adding.provider.as_ref().and_then(find).is_some_and(|provider| !shows(provider, &kind)) {
        adding.dropped = adding.provider.take();
    }
}

/// Whether `provider` can show `kind`: no kinds of its own means every kind.
fn shows(provider: &PreviewProvider, kind: &str) -> bool {
    provider.kinds.is_empty() || provider.kinds.iter().any(|own| own == kind)
}

/// The id of a kind's group on the page, which "Go to {type}" scrolls to.
pub fn group_id(kind: &str) -> iced::widget::Id {
    iced::widget::Id::from(format!("file-previews-group-{kind}"))
}

/// ↑ or ↓ (`up`) at `id` of `kind`: one place, never across the line between own renderers and servers ([`moves`]).
fn moved(state: &mut State, data: &Data, kind: &str, id: &str, up: bool) -> Action {
    let Some(entry) = data.previews.kind(kind) else { return Action::None };
    let Some(at) = entry.providers.iter().position(|provider| provider.id == id) else { return Action::None };
    let (can_up, can_down) = moves(&entry.providers, at);
    let to = match up {
        true if can_up => at - 1,
        false if can_down => at + 1,
        _ => return Action::None,
    };
    send(state, Change::put(kind, id, Some(to as u32)), Vec::new(), false, None)
}

/// Sends `change` (and after it `then`), unless a change is on its way already: the buttons wait for it, so a second
/// press never races the first. `removed` is kept as a row with "Undo", in place of an earlier entry of the same.
fn send(state: &mut State, change: Change, then: Vec<Change>, dialog: bool, removed: Option<Removed>) -> Action {
    if state.busy {
        return Action::None;
    }
    if let Some(removed) = removed {
        state.removed.retain(|earlier| !earlier.is_of(&change));
        state.removed.push(removed);
    }
    (state.busy, state.problem) = (true, None);
    let request = change.request();
    Action::AskConnections(super::Asked::Previews(Asked { change, then, dialog }), request)
}

/// The changes that put a removed kind back: its providers one by one, each at its old place. A kind without
/// providers can only be added with one, so Nextcloud is entered and taken off again.
fn undo_kind(kind: &str, providers: &[String], offered: &[PreviewProvider]) -> Vec<Change> {
    match providers.is_empty() {
        // A kind exists only through a provider, so an empty one comes back as "put, then remove again". Which
        // provider carries that step does not matter, as long as it can show the kind ([`first_provider`]).
        true => {
            let carrier = first_provider(offered).map_or_else(|| NEXTCLOUD.to_owned(), |provider| provider.id.clone());
            vec![Change::put(kind, &carrier, None), Change::remove(kind, &carrier)]
        }
        false => providers.iter().enumerate().map(|(at, id)| Change::put(kind, id, Some(at as u32))).collect(),
    }
}

/// "Add" in the dialog: after the first press the field says what is wrong ("Add" stays pressable, design skill,
/// section 5); else the kind is entered with the provider chosen.
fn submit(state: &mut State, data: &Data) -> Action {
    if state.busy {
        return Action::None;
    }
    let Some(adding) = state.dialog.as_mut() else { return Action::None };
    adding.tried = true;
    adding.problem = None;
    if kind_problem(&adding.kind, &data.previews).is_some() {
        return Action::Focus(KIND_FIELD.into());
    }
    // Without a provider the dialog says so under its choice; `tried` is set, so the line stands there now.
    let (Some(kind), Some(provider)) = (normalized(&as_kind(&adding.kind)), chosen(adding, &data.previews)) else {
        return Action::None;
    };
    adding.busy = true;
    send(state, Change::put(&kind, &provider, None), Vec::new(), true, None)
}

/// The provider the dialog adds with: the one chosen, and none before that. Nextcloud is no longer put in by
/// itself (the designer's field plan, freed by Sven on 2026-12-12): a file type is entered with the provider a
/// person picked, never with one they never looked at.
fn chosen(adding: &Adding, _previews: &Previews) -> Option<String> {
    adding.provider.clone()
}

/// The provider the dialog offers first: the first that can show every kind (the own Nextcloud server), else the
/// first of all.
pub fn first_provider(providers: &[PreviewProvider]) -> Option<&PreviewProvider> {
    providers.iter().find(|provider| provider.kinds.is_empty()).or_else(|| providers.first())
}

/// What is wrong with `typed` as a new kind, or `None`: not written as a kind (`*` is no new one), listed already, or
/// no room for another ([`MAX_KINDS`]).
pub fn kind_problem(typed: &str, previews: &Previews) -> Option<String> {
    let written = as_kind(typed);
    let Some(kind) = normalized(&written).filter(|kind| kind != ANY) else {
        // An empty field and a wrong extension each say what to write (K1 and K4 of the designer's texts, #1054).
        if written.is_empty() {
            return Some(tr("Enter a file type, such as image/heic or .heic.").to_string());
        }
        if written.starts_with('.') {
            return Some(trf(
                "“{input}” is not a valid extension. Extensions have at most 16 characters, only a–z and 0–9, such as .heic.",
                &[("input", &typed.trim())],
            ));
        }
        return Some(tr("Write a media type such as image/heic, or an extension such as .heic.").to_string());
    };
    if previews.kind(&kind).is_some() {
        return Some(tr("This file type is listed already. Add a provider to it instead.").to_string());
    }
    if previews.kinds().len() >= MAX_KINDS {
        return Some(trf("At most {n} file types. Remove one to add another.", &[("n", &MAX_KINDS)]));
    }
    None
}

/// What a person typed read as a kind: an extension written without its dot gets one ("heic" → ".heic"), since a
/// media type always holds a `/` and nothing else is entered here (the designer's review of #791).
pub fn as_kind(typed: &str) -> String {
    let text = typed.trim();
    match text.is_empty() || text == ANY || text.starts_with('.') || text.contains('/') {
        true => text.to_owned(),
        false => format!(".{text}"),
    }
}

/// The kind the dialog would enter as the person reads it, when the list's way of writing it differs from what is
/// typed (blanks, capitals, the dot of an extension, parameters after `;`) and it can be entered: the live hint
/// "Will be added as {type}" (the designer's texts for issue #1054). `None` while it is written as entered already,
/// and while the field has something wrong.
pub fn will_be(typed: &str, previews: &Previews) -> Option<String> {
    let kind = new_kind(typed, previews)?;
    (kind != typed).then_some(kind)
}

/// The kind typed when it can be entered: written right, not `*`, not listed yet, and room for it.
fn new_kind(typed: &str, previews: &Previews) -> Option<String> {
    kind_problem(typed, previews).is_none().then(|| normalized(&as_kind(typed))).flatten()
}

/// A kind of the list that people may take for `kind` (the same word, or an extension that is the media type's
/// subtype: `.heic` and `image/heic`), so the dialog says the new one stands apart from it (decision 6 of the
/// plan of issue #1054). `None` when the list holds none.
pub fn related<'a>(kind: &str, previews: &'a Previews) -> Option<&'a str> {
    let subtype = |kind: &str| kind.split_once('/').map(|(_, sub)| sub.to_owned());
    let extension = |kind: &str| kind.strip_prefix('.').map(str::to_owned);
    let akin = |listed: &str| {
        let word = kind_word(kind).is_some_and(|word| kind_word(listed) == Some(word));
        let pair = (subtype(kind).is_some() && subtype(kind) == extension(listed))
            || (extension(kind).is_some() && extension(kind) == subtype(listed));
        word || pair
    };
    previews
        .kinds()
        .iter()
        .map(|entry| entry.kind.as_str())
        .filter(|listed| *listed != ANY && *listed != kind)
        .find(|listed| akin(listed))
}

/// The kind of the list the typed one is, when it is listed already: "Go to {type}" leads there.
fn listed_as(typed: &str, previews: &Previews) -> Option<String> {
    normalized(&as_kind(typed)).filter(|kind| kind != ANY && previews.kind(kind).is_some())
}

/// "At most 10 providers for one file type. …": a kind's list is full.
fn providers_limit() -> String {
    trf("At most {n} providers for one file type. Remove one to add another.", &[("n", &MAX_PROVIDERS)])
}

/// Whether the provider at `at` of `providers` may move up and down: not past either end, and not across the line
/// between own renderers and servers, which the core keeps.
pub fn moves(providers: &[PreviewProvider], at: usize) -> (bool, bool) {
    let Some(this) = providers.get(at) else { return (false, false) };
    let up = at.checked_sub(1).and_then(|before| providers.get(before)).is_some_and(|before| before.own == this.own);
    let down = providers.get(at + 1).is_some_and(|after| after.own == this.own);
    (up, down)
}

/// The providers "Add provider…" of `entry` offers: those that can show its kind (no kinds of their own: every kind)
/// and are not on it yet.
pub fn addable<'a>(providers: &'a [PreviewProvider], entry: &PreviewKind) -> Vec<&'a PreviewProvider> {
    providers
        .iter()
        .filter(|provider| delivers(provider))
        .filter(|provider| provider.kinds.is_empty() || provider.kinds.contains(&entry.kind))
        .filter(|provider| !entry.providers.iter().any(|listed| listed.id == provider.id))
        .collect()
}

/// Whether `provider` can draw a picture right now: one that is not installed any more or switched off is skipped, so
/// entering it would only add a row that does nothing (the designer's review of #791).
fn delivers(provider: &PreviewProvider) -> bool {
    !provider.missing
}

/// The core answered a change of this page. A step of an "Undo" of a kind goes on with the next, refused or not; a
/// refusal of the last step shows above the page (or in the dialog that waits for it) and drops the row "Removed" of
/// a removal that did not happen.
pub fn answered(state: &mut State, asked: Asked, result: &Result<Response, String>) -> Action {
    let refused = match result {
        Ok(Response::Error { code, message }) => Some((Some(code.as_str()), message.clone())),
        Ok(_) => None,
        Err(message) => Some((None, message.clone())),
    };
    let Asked { change, mut then, dialog } = asked;
    // A chain walks on although a step was refused (review (4) of #791): "Undo" of a whole kind puts its providers
    // back one by one, and a server that is gone answers `not-found`, while the others still belong back. Stopping
    // there left the kind half filled and took its row "Removed · Undo" with it, because the kind was on the list
    // again – so a second try was impossible. What went wrong is kept and said once the chain is through; the first
    // refusal stands, since the ones after it usually follow from it.
    if !then.is_empty() {
        if let Some((code, why)) = &refused
            && state.problem.is_none()
        {
            state.problem = Some(said_above(refusal(*code, &change), why));
        }
        let next = then.remove(0);
        let request = next.request();
        return Action::AskConnections(super::Asked::Previews(Asked { change: next, then, dialog }), request);
    }
    let Some((code, why)) = refused else {
        (state.busy, state.adding) = (false, None);
        if dialog {
            state.dialog = None;
        }
        return Action::None;
    };
    (state.busy, state.adding) = (false, None);
    let what = refusal(code, &change);
    if dialog && let Some(adding) = state.dialog.as_mut() {
        adding.busy = false;
        adding.problem = Some(Problem { what: Some(what.unwrap_or(tr("It could not be saved."))), why });
        return Action::None;
    }
    state.removed.retain(|removed| !removed.is_of(&change));
    // A single change cleared the line when it was sent ([`send`]), so this writes it; in a chain the first
    // refusal stands and the ones after it stay quiet.
    state.problem.get_or_insert_with(|| said_above(what, &why));
    Action::None
}

/// A refusal as the line above the page reads it: what it means for a person, else the core's own words behind
/// "It could not be saved."
fn said_above(what: Option<&'static str>, why: &str) -> String {
    match what {
        Some(what) => what.to_string(),
        None if why.is_empty() => tr("It could not be saved.").to_string(),
        None => format!("{} {why}", tr("It could not be saved.")),
    }
}

/// What a refusal of `change` with the core's `code` means for a person; `None` when only the core's words tell.
fn refusal(code: Option<&str>, change: &Change) -> Option<&'static str> {
    match code {
        Some("unsupported") => Some(tr("This provider can't show this file type.")),
        Some("not-found") if change.puts_server() => Some(tr("This MCP server isn't installed any more.")),
        _ => None,
    }
}

/// What Escape closes here: the open dropdown, else the dialog. `None` when neither is open, so the page is left.
pub fn escape(state: &State) -> Option<Message> {
    if state.menus.open().is_some() {
        return Some(Message::Menus(DropdownEvent::Close));
    }
    state.dialog.as_ref().map(|_| Message::CloseAdd)
}

/// The page is left: what was removed is let go with its "Undo", and nothing stays open.
pub fn leave(state: &mut State) {
    *state = State::default();
}

/// Whether [`overlay`] shows a menu ("Add provider…" of a kind) rather than the dialog: a menu dims nothing.
pub fn menu_open(state: &State) -> bool {
    state.dialog.is_none() && state.menus.open().is_some()
}

// ----- Views -------------------------------------------------------------------------------------

/// A message of this page as one of the section's.
fn msg(message: Message) -> super::Message {
    super::Message::Previews(message)
}

/// "File previews" on the tab Built-in: one row with the number of kinds and who draws all others, which opens the
/// page.
pub fn builtin_group(data: &Data) -> Element<'_, super::Message> {
    let row = setting_row(None, tr("File types"), Some(summary(&data.previews)), chevron());
    let footer = tr("Which provider draws the picture on a file's card. Only you can change this.");
    widgets::group(tr("File previews"), vec![pressable(row, Some(super::Message::FilePreviews))], Some(footer.into()))
}

/// The line under "File types": "3 file types · All others: Nextcloud", or how the list stands while it cannot be
/// shown.
pub fn summary(previews: &Previews) -> String {
    match previews {
        Previews::Reading => tr("Reading…").to_string(),
        Previews::Failed(_) => tr("Could not be read").to_string(),
        Previews::Listed { kinds, .. } => {
            let count = kinds.iter().filter(|entry| entry.kind != ANY).count();
            let count = match count {
                1 => tr("1 file type").to_string(),
                n => trf("{n} file types", &[("n", &n)]),
            };
            let others: Vec<&str> = previews
                .kind(ANY)
                .map(|entry| entry.providers.iter().map(|provider| provider.name.as_str()).collect())
                .unwrap_or_default();
            let others = match others.is_empty() {
                true => tr("All others: no preview").to_string(),
                false => trf("All others: {providers}", &[("providers", &others.join(", "))]),
            };
            format!("{count} · {others}")
        }
    }
}

/// How wide [`header_action`] is in `class`: "Add file type…" with its icon, an icon button in a narrow window.
pub fn header_action_width(class: SizeClass) -> f32 {
    match class {
        SizeClass::Wide | SizeClass::Medium => widgets::text_button_width(true, tr("Add file type…")),
        _ => size::control_sm(),
    }
}

/// "Add file type…" in the header: a secondary button with its word, an icon in a narrow window. Off until the list
/// is read, since the dialog checks against it.
pub fn header_action<'a>(data: &Data, class: SizeClass) -> Element<'a, super::Message> {
    let open = matches!(data.previews, Previews::Listed { .. }).then(|| msg(Message::OpenAdd));
    let off = open.is_none();
    // A button that cannot be pressed says why. The icon button already lays a tooltip of its own, so it says it
    // there instead of taking a second one (review of #791, round 3).
    let waiting = tr("Available once the list is read");
    match class {
        SizeClass::Wide | SizeClass::Medium => {
            let button = widgets::text_button(Some(Icon::Plus), tr("Add file type…"), style::button::secondary, open);
            match off {
                true => widgets::with_tooltip(button, waiting),
                false => button,
            }
        }
        _ => {
            let label = if off { waiting } else { tr("Add file type…") };
            widgets::icon_button(Icon::Plus, label, open)
        }
    }
}

/// The page: why the last change failed, then a group per kind in the core's order, kinds removed meanwhile, and `*`
/// last with the page's footer. While the list is read a quiet row; when it failed, its words with "Retry".
pub fn page<'a>(state: &'a State, data: &'a Data, words: bool) -> Element<'a, super::Message> {
    let body: Element<'a, super::Message> = match &data.previews {
        Previews::Reading => {
            let head = widgets::group_title(tr("File previews"), Vec::new());
            let reading = typo::text(typo::body(), tr("Reading…")).style(theme::text_3);
            widgets::group_with(Some(head), vec![super::row_frame(reading, false)], None)
        }
        Previews::Failed(why) => {
            let why = why_text(why);
            let block = failed_block(words, tr("The file previews could not be read"), &why);
            // The same title as every other section of the page, so the error does not look like another page.
            widgets::group_with(Some(widgets::group_title(tr("File previews"), Vec::new())), vec![block], None)
        }
        Previews::Listed { kinds, .. } => {
            let mut groups: Vec<Element<'a, super::Message>> = kinds
                .iter()
                .filter(|entry| entry.kind != ANY)
                .map(|entry| kind_group(state, data, entry, words))
                .collect();
            groups.extend(state.removed.iter().enumerate().filter_map(|(at, removed)| match removed {
                Removed::Kind { kind, .. } if data.previews.kind(kind).is_none() => {
                    Some(removed_kind_group(kind, at, state.busy))
                }
                _ => None,
            }));
            groups.extend(data.previews.kind(ANY).map(|entry| kind_group(state, data, entry, words)));
            column(groups).spacing(layout::section_gap()).into()
        }
    };
    let page = column![]
        .push(state.problem.clone().map(notice))
        .push(intro())
        .push(body)
        .spacing(layout::section_gap())
        .width(Fill);
    // The groups stay as wide as they are readable; wider they only pull the buttons away from the names
    // (the designer's review of #791, round 2).
    container(container(page).max_width(GROUPS_MAX)).width(Fill).into()
}

/// How wide a group of this page may grow, whatever the window holds.
const GROUPS_MAX: f32 = 896.0;

/// The rule of the page as one sentence above the groups, so a person reads how the list works before the first
/// group instead of at its foot (issue #791, the designer's review).
fn intro<'a>() -> Element<'a, super::Message> {
    // No padding of its own: the group titles stand at the page's edge, and the sentence stands with them.
    typo::text(typo::meta(), tr(RULE)).style(theme::text_2).wrapping(Wrapping::WordOrGlyph).width(Fill).into()
}

/// How the list works, read above the groups ([`intro`]).
const RULE: &str = "Torro asks the providers from top to bottom. The first that delivers a picture draws it. Delivers none, the card shows the file type's symbol.";

/// The list could not be read. A wide window shows the section's usual row ([`failed_row`]); in a narrow one the
/// sentence is longer than the room beside a button, so the title wraps and "Retry" stands under the words instead of
/// pushing them into "…" (issue #791, the designer's review).
fn failed_block<'a>(words: bool, what: &'a str, why: &str) -> Element<'a, super::Message> {
    if words {
        return failed_row(what, why);
    }
    let alert = icon::icon(Icon::CircleAlert, icon::SIZE)
        .style(|t: &Theme, _| svg::Style { color: Some(palette(t).error_text) });
    let title = typo::text(typo::body(), what).style(theme::text).wrapping(Wrapping::WordOrGlyph).width(Fill);
    let head = row![alert, title].spacing(space::m()).align_y(Alignment::Start);
    let why =
        typo::text(typo::meta(), why.to_string()).style(theme::text_2).wrapping(Wrapping::WordOrGlyph).width(Fill);
    let retry = widgets::text_button(None, tr("Retry"), style::button::secondary, Some(super::Message::Retry));
    let lines = column![head, why, retry].spacing(space::s()).width(Fill);
    container(lines).width(Fill).padding([space::m(), space::l()]).into()
}

/// What a person reads below "The file previews could not be read". The service answered: its own sentence, which
/// the core writes for people. Nothing came back: a translated sentence, with the transport's English words behind
/// it when it has any to add (issue #791, the designer's review and review round 3).
pub fn why_text(why: &Why) -> String {
    match why {
        Why::Said(said) => said.trim().to_string(),
        Why::Silent(detail) => match detail.trim() {
            "" | SERVICE_SILENT => tr(SERVICE_SILENT).to_string(),
            other => format!("{} ({other})", tr("The service could not be asked.")),
        },
    }
}

/// The answer of the core when the service does not answer; the demo shows this state with it.
pub const SERVICE_SILENT: &str = "The service did not answer.";

/// The service answered with something this page cannot read: a programming fault, not an outage.
const UNREADABLE: &str = "The service gave an answer this page could not read.";

/// The title of a kind that has no word of its own: `*` as "All other file types", every other kind as it is
/// stored. A kind with a word is built by [`kind_head`], which gives its two halves their own weight.
fn kind_title(kind: &str) -> String {
    match kind {
        ANY => tr("All other file types").to_string(),
        other => other.to_string(),
    }
}

/// The word people use for `kind`, or `None` for one that has none (then its media type or extension stands alone).
/// Kept to the kinds the suite's own renderers and the usual cards bring, each with the extension people write for
/// it, since [`as_kind`] makes such an entry easy; a word is no help where it only repeats the extension
/// (`.acproj`).
fn kind_word(kind: &str) -> Option<&'static str> {
    let word = match kind {
        "image/png" | ".png" => "PNG image",
        "image/jpeg" | ".jpg" | ".jpeg" => "JPEG image",
        "image/webp" | ".webp" => "WebP image",
        "image/gif" | ".gif" => "GIF image",
        "image/avif" | ".avif" => "AVIF image",
        "image/heic" | ".heic" => "HEIC image",
        "image/svg+xml" | ".svg" => "SVG drawing",
        "application/pdf" | ".pdf" => "PDF document",
        "video/mp4" | ".mp4" => "MP4 video",
        "text/plain" | ".txt" => "Text file",
        _ => return None,
    };
    Some(word)
}

/// The head of a kind's group: the word people use in the page's text colour, the media type or extension behind it
/// in `text_3`, so the eye reads the word first (the designer's review of #791, round 2). A kind without a word, and
/// `*`, stand alone as a group title does.
fn kind_head<'a>(kind: &str, buttons: Vec<Element<'a, super::Message>>) -> Element<'a, super::Message> {
    let title: Element<'a, super::Message> = match kind_word(kind).filter(|_| kind != ANY) {
        Some(word) => row![
            typo::text(typo::caption(), tr(word)).style(theme::text),
            typo::text(typo::caption(), format!("· {kind}")).style(theme::text_3),
        ]
        .spacing(space::xs())
        .align_y(iced::Alignment::Center)
        .width(Fill)
        .into(),
        // A kind without a word, and `*`, read in the text colour as well: every group of the page names a file type,
        // so none of their titles is paler than the others (the designer's round 3, issue #1054).
        None => typo::text(typo::caption(), kind_title(kind)).style(theme::text).width(Fill).into(),
    };
    row![title].extend(buttons).spacing(space::s()).align_y(iced::Alignment::Center).into()
}

/// One kind: "Remove" at its title (not at `*`), a row per provider with ↑, ↓ and "Remove", the providers removed
/// meanwhile at their old places with "Undo", "No provider" when it has none, and "Add provider…".
fn kind_group<'a>(
    state: &'a State,
    data: &'a Data,
    entry: &'a PreviewKind,
    words: bool,
) -> Element<'a, super::Message> {
    let busy = state.busy;
    let remove = (entry.kind != ANY).then(|| {
        let press = (!busy).then(|| msg(Message::RemoveKind(entry.kind.clone())));
        // Its word or glyph ends where the group's card does (issue #1054).
        match words {
            // The whole group goes, not one of its rows: the word says so (the designer's review of #791).
            true => widgets::flush_end(
                widgets::text_button(None, tr("Remove file type"), style::button::ghost, press),
                widgets::text_inset(),
            ),
            false => widgets::flush_end(
                widgets::icon_button(Icon::X, tr("Remove file type"), press),
                widgets::icon_inset(Icon::X),
            ),
        }
    });
    let head = kind_head(&entry.kind, remove.into_iter().collect());
    let mut rows: Vec<Element<'a, super::Message>> = entry
        .providers
        .iter()
        .enumerate()
        .map(|(at, provider)| provider_row(data, entry, at, provider, busy, words))
        .collect();
    let mut gone: Vec<(usize, &PreviewProvider, u32)> = state
        .removed
        .iter()
        .enumerate()
        .filter_map(|(at, removed)| match removed {
            Removed::Provider { kind, provider, position }
                if *kind == entry.kind && !entry.providers.iter().any(|listed| listed.id == provider.id) =>
            {
                Some((at, provider, *position))
            }
            _ => None,
        })
        .collect();
    gone.sort_by_key(|(_, _, position)| *position);
    for (at, provider, position) in gone {
        let place = (position as usize).min(rows.len());
        rows.insert(place, removed_row(data, provider, at, busy));
    }
    if entry.providers.is_empty() {
        let detail = tr("Cards show the file type's symbol.").to_string();
        let mark = mark_cell(Some((Icon::ImageOff, false)));
        rows.insert(0, setting_row(Some(mark), tr("No provider"), Some(detail), Space::new()));
    }
    rows.push(add_row(state, data, entry));
    // The rule stands above the page ([`intro`]); the foot of `*` says only what `*` itself holds.
    let footer = (entry.kind == ANY)
        .then(|| tr("These providers draw every file type without an entry of its own.").to_string());
    // The id lets "Go to {type}" of the dialog scroll here (issue #1054).
    container(widgets::group_with(Some(head), rows, footer)).id(group_id(&entry.kind)).into()
}

/// One provider of a kind: its mark, its name, what it is (or why it is skipped), ↑, ↓ and "Remove". ↑ and ↓ are off
/// at the ends and at the line between own renderers and servers; all three while a change runs.
fn provider_row<'a>(
    data: &'a Data,
    entry: &'a PreviewKind,
    at: usize,
    provider: &'a PreviewProvider,
    busy: bool,
    words: bool,
) -> Element<'a, super::Message> {
    let (up, down) = moves(&entry.providers, at);
    let kind = &entry.kind;
    let id = &provider.id;
    let press = |on: bool, message: Message| (on && !busy).then(|| msg(message));
    let remove = press(true, Message::Remove(kind.clone(), id.clone()));
    let (remove, inset) = match words {
        true => (widgets::text_button(None, tr("Remove"), style::button::ghost, remove), widgets::text_inset()),
        false => (widgets::icon_button(Icon::X, tr("Remove"), remove), widgets::icon_inset(Icon::X)),
    };
    let buttons = row![
        widgets::icon_button(Icon::ChevronUp, tr("Move up"), press(up, Message::Up(kind.clone(), id.clone()))),
        widgets::icon_button(Icon::ChevronDown, tr("Move down"), press(down, Message::Down(kind.clone(), id.clone()))),
        remove,
    ]
    .spacing(space::xs())
    .align_y(iced::Alignment::Center);
    // The last button's word or glyph ends at the row's text edge, where the name starts at the other (issue #1054).
    let buttons = widgets::flush_end(buttons, inset);
    // The dot is for a provider that is gone; switched off is a decision, not a fault, so it carries `power-off`
    // without one (the designer's round 3, freed by Sven on 2026-12-12).
    let mark = mark_cell(Some((provider_icon(provider), provider.missing && !provider.off)));
    setting_row(Some(mark), provider_name(data, provider), Some(provider_detail(provider)), buttons)
}

/// A provider removed while the page is open: its mark and name, "Removed" below, and "Undo".
fn removed_row<'a>(data: &Data, provider: &PreviewProvider, at: usize, busy: bool) -> Element<'a, super::Message> {
    let mark = mark_cell(Some((provider_icon(provider), false)));
    let label = provider_name(data, provider);
    setting_row(Some(mark), label, Some(tr("Removed").to_string()), undo_button(at, busy))
}

/// A kind removed while the page is open: its group falls to one row with "Undo".
fn removed_kind_group<'a>(kind: &str, at: usize, busy: bool) -> Element<'a, super::Message> {
    // The group's title names the kind already, so its one row says only what happened to it.
    let detail = tr("Its files follow \"All other file types\" again.").to_string();
    let row = setting_row(None, tr("Removed"), Some(detail), undo_button(at, busy));
    widgets::group_with(Some(kind_head(kind, Vec::new())), vec![row], None)
}

/// "Undo" of the removed thing at `at`; off while a change runs.
fn undo_button<'a>(at: usize, busy: bool) -> Element<'a, super::Message> {
    let press = (!busy).then(|| msg(Message::Undo(at)));
    let undo = widgets::text_button(Some(Icon::History), tr("Undo"), style::button::ghost, press);
    widgets::flush_end(undo, widgets::text_inset())
}

/// "Add provider…" of a kind, which opens the dropdown of [`addable`] providers under it; off with nothing left to add
/// (it says so) and while a change runs; "Adding…" while its own change runs.
fn add_row<'a>(state: &'a State, data: &'a Data, entry: &'a PreviewKind) -> Element<'a, super::Message> {
    let plus = mark_cell(Some((Icon::Plus, false)));
    if state.adding.as_deref() == Some(entry.kind.as_str()) {
        let busy = widgets::flush_end(widgets::busy_button(tr("Adding…"), style::button::ghost), widgets::text_inset());
        return setting_row(Some(plus), tr("Add provider…"), None, busy);
    }
    let free = addable(data.previews.providers(), entry);
    let detail = free.is_empty().then(|| tr("Every provider that can draw this type now is listed.").to_string());
    let key = Menu::Add(entry.kind.clone());
    let press = (!free.is_empty() && !state.busy).then(|| msg(Message::Menus(DropdownEvent::Toggle(key.clone()))));
    let row = setting_row(Some(plus), tr("Add provider…"), detail, Space::new());
    let row = widgets::anchored(&state.menus.anchor(&key), pressable(row, press));
    match state.marked.as_deref() == Some(entry.kind.as_str()) {
        true => focus_ring(row),
        false => row,
    }
}

/// `row` with the 2-px focus ring laid over it, so the row keeps its size: where "Go to {type}" sent the focus
/// (issue #1054).
fn focus_ring<'a>(row: Element<'a, super::Message>) -> Element<'a, super::Message> {
    // 1 px inside the row with a small radius, so it reads as the row's focus, not as a frame of the group (the
    // design review of #1054).
    let ring = container(Space::new()).width(Fill).height(Fill).style(|t: &Theme| container::Style {
        border: iced::Border {
            color: palette(t).focus_ring,
            width: style::FOCUS_RING_WIDTH,
            radius: torro_gui::theme::radius::sm().into(),
        },
        ..container::Style::default()
    });
    stack![row, container(ring).padding(torro_gui::theme::size::HAIRLINE)].into()
}

/// The name a person reads: the core's, or for a server no longer installed the catalog's name of its id when the
/// catalog knows it (the core only has the id then).
fn provider_name(data: &Data, provider: &PreviewProvider) -> String {
    // A server switched off is still installed, so the core knows its name: only one that is gone is looked up.
    // Then the last name the suite knows for it stands here instead of its id – from the catalog, else from the
    // servers of one's own, which keep their name while the list is open. Is no name known any more, the id stays
    // (Sven's decision of 2026-12-12).
    let Some(id) = torro_core::previews::extension_of(&provider.id).filter(|_| provider.missing && !provider.off)
    else {
        return provider.name.clone();
    };
    let known = data.catalog.entries().iter().find(|entry| entry.id == id).map(|entry| entry.name.clone());
    let known = known
        .or_else(|| data.extensions.entries().iter().find(|server| server.id == id).map(|server| server.name.clone()));
    known.unwrap_or_else(|| provider.name.clone())
}

/// What a provider is, or why it is skipped now.
fn provider_detail(provider: &PreviewProvider) -> String {
    let text = match (provider.id.as_str(), provider.missing) {
        (torro_core::previews::CORE, _) => tr("Built into Torro"),
        (NEXTCLOUD, false) => tr("Your Nextcloud server"),
        (NEXTCLOUD, true) => tr("No Nextcloud account is signed in, so it is skipped"),
        (_, false) => tr("MCP server · Only files from its own tools, in the assistant and bots"),
        (_, true) if provider.off => tr("Switched off, so it is skipped"),
        (_, true) => tr("Not installed any more, so it is skipped"),
    };
    text.to_string()
}

/// The mark of a provider: the core's renderer a picture, the own server a cloud (as in the inbox), a server a
/// package – and a server switched off `power-off`, which says the state without a colour and stays apart from
/// "Not installed any more", whose package keeps the dot.
fn provider_icon(provider: &PreviewProvider) -> Icon {
    match provider.id.as_str() {
        _ if provider.off => Icon::PowerOff,
        torro_core::previews::CORE => Icon::Image,
        NEXTCLOUD => Icon::Cloud,
        _ => Icon::Package,
    }
}

/// A mark in a cell of one width for every row, so all names stand on one line: the icon in `text_2`, with a dot in
/// the attention colour on its top-right corner for a provider that is skipped now (`Mark::Badged`'s look; never the
/// colour alone, the line below says why). `None` leaves the cell empty ("No provider").
fn mark_cell<'a>(mark: Option<(Icon, bool)>) -> Element<'a, super::Message> {
    let edge = icon::SIZE + space::xs();
    let Some((which, badged)) = mark else { return Space::new().width(edge).into() };
    let icon = icon::icon(which, icon::SIZE).style(|t: &Theme, _| svg::Style { color: Some(palette(t).text_2) });
    let icon = container(icon).height(Fill).align_y(Vertical::Center);
    let cell: Element<'a, super::Message> = match badged {
        true => {
            let dot = container(widgets::status_dot(Dot::Attention))
                .width(Fill)
                .height(Fill)
                .align_x(Horizontal::Right)
                .align_y(Vertical::Top);
            stack![icon, dot].into()
        }
        false => icon.into(),
    };
    container(cell).width(edge).height(icon::SIZE).into()
}

/// The dialog "Add file type" or the open dropdown over the page; the dialog's dropdown stands over the dialog in the
/// same layer.
pub fn overlay<'a>(state: &'a State, data: &'a Data) -> Option<Element<'a, super::Message>> {
    let menu = state.menus.open().map(|key| dropdown(state, data, key));
    let Some(adding) = &state.dialog else { return menu };
    let dialog = add_dialog(state, adding, data);
    Some(match menu {
        Some(menu) => stack![widgets::inert(dialog), menu].into(),
        None => dialog,
    })
}

/// The open dropdown: a kind's providers to add, or the dialog's providers with the one chosen marked; own renderers
/// under "Torro", servers under "MCP servers".
fn dropdown<'a>(state: &'a State, data: &'a Data, key: &'a Menu) -> Element<'a, super::Message> {
    let (offered, chosen): (Vec<&PreviewProvider>, Option<String>) = match key {
        Menu::Add(kind) => match data.previews.kind(kind) {
            Some(entry) => (addable(data.previews.providers(), entry), None),
            None => (Vec::new(), None),
        },
        Menu::Dialog => {
            let typed = state.dialog.as_ref().and_then(|adding| normalized(&as_kind(&adding.kind)));
            let fits = |provider: &&PreviewProvider| {
                delivers(provider)
                    && (provider.kinds.is_empty() || typed.as_ref().is_some_and(|kind| provider.kinds.contains(kind)))
            };
            let chosen = state.dialog.as_ref().and_then(|adding| chosen(adding, &data.previews));
            (data.previews.providers().iter().filter(fits).collect(), chosen)
        }
    };
    let item = |provider: &&PreviewProvider| {
        let message = match key {
            Menu::Add(kind) => Message::Add(kind.clone(), provider.id.clone()),
            Menu::Dialog => Message::Provider(provider.id.clone()),
        };
        MenuItem::new(provider_icon(provider), provider_name(data, provider), msg(message))
            .current(chosen.as_deref() == Some(&provider.id))
    };
    let own: Vec<MenuItem<'a, super::Message>> = offered.iter().filter(|provider| provider.own).map(item).collect();
    let servers: Vec<MenuItem<'a, super::Message>> =
        offered.iter().filter(|provider| !provider.own).map(item).collect();
    let mut sections = Vec::new();
    if !own.is_empty() {
        sections.push(MenuSection::titled(tr("Torro"), own));
    }
    if !servers.is_empty() {
        sections.push(MenuSection::titled(tr("MCP servers that deliver previews"), servers));
    }
    let align = match key {
        Menu::Add(_) => Align::Start,
        Menu::Dialog => Align::End,
    };
    state.menus.view(key, sections, widgets::menu_width(), align, |event| msg(Message::Menus(event)))
}

/// "Add file type": the kind with what it may be, the provider to enter first, and "Add". The field says what is
/// wrong only after the first "Add"; what the core refused shows in the foot.
fn add_dialog<'a>(state: &'a State, adding: &'a Adding, data: &'a Data) -> Element<'a, super::Message> {
    let previews = &data.previews;
    let problem = problem_now(adding, previews);
    let input = field("image/heic", &adding.kind)
        .id(KIND_FIELD)
        .on_input(|text| msg(Message::KindText(text)))
        .on_submit(msg(Message::SubmitAdd));
    // "Go to {type}" stands right under "listed already" (the designer's texts for issue #1054).
    let go_to = problem.is_some().then(|| listed_as(&adding.kind, previews)).flatten().map(go_to_button);
    let mut input = column![input].push(problem.map(error_text)).push(go_to).spacing(space::xs());
    // While typing: what the list will hold, when it differs from what is typed, and a kind people may take for it.
    if let Some(kind) = will_be(&adding.kind, previews) {
        input = input.push(live_hint(&kind));
    }
    if let Some((existing, new)) =
        new_kind(&adding.kind, previews).and_then(|new| related(&new, previews).map(|existing| (existing, new)))
    {
        let said = trf(
            "{existing} is already in the list. {new} will be added as a separate file type.",
            &[("existing", &existing), ("new", &new)],
        );
        input = input.push(info_line(said));
    }
    let hint = tr("A media type such as image/heic, or an extension such as .heic.").to_string();
    let kind = dialog_field(tr("File type"), Some(hint), input.into());
    let picked = chosen(adding, previews)
        .and_then(|id| previews.providers().iter().find(|provider| provider.id == id))
        .map(|provider| provider_name(data, provider));
    let choose =
        choose_button(state, picked.clone().unwrap_or_else(|| tr("Choose a provider").to_string()), picked.is_none());
    let dropped = picked.is_none().then(|| dropped_line(adding, data)).flatten();
    // While the kind is wrong (or listed already), that is the one thing to fix: the provider waits (the design
    // review of #1054).
    let missing = (adding.tried && picked.is_none() && dropped.is_none() && problem_now(adding, previews).is_none())
        .then(|| tr("Choose a provider to add it with.").to_string());
    let choose = column![choose].push(dropped.map(quiet)).push(missing.map(error_text)).spacing(space::xs());
    let provider = dialog_field(tr("Provider"), None, choose.into());
    // The dialog is a frame already: the two fields stand in it without a second one around them.
    let body: Element<'a, super::Message> = column![kind, provider].spacing(space::m()).into();
    let wrong = adding.problem.clone().map(said);
    let foot = add_foot(wrong, status(adding, data), adding.busy);
    let head = dialog_head(tr("Add file type").to_string(), None, None, msg(Message::CloseAdd));
    dialog(torro_gui::dialog::frame(head, body, foot, space::xl()), size::form_max(), msg(Message::CloseAdd))
}

/// What is wrong with the kind typed, once "Add" was pressed.
fn problem_now(adding: &Adding, previews: &Previews) -> Option<String> {
    adding.tried.then(|| kind_problem(&adding.kind, previews)).flatten()
}

/// "Will be added as **{type}**": the sentence in `meta`/`text_2`, the kind in the text colour at weight 500 (the
/// designer's texts for issue #1054). Never red: nothing is wrong. Split at the place holder, so a language that puts
/// the kind in the middle keeps both halves.
fn live_hint<'a>(kind: &str) -> Element<'a, super::Message> {
    let sentence = tr("Will be added as {type}");
    let (before, after) = sentence.split_once("{type}").unwrap_or((sentence, ""));
    let part = |words: &str| typo::text(typo::meta(), words.trim().to_string()).style(theme::text_2);
    let kind = typo::text(typo::meta(), kind.to_string())
        .font(typo::body_strong().font)
        .style(theme::text)
        .wrapping(Wrapping::WordOrGlyph);
    let mut line = row![].spacing(space::xs()).align_y(Alignment::Center);
    if !before.trim().is_empty() {
        line = line.push(part(before));
    }
    line = line.push(kind);
    if !after.trim().is_empty() {
        line = line.push(part(after));
    }
    line.into()
}

/// A quiet line with the `info` icon: something to know, not something wrong.
fn info_line<'a>(said: String) -> Element<'a, super::Message> {
    let icon =
        icon::icon(Icon::Info, icon::SIZE_SM).style(|t: &Theme, _| svg::Style { color: Some(palette(t).text_3) });
    let icon = container(icon).height(typo::line_height(typo::meta())).align_y(Vertical::Center);
    row![icon, quiet(said)].spacing(space::xs()).align_y(Alignment::Start).into()
}

/// A sentence in `meta`/`text_2` that wraps.
fn quiet<'a>(said: String) -> Element<'a, super::Message> {
    typo::text(typo::meta(), said).style(theme::text_2).wrapping(Wrapping::WordOrGlyph).width(Fill).into()
}

/// "Go to {type}": small and secondary, with `arrow-down-to-line`; `kind` as the list writes it. A long media type is
/// cut with "…" to the dialog's room, the whole as tooltip (the review of #1063).
fn go_to_button<'a>(kind: String) -> Element<'a, super::Message> {
    let label = trf("Go to {type}", &[("type", &kind)]);
    let fit = responsive(move |room| {
        let words = go_to_label(&label, room.width);
        let cut = words != label;
        let button = widgets::text_button(
            Some(Icon::ArrowDownToLine),
            words,
            style::button::secondary,
            Some(msg(Message::GoTo(kind.clone()))),
        );
        if cut { widgets::with_tooltip(button, label.clone()) } else { button }
    })
    .height(iced::Length::Shrink);
    // Smaller than the dialog's own buttons: it leads away, it does not finish the dialog.
    container(fit).max_height(size::control_sm() - space::s()).into()
}

/// `label` of [`go_to_button`], cut with "…" so the button is at most `room` wide.
fn go_to_label(label: &str, room: f32) -> String {
    typo::ellipsize(label, typo::caption(), (room - widgets::text_button_width(true, "")).max(0.0))
}

/// K3: "{name} cannot show {type}. Choose another provider." while the choice is empty because the kind typed since
/// is one the provider chosen before cannot show.
fn dropped_line(adding: &Adding, data: &Data) -> Option<String> {
    let id = adding.dropped.as_ref()?;
    let provider = data.previews.providers().iter().find(|provider| provider.id == *id)?;
    let kind = normalized(&as_kind(&adding.kind)).filter(|kind| kind != ANY && !shows(provider, kind))?;
    Some(trf(
        "{name} cannot show {type}. Choose another provider.",
        &[("name", &provider_name(data, provider)), ("type", &kind)],
    ))
}

/// K2: where the dialog stands, as a sentence at the left of its foot. `None` while the field has something wrong,
/// which the field says itself, and while the line under the choice says why it is empty (K3).
fn status(adding: &Adding, data: &Data) -> Option<String> {
    if dropped_line(adding, data).is_some() {
        return None;
    }
    if adding.kind.trim().is_empty() {
        return Some(tr("Enter a file type first.").to_string());
    }
    let kind = new_kind(&adding.kind, &data.previews)?;
    let provider = chosen(adding, &data.previews)
        .and_then(|id| data.previews.providers().iter().find(|provider| provider.id == id))
        .map(|provider| provider_name(data, provider));
    Some(match provider {
        None => tr("Choose a provider first.").to_string(),
        Some(provider) => trf("{type} will be added with {provider}.", &[("type", &kind), ("provider", &provider)]),
    })
}

/// The dialog's foot: why the core refused, then the sentence of where it stands on the left and "Cancel" and "Add"
/// on the right (K2 of the designer's texts for issue #1054). In a dialog too narrow for the sentence on one line
/// beside the buttons it stands above them, so it never breaks into a column of short lines (the design review).
fn add_foot<'a>(
    wrong: Option<Element<'a, super::Message>>,
    status: Option<String>,
    busy: bool,
) -> Element<'a, super::Message> {
    // "Adding…" carries the spinning icon ([`widgets::busy_button`]); the gap between the two buttons is one `s`.
    let buttons_width = widgets::text_button_width(false, tr("Cancel"))
        + widgets::text_button_width(false, tr("Add")).max(widgets::text_button_width(true, tr("Adding…")))
        + space::s();
    let line = responsive(move |room| {
        let cancel = widgets::text_button(None, tr("Cancel"), style::button::secondary, Some(msg(Message::CloseAdd)));
        let primary = match busy {
            true => widgets::busy_button(tr("Adding…"), style::button::primary),
            false => widgets::text_button(None, tr("Add"), style::button::primary, Some(msg(Message::SubmitAdd))),
        };
        let buttons = row![cancel, primary].spacing(space::s()).align_y(Alignment::Center);
        let Some(said) = status.clone() else {
            return row![Space::new().width(Fill), buttons].align_y(Alignment::Center).into();
        };
        let beside = typo::text_width(&said, typo::meta()) + space::s() + buttons_width <= room.width;
        let sentence = typo::text(typo::meta(), said).style(theme::text_2).wrapping(Wrapping::WordOrGlyph);
        match beside {
            true => row![sentence.width(Fill), buttons].spacing(space::s()).align_y(Alignment::Center).into(),
            false => column![sentence.width(Fill), row![Space::new().width(Fill), buttons]].spacing(space::s()).into(),
        }
    })
    .height(iced::Length::Shrink);
    column![].push(wrong).push(line).spacing(space::s()).into()
}

/// A field of the dialog: its name, what it takes, and the control. Like `super::form_field`, but without its own
/// padding — the dialog's frame already holds every edge at 24 (the designer's review of #791, round 2).
fn dialog_field<'a>(
    label: &'a str,
    hint: Option<String>,
    control: Element<'a, super::Message>,
) -> Element<'a, super::Message> {
    let mut lines = column![widgets::ellipsized(typo::body(), label, theme::text)].spacing(space::xs());
    if let Some(hint) = hint {
        lines = lines.push(typo::text(typo::meta(), hint).style(theme::text_2).wrapping(Wrapping::WordOrGlyph));
    }
    lines.push(control).width(Fill).into()
}

/// The dialog's provider as a dropdown trigger beside the kind's field: the suite's select button, but with the name
/// in the type of what a person types above it, so both lines read the same (the designer's review of #791).
fn choose_button<'a>(state: &'a State, name: String, empty: bool) -> Element<'a, super::Message> {
    let anchor = state.menus.anchor(&Menu::Dialog);
    let press = msg(Message::Menus(DropdownEvent::Toggle(Menu::Dialog)));
    let tint = match empty {
        true => theme::text_3,
        false => theme::text,
    };
    let label = typo::text(typo::body(), name).wrapping(Wrapping::None).style(tint);
    let chevron = icon::icon(Icon::ChevronDown, icon::SIZE_SM)
        .style(|t: &Theme, _| svg::Style { color: Some(palette(t).text_3) });
    let content =
        row![container(label).width(Fill).clip(true), chevron].spacing(space::xs()).align_y(Alignment::Center);
    let trigger = iced::widget::button(container(content).center_y(Fill))
        .width(Fill)
        .height(size::control_sm())
        .padding(style::button_padding())
        .style(style::button::secondary)
        .on_press(press);
    widgets::anchored(&anchor, trigger)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn provider(id: &str, name: &str, own: bool) -> PreviewProvider {
        let kinds = match id {
            "core" => vec!["image/png".into(), "image/jpeg".into(), "image/webp".into()],
            _ => Vec::new(),
        };
        PreviewProvider { id: id.into(), name: name.into(), own, missing: false, off: false, kinds }
    }

    fn core() -> PreviewProvider {
        provider("core", "Torro", true)
    }

    fn cloud() -> PreviewProvider {
        provider("nextcloud", "Nextcloud", true)
    }

    fn art() -> PreviewProvider {
        provider("ext:artcraft", "ArtCraft", false)
    }

    fn grid() -> PreviewProvider {
        provider("ext:gridcraft", "GridCraft", false)
    }

    /// PNG from the core and Nextcloud, `.acproj` from Nextcloud and two servers, `.heic` empty, `*` from Nextcloud.
    fn data() -> Data {
        let kind = |kind: &str, providers: Vec<PreviewProvider>| PreviewKind { kind: kind.into(), providers };
        let kinds = vec![
            kind("image/png", vec![core(), cloud()]),
            kind(".acproj", vec![cloud(), art(), grid()]),
            kind(".heic", Vec::new()),
            kind("*", vec![cloud()]),
        ];
        let providers = vec![core(), cloud(), art(), grid()];
        Data { previews: Previews::Listed { kinds, providers }, ..Data::default() }
    }

    /// The change a message sent, with what it was for.
    fn asked(action: Action) -> (Asked, Request) {
        match action {
            Action::AskConnections(super::super::Asked::Previews(asked), request) => (asked, request),
            other => panic!("not a change of the previews: {other:?}"),
        }
    }

    fn put(kind: &str, provider: &str, position: Option<u32>) -> Request {
        Request::SetPreviewProvider { kind: kind.into(), provider: Some(provider.into()), position, remove: false }
    }

    fn ok() -> Result<Response, String> {
        Ok(Response::Ok)
    }

    /// Review (4) of #791: a step of an "Undo" that the core refuses does not end the chain. The demo's `.acproj`
    /// holds `ext:artcraft`, which is not installed any more, so putting it back answers `not-found`; the providers
    /// after it still belong back, the row "Removed · Undo" stays until the chain is through, and the page says once
    /// what did not work.
    #[test]
    fn a_refused_step_of_an_undo_does_not_end_it() {
        let data = data();
        let mut state = State::default();
        let (sent, _) = asked(update(&mut state, Message::RemoveKind(".acproj".into()), &data));
        let _ = answered(&mut state, sent, &ok());
        assert_eq!(state.removed.len(), 1, "the kind waits with its Undo");

        let (mut step, request) = asked(update(&mut state, Message::Undo(0), &data));
        let gone = Ok(Response::Error { code: "not-found".into(), message: "no such server".into() });
        let mut sent = vec![request];
        loop {
            // Only `ext:artcraft` is refused; it is the second of the three steps.
            let answer = match sent.last() == Some(&put(".acproj", "ext:artcraft", Some(1))) {
                true => gone.clone(),
                false => ok(),
            };
            match answered(&mut state, step, &answer) {
                Action::AskConnections(super::super::Asked::Previews(next), request) => {
                    sent.push(request);
                    step = next;
                }
                other => {
                    assert!(matches!(other, Action::None), "{other:?}");
                    break;
                }
            }
            assert_eq!(state.removed.len(), 1, "the row stays while the chain runs");
        }
        assert_eq!(
            sent,
            [
                put(".acproj", "nextcloud", Some(0)),
                put(".acproj", "ext:artcraft", Some(1)),
                put(".acproj", "ext:gridcraft", Some(2))
            ],
            "the refused step did not stop the one after it"
        );
        assert!(!state.busy);
        assert_eq!(state.problem.as_deref(), Some(tr("This MCP server isn't installed any more.")), "said once");
        assert_eq!(state.removed.len(), 1, "and the Undo is still there for a second try");
    }

    #[test]
    fn up_and_down_move_one_place_and_never_across_the_line() {
        let data = data();
        let acproj = &data.previews.kind(".acproj").expect("listed").providers;
        // Nextcloud is the only own one: neither way; ArtCraft only down, GridCraft only up.
        assert_eq!(moves(acproj, 0), (false, false));
        assert_eq!(moves(acproj, 1), (false, true));
        assert_eq!(moves(acproj, 2), (true, false));
        let png = &data.previews.kind("image/png").expect("listed").providers;
        assert_eq!((moves(png, 0), moves(png, 1)), ((false, true), (true, false)));

        let mut state = State::default();
        let (_, request) = asked(update(&mut state, Message::Down(".acproj".into(), "ext:artcraft".into()), &data));
        assert_eq!(request, put(".acproj", "ext:artcraft", Some(2)));
        // A change on its way: every other press waits for its answer.
        assert!(matches!(update(&mut state, Message::Up("image/png".into(), "nextcloud".into()), &data), Action::None));
        let _ = answered(
            &mut state,
            Asked { change: Change::put(".acproj", "ext:artcraft", Some(2)), then: vec![], dialog: false },
            &ok(),
        );
        let (_, request) = asked(update(&mut state, Message::Up("image/png".into(), "nextcloud".into()), &data));
        assert_eq!(request, put("image/png", "nextcloud", Some(0)));
        let _ = answered(
            &mut state,
            Asked { change: Change::put("image/png", "nextcloud", Some(0)), then: vec![], dialog: false },
            &ok(),
        );
        // Across the line the page sends nothing.
        let across = update(&mut state, Message::Up(".acproj".into(), "ext:artcraft".into()), &data);
        assert!(matches!(across, Action::None));
    }

    #[test]
    fn undo_puts_a_provider_back_at_its_place() {
        let data = data();
        let mut state = State::default();
        let (sent, request) =
            asked(update(&mut state, Message::Remove(".acproj".into(), "ext:artcraft".into()), &data));
        assert_eq!(
            request,
            Request::SetPreviewProvider {
                kind: ".acproj".into(),
                provider: Some("ext:artcraft".into()),
                position: None,
                remove: true
            }
        );
        let _ = answered(&mut state, sent, &ok());
        assert_eq!(state.removed.len(), 1, "it stays as a row with Undo");
        let (_, request) = asked(update(&mut state, Message::Undo(0), &data));
        assert_eq!(request, put(".acproj", "ext:artcraft", Some(1)));
    }

    #[test]
    fn undo_of_a_kind_puts_its_providers_back_one_by_one() {
        let data = data();
        let mut state = State::default();
        let (sent, request) = asked(update(&mut state, Message::RemoveKind(".acproj".into()), &data));
        assert_eq!(
            request,
            Request::SetPreviewProvider { kind: ".acproj".into(), provider: None, position: None, remove: true }
        );
        let _ = answered(&mut state, sent, &ok());
        let (mut step, request) = asked(update(&mut state, Message::Undo(0), &data));
        let mut sent = vec![request];
        while let Action::AskConnections(super::super::Asked::Previews(next), request) =
            answered(&mut state, step, &ok())
        {
            sent.push(request);
            step = next;
        }
        assert_eq!(
            sent,
            [
                put(".acproj", "nextcloud", Some(0)),
                put(".acproj", "ext:artcraft", Some(1)),
                put(".acproj", "ext:gridcraft", Some(2))
            ]
        );
        assert!(!state.busy, "the last answer ends the change");
        // `*` is never removed as a kind.
        assert!(matches!(update(&mut state, Message::RemoveKind("*".into()), &data), Action::None));
        // A kind without providers comes back through the first provider that can show it, taken off again.
        assert_eq!(
            undo_kind(".heic", &[], data.previews.providers()),
            [Change::put(".heic", "nextcloud", None), Change::remove(".heic", "nextcloud")]
        );
        // Without Nextcloud a server carries the step (review (2) of #791: no hard-coded provider).
        assert_eq!(
            undo_kind(".heic", &[], &[core(), art()]),
            [Change::put(".heic", "ext:artcraft", None), Change::remove(".heic", "ext:artcraft")]
        );
    }

    #[test]
    fn a_refusal_shows_above_the_page_and_drops_its_removed_row() {
        let data = data();
        let mut state = State::default();
        let (sent, _) = asked(update(&mut state, Message::Remove("image/png".into(), "core".into()), &data));
        let refused = Ok(Response::Error { code: "not-found".into(), message: "This is not on the list.".into() });
        let _ = answered(&mut state, sent, &refused);
        assert!(state.removed.is_empty() && !state.busy);
        assert_eq!(
            state.problem.as_deref(),
            Some(format!("{} This is not on the list.", tr("It could not be saved.")).as_str())
        );

        let (sent, _) = asked(update(&mut state, Message::Add("*".into(), "ext:artcraft".into()), &data));
        assert_eq!(state.adding.as_deref(), Some("*"), "its Add provider… says Adding…");
        let gone = Ok(Response::Error { code: "not-found".into(), message: "no server".into() });
        let _ = answered(&mut state, sent, &gone);
        assert_eq!(state.problem.as_deref(), Some(tr("This MCP server isn't installed any more.")));
        assert_eq!(state.adding, None);
    }

    #[test]
    fn add_provider_offers_what_can_show_the_kind_and_is_not_on_it_yet() {
        let mut data = data();
        let ids = |data: &Data, kind: &str| -> Vec<String> {
            let entry = data.previews.kind(kind).expect("listed");
            addable(data.previews.providers(), entry).iter().map(|provider| provider.id.clone()).collect()
        };
        assert_eq!(ids(&data, "image/png"), ["ext:artcraft", "ext:gridcraft"]);
        assert_eq!(
            ids(&data, ".heic"),
            ["nextcloud", "ext:artcraft", "ext:gridcraft"],
            "the core shows only PNG, JPEG, WebP"
        );
        assert!(ids(&data, ".acproj").is_empty());

        // A server that is gone or switched off draws nothing, so the menu does not offer it (designer's review).
        if let Previews::Listed { providers, .. } = &mut data.previews {
            let mut off = provider("ext:notes", "Notes", false);
            off.missing = true;
            off.off = true;
            providers.push(off);
            let mut gone = provider("ext:old", "Old", false);
            gone.missing = true;
            providers.push(gone);
        }
        assert_eq!(ids(&data, "image/png"), ["ext:artcraft", "ext:gridcraft"]);

        let mut state = State::default();
        let (_, request) = asked(update(&mut state, Message::Add(".heic".into(), "nextcloud".into()), &data));
        assert_eq!(request, put(".heic", "nextcloud", None), "the core puts it last among its side");
    }

    /// The designer's review of #791: the field takes an extension without its dot, and a group says the word for its
    /// kind before the kind itself.
    #[test]
    fn a_kind_typed_without_its_dot_gets_one_and_a_group_says_its_word() {
        assert_eq!(as_kind("heic"), ".heic");
        assert_eq!(as_kind("  HEIC  "), ".HEIC", "the case is made small later, by `normalized`");
        assert_eq!(as_kind(".heic"), ".heic", "a dot already there stays one");
        assert_eq!(as_kind("image/heic"), "image/heic", "a media type holds a slash");
        assert_eq!(as_kind("*"), "*");
        assert_eq!(as_kind("   "), "");
        // So "heic" names the same kind as "image/heic" does not: it is the extension, and it is accepted.
        let data = data();
        assert_eq!(kind_problem("webp", &data.previews), None, "\"webp\" is the extension \".webp\", a new kind");
        assert_eq!(normalized(&as_kind("WebP")), Some(".webp".to_owned()));

        assert_eq!(kind_word("image/png"), Some("PNG image"));
        assert_eq!(kind_word(".png"), kind_word("image/png"), "the extension people write means the same");
        assert_eq!(kind_word(".jpg"), kind_word(".jpeg"));
        assert_eq!(kind_word(".acproj"), None, "a kind without a word stands alone");
        assert_eq!(kind_title(".acproj"), ".acproj");
        assert_eq!(kind_title(ANY), tr("All other file types"));
    }

    /// Review of #791, round 3: only a silent service is told as one; what the core answers stands as it is.
    #[test]
    fn a_silent_service_and_an_answered_refusal_read_differently() {
        let refused = Response::Error { code: "forbidden".into(), message: "You may not read this.".into() };
        let said = Previews::from_answer(Ok(refused));
        assert_eq!(said, Previews::Failed(Why::Said("You may not read this.".into())));
        assert_eq!(why_text(&Why::Said("You may not read this.".into())), "You may not read this.");

        let silent = Previews::from_answer(Err("connection refused".into()));
        assert_eq!(silent, Previews::Failed(Why::Silent("connection refused".into())));
        let text = why_text(&Why::Silent("connection refused".into()));
        assert!(text.starts_with(tr("The service could not be asked.")), "{text}");
        assert!(text.contains("connection refused"), "the transport's words stay behind it: {text}");
        assert_eq!(why_text(&Why::Silent(String::new())), tr(SERVICE_SILENT));
        assert_eq!(why_text(&Why::Silent(SERVICE_SILENT.into())), tr(SERVICE_SILENT));

        // An answer this page cannot read is no outage either: the service was there.
        let odd = Previews::from_answer(Ok(Response::Ok));
        assert_eq!(odd, Previews::Failed(Why::Said(tr(UNREADABLE).to_string())));
        let listed = Previews::from_answer(Ok(Response::PreviewProviders { kinds: vec![], providers: vec![] }));
        assert!(matches!(listed, Previews::Listed { .. }));
    }

    #[test]
    fn a_full_kind_takes_no_other_provider() {
        let mut data = data();
        if let Previews::Listed { kinds, .. } = &mut data.previews {
            kinds[2].providers = (0..MAX_PROVIDERS).map(|at| provider(&format!("ext:s{at}"), "S", false)).collect();
        }
        let mut state = State::default();
        assert!(matches!(update(&mut state, Message::Add(".heic".into(), "nextcloud".into()), &data), Action::None));
        assert_eq!(state.problem, Some(providers_limit()));
    }

    #[test]
    fn the_dialog_says_what_is_wrong_only_after_add() {
        let data = data();
        assert_eq!(kind_problem("Image/HEIC", &data.previews), None);
        assert_eq!(
            kind_problem("image/not a kind", &data.previews).as_deref(),
            Some(tr("Write a media type such as image/heic, or an extension such as .heic."))
        );
        // "heic" is read as the extension ".heic" ([`as_kind`]), which this list holds already.
        assert_eq!(
            kind_problem("heic", &data.previews).as_deref(),
            Some(tr("This file type is listed already. Add a provider to it instead."))
        );
        assert!(kind_problem("*", &data.previews).is_some(), "* is there already, and no new kind");
        assert_eq!(
            kind_problem(".ACPROJ", &data.previews).as_deref(),
            Some(tr("This file type is listed already. Add a provider to it instead."))
        );

        let mut state = State::default();
        let _ = update(&mut state, Message::OpenAdd, &data);
        let _ = update(&mut state, Message::KindText("heic".into()), &data);
        assert!(!state.dialog.as_ref().expect("open").tried, "nothing is marked before the first Add");
        assert!(matches!(update(&mut state, Message::SubmitAdd, &data), Action::Focus(_)));
        assert!(state.dialog.as_ref().expect("open").tried && !state.busy);

        let _ = update(&mut state, Message::KindText("Image/HEIC".into()), &data);
        // Nothing is put in by itself (Sven's decision of 2026-12-12): without a provider "Add" sends nothing and
        // the dialog says so under its choice.
        assert!(matches!(update(&mut state, Message::SubmitAdd, &data), Action::None), "no provider, no request");
        assert!(state.dialog.as_ref().is_some_and(|adding| adding.provider.is_none()));
        let _ = update(&mut state, Message::Provider("nextcloud".into()), &data);
        let (sent, request) = asked(update(&mut state, Message::SubmitAdd, &data));
        assert_eq!(request, put("image/heic", "nextcloud", None), "the provider a person picked");
        let refused = Ok(Response::Error { code: "unsupported".into(), message: "cannot".into() });
        let _ = answered(&mut state, sent.clone(), &refused);
        let problem = state.dialog.as_ref().and_then(|adding| adding.problem.clone()).expect("in the dialog");
        assert_eq!(problem.what, Some(tr("This provider can't show this file type.")));
        assert_eq!(state.problem, None, "the dialog shows it, not the page");

        let _ = update(&mut state, Message::Provider("ext:artcraft".into()), &data);
        let (sent, request) = asked(update(&mut state, Message::SubmitAdd, &data));
        assert_eq!(request, put("image/heic", "ext:artcraft", None));
        let _ = answered(&mut state, sent, &ok());
        assert!(state.dialog.is_none(), "added: the dialog closes");
    }

    /// A long media type is cut so "Go to {type}" stays inside a narrow dialog; a short one stands whole.
    #[test]
    fn go_to_a_long_type_stays_inside_the_dialog() {
        let _switching = super::super::super::tests::switching();
        let long = "application/vnd.openxmlformats-officedocument.wordprocessingml.document";
        let label = trf("Go to {type}", &[("type", &long)]);
        for room in [300.0, 400.0] {
            let cut = go_to_label(&label, room);
            assert!(cut != label && widgets::text_button_width(true, &cut) <= room, "{room}: {cut}");
        }
        let short = trf("Go to {type}", &[("type", &".acproj")]);
        assert_eq!(go_to_label(&short, 300.0), short);
    }

    /// K1 and K4 of the designer's texts for #1054: an empty field and a wrong extension each say what to write.
    #[test]
    fn an_empty_field_and_a_wrong_extension_say_what_to_write() {
        let data = data();
        assert_eq!(
            kind_problem("  ", &data.previews).as_deref(),
            Some(tr("Enter a file type, such as image/heic or .heic."))
        );
        let long = ".abcdefghijklmnopq";
        let said = trf(
            "“{input}” is not a valid extension. Extensions have at most 16 characters, only a–z and 0–9, such as .heic.",
            &[("input", &long)],
        );
        assert_eq!(kind_problem(long, &data.previews), Some(said));
        // 16 after the dot is what the sentence allows, so the dialog takes it.
        assert_eq!(kind_problem(".abcdefghijklmnop", &data.previews), None, "16 after the dot");
        // Without its dot the person's own words stand in the sentence, not the dot the dialog adds.
        let said = trf(
            "“{input}” is not a valid extension. Extensions have at most 16 characters, only a–z and 0–9, such as .heic.",
            &[("input", &"he ic")],
        );
        assert_eq!(kind_problem(" he ic ", &data.previews), Some(said));
    }

    /// The live hint of #1054: only when the list writes the kind otherwise than typed, and only for a kind that can
    /// be entered; a kind people may take for it is named below.
    #[test]
    fn the_live_hint_shows_only_what_the_list_writes_otherwise() {
        let data = data();
        let previews = &data.previews;
        assert_eq!(will_be("Image/HEIC", previews).as_deref(), Some("image/heic"));
        assert_eq!(will_be("tiff", previews).as_deref(), Some(".tiff"), "the dot is added");
        assert_eq!(will_be(" image/tiff ", previews).as_deref(), Some("image/tiff"), "blanks go");
        assert_eq!(will_be("image/tiff; q=1", previews).as_deref(), Some("image/tiff"), "parameters go");
        assert_eq!(will_be("image/tiff", previews), None, "written as the list writes it");
        assert_eq!(will_be("HEIC", previews), None, "listed already: the field says so instead");
        assert_eq!(will_be("", previews), None);
        // `.heic` is listed: `image/heic` is its media type, and both read "HEIC image".
        assert_eq!(related("image/heic", previews), Some(".heic"));
        // `image/png` is listed; `.png` shares its subtype and its word.
        assert_eq!(related(".png", previews), Some("image/png"));
        assert_eq!(related("image/tiff", previews), None);
        assert_eq!(related(".acproj", previews), None, "a listed kind is not related to itself");
    }

    /// "Go to {type}" of #1054: closes the dialog, scrolls to the group and marks its "Add provider…" until the page
    /// is used again.
    #[test]
    fn go_to_closes_the_dialog_and_marks_the_group() {
        let data = data();
        let mut state = State::default();
        let _ = update(&mut state, Message::OpenAdd, &data);
        let _ = update(&mut state, Message::KindText("ACPROJ".into()), &data);
        let _ = update(&mut state, Message::SubmitAdd, &data);
        let adding = state.dialog.as_ref().expect("open");
        assert_eq!(listed_as(&adding.kind, &data.previews).as_deref(), Some(".acproj"), "as the list writes it");
        let _ = overlay(&state, &data).expect("the dialog with its button");
        match update(&mut state, Message::GoTo(".acproj".into()), &data) {
            Action::ScrollTo(id) => assert_eq!(id, group_id(".acproj")),
            other => panic!("no jump: {other:?}"),
        }
        assert!(state.dialog.is_none(), "the dialog closes");
        assert_eq!(state.marked.as_deref(), Some(".acproj"));
        let _ = page(&state, &data, true);
        let _ = update(&mut state, Message::Menus(DropdownEvent::Close), &data);
        assert_eq!(state.marked, None, "the next action of the page takes the ring away");
        assert!(matches!(update(&mut state, Message::GoTo(".tiff".into()), &data), Action::None), "not listed");
    }

    /// K3 of #1054: a provider that cannot show the kind typed since is dropped from the choice, and the line under
    /// it names it until another is chosen.
    #[test]
    fn a_provider_that_cannot_show_the_new_kind_is_dropped() {
        let data = data();
        let mut state = State::default();
        let _ = update(&mut state, Message::OpenAdd, &data);
        let _ = update(&mut state, Message::KindText("image/webp".into()), &data);
        let _ = update(&mut state, Message::Provider("core".into()), &data);
        let _ = update(&mut state, Message::KindText("image/tif".into()), &data);
        let adding = state.dialog.as_ref().expect("open");
        assert_eq!((adding.provider.as_deref(), adding.dropped.as_deref()), (None, Some("core")));
        let said =
            trf("{name} cannot show {type}. Choose another provider.", &[("name", &"Torro"), ("type", &"image/tif")]);
        assert_eq!(dropped_line(adding, &data), Some(said));
        // A kind that is not written right yet drops nothing; one the provider can show keeps it.
        let _ = update(&mut state, Message::Provider("core".into()), &data);
        let _ = update(&mut state, Message::KindText("image/".into()), &data);
        assert_eq!(state.dialog.as_ref().and_then(|adding| adding.provider.as_deref()), Some("core"));
        let _ = update(&mut state, Message::KindText("image/webp".into()), &data);
        assert_eq!(state.dialog.as_ref().and_then(|adding| adding.provider.as_deref()), Some("core"));
        let _ = update(&mut state, Message::Provider("nextcloud".into()), &data);
        let _ = update(&mut state, Message::KindText("image/tif".into()), &data);
        assert_eq!(state.dialog.as_ref().and_then(|adding| adding.provider.as_deref()), Some("nextcloud"), "shows all");
        // On the way from one kind Torro shows to another, a kind it cannot show drops it only for a moment.
        let _ = update(&mut state, Message::Provider("core".into()), &data);
        let _ = update(&mut state, Message::KindText("image/webp".into()), &data);
        let _ = update(&mut state, Message::KindText("image/web".into()), &data);
        assert_eq!(state.dialog.as_ref().and_then(|adding| adding.provider.as_deref()), None);
        let _ = update(&mut state, Message::KindText("image/jpeg".into()), &data);
        let adding = state.dialog.as_ref().expect("open");
        assert_eq!((adding.provider.as_deref(), adding.dropped.as_deref()), (Some("core"), None), "it comes back");
    }

    /// K2 of #1054: the foot says where the dialog stands.
    #[test]
    fn the_foot_says_where_the_dialog_stands() {
        let data = data();
        let mut adding = Adding::default();
        assert_eq!(status(&adding, &data).as_deref(), Some(tr("Enter a file type first.")));
        adding.kind = "image/tiff".into();
        assert_eq!(status(&adding, &data).as_deref(), Some(tr("Choose a provider first.")));
        adding.provider = Some("nextcloud".into());
        let said = trf("{type} will be added with {provider}.", &[("type", &"image/tiff"), ("provider", &"Nextcloud")]);
        assert_eq!(status(&adding, &data), Some(said));
        adding.kind = ".acproj".into();
        assert_eq!(status(&adding, &data), None, "the field says what is wrong itself");
    }

    #[test]
    fn escape_closes_the_menu_then_the_dialog_and_leaving_forgets() {
        let data = data();
        let mut state = State::default();
        let _ = update(&mut state, Message::OpenAdd, &data);
        let _ = update(&mut state, Message::Menus(DropdownEvent::Toggle(Menu::Dialog)), &data);
        assert!(!menu_open(&state), "over the dialog it is no menu of the page");
        assert_eq!(escape(&state), Some(Message::Menus(DropdownEvent::Close)));
        let _ = update(&mut state, Message::Menus(DropdownEvent::Close), &data);
        assert_eq!(escape(&state), Some(Message::CloseAdd));
        let _ = update(&mut state, Message::CloseAdd, &data);
        assert_eq!(escape(&state), None);
        let _ = update(&mut state, Message::Menus(DropdownEvent::Toggle(Menu::Add(".heic".into()))), &data);
        assert!(menu_open(&state));
        let (sent, _) = asked(update(&mut state, Message::Remove("image/png".into(), "core".into()), &data));
        let _ = answered(&mut state, sent, &ok());
        leave(&mut state);
        assert!(state.removed.is_empty() && state.menus.open().is_none());
    }

    #[test]
    fn the_row_on_built_in_says_how_many_and_who_draws_the_rest() {
        let data = data();
        assert_eq!(
            summary(&data.previews),
            format!(
                "{} · {}",
                trf("{n} file types", &[("n", &3)]),
                trf("All others: {providers}", &[("providers", &"Nextcloud")])
            )
        );
        assert_eq!(summary(&Previews::Reading), tr("Reading…"));
        assert_eq!(summary(&Previews::Failed(Why::Silent("x".into()))), tr("Could not be read"));
        assert_eq!(first_provider(data.previews.providers()).map(|provider| provider.id.as_str()), Some("nextcloud"));
    }

    #[test]
    fn the_page_and_its_dialog_build_in_every_state() {
        let data = data();
        let mut state = State::default();
        for words in [true, false] {
            let _ = page(&state, &data, words);
        }
        let _ = update(&mut state, Message::RemoveKind(".heic".into()), &data);
        let _ = page(&state, &data, true);
        let _ = update(&mut state, Message::OpenAdd, &data);
        assert!(overlay(&state, &data).is_some());
        for previews in [Previews::Reading, Previews::Failed(Why::Silent("down".into()))] {
            let data = Data { previews, ..Data::default() };
            // Both ways: the narrow failed state stacks its words and "Retry" ([`failed_block`]).
            for words in [true, false] {
                let _ = page(&State::default(), &data, words);
            }
            let _ = builtin_group(&data);
        }
    }
}
