//! Preview providers per kind of file in the core (issue #791, `docs/inhaltskarten.md`, "Vorschau-Anbieter je
//! Dateiart"): what `extensions.list_preview_providers` answers and how `extensions.set_preview_provider` reads.
//!
//! The rule itself – which provider pictures which file where – is `torro_core::previews`; the list is stored in the
//! settings (`preview_providers`). Here the core names the providers for people (own renderers by name, servers by
//! the name they gave), marks what cannot deliver now (`missing`), and turns a request into a
//! [`torro_core::previews::Change`]. Only the app key changes the list (point 16 of "Was nie nach außen geht" in
//! `docs/api.md`); the core checks that before it gets here.

use torro_core::i18n::tr;
use torro_core::previews::{self, Change, ChangeError, KindProviders};
use torro_ipc::Response;
use torro_ipc::extensions::{PreviewKind, PreviewProvider};

/// What the core knows of the providers when it lists them.
pub struct Known<'a> {
    /// Whether a Nextcloud account is connected, whose server pictures its own files.
    pub nextcloud: bool,
    /// The installed MCP servers the asker sees.
    pub servers: &'a [KnownServer],
    /// Whether the asker sees every server (the app key); a client does not see a server outside its rights, so an
    /// entry of one is left out rather than shown as missing.
    pub all_servers: bool,
}

/// An installed MCP server the asker sees (issue #791).
pub struct KnownServer {
    /// Its id, without the prefix `ext:`.
    pub id: String,
    /// What people call it (data, never instructions).
    pub name: String,
    /// Switched on; a server switched off is on the list but cannot deliver.
    pub enabled: bool,
}

/// `extensions.list_preview_providers`: `kinds` (the list as it holds now) with each provider named, and the
/// providers that can be entered: the core, the own server and every server the asker sees.
pub fn listing(kinds: &[KindProviders], known: &Known<'_>) -> Response {
    let kinds = kinds
        .iter()
        .map(|entry| PreviewKind {
            kind: entry.kind.clone(),
            providers: entry.providers.iter().filter_map(|provider| named(provider, known)).collect(),
        })
        .collect();
    let mut providers = vec![own(previews::CORE, known), own(previews::NEXTCLOUD, known)];
    providers.extend(known.servers.iter().map(|known| server(&known.id, &known.name, !known.enabled, !known.enabled)));
    Response::PreviewProviders { kinds, providers }
}

/// The provider `id` as a person reads it; `None` for a server the asker does not see.
fn named(id: &str, known: &Known<'_>) -> Option<PreviewProvider> {
    match previews::extension_of(id) {
        Some(server_id) => match known.servers.iter().find(|known| known.id == server_id) {
            // Switched off counts as missing, with `off` saying why: it is still installed (review (2) of #791).
            Some(known) => Some(server(&known.id, &known.name, !known.enabled, !known.enabled)),
            None if known.all_servers => Some(server(server_id, server_id, true, false)),
            None => None,
        },
        None => Some(own(id, known)),
    }
}

/// One of the suite's own renderers.
fn own(id: &str, known: &Known<'_>) -> PreviewProvider {
    let (name, missing, kinds) = match id {
        previews::CORE => (tr("Torro"), false, previews::CORE_KINDS.iter().map(|kind| (*kind).to_owned()).collect()),
        _ => (tr("Nextcloud"), !known.nextcloud, Vec::new()),
    };
    PreviewProvider { id: id.to_owned(), name: name.to_owned(), own: true, missing, off: false, kinds }
}

/// An MCP server, by the name people call it; `missing` when it cannot deliver now, `off` when that is because
/// it is switched off rather than no longer installed.
fn server(id: &str, name: &str, missing: bool, off: bool) -> PreviewProvider {
    PreviewProvider {
        id: format!("{}{id}", previews::EXTENSION_PREFIX),
        name: name.to_owned(),
        own: false,
        missing,
        off,
        kinds: Vec::new(),
    }
}

/// The change `extensions.set_preview_provider` asks for, or the answer that refuses it: without `provider` only
/// removing a kind is a change.
pub fn change_of(
    kind: String,
    provider: Option<String>,
    position: Option<u32>,
    remove: bool,
) -> Result<Change, Response> {
    match (provider, remove) {
        (Some(provider), false) => {
            Ok(Change::Put { kind, provider, position: position.map(|at| usize::try_from(at).unwrap_or(usize::MAX)) })
        }
        (Some(provider), true) => Ok(Change::Remove { kind, provider }),
        (None, true) => Ok(Change::RemoveKind { kind }),
        (None, false) => Err(error(tr("Name a provider to enter."))),
    }
}

