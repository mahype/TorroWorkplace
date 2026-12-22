//! The header of an app's settings in a narrow window, laid out as the window shows it (issue #1054). A test binary of
//! its own: it switches the design of the whole process, which the crate's other tests measure with.

use std::sync::Arc;

use iced::Element;
use iced_test::selector::Candidate;
use torro_core::AppId;
use torro_core::i18n::tr;
use torro_gui::icon::Icon;
use torro_gui::layout::SizeClass;
use torro_gui::shell;
use torro_ipc::Request;
use torro_settings_ui::demo::Demo;
use torro_settings_ui::host::{ACCOUNTS, Message, SUITE_SECTIONS};
use torro_settings_ui::{Frame, Host, Page, Section};

/// The narrow window of an app with its settings open: the top row at `zoom` with the settings button, the header of
/// `page` in it.
fn narrow_window<'a>(host: &'a Host, page: Page<'a, Message>, width: f32, zoom: f32) -> Element<'a, Message> {
    let Frame { header, body, .. } = host.view_in(SizeClass::Narrow, width, page, |m| m);
    let top = shell::TopRow::new(zoom, Message::Close)
        .title(AppId::CALENDAR)
        .sidebar("Show sidebar", Message::Close)
        .settings(Message::Close)
        .settings_open(true);
    shell::shell(SizeClass::Narrow, iced::widget::space(), header, body, None).top_row(top).into()
}

/// The words the top row shows of `name`, each line with where it ends below: in the window of
/// [`narrow_window`], laid out with the app's fonts.
fn lines_of(name: &str, view: Element<'_, Message>, width: f32, row: f32) -> Vec<String> {
    let mut ui = iced_test::Simulator::with_size(torro_gui::settings(), iced::Size::new(width, 700.0), view);
    let mut lines = Vec::new();
    let _ = ui.find(|candidate: Candidate<'_>| -> Option<()> {
        if let Candidate::Text { content, bounds, .. } = candidate {
            let part = content.trim_end_matches('…');
            if bounds.y < row && !part.is_empty() && name.contains(part) {
                assert!(bounds.y >= 0.0 && bounds.y + bounds.height <= row, "{content}: {bounds:?}");
                lines.push(content.to_string());
            }
        }
        None
    });
    lines
}

/// Every name a section of an app's settings has is whole in a narrow window, in the standard and in Comfort: on
/// one line, or on two broken between its words – never inside one and never cut (the designer's round 2 of #1063:
/// the rule of the control centre's header holds in the apps' settings too). Then the header takes the zoom of the
/// row it lies in, not the one the settings loaded last (the review of #1063).
#[test]
fn a_narrow_header_never_breaks_a_section_s_name_inside_a_word() {
    let own = ["Calendars", "Reminders", "Night", "Working hours", "Lists"];
    let shared =
        [&SUITE_SECTIONS[..], &[ACCOUNTS], &torro_settings_ui::mail::SECTIONS, &torro_settings_ui::inbox::SECTIONS];
    let names = shared.into_iter().flatten().map(|section| section.label);
    let names: Vec<&str> = own
        .into_iter()
        .chain(names)
        .chain(torro_settings_ui::assistant::SECTIONS.map(|section| section.label))
        .collect();
    let sections = own.map(|label| Section { id: label, icon: Icon::Bell, label }).to_vec();
    let (mut host, _load) = Host::new(Arc::new(Demo::new()), sections, vec![Request::Settings]);
    host.update::<()>(Message::Loaded(Box::default()));
    host.open("Reminders");
    let row = shell::top_row_height(1.0);
    let mut broken = Vec::new();
    for look in ["torro", "comfort"] {
        torro_gui::design::show(torro_gui::design::Folders::default().look(look));
        for width in [480.0, 390.0] {
            for name in names.iter().map(|name| tr(name)) {
                let view =
                    narrow_window(&host, Page::new(iced::widget::space()).sub_page(name, Message::Back), width, 1.0);
                let lines = lines_of(name, view, width, row);
                if lines.join(" ") != name {
                    broken.push(format!("{look} {width}: {name} as {lines:?}"));
                }
            }
        }
    }
    assert!(broken.is_empty(), "{broken:#?}");
    torro_gui::design::show(torro_core::design::Selection::standard());
    assert_eq!(host.data().settings.zoom.factor(), 1.0, "what the settings loaded");
    let name = "Previews of very large files here";
    let shown = |zoom: f32| {
        let width = 390.0 / zoom;
        let view = narrow_window(&host, Page::new(iced::widget::space()).sub_page(name, Message::Back), width, zoom);
        lines_of(name, view, width, shell::top_row_height(zoom)).len()
    };
    assert_eq!((shown(1.0), shown(1.25)), (2, 1), "the window's zoom decides");
}
