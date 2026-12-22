//! How the assistant's window looks (design skill `torro-design`): the Linear frame of the suite
//! (`torro_gui::shell`) with the conversations in the sidebar, the chat as the content – its
//! entries in a column of reading width ([`size::content_max`]) that stays at the bottom while an
//! answer grows, the composer below – and the glance of mini and strip tiles.
//!
//! Nothing here changes state: every control sends a [`Message`] that [`App::update`] handles.
//!
//! - **Wide:** sidebar (or the rail) | header "title · engine" with "…" | chat.
//! - **Medium:** the rail; the expanded sidebar opens as a drawer (panel button, search, `[`).
//! - **Narrow:** flush; the drawer holds the conversations, the header a "New chat" button.
//! - **Mini, strip:** the newest answer and a one-line composer; nothing else.
//! - **Chat window:** flush in every size, without sidebar.
//!
//! Bots (task B.3): their rows, the editor that takes the chat's place, a bot's menu and the card of
//! a proposal are drawn in [`editor`]. The cards of a conversation (task WZ.8, a file a tool made)
//! in [`cards`].
//!
//! The settings (task S.18) take header and content area from `torro_settings_ui::Host`
//! ([`App::settings_frame`]) while they are open; the sidebar stays as it is.

use std::collections::HashSet;

use iced::widget::text::Wrapping;
use iced::widget::{
    Space, button, column, container, mouse_area, responsive, row, scrollable, stack, text_editor, text_input,
};
use iced::{Alignment, Background, Element, Fill, Padding, Theme};
use torro_core::AppId;
use torro_core::i18n::{tr, trc, trf};
use torro_gui::icon::{self, Icon};
use torro_gui::layout::SizeClass;
use torro_gui::shell::{self, Cover, SidebarMode, Surface, TitleButtons, TopRow};
use torro_gui::theme::{self, Palette, palette, size, space};
use torro_gui::widgets::{self, Align, Anchor, Mark, MenuItem, MenuSection, Placement, RowAction, Trail};
use torro_gui::{layout, markdown, style, typo};
use torro_ipc::api::Area;
use torro_ipc::assistant::{ContextFill, ConversationHit, ConversationSummary, EngineKind, Entry, EntryContent};
use torro_ipc::{ApprovalInfo, ApprovalState};
use torro_settings_ui::Frame;
use torro_settings_ui::assistant as settings;

use crate::app::{
    Access, App, Dialog, Dictation, EDITOR, HISTORY, MINI_INPUT, Menu, MenuAt, Message, RENAME, SEARCH, SEARCH_FROM,
    composer_binding,
};
use crate::bots;
use crate::chat::{self, Choice};

mod cards;
#[cfg(test)]
pub(crate) use cards::CardLook;
mod editor;
mod job;

/// The fewest lines of an answer worth scrolling in a glance with a file card under it; with less
/// room the answer shows as one line.
const GLANCE_LINES: f32 = 3.0;

/// The anchors of the menus that float next to their buttons; new in every `view`.
#[derive(Default)]
struct Anchors {
    header: Anchor,
    picker: Anchor,
    /// The permission mode under the composer (issue #132).
    mode: Anchor,
    areas: Anchor,
    row: Anchor,
    /// A bot's row in the sidebar, for its menu.
    bot_row: Anchor,
    /// The engine of the bot editor.
    bot_picker: Anchor,
    /// The "…" of the sidebar's groups "Recent" and "Archive" (issue #697).
    recent: Anchor,
    archive: Anchor,
    /// "Choose another model" of a job whose model is gone (issue #962).
    job_model: Anchor,
}

/// What the bar of a sidebar row ("…" and the bin, issue #697) takes of the title's room: its two icon
/// buttons with their frame and a gap before them; the marks at the row's end it stands beside are
/// counted apart.
fn row_bar_room() -> f32 {
    let bar: [RowAction<'_, ()>; 2] =
        [RowAction::new(Icon::Ellipsis, "", "", ()), RowAction::new(Icon::Trash2, "", "", ())];
    widgets::row_actions_width(&bar, false) + space::s()
}

/// A dialog's card: `title`, `content`, then "Cancel" and `confirm` at the right.
fn dialog_card<'a>(
    title: String,
    content: Element<'a, Message>,
    confirm: Element<'a, Message>,
) -> Element<'a, Message> {
    dialog_card_with(title, content, tr("Cancel"), confirm)
}

/// A [`dialog_card`] whose way back says `back` ("Keep job", issue #962).
fn dialog_card_with<'a>(
    title: String,
    content: Element<'a, Message>,
    back: &'a str,
    confirm: Element<'a, Message>,
) -> Element<'a, Message> {
    let cancel = widgets::text_button(None, back, style::button::ghost, Some(Message::CloseDialog));
    let buttons = row![Space::new().width(Fill), cancel, confirm].spacing(space::s()).align_y(Alignment::Center);
    let card = column![typo::text(typo::title(), title), content, buttons].spacing(space::l());
    container(card).width(Fill).padding(layout::panel_padding()).style(style::container::popover).into()
}

/// A sidebar group's title with `more`, its "…", at the end (issue #697); the title alone without.
fn group_with<'a>(group: Element<'a, Message>, more: Option<Element<'a, Message>>) -> Element<'a, Message> {
    match more {
        // The button centred on the title's line, which sits at the bottom of the group's head.
        Some(more) => {
            let more = container(more).height(size::row_sidebar()).center_y(size::row_sidebar());
            row![container(group).width(Fill), more].align_y(Alignment::End).into()
        }
        None => group,
    }
}

/// How high the empty composer is in all (issue #747): the editor's least height of its text, its
/// padding, and the row of options under the text. The line of a conversation by voice takes as much.
fn composer_height() -> f32 {
    let row_room = size::control_sm() + space::xs();
    editor_heights().0 + style::INPUT_PADDING.top + style::INPUT_PADDING.bottom + row_room
}

/// The composer's text area: two lines high at first, at most eight, then it scrolls.
fn editor_heights() -> (f32, f32) {
    let line = typo::line_height(typo::body());
    let frame = style::INPUT_PADDING.top + style::INPUT_PADDING.bottom;
    (2.0 * line + frame, 8.0 * line + frame)
}

/// How wide the label of the picker may get before it is cut: room for it beside the plus, the
/// mode's shield, the microphone and "Send" in a narrow window.
fn label_room(class: SizeClass) -> f32 {
    match class {
        SizeClass::Wide | SizeClass::Medium => size::sidebar(),
        SizeClass::Narrow | SizeClass::Mini | SizeClass::Strip => size::props() / 2.0,
    }
}

/// The colours answers are read in: the paragraphs of Markdown in `text`, not the quieter
/// `text_2` of notes, since the answer is what the person asked for.
fn answer_colours(mut colours: Palette) -> Palette {
    colours.text_2 = colours.text;
    colours
}

/// Above and below a tool line's words: one line is then as high as a small control.
fn tool_inset() -> f32 {
    ((size::control_sm() - typo::line_height(typo::meta())) / 2.0).max(0.0)
}

/// A tool's input: for an object one line per field, the name quiet, the value in monospace; any
/// other input as JSON.
fn input_view<'a>(input: &serde_json::Value) -> Element<'a, Message> {
    let mono = |text: String| typo::text(typo::meta(), text).font(markdown::MONO).style(theme::text_2);
    let Some(fields) = input.as_object().filter(|fields| !fields.is_empty()) else {
        return mono(serde_json::to_string_pretty(input).unwrap_or_else(|_| input.to_string())).into();
    };
    let lines = fields.iter().map(|(name, value)| {
        let value = match value {
            serde_json::Value::String(text) => text.clone(),
            other => other.to_string(),
        };
        row![typo::text(typo::meta(), name.clone()).style(theme::text_3), mono(value).wrapping(Wrapping::WordOrGlyph)]
            .spacing(space::s())
            .into()
    });
    column(lines).spacing(space::xs()).into()
}

/// The width a conversation's title has in a sidebar row: the sidebar `width` wide (as dragged,
/// issue #604) less its edges and the row's own padding.
fn row_title_room(width: f32) -> f32 {
    width - 2.0 * space::s() - style::ITEM_PADDING.left - style::ITEM_PADDING.right
}

/// How far what belongs to a tool line (its input, result and hints) is indented: under its words,
/// past the icon.
fn tool_indent() -> f32 {
    icon::SIZE_SM + space::s()
}

/// `which` at `edge` in a colour of the palette.
fn tinted<'a>(which: Icon, edge: f32, colour: fn(&Palette) -> iced::Color) -> Element<'a, Message> {
    icon::icon(which, edge).style(move |t, _| iced::widget::svg::Style { color: Some(colour(&palette(t))) }).into()
}

/// The icon of a tool's area.
fn area_icon(area: Option<Area>) -> Icon {
    match area {
        Some(Area::Calendar) => Icon::Calendar,
        Some(Area::Tasks) => Icon::ListTodo,
        Some(Area::Github) => Icon::Github,
        Some(Area::Inbox) => Icon::Inbox,
        Some(Area::Mail) => Icon::Mail,
        Some(Area::Chat) => Icon::MessageCircle,
        Some(Area::Presence) => Icon::Users,
        Some(Area::Workspaces) => Icon::LayoutGrid,
        Some(Area::Accounts) => Icon::Users,
        Some(Area::Settings) => shell::SETTINGS_ICON,
        Some(Area::Apps) => Icon::AppWindow,
        Some(Area::Ai) => Icon::Sparkles,
        Some(Area::Bots) => Icon::Users,
        // The assistant's own tools (task WZ.8): the only one makes files.
        Some(Area::Tools) => cards::FILE_ICON,
        // MCP servers (issue #302): connections to programs and addresses.
        Some(Area::Extensions) => Icon::Link,
        _ => Icon::Search,
    }
}

/// Whether `line` of a terminal approval's details is its warning ("Looks dangerous: …", issue #754), by the start of
/// the line as the core writes it in the suite's language.
fn looks_dangerous(line: &str) -> bool {
    let prefix = tr("Looks dangerous: {patterns}").split("{patterns}").next().unwrap_or_default();
    !prefix.is_empty() && line.starts_with(prefix)
}

/// Whether `line` of a terminal approval's details is small print: the limits, the sandbox and what "Always" keeps.
fn card_small_print(line: &str) -> bool {
    let starts = |english: &'static str| {
        let prefix = tr(english).split('{').next().unwrap_or_default();
        !prefix.is_empty() && line.starts_with(prefix)
    };
    starts("Limits: 120 s, 20,000 characters of output")
        || starts("Limits: runs until stopped or the conversation ends, the last 1 MB of output is kept")
        || starts("No sandbox: Torro can't stop this command from reading or changing other files.")
        || starts("\"Always\" allows exactly this command in this folder.")
        || starts("\"Always\" allows every command that matches {patterns}, in every allowed folder.")
}

/// How many characters of a command of the terminal the approval card shows before "Show all" (issue #754).
const COMMAND_SHOWN: usize = 160;