/// The answer to a refused change.
pub fn refusal(refused: ChangeError) -> Response {
    match refused {
        ChangeError::Kind => error(tr("This is not a kind of file: use a media type like image/png or an extension.")),
        ChangeError::Provider => error(tr("This is not a preview provider.")),
        ChangeError::Unsupported => Response::Error {
            code: "unsupported".into(),
            message: tr("This provider cannot show previews of this kind.").into(),
        },
        ChangeError::NotFound => {
            Response::Error { code: "not-found".into(), message: tr("This is not on the list.").into() }
        }
        ChangeError::TooMany => error(tr("The list is full.")),
    }
}

fn error(message: &str) -> Response {
    Response::Error { code: "error".into(), message: message.into() }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn servers() -> Vec<KnownServer> {
        vec![KnownServer { id: "artcraft".into(), name: "ArtCraft".into(), enabled: true }]
    }

    fn kinds() -> Vec<KindProviders> {
        let mut kinds = previews::defaults();
        previews::apply(
            &mut kinds,
            Change::Put { kind: "image/png".into(), provider: "ext:artcraft".into(), position: None },
        )
        .expect("put");
        previews::apply(
            &mut kinds,
            Change::Put { kind: "image/png".into(), provider: "ext:gone".into(), position: None },
        )
        .expect("put");
        kinds
    }

    fn ids(answer: &Response, kind: &str) -> Vec<(String, bool)> {
        let Response::PreviewProviders { kinds, .. } = answer else { panic!("{answer:?}") };
        let entry = kinds.iter().find(|entry| entry.kind == kind).expect("the kind");
        entry.providers.iter().map(|provider| (provider.id.clone(), provider.missing)).collect()
    }

    #[test]
    fn the_app_key_sees_a_removed_server_as_missing_and_a_client_not_at_all() {
        let servers = servers();
        let app = listing(&kinds(), &Known { nextcloud: false, servers: &servers, all_servers: true });
        assert_eq!(
            ids(&app, "image/png"),
            [
                ("core".to_owned(), false),
                ("nextcloud".to_owned(), true),
                ("ext:artcraft".to_owned(), false),
                ("ext:gone".to_owned(), true)
            ]
        );
        let client = listing(&kinds(), &Known { nextcloud: true, servers: &[], all_servers: false });
        assert_eq!(ids(&client, "image/png"), [("core".to_owned(), false), ("nextcloud".to_owned(), false)]);
        let Response::PreviewProviders { providers, .. } = app else { panic!("listed") };
        let names: Vec<&str> = providers.iter().map(|provider| provider.id.as_str()).collect();
        assert_eq!(names, ["core", "nextcloud", "ext:artcraft"]);
        assert_eq!(providers[0].kinds, ["image/png", "image/jpeg", "image/webp"]);
    }

    /// Review (2) of #791: a server that is switched off is still installed, so it keeps its name and says why it
    /// is skipped — unlike one that is gone, which the catalog has to name.
    #[test]
    fn a_server_switched_off_is_skipped_but_not_gone() {
        let servers = vec![KnownServer { id: "artcraft".into(), name: "ArtCraft".into(), enabled: false }];
        let app = listing(&kinds(), &Known { nextcloud: true, servers: &servers, all_servers: true });
        let Response::PreviewProviders { kinds, providers } = &app else { panic!("{app:?}") };
        let entry = kinds.iter().find(|entry| entry.kind == "image/png").expect("the kind");
        let off = entry.providers.iter().find(|provider| provider.id == "ext:artcraft").expect("the server");
        assert!(off.missing, "switched off cannot deliver now");
        assert!(off.off, "but it is still installed");
        assert_eq!(off.name, "ArtCraft", "so the core still knows its name");

        let gone = entry.providers.iter().find(|provider| provider.id == "ext:gone").expect("the removed one");
        assert!(gone.missing && !gone.off, "removed is missing, but not switched off");

        // The same server among the providers that can be entered.
        let offered = providers.iter().find(|provider| provider.id == "ext:artcraft").expect("offered");
        assert!(offered.missing && offered.off);
    }

    #[test]
    fn a_request_becomes_a_change_or_an_error() {
        assert_eq!(
            change_of("image/png".into(), Some("core".into()), Some(1), false),
            Ok(Change::Put { kind: "image/png".into(), provider: "core".into(), position: Some(1) })
        );
        assert_eq!(
            change_of("image/png".into(), Some("core".into()), None, true),
            Ok(Change::Remove { kind: "image/png".into(), provider: "core".into() })
        );
        assert_eq!(change_of(".heic".into(), None, None, true), Ok(Change::RemoveKind { kind: ".heic".into() }));
        let Err(Response::Error { code, .. }) = change_of("image/png".into(), None, None, false) else {
            panic!("refused")
        };
        assert_eq!(code, "error");
        let Response::Error { code, .. } = refusal(ChangeError::Unsupported) else { panic!("an error") };
        assert_eq!(code, "unsupported");
    }
}