impl App {
    /// The window with the zoom badge and the notice over it; in mini and strip the glance.
    pub fn view(&self) -> Element<'_, Message> {
        let class = self.class();
        if !self.has_top_row() {
            let surface = if self.listed || self.chat_only { Surface::of(class) } else { Surface::Window };
            return widgets::ctrl_guard(shell::titlebar(
                self.zoom.view(self.glance(class)),
                self.zoom.factor(),
                surface,
                Cover::Nothing,
                TitleButtons::none(),
                Message::DragWindow,
            ));
        }
        // Always two layers, so the window keeps its state when the notice comes and goes. The shell
        // brings its top row (issue #459), so the window needs no band.
        let window = stack![self.window(class), self.notice_layer()].width(Fill).height(Fill);
        widgets::ctrl_guard(self.zoom.view(window))
    }

    /// Whether the window is the shell with its top row: every window but the glance of a tile, which
    /// keeps the band.
    pub(crate) fn has_top_row(&self) -> bool {
        !self.is_glance()
    }

    /// The window's top row (issue #459): the panel button (not in a chat window, which has no
    /// sidebar), the settings – marked while they fill the content area, and the way
    /// back out of them – and what lies over the top of the window.
    fn top_row(&self, class: SizeClass) -> TopRow<Message> {
        let mut top = TopRow::new(self.zoom.factor(), Message::DragWindow)
            .title(AppId::ASSISTANT)
            .sidebar_at_edge(true)
            .settings(Message::ToggleSettings)
            .settings_open(self.settings.is_some())
            .cover(self.cover());
        if !self.chat_only {
            top = top.sidebar(shell::sidebar_button_label(class, self.sidebar, self.drawer), Message::ToggleSidebar);
        }
        top
    }

    /// What lies over the top of the window, which the top row repeats: the drawer. A dialog – the
    /// window's own or one of an open settings section – lies over the whole window, the top row
    /// included ([`App::window`]), so the row does not dim it a second time.
    fn cover(&self) -> Cover {
        if self.chat_only { Cover::Nothing } else { Cover::drawer(self.class(), self.drawer) }
    }

    /// The dialog of the open settings section ("Forget this note?"), while one is open.
    fn settings_dialog(&self) -> Option<Element<'_, Message>> {
        let pane = self.settings.as_ref()?;
        settings::overlay(&pane.sections, pane.host.data()).map(|dialog| dialog.map(Message::SettingsPage))
    }

    /// The header bar and the content area of the open settings, as the host draws them: the
    /// section list (wide), the menu in the header (medium) or the steps of a narrow window.
    fn settings_frame<'a>(&'a self, pane: &'a crate::app::SettingsPane, class: SizeClass) -> Frame<'a, Message> {
        let page = settings::page(&pane.sections, pane.host.data(), pane.host.current().id, class);
        let page = page.map(Message::SettingsPage);
        pane.host.view_in(class, self.panes(), page, Message::SettingsHost)
    }

    /// The notice at the bottom centre; empty without one.
    fn notice_layer(&self) -> Element<'_, Message> {
        match &self.notice {
            Some(notice) => widgets::toast(notice.text.as_str(), None),
            None => Space::new().into(),
        }
    }

    /// The whole window in the layout of `class`, with its menus and dialogs.
    fn window(&self, class: SizeClass) -> Element<'_, Message> {
        let anchors = Anchors::default();
        // The settings take header and content area; the sidebar and its menus stay.
        let (header, body, layer) = match &self.settings {
            Some(pane) => {
                let frame = self.settings_frame(pane, class);
                (frame.header, frame.body, self.layer(&anchors).or(frame.overlay))
            }
            None => (self.header(class, &anchors).into(), self.body(class, &anchors), self.layer(&anchors)),
        };
        let window: Element<'_, Message> = if self.chat_only {
            // A chat window has no sidebar: the flush frame of the narrow layout in every size.
            shell::shell(SizeClass::Narrow, Space::new(), header, body, None)
                .overlay(layer)
                .top_row(self.top_row(SizeClass::Narrow))
                .into()
        } else {
            let rail = (shell::sidebar_mode(class, self.sidebar) == Some(SidebarMode::Rail))
                .then(|| self.sidebar(SidebarMode::Rail, &anchors));
            shell::shell(class, self.sidebar(SidebarMode::Expanded, &anchors), header, body, None)
                .sidebar_width(self.sidebar_room(), self.side.dragging, Message::SidebarWidth)
                .rail(rail)
                .drawer(self.drawer, Message::CloseMenu)
                .overlay(layer)
                .top_row(self.top_row(class))
                .into()
        };
        let window = match &self.dialog {
            Some(dialog) => {
                widgets::modal(window, self.dialog_view(dialog), widgets::DIALOG_WIDTH, Message::CloseDialog)
            }
            None => window,
        };
        // A question of the open settings section lies over the window, like the window's own.
        match self.settings_dialog() {
            Some(dialog) => stack![window, dialog].width(Fill).height(Fill).into(),
            None => window,
        }
    }

    /// The open menu, floating at its button.
    fn layer(&self, anchors: &Anchors) -> Option<Element<'_, Message>> {
        let menu = self.menu.as_ref()?;
        Some(match menu {
            // The picker stands at the right of the composer (issue #699): its menu ends there too.
            Menu::Picker => widgets::floating(
                &anchors.picker,
                Placement::Below(Align::End),
                self.picker_menu(self.choice.as_ref(), Message::Pick, true),
                Message::CloseMenu,
            ),
            Menu::BotPicker => {
                let chosen = self.bot_draft.as_ref().and_then(|draft| draft.choice.as_ref());
                let menu = self.picker_menu(chosen, |choice| Message::Draft(bots::DraftEdit::Engine(choice)), false);
                widgets::floating(&anchors.bot_picker, Placement::Below(Align::Start), menu, Message::CloseMenu)
            }
            Menu::Bot { id } => widgets::floating(
                &anchors.bot_row,
                Placement::Below(Align::Start),
                self.bot_menu(id),
                Message::CloseMenu,
            ),
            Menu::Mode => {
                widgets::floating(&anchors.mode, Placement::Below(Align::Start), self.mode_menu(), Message::CloseMenu)
            }
            Menu::Areas => {
                widgets::floating(&anchors.areas, Placement::Below(Align::Start), self.areas_menu(), Message::CloseMenu)
            }
            // At a row the menu hangs at its "…" (issue #697), which stays while the menu is open.
            Menu::Conversation { id, at } => {
                let (anchor, align) = match at {
                    MenuAt::Header => (&anchors.header, Align::End),
                    MenuAt::Row => (&anchors.row, Align::End),
                };
                widgets::floating(anchor, Placement::Below(align), self.conversation_menu(id), Message::CloseMenu)
            }
            Menu::Recent => {
                let items = vec![MenuItem::new(Icon::Archive, tr("Archive all…"), Message::AskArchiveAll)];
                let delete = MenuItem::new(Icon::Trash2, tr("Delete all…"), Message::AskDeleteAll);
                let menu = widgets::menu(vec![MenuSection::new(items), MenuSection::new(vec![delete])]);
                widgets::floating(&anchors.recent, Placement::Below(Align::End), menu, Message::CloseMenu)
            }
            // A job whose model is gone (issue #962): the models without effort; a pick resumes the job with it.
            Menu::JobModel => {
                let own = self
                    .job
                    .as_ref()
                    .map(|view| Choice { engine: view.job.engine.clone(), model: Some(view.job.model.clone()) });
                let menu = self.picker_menu(
                    own.as_ref(),
                    |choice| Message::Job(crate::job::JobAction::ResumeWith(choice)),
                    false,
                );
                widgets::floating(&anchors.job_model, Placement::Below(Align::Start), menu, Message::CloseMenu)
            }
            Menu::Archive => {
                let empty = MenuItem::new(Icon::Trash2, tr("Empty archive…"), Message::AskEmptyArchive);
                let menu = widgets::menu(vec![MenuSection::new(vec![empty])]);
                widgets::floating(&anchors.archive, Placement::Below(Align::End), menu, Message::CloseMenu)
            }
        })
    }

    // -- Sidebar --------------------------------------------------------------------------------

    /// The sidebar in `mode`: the search and the conversations, pinned ones first, in the expanded
    /// sidebar; the rail has the head alone (the conversations have no icons to tell them apart,
    /// and the drawer lists them).
    fn sidebar<'a>(&'a self, mode: SidebarMode, anchors: &Anchors) -> Element<'a, Message> {
        // The sidebar begins with its tools (issue #459); there is no app switcher (#530).
        // No magnifier: the field "Search conversations" stands right below (design review of #459).
        let head = shell::sidebar_tools(mode, false, Message::Switcher);
        let mut items: Vec<Element<'a, Message>> = Vec::new();
        // Before the conversations came there is nothing to search.
        if mode == SidebarMode::Expanded && self.listed {
            let body = typo::body();
            let search = text_input(tr("Search conversations"), &self.search)
                .id(SEARCH)
                .size(body.size)
                .line_height(body.line_height)
                .font(body.font)
                .padding(style::INPUT_PADDING)
                .width(Fill)
                .style(style::text_input)
                .on_input(Message::Search);
            items.push(search.into());
            // A search through the history (issue #704): its hits take the place of the groups.
            match self.history_search() {
                Some(Ok(hits)) => {
                    items.extend(self.hit_rows(mode, hits));
                    return shell::sidebar(head, items, Vec::new());
                }
                // Without the core's search the titles are still filtered, below the note.
                Some(Err(_)) => items.push(sidebar_note(tr("Search is not available"))),
                None => {}
            }
            // The bots (task B.3) before the conversations: few, and each a way into its chat.
            if self.bots_loaded {
                items.push(widgets::sidebar_group_in(mode, tr("Bots"), None));
                items.extend(self.bots.iter().map(|bot| self.bot_row(bot, anchors)));
                let new = self.bot_draft.as_ref().is_some_and(|draft| draft.id.is_none());
                items.push(widgets::sidebar_item_in(
                    mode,
                    Icon::Plus,
                    tr("New bot"),
                    Trail::None,
                    new,
                    Message::NewBot,
                ));
            }
            let (pinned, recent) = chat::sidebar_groups(&self.conversations, &self.search);
            if !pinned.is_empty() {
                items.push(widgets::sidebar_group_in(mode, tr("Pinned"), None));
                items.extend(pinned.into_iter().map(|c| self.conversation_row(c, anchors)));
            }
            if !recent.is_empty() {
                let more = self.group_more(Menu::Recent, &anchors.recent);
                items.push(group_with(widgets::sidebar_group_in(mode, tr("Recent"), None), Some(more)));
                items.extend(recent.into_iter().map(|c| self.conversation_row(c, anchors)));
            }
            // The archive at the bottom (issue #697): closed, with its number; open while searching, so
            // what matches there shows too.
            let archived = chat::archived_group(&self.conversations, &self.search);
            if !archived.is_empty() {
                let open = self.archive_open || !self.search.trim().is_empty();
                let label = trf("Archive ({n})", &[("n", &archived.len())]);
                let group = widgets::sidebar_group_in(mode, label, Some((open, Message::ToggleArchive)));
                let more = self.group_more(Menu::Archive, &anchors.archive);
                items.push(group_with(group, Some(more)));
                if open {
                    items.extend(archived.into_iter().map(|c| self.conversation_row(c, anchors)));
                }
            }
            if self.listed && self.conversations.is_empty() {
                items.push(sidebar_note(tr("No conversations yet")));
            } else if self.listed && !self.search.trim().is_empty() && self.shown_count() == 0 {
                items.push(sidebar_note(tr("No conversation matches")));
            }
        }
        // "Settings" sits in the top row's right corner (issue #459).
        shell::sidebar(head, items, Vec::new())
    }

    /// The hits of the search through the history once the core answered for the words in the field
    /// (issue #704), the last ones while the answer for new words is on its way; `None` below [`SEARCH_FROM`]
    /// characters and before the first answer.
    fn history_search(&self) -> Option<&Result<Vec<ConversationHit>, crate::backend::Refusal>> {
        let query = self.search.trim();
        // The last hits stay while the answer for the words in the field is on its way (review of #741).
        let current = self.hits_for == query || self.asked == query;
        (query.chars().count() >= SEARCH_FROM && current).then_some(self.hits.as_ref()).flatten()
    }

    /// The rows of the search's hits: under "Results" one row per conversation with its title and the
    /// snippet of its newest hit, the hit opened last chosen; a note when nothing matches.
    fn hit_rows<'a>(&'a self, mode: SidebarMode, hits: &'a [ConversationHit]) -> Vec<Element<'a, Message>> {
        if hits.is_empty() {
            return vec![sidebar_note(tr("No conversation matches"))];
        }
        let mut rows = vec![widgets::sidebar_group_in(mode, tr("Results"), None)];
        let mut seen = HashSet::new();
        for hit in hits.iter().filter(|hit| seen.insert(hit.conversation.as_str())) {
            let chosen = self.current.as_deref() == Some(hit.conversation.as_str())
                && self.marked.as_ref().is_none_or(|(id, _)| *id == hit.conversation);
            rows.push(widgets::sidebar_item_detail_in(
                mode,
                Icon::MessageCircle,
                hit.title.as_str(),
                hit.snippet.as_str(),
                Trail::None,
                chosen,
                Message::OpenHit(hit.conversation.clone(), hit.seq),
            ));
        }
        rows
    }

    /// How many conversations the search leaves, the archived ones too.
    fn shown_count(&self) -> usize {
        let (pinned, recent) = chat::sidebar_groups(&self.conversations, &self.search);
        pinned.len() + recent.len() + chat::archived_group(&self.conversations, &self.search).len()
    }

    /// The "…" at the end of a sidebar group's title (issue #697) that opens `menu`, at `anchor`.
    fn group_more<'a>(&self, menu: Menu, anchor: &Anchor) -> Element<'a, Message> {
        let more = widgets::icon_button(Icon::Ellipsis, tr("More"), Some(Message::ToggleMenu(menu)));
        widgets::anchored(anchor, more)
    }

    /// A conversation in the sidebar: its title on a row of the sidebar's height, the open one
    /// chosen, one that answers with a quiet mark, one about a mail with the mail's (issue #605). A
    /// click opens it, a double click opens it in a window of its own, a right click its menu.
    fn conversation_row<'a>(
        &'a self,
        conversation: &'a ConversationSummary,
        anchors: &Anchors,
    ) -> Element<'a, Message> {
        let id = conversation.id.clone();
        let active = self.current.as_ref() == Some(&id);
        let hovered = self.hover.as_ref() == Some(&id);
        // The title fits the row or ends in "…", with the whole title as tooltip; the marks before
        // and after it take their room.
        let about = conversation.about.is_some();
        // A job that waits for the person (issue #962) shows in place of "Answering".
        let waiting = self.waiting_mark(&conversation.id);
        let marked = conversation.running || waiting.is_some();
        let marks = usize::from(marked) + usize::from(about);
        let menu_here = matches!(&self.menu, Some(Menu::Conversation { id: open, at: MenuAt::Row }) if *open == id);
        let mut room = row_title_room(self.sidebar_shown()) - marks as f32 * (icon::SIZE_SM + space::s());
        // While "…" and the bin stand over the row's end (issue #697), the title ends in "…" before them.
        if hovered || menu_here {
            room -= row_bar_room();
        }
        let shown = typo::ellipsize(&conversation.title, typo::body(), room);
        let cut = shown != conversation.title;
        let title = container(typo::text(typo::body(), shown).wrapping(Wrapping::None)).width(Fill).clip(true);
        let title: Element<'a, Message> =
            if cut { widgets::with_tooltip(title, conversation.title.as_str()) } else { title.into() };
        let mut content = row![].spacing(space::s()).align_y(Alignment::Center);
        // A chat about a mail (issue #605, "Ask AI…" in the mail window) carries the mail's mark.
        if about {
            content = content
                .push(widgets::with_tooltip(tinted(Icon::Mail, icon::SIZE_SM, |p| p.text_3), tr("About a mail")));
        }
        let mut content = content.push(title);
        if let Some(waiting) = waiting {
            content = content.push(waiting);
        } else if conversation.running {
            content = content.push(widgets::with_tooltip(
                tinted(Icon::CircleDotDashed, icon::SIZE_SM, |p| p.text_3),
                tr("Answering"),
            ));
        }
        // The row is no button, so the double and right clicks reach it; it takes the button
        // style of a sidebar row for its surface and text.
        let surface = container(content)
            .width(Fill)
            .height(size::row_sidebar())
            .padding(style::ITEM_PADDING)
            .center_y(size::row_sidebar())
            .style(move |t: &Theme| {
                // Its menu open (issue #697), the row stays marked as under the pointer.
                let status = if hovered || menu_here { button::Status::Hovered } else { button::Status::Active };
                let look = style::button::sidebar_item(active)(t, status);
                container::Style {
                    background: look.background,
                    text_color: Some(look.text_color),
                    border: look.border,
                    ..container::Style::default()
                }
            });
        let menu = Menu::Conversation { id: id.clone(), at: MenuAt::Row };
        let row = mouse_area(surface)
            .on_press(Message::Select(id.clone()))
            .on_double_click(Message::OpenInWindow(id.clone()))
            .on_right_press(Message::ToggleMenu(menu.clone()))
            .on_enter(Message::Hover(Some(id.clone())))
            .on_exit(Message::Hover(None))
            .interaction(iced::mouse::Interaction::Pointer);
        // "…" and the bin at the row's end while the pointer is on it (issue #697), and while its menu is
        // open, which hangs at the "…" – a right click opens the same menu there.
        let mut more = RowAction::new(Icon::Ellipsis, tr("More"), "", Message::ToggleMenu(menu));
        if menu_here {
            more = more.at(&anchors.row);
        }
        let delete = RowAction::new(Icon::Trash2, tr("Delete"), "", Message::AskDelete(id));
        // The bar keeps the row's own inset and leaves the mark of an answer that runs free.
        let mut right = style::ITEM_PADDING.right;
        if marked {
            right += icon::SIZE_SM + space::s();
        }
        widgets::row_actions_inset(row, vec![more, delete], menu_here, false, right)
    }

    // -- Header ---------------------------------------------------------------------------------

    /// The header: the conversation's title with its engine and model quietly beside it, and its
    /// "…" menu; in the narrow main window "New chat" (the panel button that opens the drawer lies in
    /// the top row, issue #459).
    fn header<'a>(&'a self, class: SizeClass, anchors: &Anchors) -> Element<'a, Message> {
        let mut leading = Vec::new();
        // Narrow has neither sidebar nor rail, whose head holds "New".
        let narrow_main = !self.chat_only && class == SizeClass::Narrow;
        if let Some(draft) = &self.bot_draft {
            return self.editor_header(draft, class, leading);
        }
        // Who answers: the assistant's or the bot's picture, and its name before the engine (task
        // C.10, B.3).
        let (name, picture) = self.speaker();
        leading.push(avatar(&name, &picture, header_avatar()));
        // A new chat has no engine yet: its picture says who answers, the welcome says the name. A
        // deleted bot has no engine. Narrow drops the note: beside the top row's pieces (issue #459)
        // the title needs the room, and the picture says who answers.
        let note = match (class == SizeClass::Narrow, self.chat_bot().is_some(), self.bot_gone()) {
            (true, _, _) => None,
            (false, true, true) => Some(name.clone()),
            (false, _, _) => self.engine_note().map(|engine| format!("{name} · {engine}")),
        };
        let mut trailing = Vec::new();
        // How full the conversation's context is (issue #831), only where the core measured it.
        let fill = self.context_fill();
        if let Some(fill) = fill {
            trailing.push(context_fill(fill, class));
        }
        // A chat window has no sidebar with "New" either (issue #831); a bot's has "Edit bot" with the same
        // pen instead.
        if narrow_main || (self.chat_only && self.chat_bot().is_none()) {
            trailing.push(widgets::icon_button(Icon::SquarePen, tr("New chat"), Some(Message::NewChat)));
        }
        if let Some(id) = self.chat_bot().filter(|_| !self.bot_gone()) {
            let edit = Message::EditBot(id.to_owned());
            trailing.push(widgets::icon_button(Icon::SquarePen, tr("Edit bot"), Some(edit)));
        }
        if let Some(id) = self.current.clone().filter(|_| self.transcript.summary.is_some()) {
            let menu = Menu::Conversation { id, at: MenuAt::Header };
            let more = widgets::icon_button(Icon::Ellipsis, tr("More"), Some(Message::ToggleMenu(menu)));
            trailing.push(widgets::anchored(&anchors.header, more));
        }
        let title = match class {
            SizeClass::Narrow => {
                // The fill is words, not a button: its own width, so the title keeps what is left (design review).
                let words = fill
                    .map_or(0.0, |fill| typo::text_width(&context_label(fill), typo::meta().tabular()) + space::s());
                let buttons = trailing.len() - usize::from(fill.is_some());
                self.narrow_title(self.conversation_title(), buttons, words)
            }
            _ => shell::header_title(None, self.conversation_title(), note),
        };
        shell::header_bar(leading, title, trailing)
    }

    /// The title of a narrow header, cut with "…" to the room it has (issue #459) and then shown whole
    /// as tooltip: the window less the top row's lead and settings, the header's padding, the picture
    /// before the title, `buttons` icon buttons after it and `words` of other things there (the context's fill,
    /// issue #831).
    fn narrow_title<'a>(&self, title: String, buttons: usize, words: f32) -> Element<'a, Message> {
        let class = SizeClass::Narrow;
        let button = size::control_sm() + space::s();
        // A chat window's top row has no panel button (issue #831).
        let lead = shell::head_inset(class, self.sidebar, self.zoom.factor())
            - if self.chat_only { shell::panel_button_room() } else { 0.0 };
        let fixed = lead
            + 2.0 * space::s()
            + shell::settings_room(class, self.zoom.factor())
            + header_avatar()
            + space::s()
            + space::s();
        let room = (self.size.width - fixed - buttons as f32 * button - words).max(0.0);
        let shown = typo::ellipsize(&title, typo::body_strong(), room);
        if shown == title {
            return shell::header_title(None, title, None);
        }
        widgets::with_tooltip(shell::header_title(None, shown, None), title)
    }

    /// How full the open conversation's context was at its latest answer (issue #831): `None` for a new chat, an
    /// agent's conversation and one before its first answer.
    pub(crate) fn context_fill(&self) -> Option<ContextFill> {
        self.current.as_ref()?;
        self.transcript.summary.as_ref()?.context
    }

    /// "Ollama · qwen3:14b": who answers next in the open conversation, the model chosen in the window (issue
    /// #852) or else the one that answered last, as the core keeps it in the summary.
    fn engine_note(&self) -> Option<String> {
        let summary = self.transcript.summary.as_ref()?;
        Some(self.choice_label(&Choice { engine: summary.engine.clone(), model: summary.model.clone() }))
    }

    /// An engine with its model, as the picker names them.
    fn choice_label(&self, choice: &Choice) -> String {
        let engine = self.engines.iter().find(|engine| engine.id == choice.engine);
        let engine_name = engine.map_or(choice.engine.as_str(), |engine| engine.name.as_str());
        match choice.model.as_ref().map(|id| self.model_name(&choice.engine, id)) {
            Some(model) => format!("{engine_name} · {model}"),
            None => engine_name.to_owned(),
        }
    }

    /// What the model `id` of `engine` is called: an agent's own (issue #131), an AI account's as
    /// listed – turned on or not –, else its id.
    fn model_name(&self, engine: &str, id: &str) -> String {
        let fixed = self.engines.iter().find(|known| known.id == engine).map(|known| known.models.as_slice());
        let listed = self.models.get(engine).and_then(|models| models.as_ref().ok());
        fixed
            .into_iter()
            .chain(listed.map(Vec::as_slice))
            .flatten()
            .find(|model| model.id == id)
            .map_or_else(|| id.to_owned(), |model| model.name.clone())
    }

    // -- Body -----------------------------------------------------------------------------------

    /// The chat: the entries above, the composer below; or loading and the error of the first load.
    fn body<'a>(&'a self, class: SizeClass, anchors: &Anchors) -> Element<'a, Message> {
        if let Some(draft) = &self.bot_draft {
            return self.editor(draft, class, anchors);
        }
        if !self.chat_only && !self.listed {
            return match &self.list_error {
                Some(_) => widgets::error_state(tr("Couldn't load the conversations."), Message::Retry),
                None => widgets::loading(),
            };
        }
        if self.chat_error.is_some() {
            return widgets::error_state(tr("Couldn't load the conversation."), Message::Retry);
        }
        if self.current.is_some() && self.transcript.summary.is_none() {
            return widgets::loading();
        }
        let side = match class {
            SizeClass::Wide | SizeClass::Medium => space::l(),
            _ => space::m(),
        };
        let history: Element<'a, Message> = if self.current.is_none() {
            container(self.welcome()).width(Fill).height(Fill).into()
        } else {
            let entries = container(widgets::content(size::content_max(), self.entries(anchors)))
                .width(Fill)
                .padding(Padding { top: space::xl(), right: side, bottom: space::l(), left: side });
            // Anchored at the top: an answer that grows below moves nothing the person scrolled up
            // to read. At the bottom the history keeps to the newest entry (`App::scroll_to_newest`).
            scrollable(entries)
                .id(HISTORY)
                .direction(scrollable::Direction::Vertical(style::scrollbar()))
                .on_scroll(Message::HistoryScrolled)
                .style(style::scrollable)
                .width(Fill)
                .height(Fill)
                .into()
        };
        let composer: Element<'a, Message> = match self.own_talk() {
            _ if self.bot_gone() => self.gone_note(),
            // Issue #747: in a conversation by voice the line of the listener takes the composer's place.
            Some(talk) => self.talk_line(talk),
            None => self.composer(class, anchors),
        };
        let composer = container(widgets::content(size::content_max(), composer)).width(Fill).padding(Padding {
            top: 0.0,
            right: side,
            bottom: side,
            left: side,
        });
        column![history, composer].height(Fill).into()
    }

    /// What a new chat shows above the composer: the first start without the assistant's client,
    /// the hint without an AI account, else a short welcome.
    fn welcome(&self) -> Element<'_, Message> {
        if let Some(bot) = self.chat_bot() {
            return self.bot_welcome(bot);
        }
        if self.access == Access::Missing {
            return prompt_state(
                tr("Choose what the assistant may use"),
                tr(
                    "Until then it answers without your calendar, tasks, Notification Hub or mail. You decide area by area, and you can change it any time.",
                ),
                Some((tr("Set up access"), Message::SetUp)),
            );
        }
        // AI accounts, but none with a model on (task S.26): the core lists none of them.
        if self.no_model_on() {
            return prompt_state(
                tr("No model is turned on"),
                tr("Turn on models in Settings › AI."),
                Some((tr("Manage models"), Message::ManageModels)),
            );
        }
        if self.engines_loaded && self.engines.is_empty() {
            return prompt_state(
                tr("No AI account yet"),
                tr("Add a model on this computer with Ollama or LM Studio, or open models over OpenRouter."),
                Some((tr("Add an AI account"), Message::AddAiAccount)),
            );
        }
        self.greeting()
    }

    /// The welcome of a new chat (task C.10): who answers – the assistant's picture, name and
    /// description close together –, then "What can I do for you?" and what it can be asked about.
    fn greeting(&self) -> Element<'_, Message> {
        let mut who = column![
            avatar(self.assistant_name(), self.assistant_avatar(), size::control_lg()),
            typo::text(typo::meta(), self.assistant_name().to_owned()).style(theme::text_2).wrapping(Wrapping::None),
        ]
        .spacing(space::xs())
        .align_x(Alignment::Center);
        if let Some(description) = self.profile.as_ref().map(|p| p.description.as_str()).filter(|d| !d.is_empty()) {
            who = who
                .push(typo::text(typo::meta(), description.to_owned()).style(theme::text_3).align_x(Alignment::Center));
        }
        let ask = column![
            typo::text(typo::body_strong(), tr("What can I do for you?")).align_x(Alignment::Center),
            typo::text(
                typo::body(),
                tr("Ask about your calendar, tasks, Notification Hub or mail. The assistant uses only what you allowed."),
            )
            .style(theme::text_2)
            .align_x(Alignment::Center)
        ]
        .spacing(space::s())
        .align_x(Alignment::Center);
        let content = column![who, ask].spacing(space::l()).align_x(Alignment::Center).max_width(size::panel());
        container(content).center(Fill).padding(space::xl()).into()
    }

    /// The entries in order, the growing answer last; tool lines close together, everything else
    /// with room between. While an answer appears letter by letter, what came after it waits, and
    /// before its first letter it takes no room; so does a card the core has not resolved yet.
    fn entries<'a>(&'a self, anchors: &Anchors) -> Element<'a, Message> {
        let colours = answer_colours(palette(&self.theme()));
        let mut list = column![].width(Fill);
        let mut previous_tool: Option<bool> = None;
        let appearing = self.appearing();
        // What was heard of the answers that were interrupted (issue #835), looked up once for all entries.
        let heard = torro_ipc::assistant::heard_by_entry(&self.transcript.entries);
        for entry in &self.transcript.entries {
            if appearing.is_some_and(|seq| entry.seq > seq) {
                break;
            }
            // A card the core has not resolved yet stands as a placeholder in its size (S3 of issue #784), so the
            // answer does not jump when it comes.
            if !self.answer_shows(entry.seq) {
                continue;
            }
            let tool = matches!(entry.content, EntryContent::Tool { .. });
            if let Some(was_tool) = previous_tool {
                let gap = if was_tool && tool { space::xs() } else { space::l() };
                list = list.push(Space::new().height(gap));
            }
            previous_tool = Some(tool);
            // The hit opened from the search (issue #704) shows on a neutral ground.
            let hit =
                self.marked.as_ref().is_some_and(|(id, seq)| *seq == entry.seq && self.current.as_ref() == Some(id));
            if hit {
                let heard = heard.get(&entry.seq).copied();
                list = list.push(container(self.entry(entry, heard, colours)).width(Fill).padding(space::s()).style(
                    |t: &Theme| container::Style {
                        background: Some(Background::Color(palette(t).selected)),
                        border: iced::border::rounded(theme::radius::sm()),
                        ..container::Style::default()
                    },
                ));
            } else {
                list = list.push(self.entry(entry, heard.get(&entry.seq).copied(), colours));
            }
        }
        // The assistant proposed a bot and waits for the person's word (task B.2).
        if let Some(card) = self.proposal_card() {
            list = list.push(Space::new().height(space::l())).push(card);
        }
        // An answer runs, and nothing shows it yet: a quiet word, no spinner.
        let writing = self.transcript.growing().is_some_and(|entry| self.answer_shows(entry.seq))
            || appearing.is_some_and(|seq| self.answer_shows(seq));
        if self.transcript.running() && !writing && !self.waits_for_approval() {
            list = list.push(Space::new().height(space::l()));
            list = list.push(typo::text(typo::meta(), tr("Working …")).style(theme::text_3));
        }
        // The conversation's job (issue #962) as the last entry, under "Working …": its state and controls stay at
        // the foot of the history.
        if let Some(card) = self.job_entry(anchors) {
            list = list.push(Space::new().height(space::l())).push(card);
        }
        list.into()
    }

    /// One entry; `heard` is what was read aloud of an answer the person interrupted (issue #835,
    /// [`torro_ipc::assistant::heard_of`]).
    fn entry<'a>(&'a self, entry: &'a Entry, heard: Option<&'a str>, colours: Palette) -> Element<'a, Message> {
        match &entry.content {
            EntryContent::Message { text, .. } => {
                let bubble = container(typo::text(typo::body(), text.as_str()).wrapping(Wrapping::WordOrGlyph))
                    .padding([space::s(), space::m()])
                    .max_width(size::form_max())
                    .style(style::container::group);
                container(bubble).width(Fill).align_right(Fill).into()
            }
            EntryContent::Answer { text, spoken, .. } => {
                let shown: Element<'a, Message> = match self.answers.get(&entry.seq) {
                    Some((_, items)) => markdown::view(items, colours).map(Message::OpenLink),
                    None => typo::text(typo::body(), text.as_str()).into(),
                };
                let mut answer = column![].spacing(space::s());
                // The spoken part in a bubble of its own above the shown one (issues #774, #827), so one
                // sees at a glance what was said and what is only shown; "Repeat" and "Stop" belong to it.
                // Interrupted while it was read (issue #835), the bubble holds only what was heard; the
                // shown part stays whole below it.
                let spoken = heard.or(spoken.as_deref()).filter(|spoken| !spoken.trim().is_empty());
                let mut controls = self.speech_controls(entry.seq, spoken.is_some());
                if let Some(spoken) = spoken {
                    let head = row![
                        tinted(Icon::Volume2, icon::SIZE_SM, |p| p.text_3),
                        typo::text(typo::caption(), tr("Spoken")).style(theme::text_3)
                    ]
                    .spacing(space::s())
                    .align_y(Alignment::Center);
                    let mut bubble = column![head, typo::text(typo::body(), spoken).wrapping(Wrapping::WordOrGlyph)]
                        .spacing(space::xs());
                    // The ghost buttons bring their own room: less padding below and to the right keeps
                    // the bubble balanced and their words on the axis of its text.
                    let mut padding = Padding::from([space::s(), space::m()]);
                    if let Some(controls) = controls.take() {
                        bubble = bubble.push(container(controls).width(Fill).align_right(Fill));
                        padding = Padding { right: space::xs(), bottom: space::xs(), ..padding };
                    }
                    answer = answer.push(
                        container(bubble).padding(padding).max_width(size::form_max()).style(style::container::spoken),
                    );
                    // A little more room between the bubble's edge and what is shown below it.
                    if !text.trim().is_empty() {
                        answer = answer.push(Space::new().height(space::xs()));
                    }
                }
                if !text.trim().is_empty() {
                    answer = answer.push(shown);
                }
                // Without a spoken part, "Stop" stays under the answer while it is read.
                if let Some(controls) = controls {
                    answer = answer.push(controls);
                }
                answer.into()
            }
            EntryContent::Tool { name, input, summary, error, lack } => {
                self.tool(entry.seq, name, input, summary, error.as_deref(), *lack)
            }
            EntryContent::Approval { id } => self.approval_card(id, self.approvals.get(id)),
            // A job paused (issue #962) is no error: a quiet line like "Stopped", the card below says what to do.
            EntryContent::Error { message, code } if code == "paused" => row![
                tinted(Icon::Pause, icon::SIZE_SM, |p| p.text_3),
                typo::text(typo::meta(), message.as_str()).style(theme::text_3).wrapping(Wrapping::WordOrGlyph)
            ]
            .spacing(space::s())
            .align_y(Alignment::Center)
            .into(),
            EntryContent::Error { message, .. } => row![
                tinted(Icon::CircleAlert, icon::SIZE, |p| p.error_text),
                typo::text(typo::body(), message.as_str()).style(theme::text_2).wrapping(Wrapping::WordOrGlyph)
            ]
            .spacing(space::s())
            .align_y(Alignment::Center)
            .into(),
            // Interrupted by the person's voice (issue #835), or stopped in the window.
            EntryContent::Stopped { heard } => row![
                tinted(Icon::Square, icon::SIZE_SM, |p| p.text_3),
                typo::text(typo::meta(), if heard.is_some() { tr("Interrupted") } else { tr("Stopped") })
                    .style(theme::text_3)
            ]
            .spacing(space::s())
            .align_y(Alignment::Center)
            .into(),
            // What the core resolved for it (`assistant.get_cards`), a placeholder while it is not resolved
            // yet; nothing for a link that stays a link.
            EntryContent::Card { .. } => self.card(entry.seq).unwrap_or_else(|| Space::new().into()),
        }
    }

    /// A tool line: the area's icon, "Searched mail · 12 results" and a chevron; a click unfolds
    /// its input and result, and "Open Calendar" for the app that shows it. A refused tool says so
    /// in the error colour, and for `forbidden` why (`lack`, issue #133) and, where the rights lift
    /// it, how to change them ([`chat::refusal_hint`]).
    fn tool<'a>(
        &'a self,
        seq: u64,
        name: &'a str,
        input: &'a serde_json::Value,
        summary: &'a str,
        error: Option<&'a str>,
        lack: Option<torro_ipc::api::Lack>,
    ) -> Element<'a, Message> {
        let area = chat::area_of(name);
        let open = self.expanded.contains(&seq);
        let asked = bots::asked_bot(name, input);
        // A bot the person has not asked for yet is a proposal, no failure: its mark stays quiet.
        let proposed = asked.is_some() && error == Some("forbidden");
        // A step of the job that may or may not have run (issue #962) is no failure: it waits for the person.
        let unclear =
            self.job.as_ref().is_some_and(|view| view.uncertain().iter().any(|step| step.result == Some(seq)));
        let mark: Element<'a, Message> = match error {
            _ if unclear => tinted(Icon::TriangleAlert, icon::SIZE_SM, |p| p.attention_text),
            Some(_) if !proposed => tinted(Icon::CircleAlert, icon::SIZE_SM, |p| p.error_text),
            _ => tinted(area_icon(area), icon::SIZE_SM, |p| p.text_3),
        };
        let chevron = if open { Icon::ChevronDown } else { Icon::ChevronRight };
        let words = match (&asked, error) {
            // "Asked Travel planner · 3 steps" (task B.2): the core's words, the bot by its name.
            (Some(_), None) if !summary.is_empty() => summary.to_owned(),
            // Refused because the person had not asked for it: a proposal, the card follows.
            (Some(asked), Some("forbidden")) => trf("Wants to ask {bot}", &[("bot", &self.bot_name(&asked.bot))]),
            (Some(asked), _) => {
                let tool = trf("Asked {bot}", &[("bot", &self.bot_name(&asked.bot))]);
                match chat::tool_outcome(summary, error) {
                    outcome if outcome.is_empty() => tool,
                    outcome => trf("{tool} · {outcome}", &[("tool", &tool), ("outcome", &outcome)]),
                }
            }
            // The file card right under it names the file and its size: the line only says what
            // was done ("Created PDF"), not the name a second time.
            (None, None) if self.file_card_after(seq) => chat::tool_title(name),
            (None, _) if unclear => {
                trf("{tool} · {outcome}", &[("tool", &chat::step_title(name)), ("outcome", &tr("Unclear"))])
            }
            (None, _) => chat::tool_line(name, summary, error),
        };
        let line = row![
            mark,
            typo::text(typo::meta(), words).wrapping(Wrapping::WordOrGlyph),
            tinted(chevron, icon::SIZE_SM, |p| p.text_3)
        ]
        .spacing(space::s())
        .align_y(Alignment::Center);
        // A long line wraps rather than being cut; one line is as high as a small control.
        let line = button(line)
            .padding(Padding { top: tool_inset(), bottom: tool_inset(), left: 0.0, right: space::s() })
            .style(style::button::ghost)
            .on_press(Message::ToggleTool(seq));
        let mut parts = column![line].spacing(space::xs());
        // A bot the assistant may not ask is the person's to name or confirm (task B.2), not a
        // right to change.
        if error == Some("forbidden") && area != Some(Area::Bots) {
            let who = match self.chat_bot() {
                Some(bot) => chat::Answerer::Bot(self.listed_bot(bot).map(|listed| listed.name.as_str())),
                None => chat::Answerer::Assistant,
            };
            let (what, change) = chat::refusal_hint(area, lack, who);
            let mut hint = row![typo::text(typo::meta(), what).style(theme::text_2).wrapping(Wrapping::WordOrGlyph)]
                .spacing(space::s())
                .align_y(Alignment::Center);
            if change {
                hint = hint.push(widgets::text_button(
                    None,
                    tr("Change access"),
                    style::button::ghost,
                    Some(Message::SetUp),
                ));
            }
            parts = parts.push(container(hint).padding(Padding::new(0.0).left(tool_indent())));
        }
        if let Some(asked) = asked.as_ref().filter(|_| open) {
            // Asking a bot: the question in words and the way to its chat, no ids (task B.2).
            let question = input.get("text").and_then(serde_json::Value::as_str).unwrap_or_default();
            let mut detail = column![
                typo::text(typo::caption(), tr("Question")).style(theme::text_3),
                typo::text(typo::body(), question.to_owned()).style(theme::text_2).wrapping(Wrapping::WordOrGlyph),
            ]
            .spacing(space::xs());
            if error.is_none() {
                detail = detail.push(widgets::text_button(
                    Some(Icon::ArrowUpRight),
                    tr("Open chat"),
                    style::button::ghost,
                    Some(self.open_asked(asked.clone())),
                ));
            }
            parts = parts.push(container(detail).padding(Padding::new(0.0).left(tool_indent())));
        } else if open {
            let mut result =
                row![typo::text(typo::meta(), summary).style(theme::text_2).wrapping(Wrapping::WordOrGlyph)]
                    .spacing(space::s())
                    .align_y(Alignment::Center);
            let open_in = |area| chat::open_in(area, torro_gui::installed::is_installed);
            if let Some(app) = area.and_then(open_in).filter(|_| error.is_none()) {
                let label = trf("Open {app}", &[("app", &app_short_name(app))]);
                let open_app = Message::OpenApp(app.binary.to_owned());
                result = result.push(widgets::text_button(
                    Some(Icon::ArrowUpRight),
                    label,
                    style::button::ghost,
                    Some(open_app),
                ));
            }
            let detail = column![
                typo::text(typo::caption(), tr("Input")).style(theme::text_3),
                input_view(input),
                typo::text(typo::caption(), tr("Result")).style(theme::text_3),
                result,
            ]
            .spacing(space::xs());
            parts = parts.push(container(detail).padding(Padding::new(0.0).left(tool_indent())));
        }
        parts.into()
    }

    /// The approval card: what the tool would do, in the core's words (its summary and details,
    /// never the model's text), and "Allow" / "Deny" while it waits – disabled while a decision
    /// is on its way. Decided, it says how.
    fn approval_card<'a>(&'a self, id: &'a str, approval: Option<&'a ApprovalInfo>) -> Element<'a, Message> {
        let head = row![
            tinted(Icon::ShieldAlert, icon::SIZE, |p| p.attention_text),
            typo::text(typo::body_strong(), tr("Approval needed"))
        ]
        .spacing(space::s())
        .align_y(Alignment::Center);
        let mut card = column![head].spacing(space::s());
        let Some(approval) = approval else {
            card = card.push(typo::text(typo::meta(), tr("Loading …")).style(theme::text_3));
            return container(card).width(Fill).padding(layout::panel_padding()).style(style::container::group).into();
        };
        // A command of the terminal (issue #754): its line shortened until "Show all", and four answers.
        let terminal = torro_ipc::tools::is_terminal_command(&approval.command);
        card = card.push(typo::text(typo::body(), approval.summary.as_str()).wrapping(Wrapping::WordOrGlyph));
        for line in &approval.details {
            let long = terminal && line.starts_with("$ ") && line.chars().count() > COMMAND_SHOWN;
            let whole = self.whole_commands.contains(id);
            let shown = match long && !whole {
                true => format!("{}…", line.chars().take(COMMAND_SHOWN).collect::<String>()),
                false => line.clone(),
            };
            // The warning of a command of the terminal stands out: an icon in attention and text in `TEXT`; its limits
            // and the missing sandbox are the small print (design review of #754).
            let warning = terminal && looks_dangerous(line);
            let small = terminal && !warning && !line.starts_with("$ ") && card_small_print(line);
            let text = typo::text(typo::meta(), shown).wrapping(Wrapping::WordOrGlyph);
            let text = match (warning, small) {
                (true, _) => text.style(theme::text),
                (false, true) => text.style(theme::text_3),
                (false, false) => text.style(theme::text_2),
            };
            card = card.push(match warning {
                true => row![tinted(Icon::TriangleAlert, icon::SIZE_SM, |p| p.attention_text), text]
                    .spacing(space::s())
                    .align_y(Alignment::Center)
                    .into(),
                false => Element::from(text),
            });
            if long {
                let (icon, label) = match whole {
                    true => (Icon::ChevronDown, tr("Show less")),
                    false => (Icon::ChevronRight, tr("Show all")),
                };
                let toggle = Some(Message::ToggleCommand(id.to_owned()));
                card = card.push(widgets::text_button(Some(icon), label, style::button::ghost, toggle));
            }
        }
        let footer: Element<'a, Message> = match &approval.state {
            ApprovalState::Pending if terminal => {
                let open = self.deciding.is_none();
                let decide = |answer: chat::Answer| open.then(|| Message::Decide(id.to_owned(), answer));
                let scoped = |scope| decide(chat::Answer::Scoped(scope));
                // "Deny" first and on its own, the three that allow together behind it: in a narrow chat they wrap as
                // a group, never "Deny" alone by chance (design review of #754).
                let buttons: Vec<Element<'a, Message>> = vec![
                    widgets::text_button(
                        Some(Icon::X),
                        tr("Deny"),
                        style::button::secondary,
                        decide(chat::Answer::Deny),
                    ),
                    widgets::text_button(
                        Some(Icon::Check),
                        tr("Allow once"),
                        style::button::secondary,
                        scoped(torro_ipc::ApprovalScope::Once),
                    ),
                    widgets::text_button(
                        None,
                        tr("In this conversation"),
                        style::button::secondary,
                        scoped(torro_ipc::ApprovalScope::Conversation),
                    ),
                    widgets::text_button(
                        None,
                        tr("Always"),
                        style::button::secondary,
                        scoped(torro_ipc::ApprovalScope::Always),
                    ),
                ];
                // Four buttons do not fit a narrow chat in one row: "Deny" keeps its own, the others wrap together.
                let mut buttons = buttons.into_iter();
                let deny = buttons.next();
                let allow = iced::widget::row(buttons).spacing(space::s()).wrap().vertical_spacing(space::s());
                iced::widget::row(deny).push(allow).spacing(space::s()).wrap().vertical_spacing(space::s()).into()
            }
            ApprovalState::Pending => {
                let open = self.deciding.is_none();
                let decide = |answer: chat::Answer| open.then(|| Message::Decide(id.to_owned(), answer));
                row![
                    widgets::text_button(
                        Some(Icon::Check),
                        tr("Allow"),
                        style::button::secondary,
                        decide(chat::Answer::Allow)
                    ),
                    widgets::text_button(
                        Some(Icon::X),
                        tr("Deny"),
                        style::button::secondary,
                        decide(chat::Answer::Deny)
                    ),
                ]
                .spacing(space::s())
                .into()
            }
            ApprovalState::Running | ApprovalState::Done { .. } => {
                outcome(tinted(Icon::CircleCheck, icon::SIZE_SM, |p| p.ok), tr("Allowed"))
            }
            ApprovalState::Denied => outcome(tinted(Icon::CircleX, icon::SIZE_SM, |p| p.error_text), tr("Denied")),
            ApprovalState::Expired => outcome(tinted(Icon::Clock, icon::SIZE_SM, |p| p.text_3), tr("Expired")),
        };
        card = card.push(footer);
        container(card).width(Fill).padding(layout::panel_padding()).style(style::container::group).into()
    }

    // -- Composer -------------------------------------------------------------------------------

    /// The composer (issue #699, "A" of the draft): one frame, the text on top (`Enter` sends,
    /// `Shift + Enter` a new line), at its bottom a quiet row – left the plus with the areas, a chip
    /// for each area switched off and the permission mode with its shield; right the model and its
    /// effort in one menu, the microphone and the round "Send", "Stop" or "Sending…". Nothing stands
    /// under the frame. Narrower, the row drops the effort first, then the mode's word (only its
    /// shield stays); in a bot's chat plus and mode are not there.
    fn composer<'a>(&'a self, class: SizeClass, anchors: &Anchors) -> Element<'a, Message> {
        let body = typo::body();
        let (least, most) = editor_heights();
        // While the microphone records, the field says so in words too (issue #699).
        let placeholder = match self.dictation {
            Dictation::Recording => tr("Listening…").to_owned(),
            _ if self.as_job && self.offers_job() => tr("Describe the job…").to_owned(),
            _ => self.placeholder(),
        };
        // The editor is the frame of the whole field (its focus ring shows on it); the row of
        // options lies over its bottom, where the editor keeps room free for it.
        let row_room = size::control_sm() + space::xs();
        let editor = text_editor(&self.editor)
            .id(EDITOR)
            .placeholder(placeholder)
            .size(body.size)
            .line_height(body.line_height)
            .font(body.font)
            .padding(Padding { bottom: style::INPUT_PADDING.bottom + row_room, ..style::INPUT_PADDING })
            .min_height(least)
            .max_height(most)
            .wrapping(Wrapping::WordOrGlyph)
            .style(style::text_editor_composer)
            .key_binding(composer_binding)
            .on_action(Message::Edit);
        let wide = class == SizeClass::Wide;
        let roomy = matches!(class, SizeClass::Wide | SizeClass::Medium);
        let mut left = row![].spacing(space::xs()).align_y(Alignment::Center);
        if self.offers_areas_and_mode() {
            let offers_job = self.offers_job();
            // The plus holds "Run as job" too (issue #962), so it stands wherever a job can start.
            if !self.switchable().is_empty() || offers_job {
                let tip = if self.switchable().is_empty() { tr("Options") } else { tr("Areas") };
                let plus = widgets::icon_button(Icon::Plus, tip, Some(Message::ToggleMenu(Menu::Areas)));
                left = left.push(widgets::anchored(&anchors.areas, plus));
                if self.as_job && offers_job {
                    left = left.push(match roomy {
                        // The same mark as in the plus menu and the narrow switch, so both read as one thing.
                        true => widgets::chip_removable(
                            tinted(Icon::ListChecks, icon::SIZE_SM, |p| p.text_2),
                            tr("As job"),
                            None,
                            tr("Send normally instead"),
                            Some(Message::ToggleJob),
                        ),
                        false => widgets::icon_toggle(
                            Icon::ListChecks,
                            tr("Send normally instead"),
                            true,
                            Some(Message::ToggleJob),
                        ),
                    });
                }
                if roomy {
                    for area in &self.without {
                        let label = trf("Without {areas}", &[("areas", &chat::area_name(*area))]);
                        left = left.push(widgets::dismiss_chip(label, Message::ToggleArea(*area)));
                    }
                } else if !self.without.is_empty() {
                    let label = match self.without.len() {
                        1 => tr("1 area off").to_owned(),
                        n => trf("{n} areas off", &[("n", &n)]),
                    };
                    left = left.push(widgets::text_button(
                        None,
                        label,
                        style::button::ghost,
                        Some(Message::ToggleMenu(Menu::Areas)),
                    ));
                }
            }
            if let Access::Granted(_) = &self.access {
                let shield = mode_shield(self.mode);
                let name = chat::mode_name(self.mode);
                let mode = if roomy {
                    widgets::quiet_select_marked(
                        &anchors.mode,
                        Some(shield),
                        Some(name),
                        Message::ToggleMenu(Menu::Mode),
                    )
                } else {
                    let only = widgets::quiet_select_marked(
                        &anchors.mode,
                        Some(shield),
                        None::<&str>,
                        Message::ToggleMenu(Menu::Mode),
                    );
                    widgets::with_tooltip(only, name)
                };
                left = left.push(mode);
            }
        }
        let room = label_room(class);
        let picker: Element<'a, Message> = match &self.choice {
            Some(choice) => {
                let mut label = self.composer_label(choice);
                if wide && self.effort_offered() {
                    label = format!("{label} · {}", chat::effort_name(self.effort));
                }
                let label = typo::ellipsize(&label, typo::caption(), room);
                widgets::with_tooltip(
                    widgets::quiet_select(&anchors.picker, label, Message::ToggleMenu(Menu::Picker)),
                    self.choice_label(choice),
                )
            }
            None if self.no_model_on() => {
                typo::text(typo::meta(), tr("No model is turned on")).style(theme::text_3).into()
            }
            None if self.engines_loaded => typo::text(typo::meta(), tr("No AI account")).style(theme::text_3).into(),
            None => typo::text(typo::meta(), tr("Loading …")).style(theme::text_3).into(),
        };
        // "Run as job" (issue #962): the same button starts the job; in a job's conversation "Stop" pauses it, and
        // says so.
        let job = self.as_job && self.offers_job();
        let send_word = if job { tr("Start job") } else { tr("Send") };
        let send = if self.transcript.running() && self.stop_pauses_job() {
            widgets::round_button(Icon::Pause, tr("Pause job"), style::button::round_quiet, Some(Message::Stop))
        } else if self.transcript.running() {
            widgets::round_button(Icon::Square, tr("Stop"), style::button::round_quiet, Some(Message::Stop))
        } else if self.sending {
            widgets::round_busy(if job { tr("Starting job…") } else { tr("Sending…") })
        } else if self.choice.is_some() && !self.editor.text().trim().is_empty() {
            widgets::round_button(Icon::ArrowUp, send_word, style::button::round_primary, Some(Message::Send))
        } else {
            widgets::round_button(Icon::ArrowUp, send_word, style::button::round_quiet, None)
        };
        let mut right = row![picker, self.speaker_button()].spacing(space::xs()).align_y(Alignment::Center);
        if self.offers_talk() {
            right = right.push(self.talk_button(wide));
        }
        let right = right.push(self.mic_button()).push(send);
        let options = row![left, Space::new().width(Fill), right].spacing(space::s()).align_y(Alignment::Center);
        let options = container(options).padding(Padding::new(space::xs()).top(0.0)).height(Fill).align_bottom(Fill);
        stack![editor, options].width(Fill).into()
    }

    /// The model of `choice` as the composer's quiet row names it (issue #699): the model's name,
    /// the engine's where the engine picks it.
    fn composer_label(&self, choice: &Choice) -> String {
        match &choice.model {
            Some(id) => self.model_name(&choice.engine, id),
            None => self
                .engines
                .iter()
                .find(|engine| engine.id == choice.engine)
                .map_or_else(|| choice.engine.clone(), |engine| engine.name.clone()),
        }
    }

    /// The speaker of the composer (issue #745): reading answers aloud on or off, told apart by the
    /// icon (a speaker with waves or with a cross), not by colour alone.
    fn speaker_button(&self) -> Element<'_, Message> {
        let (glyph, colour, tip): (Icon, fn(&Palette) -> iced::Color, &str) = match self.read_aloud {
            true => (Icon::Volume2, |p| p.text_2, tr("Stop reading answers aloud")),
            false => (Icon::VolumeX, |p| p.text_3, tr("Read answers aloud")),
        };
        let speaker = button(container(tinted(glyph, icon::SIZE, colour)).center(Fill))
            .width(size::control_sm())
            .height(size::control_sm())
            .padding(0)
            .style(style::button::icon)
            .on_press(Message::ToggleReadAloud);
        widgets::with_tooltip(speaker, tip)
    }

    /// "Talk" of the composer (issue #747): starts a conversation by voice, with its word in a wide
    /// window, else as an icon with the word as its tooltip, so "Send" always keeps its place. Off
    /// while an answer runs; turning arrows until the core started it.
    fn talk_button(&self, wide: bool) -> Element<'_, Message> {
        if self.talk_starting {
            return widgets::round_busy(tr("Starting…"));
        }
        let press = self.can_talk().then_some(Message::Talk);
        let talk = match wide {
            true => widgets::text_button(Some(Icon::AudioLines), trc("voice", "Talk"), style::button::ghost, press),
            false => widgets::icon_button(Icon::AudioLines, trc("voice", "Talk"), press),
        };
        widgets::with_tooltip(talk, tr("Talk to the assistant without the wake word"))
    }

    /// The line in place of the composer during this window's conversation by voice (issue #747),
    /// built like the empty composer so nothing moves: in its frame and as high, a dot and what the
    /// voice chat does in words – listening, recording, recognizing, thinking, looking at the calendar,
    /// speaking (issue #830) – on the line of the placeholder, and "End talk" (also Escape) where "Send"
    /// stands. It is the only place the window shows the state, so it is not said twice.
    fn talk_line(&self, talk: &torro_ipc::Talk) -> Element<'_, Message> {
        use torro_ipc::VoiceState;
        // The dot is about the microphone: red while it records, green while it waits for the person.
        let status = match talk.state {
            VoiceState::Recording => widgets::Status::Attention,
            VoiceState::Off | VoiceState::Listening | VoiceState::Conversing => widgets::Status::Ok,
            _ => widgets::Status::Inactive,
        };
        // A talk needs no wake word: while the listener starts (`Off`) or still waits for it, the line
        // says it listens, as before issue #830.
        let doing = match talk.state {
            VoiceState::Off | VoiceState::Listening => tr("Listening…").to_string(),
            state => torro_gui::chat::voice_doing(state, talk.tool.as_deref()),
        };
        // "Looking at the Notification Hub …" may not fit a narrow window: cut with "…", whole as tooltip.
        let doing = container(widgets::ellipsized(typo::body(), doing, theme::text)).width(Fill);
        let state = row![widgets::status_dot(status), doing].spacing(space::s()).align_y(Alignment::Center);
        let end = widgets::text_button(Some(Icon::X), tr("End talk"), style::button::secondary, Some(Message::EndTalk));
        let end = widgets::with_tooltip(end, tr("End talk (Esc)"));
        let line = column![
            container(state).padding(Padding { left: style::INPUT_PADDING.left, ..Padding::ZERO }),
            Space::new().height(Fill),
            row![Space::new().width(Fill), end]
        ];
        container(line)
            .padding(Padding { top: style::INPUT_PADDING.top, right: space::xs(), bottom: space::xs(), left: 0.0 })
            .width(Fill)
            .height(composer_height())
            .style(style::container::composer)
            .into()
    }

    /// "Repeat" and "Stop" under an answer (issue #774): "Repeat" under one with a spoken part reads it
    /// again, "Stop" is active while the answer is read, by this window or, in its conversation by voice,
    /// by the listener at its last answer. An answer without a spoken part has only "Stop", and only
    /// while it is read. None in mini and strip, which read nothing themselves.
    fn speech_controls(&self, seq: u64, spoken: bool) -> Option<Element<'_, Message>> {
        if self.is_glance() {
            return None;
        }
        // Numbers count per conversation: the open one must be the one that reads.
        let read_here = self.reading == Some(seq) && self.reading_in == self.current;
        let talking = self.own_talk().is_some()
            && self.talk_speaking
            && self.transcript.last_answer().is_some_and(|entry| entry.seq == seq);
        let reading = read_here || talking;
        if !spoken && !reading {
            return None;
        }
        let mut controls = row![].spacing(space::xs()).align_y(Alignment::Center);
        if spoken {
            let repeat = widgets::text_button(
                Some(Icon::RefreshCw),
                trc("speech", "Repeat"),
                style::button::ghost,
                Some(Message::RepeatSpoken(seq)),
            );
            controls = controls.push(widgets::with_tooltip(repeat, tr("Read the spoken part again")));
        }
        let stop = widgets::text_button(
            Some(Icon::Square),
            tr("Stop"),
            style::button::ghost,
            reading.then_some(Message::StopReading),
        );
        controls = controls.push(widgets::with_tooltip(stop, tr("Stop reading aloud")));
        Some(controls.into())
    }

    /// The microphone of the composer (issue #699): pale while speech recognition is not set up (a
    /// click opens Settings › Assistant › Voice › Models, issue #823); while it records a round
    /// surface with the icon in the attention colour (red stays for "Send") and "Listening…" in the
    /// field, so it never shows by colour alone; turning arrows while the speech becomes text.
    fn mic_button(&self) -> Element<'_, Message> {
        let (colour, tip, look): (fn(&Palette) -> iced::Color, &str, widgets::ButtonStyle) = match self.dictation {
            Dictation::Stopping => return widgets::round_busy(tr("Transcribing…")),
            Dictation::Recording => (|p| p.attention_text, tr("Stop dictating"), style::button::round_quiet),
            Dictation::Idle if self.can_dictate() => (|p| p.text_2, tr("Dictate"), style::button::icon),
            Dictation::Idle => (
                |p| p.text_3,
                tr("Download speech recognition under Settings › Assistant › Voice › Models"),
                style::button::icon,
            ),
        };
        let mic = button(container(tinted(Icon::Mic, icon::SIZE, colour)).center(Fill))
            .width(size::control_sm())
            .height(size::control_sm())
            .padding(0)
            .style(look)
            .on_press(Message::Dictate);
        widgets::with_tooltip(mic, tip)
    }

    /// The permission mode's menu (issue #132): each mode, the narrowest first, a check at the
    /// chosen; under them what the next message may do in words (issue #699: the line that stood
    /// under the composer).
    fn mode_menu(&self) -> Element<'_, Message> {
        let check = palette(&self.theme()).text_2;
        let items = torro_ipc::assistant::Mode::ALL
            .into_iter()
            .map(|mode| {
                MenuItem::new(Mark::Check(check, self.mode == mode), chat::mode_name(mode), Message::PickMode(mode))
            })
            .collect();
        let sections = vec![MenuSection::titled(tr("What the assistant may do here"), items)];
        let Access::Granted(rights) = &self.access else { return widgets::menu(sections) };
        let line = chat::access_line(rights, &self.without, self.mode);
        let line = typo::text(typo::meta(), line).style(theme::text_3).wrapping(Wrapping::WordOrGlyph);
        widgets::menu_with(sections, tr("Access"), line)
    }

    /// The picker: each engine with the models that can call tools and are turned on (task S.26);
    /// an engine whose models did not come is offered as it is, and the engine picks its model.
    /// `chosen` has the check, a pick sends `pick` (the composer's choice, or the bot editor's
    /// engine). A chosen model that is turned off stands on top of its engine with why "Automatic"
    /// answers; "Manage models" at the end opens the control centre's AI section.
    fn picker_menu(
        &self,
        chosen: Option<&Choice>,
        pick_message: fn(Choice) -> Message,
        with_effort: bool,
    ) -> Element<'_, Message> {
        let check = palette(&self.theme()).text_2;
        let mut sections: Vec<MenuSection<Message>> = self
            .engines
            .iter()
            .map(|engine| {
                let pick = |model: Option<String>| Choice { engine: engine.id.clone(), model };
                let item = |label: String, choice: Choice| {
                    let on = chosen == Some(&choice);
                    MenuItem::new(Mark::Check(check, on), label, pick_message(choice))
                };
                let items = match (engine.kind, self.offered_models(&engine.id)) {
                    (EngineKind::Ai, Some(Ok(models))) => {
                        // The model a bot, the default or the conversation holds, turned off since.
                        let off = chosen.filter(|choice| choice.engine == engine.id && self.turned_off(choice));
                        let mut items: Vec<MenuItem<'_, Message>> = off
                            .into_iter()
                            .flat_map(|choice| {
                                let name = choice.model.as_deref().map(|id| self.model_name(&engine.id, id));
                                [
                                    item(name.unwrap_or_default(), choice.clone()),
                                    MenuItem::new(Icon::Info, tr("Turned off in Settings › AI"), Message::CloseMenu),
                                ]
                            })
                            .collect();
                        if models.is_empty() {
                            items.push(MenuItem::new(
                                Icon::CircleAlert,
                                self.none_offered(&engine.id),
                                Message::CloseMenu,
                            ));
                        }
                        items.extend(models.into_iter().map(|model| item(model.name.clone(), pick(Some(model.id)))));
                        items
                    }
                    (EngineKind::Ai, Some(Err(_))) => vec![item(tr("Automatic").to_owned(), pick(None))],
                    (EngineKind::Ai, None) => vec![item(tr("Automatic").to_owned(), pick(None))],
                    // An agent picks its model itself or takes one of its own (issue #131); since issue
                    // #664 it reads mail as its rights allow, so nothing is said about mail here. No
                    // agent is offered since issue #219, so this arm is reached only where one is
                    // listed again; the kind stays in the protocol, so the picker keeps showing it.
                    (EngineKind::Agent, offered) => {
                        let models = offered.and_then(Result::ok).unwrap_or_default();
                        std::iter::once(item(tr("Automatic").to_owned(), pick(None)))
                            .chain(models.into_iter().map(|model| item(model.name.clone(), pick(Some(model.id)))))
                            .collect()
                    }
                    (EngineKind::Test, _) => vec![item(engine.name.clone(), pick(None))],
                };
                let title = match &engine.problem {
                    Some(problem) => format!("{} · {problem}", engine.name),
                    None => engine.name.clone(),
                };
                MenuSection::titled(title, items)
            })
            .collect();
        // Which models are offered is set under Settings › AI (task S.26, issue #410), not here.
        let mut after = Vec::new();
        if self.engines.iter().any(|engine| engine.kind == EngineKind::Ai) {
            let manage = MenuItem::new(Icon::Layers, tr("Manage models"), Message::ManageModels);
            after.push(MenuSection::new(vec![manage]));
        }
        // The effort of the composer's model as a row under the models (issues #131, #699), only
        // for a model that thinks; the bot editor has none.
        if with_effort && self.effort_offered() {
            let levels = std::iter::once(None).chain(torro_core::ai::Effort::ALL.into_iter().map(Some));
            let active = levels.clone().position(|effort| effort == self.effort).unwrap_or_default();
            // The whole row stands in the menu, in every language: the card grows for it.
            let names: Vec<&str> = levels.clone().map(chat::effort_name).collect();
            let width = widgets::menu_extra_width(widgets::segmented_width(&names));
            let row = widgets::segmented(
                levels.map(|effort| (chat::effort_name(effort), Message::PickEffort(effort))),
                active,
            );
            return widgets::menu_with_between(sections, tr("How hard the model thinks"), row, after, width);
        }
        sections.extend(after);
        widgets::menu(sections)
    }

    /// Why an AI account offers no model (task S.26): none of its models is turned on, or those that
    /// are cannot call tools.
    fn none_offered(&self, engine: &str) -> &'static str {
        let listed = self.models.get(engine).and_then(|models| models.as_ref().ok());
        match listed.is_some_and(|models| models.iter().any(|model| model.enabled)) {
            true => tr("No model here can use tools"),
            false => tr("No model is turned on"),
        }
    }

    /// The areas of the composer: each with a check while the assistant may use it here.
    fn areas_menu(&self) -> Element<'_, Message> {
        let check = palette(&self.theme()).text_2;
        let items: Vec<MenuItem<'_, Message>> = self
            .switchable()
            .into_iter()
            .map(|area| {
                let on = !self.without.contains(&area);
                MenuItem::new(Mark::Check(check, on), chat::area_name(area), Message::ToggleArea(area))
            })
            .collect();
        let mut sections = Vec::new();
        if !items.is_empty() {
            sections.push(MenuSection::titled(tr("The assistant may use"), items));
        }
        // Issue #962: a job is started on purpose, never by a normal "Send"; no check mark, so it does not read as
        // one more area.
        if self.offers_job() {
            let job = MenuItem::new(Icon::ListChecks, tr("Run as job"), Message::ToggleJob).current(self.as_job);
            sections.push(MenuSection::new(vec![job]));
        }
        widgets::menu(sections)
    }

    /// A conversation's menu: Rename, Pin or Unpin, Archive, Open in new window (main window), Delete;
    /// an archived one has Restore in place of Pin and Archive (issue #697).
    fn conversation_menu(&self, id: &str) -> Element<'_, Message> {
        let known = self.conversations.iter().find(|c| c.id == id);
        let (pinned, archived) = known.map_or((false, false), |c| (c.pinned, c.archived));
        let mut items = vec![MenuItem::new(Icon::SquarePen, tr("Rename…"), Message::AskRename(id.to_owned()))];
        if archived {
            items.push(MenuItem::new(
                Icon::Inbox,
                trc("action", "Restore"),
                Message::Archive(vec![id.to_owned()], false),
            ));
        } else {
            items.push(if pinned {
                MenuItem::new(Icon::PinOff, tr("Unpin"), Message::Pin(id.to_owned(), false))
            } else {
                MenuItem::new(Icon::Flag, tr("Pin"), Message::Pin(id.to_owned(), true))
            });
            items.push(MenuItem::new(
                Icon::Archive,
                trc("action", "Archive"),
                Message::Archive(vec![id.to_owned()], true),
            ));
        }
        if !self.chat_only {
            items.push(MenuItem::new(Icon::AppWindow, tr("Open in new window"), Message::OpenInWindow(id.to_owned())));
        }
        let delete = MenuItem::new(Icon::Trash2, tr("Delete…"), Message::AskDelete(id.to_owned()));
        widgets::menu(vec![MenuSection::new(items), MenuSection::new(vec![delete])])
    }

    /// The dialog over the window: renaming (the field, "Cancel", "Rename") or the question before
    /// deleting.
    fn dialog_view<'a>(&'a self, dialog: &'a Dialog) -> Element<'a, Message> {
        let body = typo::body();
        let (title, content, confirm): (&str, Element<'a, Message>, Element<'a, Message>) = match dialog {
            Dialog::Rename { title, .. } => {
                let field = text_input(tr("Title"), title)
                    .id(RENAME)
                    .size(body.size)
                    .line_height(body.line_height)
                    .font(body.font)
                    .padding(style::INPUT_PADDING)
                    .width(Fill)
                    .style(style::text_input)
                    .on_input(Message::RenameInput)
                    .on_submit(Message::ConfirmRename);
                let ready = !title.trim().is_empty();
                let confirm = widgets::text_button(
                    None,
                    tr("Rename"),
                    style::button::secondary,
                    ready.then_some(Message::ConfirmRename),
                );
                (tr("Rename conversation"), field.into(), confirm)
            }
            Dialog::Delete { title, .. } => {
                let text = trf("“{title}” and everything in it will be deleted for good.", &[("title", title)]);
                let words = typo::text(typo::body(), text).style(theme::text_2).wrapping(Wrapping::WordOrGlyph);
                let confirm = widgets::text_button(
                    Some(Icon::Trash2),
                    tr("Delete conversation"),
                    style::button::danger,
                    Some(Message::ConfirmDelete),
                );
                (tr("Delete this conversation?"), words.into(), confirm)
            }
            Dialog::DeleteBot { name, .. } => {
                let text = trf(
                    "“{name}” and its access will be deleted for good. Its conversations stay, but no one answers there any more.",
                    &[("name", name)],
                );
                let words = typo::text(typo::body(), text).style(theme::text_2).wrapping(Wrapping::WordOrGlyph);
                let confirm = widgets::text_button(
                    Some(Icon::Trash2),
                    tr("Delete bot"),
                    style::button::danger,
                    Some(Message::ConfirmDeleteBot),
                );
                (tr("Delete this bot?"), words.into(), confirm)
            }
            // Issue #697: the question names how many, and so does its button.
            Dialog::ArchiveMany { ids } => {
                let n = ids.len();
                let (title, label) = if n == 1 {
                    (tr("Archive 1 conversation?").to_owned(), tr("Archive 1 conversation").to_owned())
                } else {
                    (trf("Archive {n} conversations?", &[("n", &n)]), trf("Archive {n} conversations", &[("n", &n)]))
                };
                let text = tr(
                    "They move to the archive at the bottom of the sidebar, where you can restore them. Pinned conversations stay.",
                );
                let words = typo::text(typo::body(), text).style(theme::text_2).wrapping(Wrapping::WordOrGlyph);
                let confirm = widgets::text_button(
                    Some(Icon::Archive),
                    label,
                    style::button::secondary,
                    Some(Message::ConfirmMany),
                );
                return dialog_card(title, words.into(), confirm);
            }
            // Issue #962: "Cancel" would read as the action itself, so the way back is "Keep job".
            Dialog::CancelJob { .. } => {
                let text = tr("Nothing more of it will run. Steps already done stay done.");
                let words = typo::text(typo::body(), text).style(theme::text_2).wrapping(Wrapping::WordOrGlyph);
                let confirm = widgets::text_button(
                    Some(Icon::CircleSlash),
                    tr("Cancel job"),
                    style::button::danger,
                    Some(Message::ConfirmCancelJob),
                );
                return dialog_card_with(tr("Cancel this job?").to_owned(), words.into(), tr("Keep job"), confirm);
            }
            Dialog::DeleteMany { ids, archive } => {
                let n = ids.len();
                let label = if n == 1 {
                    tr("Delete 1 conversation").to_owned()
                } else {
                    trf("Delete {n} conversations", &[("n", &n)])
                };
                let (title, text) = match (archive, n == 1) {
                    (true, _) => (
                        tr("Empty the archive?").to_owned(),
                        tr("Every archived conversation and everything in it will be deleted for good.").to_owned(),
                    ),
                    (false, true) => (
                        tr("Delete 1 conversation?").to_owned(),
                        tr("Everything in it is deleted for good. Pinned ones stay.").to_owned(),
                    ),
                    (false, false) => (
                        trf("Delete {n} conversations?", &[("n", &n)]),
                        tr("Everything in them is deleted for good. Pinned ones stay.").to_owned(),
                    ),
                };
                let words = typo::text(typo::body(), text).style(theme::text_2).wrapping(Wrapping::WordOrGlyph);
                let confirm =
                    widgets::text_button(Some(Icon::Trash2), label, style::button::danger, Some(Message::ConfirmMany));
                return dialog_card(title, words.into(), confirm);
            }
        };
        dialog_card(title.to_owned(), content, confirm)
    }

    // -- Mini and strip -------------------------------------------------------------------------

    /// The glance of mini and strip tiles: the newest answer, read from a distance, and a one-line
    /// composer – the tile's one purpose. No sidebar, menus or dialogs.
    fn glance(&self, class: SizeClass) -> Element<'_, Message> {
        let strip = class == SizeClass::Strip;
        let padding = if strip { Padding::new(space::s()).horizontal(space::m()) } else { Padding::new(space::m()) };
        let body = typo::body();
        let field = text_input(&self.placeholder(), &self.mini)
            .id(MINI_INPUT)
            .size(body.size)
            .line_height(body.line_height)
            .font(body.font)
            .padding(style::INPUT_PADDING)
            .width(Fill)
            .style(style::text_input)
            .on_input(Message::MiniInput)
            .on_submit(Message::Send);
        // A deleted bot answers no more: no field to type into, the note says why.
        let field: Element<'_, Message> = if self.bot_gone() {
            let note = typo::ellipsize(tr("This bot was deleted."), typo::meta(), self.size.width);
            typo::text(typo::meta(), note).style(theme::text_3).wrapping(Wrapping::None).into()
        } else {
            field.into()
        };
        let mut composer = row![field].spacing(space::s()).align_y(Alignment::Center);
        if self.transcript.running() {
            composer = composer.push(stop_button(class, self.stop_pauses_job()));
        }
        let content: Element<'_, Message> = if strip {
            // A flat strip: the answer takes the height, the composer stands beside it at the bottom,
            // and the answer's last line – or the quiet word – on the field's middle line (issue #547),
            // so both share one axis. Only a written answer ends in body text; a deleted bot has a
            // line of meta text in place of the field, on the bottom edge already.
            let answer = self.transcript.last_answer().is_some_and(|entry| self.answer_shows(entry.seq));
            let last = if answer && !self.waits_in_glance() { body } else { typo::meta() };
            let shown = container(self.glance_answer(true))
                .height(Fill)
                .align_bottom(Fill)
                .padding(Padding::ZERO.bottom(if self.bot_gone() { 0.0 } else { glance_lift(last) }));
            row![shown, container(composer).width(size::props()).align_bottom(Fill)].spacing(space::m()).into()
        } else {
            let mut column = column![].spacing(space::s());
            if self.current.is_some() {
                let title = typo::ellipsize(&self.conversation_title(), typo::meta(), self.size.width);
                column = column.push(typo::text(typo::meta(), title).style(theme::text_3).wrapping(Wrapping::None));
            }
            // Only whole lines (design review of #547): the answer, scrolled to its end, gets a height
            // of whole lines at the bottom of its room, so no line is cut in half at the top.
            let shown = responsive(move |room| {
                let line = typo::line_height(typo::body());
                let whole = (room.height / line).floor() * line;
                container(container(self.glance_answer(false)).height(whole.max(0.0)))
                    .height(Fill)
                    .align_bottom(Fill)
                    .into()
            });
            column.push(shown).push(composer).into()
        };
        container(content)
            .width(Fill)
            .height(Fill)
            .padding(padding)
            .style(|t: &Theme| container::Style {
                background: Some(Background::Color(palette(t).panel)),
                ..container::Style::default()
            })
            .into()
    }

    /// What the glance shows above (or beside) its composer: an approval that waits, in the
    /// core's words – the person decides in a larger window –, else the newest answer, scrolled to
    /// its end so nothing is cut off unseen; "Working …" while an answer runs without text yet.
    ///
    /// A file made for the newest message (task WZ.8) stands as one line under the answer, outside
    /// its scrolling, so the scroll bar never lies over it; with room for fewer than three lines the
    /// answer above it shrinks to one line cut with "…" (`chat::answer_line`), without room for one
    /// it is left out.
    ///
    /// In the strip (`strip`) the answer is only as high as it is, so it can stand at the bottom.
    fn glance_answer(&self, strip: bool) -> Element<'_, Message> {
        let card = self.newest_card_line();
        let answer = self.transcript.last_answer().filter(|entry| self.answer_shows(entry.seq));
        match (card, answer) {
            (Some(card), Some(entry)) if !self.waits_in_glance() => {
                let answer = responsive(move |room| {
                    let line_height = typo::line_height(typo::body());
                    if room.height >= GLANCE_LINES * line_height {
                        // In the strip the answer stands on the card, not at the top (issue #547).
                        return container(self.glance_scroll(strip)).height(Fill).align_bottom(Fill).into();
                    }
                    // Not even one line: the card alone says what came of it.
                    if room.height < line_height {
                        return Space::new().into();
                    }
                    let line = match &entry.content {
                        // The spoken part says it in short (issue #774).
                        EntryContent::Answer { text, spoken, .. } => chat::answer_line(
                            spoken.as_deref().filter(|spoken| !spoken.trim().is_empty()).unwrap_or(text),
                        ),
                        _ => String::new(),
                    };
                    container(widgets::ellipsized(typo::body(), line, theme::text))
                        .width(Fill)
                        .align_bottom(Fill)
                        .into()
                });
                column![answer, card].spacing(space::s()).into()
            }
            _ => self.glance_scroll(strip),
        }
    }

    /// Whether an approval waits in the conversation: the glance shows it instead of the answer.
    fn waits_in_glance(&self) -> bool {
        self.transcript
            .approvals()
            .into_iter()
            .any(|id| self.approvals.get(id).is_some_and(|approval| approval.state.is_pending()))
    }

    /// The scrolling part of [`App::glance_answer`]: the approval, the answer, or a quiet word.
    fn glance_scroll(&self, strip: bool) -> Element<'_, Message> {
        let waiting = self
            .transcript
            .approvals()
            .into_iter()
            .find_map(|id| self.approvals.get(id).filter(|approval| approval.state.is_pending()));
        if let Some(approval) = waiting {
            // The heading stays above what scrolls (design review of #547): scrolled to its end, a
            // small tile would show only the last sentence, without what it is about.
            let heading = row![
                tinted(Icon::ShieldAlert, icon::SIZE, |p| p.attention_text),
                typo::text(typo::body_strong(), tr("Approval needed"))
            ]
            .spacing(space::s())
            .align_y(Alignment::Center);
            let words = column![
                typo::text(typo::body(), approval.summary.as_str()).wrapping(Wrapping::WordOrGlyph),
                typo::text(typo::meta(), tr("Allow or deny it in a larger window.")).style(theme::text_3),
            ]
            .spacing(space::xs());
            let height = if strip { iced::Length::Shrink } else { Fill };
            return column![heading, glance_scrollable(words.into(), strip)].spacing(space::xs()).height(height).into();
        }
        let content: Element<'_, Message> =
            if let Some(entry) = self.transcript.last_answer().filter(|entry| self.answer_shows(entry.seq)) {
                let heard = torro_ipc::assistant::heard_of(&self.transcript.entries, entry.seq);
                self.entry(entry, heard, answer_colours(palette(&self.theme())))
            } else if self.transcript.running() {
                typo::text(typo::meta(), tr("Working …")).style(theme::text_3).into()
            } else {
                typo::text(typo::meta(), tr("Ask anything – the answer shows here.")).style(theme::text_3).into()
            };
        glance_scrollable(content, strip)
    }
}

impl App {
    /// The short form of the newest resolved card after the person's newest message, for the
    /// glance; `None` when that message brought no card.
    fn newest_card_line(&self) -> Option<Element<'_, Message>> {
        let after = self
            .transcript
            .entries
            .iter()
            .rev()
            .find(|entry| matches!(entry.content, EntryContent::Message { .. }))
            .map_or(0, |entry| entry.seq);
        let seq = self.transcript.cards().into_iter().rev().find(|seq| *seq > after && self.cards.contains_key(seq))?;
        self.card_line(seq)
    }
}

/// The short name of an app for "Open …": "Calendar", "Tasks", "Inbox".
fn app_short_name(app: torro_core::AppId) -> &'static str {
    match app.binary {
        "torrocalendar" => tr("Calendar"),
        "torrotasks" => tr("Tasks"),
        "torroinbox" => tr("Notification Hub"),
        _ => app.display_name,
    }
}

/// How a decided approval went: a mark and a word.
fn outcome<'a>(mark: Element<'a, Message>, word: &'a str) -> Element<'a, Message> {
    row![mark, typo::text(typo::meta(), word).style(theme::text_2)]
        .spacing(space::s())
        .align_y(Alignment::Center)
        .into()
}

/// A quiet line in the sidebar ("No conversations yet").
fn sidebar_note<'a>(text: &'a str) -> Element<'a, Message> {
    container(typo::text(typo::meta(), text).style(theme::text_3)).padding(style::ITEM_PADDING.top(space::m())).into()
}

/// How full a conversation's context is, in percent of the limit from which older parts are shortened (issue
/// #831): 100 once shortened, never more.
pub(crate) fn context_percent(fill: ContextFill) -> u32 {
    if fill.shortened {
        return 100;
    }
    let percent = fill.used.saturating_mul(100) / fill.limit.max(1);
    u32::try_from(percent.min(100)).unwrap_or(100)
}

/// The words beside the bar: "64%", or "Shortened" once older parts were left out.
pub(crate) fn context_label(fill: ContextFill) -> String {
    match fill.shortened {
        true => tr("Shortened").to_string(),
        false => trf("{percent}%", &[("percent", &context_percent(fill))]),
    }
}

/// The tooltip of the fill: the numbers behind it, "about" since the core counts characters by three.
pub(crate) fn context_tip(fill: ContextFill) -> String {
    let numbers: [(&str, &dyn std::fmt::Display); 3] = [
        ("used", &torro_gui::units::format_count(fill.used)),
        ("limit", &torro_gui::units::format_count(fill.limit)),
        ("window", &torro_gui::units::format_count(fill.window)),
    ];
    match fill.shortened {
        true => trf(
            "Older parts were shortened: about {used} tokens, more than the {limit} that fit · context window {window}",
            &numbers,
        ),
        false => {
            trf("About {used} of {limit} tokens before older parts are shortened · context window {window}", &numbers)
        }
    }
}

/// The fill in the header (issue #831): a neutral bar with the share from Medium up, in Narrow the words alone;
/// the numbers in the tooltip.
fn context_fill<'a>(fill: ContextFill, class: SizeClass) -> Element<'a, Message> {
    let words = typo::text(typo::meta().tabular(), context_label(fill)).style(theme::text_3).wrapping(Wrapping::None);
    let shown: Element<'a, Message> = match class {
        SizeClass::Narrow => words.into(),
        _ => row![widgets::share_bar(context_percent(fill), 100), words]
            .spacing(space::s())
            .align_y(Alignment::Center)
            .into(),
    };
    widgets::with_tooltip(shown, context_tip(fill))
}

/// The assistant's picture in the header: smaller than a control, so the title keeps its line.
fn header_avatar() -> f32 {
    size::control_sm() - space::s()
}

/// The symbol of a picture of the profile ([`torro_ipc::assistant::AVATARS`]); `None` for the
/// letter and for a picture this window does not know, which shows as the letter.
pub fn avatar_icon(id: &str) -> Option<Icon> {
    match id {
        "sparkles" => Some(Icon::Sparkles),
        "sun" => Some(Icon::Sun),
        "moon" => Some(Icon::Moon),
        "cloud" => Some(Icon::Cloud),
        "radar" => Some(Icon::Radar),
        "user" => Some(Icon::User),
        _ => None,
    }
}

/// The assistant's picture, round, `edge` across: its symbol, else the first letter of `name`
/// (`?` without one), in `text` on `selected` – neutral, the red is the app logo's. The same look
/// as in the control centre's Assistant › Profile.
fn avatar<'a>(name: &str, avatar: &str, edge: f32) -> Element<'a, Message> {
    // A symbol keeps a ring of room in a small circle.
    let symbol_edge = if edge < size::control_sm() { icon::SIZE_SM } else { icon::SIZE };
    let face: Element<'a, Message> = match avatar_icon(avatar) {
        Some(symbol) => tinted(symbol, symbol_edge, |p| p.text),
        None => {
            let letter = name.trim().chars().next().map_or_else(|| "?".to_owned(), |c| c.to_uppercase().to_string());
            let style = if edge >= size::control_lg() { typo::title() } else { typo::caption() };
            typo::text(style, letter).style(theme::text).wrapping(Wrapping::None).into()
        }
    };
    container(face)
        .center(edge)
        .style(move |t: &Theme| container::Style {
            background: Some(Background::Color(palette(t).selected)),
            border: iced::border::rounded(edge / 2.0),
            ..container::Style::default()
        })
        .into()
}

/// A state in the middle of the chat: what this is (`title`), what to do (`hint`), and a button
/// that does it – the empty state with a way out.
fn prompt_state<'a>(title: &'a str, hint: &'a str, action: Option<(&'a str, Message)>) -> Element<'a, Message> {
    let mut content = column![
        tinted(Icon::Sparkles, icon::SIZE, |p| p.text_3),
        typo::text(typo::body_strong(), title).align_x(Alignment::Center),
        typo::text(typo::body(), hint).style(theme::text_2).align_x(Alignment::Center)
    ]
    .spacing(space::s())
    .align_x(Alignment::Center)
    .max_width(size::panel());
    if let Some((label, message)) = action {
        content = content.push(Space::new().height(space::xs()));
        content = content.push(widgets::text_button(None, label, style::button::secondary, Some(message)));
    }
    container(content).center(Fill).padding(space::xl()).into()
}

/// What scrolls in the glance, scrolled to its end: as high as it is in the strip (so it can stand
/// at the bottom, issue #547), else as high as its room.
fn glance_scrollable(content: Element<'_, Message>, strip: bool) -> Element<'_, Message> {
    scrollable(container(content).width(Fill))
        .direction(scrollable::Direction::Vertical(style::scrollbar()))
        .anchor_bottom()
        .style(style::scrollable)
        .width(Fill)
        .height(if strip { iced::Length::Shrink } else { Fill })
        .into()
}

/// "Stop" while an answer runs: with its word where there is room, only its icon in narrow windows
/// and tiles (design review of #547), where the word was squeezed to a dot.
/// "Stop" of mini and strip; in a job's conversation "Pause job" (issue #962), which is what it does there.
fn stop_button<'a>(class: SizeClass, job: bool) -> Element<'a, Message> {
    let (which, word) = if job { (Icon::Pause, tr("Pause job")) } else { (Icon::Square, tr("Stop")) };
    match class {
        SizeClass::Wide | SizeClass::Medium => {
            widgets::text_button(Some(which), word, style::button::secondary, Some(Message::Stop))
        }
        SizeClass::Narrow | SizeClass::Mini | SizeClass::Strip => {
            widgets::compact_button(which, word, style::button::secondary, Some(Message::Stop))
        }
    }
}

/// The shield of a permission mode in the composer (issue #699), in its colour: "Default access" in
/// attention orange, "Ask before changes" light (`text_2`), "Read only" grey (`text_3`). The word or
/// its tooltip says the mode; the colour alone carries nothing.
fn mode_shield<'a>(mode: torro_ipc::assistant::Mode) -> Element<'a, Message> {
    use torro_ipc::assistant::Mode;
    let colour: fn(&Palette) -> iced::Color = match mode {
        // `attention_text`: a small icon must reach 3:1 on the light panel too.
        Mode::Default => |p| p.attention_text,
        Mode::Ask => |p| p.text_2,
        Mode::ReadOnly => |p| p.text_3,
    };
    tinted(Icon::Shield, icon::SIZE_SM, colour)
}

/// How far the answer of the strip stands above its bottom (issue #547): the middle of its last line,
/// in `last`, on the middle line of the field beside it, which stands at the bottom.
fn glance_lift(last: typo::Level) -> f32 {
    let field = typo::line_height(typo::body()) + style::INPUT_PADDING.top + style::INPUT_PADDING.bottom;
    ((field - typo::line_height(last)) / 2.0).max(0.0)
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use iced::Size;
    use torro_gui::source::Source;

    use super::*;
    use crate::backend::Backend;
    use crate::demo;
    use crate::launch::Launch;

    /// A demo window started with `words` (`--demo` added), after the core answered.
    fn launched(words: &[&str]) -> App {
        let all: Vec<String> = ["--demo"].iter().chain(words).map(|word| word.to_string()).collect();
        let launch = Launch::parse(&all).expect("valid parameters");
        let backend = Backend::Demo(Arc::new(demo::Demo::new(chrono::Utc::now(), demo::Setup::default())));
        let mut app = App::new(backend, Source::from_args(vec!["--demo".to_string()]), launch).0;
        let _ = app.update(Message::CoreReady);
        app
    }

    /// Issue #604: the expanded sidebar is dragged inside its limits, its rows cut their titles at the
    /// width dragged, the drawer keeps `size::sidebar()`, and the window builds while a drag runs.
    #[test]
    fn the_sidebar_is_dragged_and_its_rows_follow() {
        use torro_gui::split::SplitEvent;
        let mut app = launched(&[]);
        let _ = app.update(Message::Resized(Size::new(1400.0, 900.0)));
        let _ = app.update(Message::StoredWidths(std::collections::HashMap::from([("sidebar".to_string(), 320.0)])));
        assert_eq!((app.sidebar_room(), app.sidebar_shown()), (320.0, 320.0));
        let _ = app.update(Message::SidebarWidth(SplitEvent::Grab));
        let _ = app.update(Message::SidebarWidth(SplitEvent::Drag(9999.0)));
        let _ = app.view();
        let _ = app.update(Message::SidebarWidth(SplitEvent::Release));
        assert_eq!(app.sidebar_room(), 2.0 * size::sidebar(), "at most twice the default");
        assert!(row_title_room(app.sidebar_shown()) > row_title_room(size::sidebar()), "titles get the room");
        let _ = app.update(Message::Resized(Size::new(800.0, 700.0)));
        assert_eq!(app.sidebar_shown(), size::sidebar(), "the drawer keeps its width");
        let _ = app.view();
        let _ = app.update(Message::Resized(Size::new(1400.0, 900.0)));
        let _ = app.update(Message::SidebarWidth(SplitEvent::Reset));
        assert_eq!(app.sidebar_room(), size::sidebar());
    }

    /// Issue #547: "Stop" builds in every class, and the strip lifts the answer's last
    /// line onto the middle line of its field – a line of meta text a little more than one of body.
    #[test]
    fn send_and_the_strip_line_up() {
        for class in [SizeClass::Wide, SizeClass::Medium, SizeClass::Narrow, SizeClass::Mini, SizeClass::Strip] {
            drop(stop_button(class, false));
            drop(stop_button(class, true));
        }
        assert_eq!(glance_lift(typo::body()), style::INPUT_PADDING.top);
        assert!(glance_lift(typo::meta()) >= glance_lift(typo::body()));
        let mut app = launched(&[]);
        let _ = app.update(Message::Resized(Size::new(1200.0, 200.0)));
        let _ = app.view();
    }

    /// Issue #459: the main window and a chat window show the shell with its top row – panel button
    /// (not in a chat window) and the settings in one row – in every layout; the glance
    /// of a tile keeps the band.
    #[test]
    fn the_window_has_the_top_row_where_it_shows_the_shell() {
        for words in [&[][..], &["--chat", "new"][..]] {
            let mut app = launched(words);
            for size in [Size::new(1600.0, 1000.0), Size::new(800.0, 600.0), Size::new(480.0, 900.0)] {
                let _ = app.update(Message::Resized(size));
                assert!(app.has_top_row(), "{words:?} {size:?}");
                let _ = app.view();
                let _ = app.update(Message::ToggleSettings);
                let _ = app.view();
                let _ = app.update(Message::ToggleSettings);
            }
            for size in [Size::new(240.0, 160.0), Size::new(1200.0, 200.0)] {
                let _ = app.update(Message::Resized(size));
                assert!(!app.has_top_row(), "{words:?} {size:?}: a glance has no top row");
                let _ = app.view();
            }
        }
    }
}
