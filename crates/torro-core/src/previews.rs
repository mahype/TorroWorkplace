//! Preview providers per kind of file (issue #791, `docs/inhaltskarten.md`, "Vorschau-Anbieter je Dateiart"):
//! which provider gives the picture of a file card.
//!
//! - A kind ([`valid_kind`]) is a media type (`application/pdf`, `image/png`), an extension for files whose type is
//!   not known (`.heic`), or [`ANY`] for every kind without an entry of its own.
//! - Each kind has its providers in order ([`KindProviders`]); the first one that delivers a picture counts
//!   ([`pick`]). Without one, the card shows the symbol of its kind.
//! - Providers are the suite's own renderers ([`CORE`] for PNG, JPEG and WebP, [`NEXTCLOUD`] for the files of the own
//!   server) and connected MCP servers (`ext:<id>`, [`extension_of`]). Own renderers always stand before servers
//!   ([`apply`] keeps them there): a server never overrides one.
//! - A server counts only for a file from the result of one of its own tools in that conversation, never in the chat
//!   with people ([`Context`]): the core never asks it by itself, and an entry only says which kinds it may picture.
//! - Only a person changes the list (`extensions.set_preview_provider`, app key only): an agent could otherwise make
//!   itself the provider of other people's files. The service decides; the windows only ask.

use schemars::JsonSchema;
use serde::{Deserialize, Deserializer, Serialize};

/// The kind that stands for every kind without an entry of its own.
pub const ANY: &str = "*";

/// The core's own renderer: it shrinks pictures it can read itself ([`CORE_KINDS`]).
pub const CORE: &str = "core";

/// The own Nextcloud server: the previews it makes of its own files, for every kind.
pub const NEXTCLOUD: &str = "nextcloud";

/// What the provider id of an MCP server starts with: `ext:<id>`.
pub const EXTENSION_PREFIX: &str = "ext:";

/// The kinds the core's renderer can picture.
pub const CORE_KINDS: [&str; 3] = ["image/png", "image/jpeg", "image/webp"];

/// The most kinds the list keeps; a file edited by hand with more is cut when it is read.
pub const MAX_KINDS: usize = 100;

/// The most providers one kind keeps.
pub const MAX_PROVIDERS: usize = 10;

/// The most characters in the id of an MCP server ([`valid_server_id`]), as `torro_ipc::extensions::MAX_ID_CHARS`.
pub const MAX_SERVER_ID_CHARS: usize = 24;

/// The longest kind: a media type is at most 127 characters for each of its halves (RFC 6838).
const MAX_KIND: usize = 255;

/// The longest extension of a kind, its dot not counted: what the dialog's text names (issue #1054, K4). Kinds stored
/// under the former limit of 15 stay valid, as it only grew.
const MAX_EXTENSION: usize = 16;

/// The providers of one kind, in the order they are asked.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct KindProviders {
    /// The kind: a media type (`image/png`), an extension (`.heic`) or `*` for every other kind.
    pub kind: String,
    /// The providers' ids in order: `core`, `nextcloud` or `ext:<id>`. Empty: the symbol of the kind.
    pub providers: Vec<String>,
}

/// The list as it stands when no person changed it: PNG, JPEG and WebP from the core, then from the own server;
/// every other kind from the own server.
pub fn defaults() -> Vec<KindProviders> {
    let mut kinds: Vec<KindProviders> = CORE_KINDS
        .iter()
        .map(|kind| KindProviders { kind: (*kind).into(), providers: vec![CORE.into(), NEXTCLOUD.into()] })
        .collect();
    kinds.push(KindProviders { kind: ANY.into(), providers: vec![NEXTCLOUD.into()] });
    kinds
}

/// The list that holds now: what a person set (`stored`), else [`defaults`].
pub fn effective(stored: Option<&[KindProviders]>) -> Vec<KindProviders> {
    stored.map_or_else(defaults, <[KindProviders]>::to_vec)
}

/// Whether `kind` is written as a kind: [`ANY`], an extension (`.` and 1 to 16 letters or digits, lower case) or a
/// media type `type/subtype` in lower case without parameters.
pub fn valid_kind(kind: &str) -> bool {
    if kind == ANY {
        return true;
    }
    if let Some(extension) = kind.strip_prefix('.') {
        return extension.len() <= MAX_EXTENSION
            && !extension.is_empty()
            && extension.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit());
    }
    let part = |part: &str| {
        !part.is_empty() && part.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b".+-_".contains(&b))
    };
    kind.len() <= MAX_KIND && kind.split_once('/').is_some_and(|(kind, sub)| part(kind) && part(sub))
}

/// `kind` as the list writes it: trimmed, in lower case, a media type without its parameters
/// (`Image/PNG; q=1` → `image/png`). `None` when it is no kind then ([`valid_kind`]).
pub fn normalized(kind: &str) -> Option<String> {
    let kind = kind.split(';').next().unwrap_or_default().trim().to_ascii_lowercase();
    valid_kind(&kind).then_some(kind)
}

/// Whether `provider` is one of the suite's own renderers.
pub fn is_own(provider: &str) -> bool {
    provider == CORE || provider == NEXTCLOUD
}

/// The id of the MCP server `provider` names (`ext:<id>`), `None` for an own renderer or another text. The id
/// must fit [`valid_server_id`], so a list edited by hand cannot smuggle a made-up name past the reading
/// ([`lenient`]) and show it to the app key as a provider.
pub fn extension_of(provider: &str) -> Option<&str> {
    provider.strip_prefix(EXTENSION_PREFIX).filter(|id| valid_server_id(id))
}

/// Whether `id` can be the id of an MCP server: 1 to [`MAX_SERVER_ID_CHARS`] characters of `a-z`, `0-9` and `-`,
/// starting with a letter. The same rule as `torro_ipc::extensions::valid_id`, which the core cannot reach from
/// here (`torro-ipc` builds on `torro-core`); a test there holds the two together.
pub fn valid_server_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= MAX_SERVER_ID_CHARS
        && id.chars().next().is_some_and(|first| first.is_ascii_lowercase())
        && id.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

/// Whether `provider` can be entered for `kind` at all: the core only for [`CORE_KINDS`], the own server and a
/// server for every kind.
pub fn can_render(provider: &str, kind: &str) -> bool {
    match provider {
        CORE => CORE_KINDS.contains(&kind),
        NEXTCLOUD => true,
        other => extension_of(other).is_some(),
    }
}

/// Where a file card is shown, which decides which providers may be asked.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Context<'a> {
    /// In the chat with people: only own renderers, since no tool of a person called a server there.
    pub people: bool,
    /// The MCP server whose tool gave the file in this conversation of the assistant or a bot; `None` for a file
    /// from anywhere else. Only that server may be asked.
    pub tool_server: Option<&'a str>,
}

/// The providers listed for a file of the media type `media_type` named `name` in `kinds`: the entry of its media
/// type, else of its extension, else of [`ANY`]; none without any of them.
pub fn providers_for<'a>(kinds: &'a [KindProviders], media_type: &str, name: &str) -> &'a [String] {
    let entry = |kind: &str| kinds.iter().find(|entry| entry.kind == kind).map(|entry| entry.providers.as_slice());
    let by_type =
        normalized(media_type).filter(|kind| kind != ANY && !kind.starts_with('.')).and_then(|kind| entry(&kind));
    let by_extension = || {
        let (_, extension) = name.rsplit_once('.')?;
        entry(&normalized(&format!(".{extension}"))?)
    };
    by_type.or_else(by_extension).or_else(|| entry(ANY)).unwrap_or_default()
}

/// The provider that gives the picture of a file of the media type `media_type` named `name` shown in `context`: the
/// first of its kind's providers ([`providers_for`]) that may be asked there and that `delivers`. A server may be
/// asked only for a file of its own tool and never in the chat with people. `None`: the card shows the symbol.
pub fn pick<'a>(
    kinds: &'a [KindProviders],
    media_type: &str,
    name: &str,
    context: Context<'_>,
    delivers: impl Fn(&str) -> bool,
) -> Option<&'a str> {
    providers_for(kinds, media_type, name)
        .iter()
        .map(String::as_str)
        .filter(|provider| match extension_of(provider) {
            Some(id) => !context.people && context.tool_server == Some(id),
            None => is_own(provider),
        })
        .find(|provider| delivers(provider))
}

/// A change of the list, as `extensions.set_preview_provider` asks for it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Change {
    /// Enters `provider` for `kind` at `position` (0 is first; `None` or beyond the end: last), or moves it there
    /// when it is entered already. A kind not on the list yet is added with it.
    Put { kind: String, provider: String, position: Option<usize> },
    /// Takes `provider` off `kind`; the kind stays, without providers it shows the symbol.
    Remove { kind: String, provider: String },
    /// Takes `kind` off the list, so its files follow [`ANY`] again. [`ANY`] itself stays (emptied).
    RemoveKind { kind: String },
}

/// Why a [`Change`] was refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChangeError {
    /// The kind is not written as one ([`valid_kind`]).
    Kind,
    /// The provider is no provider id.
    Provider,
    /// The provider cannot picture this kind ([`can_render`]).
    Unsupported,
    /// The kind or the provider is not on the list.
    NotFound,
    /// More kinds than [`MAX_KINDS`] or providers than [`MAX_PROVIDERS`].
    TooMany,
}

/// Applies `change` to `kinds`. Own renderers always stand before servers afterwards: a server put first lands
/// right after the last own renderer, an own renderer put after a server right before the first one.
pub fn apply(kinds: &mut Vec<KindProviders>, change: Change) -> Result<(), ChangeError> {
    match change {
        Change::Put { kind, provider, position } => {
            let kind = normalized(&kind).ok_or(ChangeError::Kind)?;
            if !is_own(&provider) && extension_of(&provider).is_none() {
                return Err(ChangeError::Provider);
            }
            if !can_render(&provider, &kind) {
                return Err(ChangeError::Unsupported);
            }
            let index = match kinds.iter().position(|entry| entry.kind == kind) {
                Some(index) => index,
                None if kinds.len() >= MAX_KINDS => return Err(ChangeError::TooMany),
                None => {
                    // A new kind goes before `*`, which reads last.
                    let at = kinds.iter().position(|entry| entry.kind == ANY).unwrap_or(kinds.len());
                    kinds.insert(at, KindProviders { kind, providers: Vec::new() });
                    at
                }
            };
            let providers = &mut kinds[index].providers;
            providers.retain(|entered| *entered != provider);
            if providers.len() >= MAX_PROVIDERS {
                return Err(ChangeError::TooMany);
            }
            let own = providers.iter().filter(|entered| is_own(entered)).count();
            let (lowest, highest) = if is_own(&provider) { (0, own) } else { (own, providers.len()) };
            let at = position.unwrap_or(usize::MAX).clamp(lowest, highest);
            providers.insert(at, provider);
            Ok(())
        }
        Change::Remove { kind, provider } => {
            let kind = normalized(&kind).ok_or(ChangeError::Kind)?;
            let entry = kinds.iter_mut().find(|entry| entry.kind == kind).ok_or(ChangeError::NotFound)?;
            let before = entry.providers.len();
            entry.providers.retain(|entered| *entered != provider);
            if entry.providers.len() == before {
                return Err(ChangeError::NotFound);
            }
            Ok(())
        }
        Change::RemoveKind { kind } => {
            let kind = normalized(&kind).ok_or(ChangeError::Kind)?;
            let index = kinds.iter().position(|entry| entry.kind == kind).ok_or(ChangeError::NotFound)?;
            if kind == ANY {
                kinds[index].providers.clear();
            } else {
                kinds.remove(index);
            }
            Ok(())
        }
    }
}

/// Reads the stored list leniently (`preview_providers` of the settings): an entry that does not fit is dropped,
/// a provider the core cannot use for its kind too, own renderers are put before servers, and at most
/// [`MAX_KINDS`] kinds with [`MAX_PROVIDERS`] providers each are kept. A value that is no list reads as `None`
/// (the defaults).
pub fn lenient<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<Vec<KindProviders>>, D::Error> {
    let value = serde_json::Value::deserialize(deserializer)?;
    let Some(entries) = value.as_array() else { return Ok(None) };
    let mut kinds: Vec<KindProviders> = Vec::new();
    for entry in entries {
        let Ok(entry) = serde_json::from_value::<KindProviders>(entry.clone()) else { continue };
        let Some(kind) = normalized(&entry.kind) else { continue };
        if kinds.iter().any(|seen| seen.kind == kind) || kinds.len() >= MAX_KINDS {
            continue;
        }
        let mut providers: Vec<String> = Vec::new();
        for provider in entry.providers {
            if can_render(&provider, &kind) && !providers.contains(&provider) && providers.len() < MAX_PROVIDERS {
                providers.push(provider);
            }
        }
        providers.sort_by_key(|provider| !is_own(provider));
        kinds.push(KindProviders { kind, providers });
    }
    Ok(Some(kinds))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds() -> Vec<KindProviders> {
        defaults()
    }

    fn put(kind: &str, provider: &str, position: Option<usize>) -> Change {
        Change::Put { kind: kind.into(), provider: provider.into(), position }
    }

    fn of<'a>(kinds: &'a [KindProviders], kind: &str) -> Vec<&'a str> {
        kinds
            .iter()
            .find(|entry| entry.kind == kind)
            .map(|entry| entry.providers.iter().map(String::as_str).collect())
            .unwrap_or_default()
    }

    #[test]
    fn kinds_are_media_types_extensions_or_any() {
        for kind in ["*", "image/png", "application/vnd.ms-excel", "image/svg+xml", ".heic", ".7z"] {
            assert!(valid_kind(kind), "{kind}");
        }
        for kind in
            ["", "image", "Image/PNG", "image/", "/png", ".", ".HEIC", ".tar.gz", ".verylongextension1", "a b/c"]
        {
            assert!(!valid_kind(kind), "{kind}");
        }
        assert_eq!(normalized(" Image/PNG; charset=x ").as_deref(), Some("image/png"));
        assert_eq!(normalized(".HEIC").as_deref(), Some(".heic"));
        assert_eq!(normalized("nonsense"), None);
    }

    /// An extension has at most 16 letters or digits after its dot, as the dialog says (issue #1054, K4).
    #[test]
    fn an_extension_has_at_most_sixteen_characters_after_its_dot() {
        let sixteen = format!(".{}", "a1".repeat(8));
        let seventeen = format!("{sixteen}x");
        assert!(valid_kind(&sixteen), "16 after the dot");
        assert!(!valid_kind(&seventeen), "17 after the dot");
        assert_eq!(normalized(&sixteen.to_uppercase()).as_deref(), Some(sixteen.as_str()));
    }

    /// The defaults: pictures from the core, then from the own server; everything else from the own server.
    #[test]
    fn the_core_pictures_its_kinds_and_the_own_server_everything() {
        let kinds = kinds();
        assert_eq!(providers_for(&kinds, "image/png", "a.png"), ["core", "nextcloud"]);
        assert_eq!(providers_for(&kinds, "application/pdf", "a.pdf"), ["nextcloud"]);
        assert_eq!(providers_for(&kinds, "", "a.unknown"), ["nextcloud"]);
        let only_server = |provider: &str| provider == NEXTCLOUD;
        assert_eq!(pick(&kinds, "image/png", "a.png", Context::default(), only_server), Some("nextcloud"));
        assert_eq!(pick(&kinds, "image/png", "a.png", Context::default(), |_| true), Some("core"));
        assert_eq!(pick(&kinds, "application/pdf", "a.pdf", Context::default(), |p| p == CORE), None, "the symbol");
    }

    /// The media type decides; an extension only when the type has no entry, then `*`.
    #[test]
    fn the_media_type_goes_before_the_extension_and_any_comes_last() {
        let mut kinds = kinds();
        apply(&mut kinds, put(".heic", "ext:photos", None)).expect("put");
        apply(&mut kinds, put("image/heic", "nextcloud", None)).expect("put");
        assert_eq!(providers_for(&kinds, "image/heic", "a.heic"), ["nextcloud"]);
        assert_eq!(providers_for(&kinds, "application/octet-stream", "a.HEIC"), ["ext:photos"]);
        apply(&mut kinds, Change::RemoveKind { kind: "*".into() }).expect("emptied");
        assert!(providers_for(&kinds, "application/pdf", "a.pdf").is_empty());
        assert_eq!(kinds.last().map(|entry| entry.kind.as_str()), Some("*"), "any stays, last");
    }

    /// A server only for a file of its own tool and never in the chat with people; an own renderer goes before it.
    #[test]
    fn a_server_pictures_only_what_its_tool_gave_and_never_in_the_chat_with_people() {
        let mut kinds = kinds();
        // A new kind starts with what is put, not with the providers of `*`.
        apply(&mut kinds, put("application/pdf", "ext:artcraft", None)).expect("put");
        assert_eq!(of(&kinds, "application/pdf"), ["ext:artcraft"]);
        apply(&mut kinds, put("application/pdf", "nextcloud", None)).expect("put");
        apply(&mut kinds, put("application/pdf", "ext:artcraft", Some(0))).expect("moved");
        assert_eq!(of(&kinds, "application/pdf"), ["nextcloud", "ext:artcraft"], "after the own renderer");
        let server = |provider: &str| provider.starts_with(EXTENSION_PREFIX);
        let from_tool = Context { people: false, tool_server: Some("artcraft") };
        assert_eq!(pick(&kinds, "application/pdf", "a.pdf", from_tool, server), Some("ext:artcraft"));
        assert_eq!(pick(&kinds, "application/pdf", "a.pdf", Context::default(), server), None, "not its file");
        let other = Context { people: false, tool_server: Some("wordcraft") };
        assert_eq!(pick(&kinds, "application/pdf", "a.pdf", other, server), None, "another server's file");
        let people = Context { people: true, tool_server: Some("artcraft") };
        assert_eq!(pick(&kinds, "application/pdf", "a.pdf", people, server), None, "chat with people");
        assert_eq!(pick(&kinds, "application/pdf", "a.pdf", from_tool, |_| true), Some("nextcloud"));
    }

    #[test]
    fn providers_are_put_moved_and_removed_and_own_ones_stay_first() {
        let mut kinds = kinds();
        apply(&mut kinds, put("image/png", "ext:artcraft", None)).expect("put");
        apply(&mut kinds, put("image/png", "nextcloud", Some(0))).expect("moved");
        assert_eq!(of(&kinds, "image/png"), ["nextcloud", "core", "ext:artcraft"]);
        apply(&mut kinds, put("image/png", "core", Some(9))).expect("moved to the end of the own ones");
        assert_eq!(of(&kinds, "image/png"), ["nextcloud", "core", "ext:artcraft"]);
        apply(&mut kinds, Change::Remove { kind: "image/png".into(), provider: "core".into() }).expect("removed");
        assert_eq!(of(&kinds, "image/png"), ["nextcloud", "ext:artcraft"]);
        assert_eq!(
            apply(&mut kinds, Change::Remove { kind: "image/png".into(), provider: "core".into() }),
            Err(ChangeError::NotFound)
        );
        apply(&mut kinds, Change::RemoveKind { kind: "image/png".into() }).expect("kind removed");
        assert!(of(&kinds, "image/png").is_empty());
        assert_eq!(providers_for(&kinds, "image/png", "a.png"), ["nextcloud"], "follows * again");
    }

    #[test]
    fn what_cannot_be_entered_is_refused() {
        let mut kinds = kinds();
        assert_eq!(apply(&mut kinds, put("application/pdf", "core", None)), Err(ChangeError::Unsupported));
        assert_eq!(apply(&mut kinds, put("not a kind", "nextcloud", None)), Err(ChangeError::Kind));
        assert_eq!(apply(&mut kinds, put("image/png", "someone", None)), Err(ChangeError::Provider));
        assert_eq!(apply(&mut kinds, put("image/png", "ext:", None)), Err(ChangeError::Provider));
        assert_eq!(apply(&mut kinds, Change::RemoveKind { kind: "text/plain".into() }), Err(ChangeError::NotFound));
        for n in 0..MAX_PROVIDERS - 2 {
            apply(&mut kinds, put("image/png", &format!("ext:s{n}"), None)).expect("room");
        }
        assert_eq!(apply(&mut kinds, put("image/png", "ext:one-more", None)), Err(ChangeError::TooMany));
        let before = kinds.clone();
        assert_eq!(apply(&mut kinds, put("image/png", "ext:s0", Some(2))), Ok(()), "moving needs no room");
        assert_eq!(kinds.len(), before.len());
    }

    /// A list edited by hand: what does not fit is dropped, own renderers are put first, no list is the defaults.
    #[test]
    fn a_stored_list_is_read_leniently() {
        #[derive(Deserialize)]
        struct Holder {
            #[serde(default, deserialize_with = "lenient")]
            previews: Option<Vec<KindProviders>>,
        }
        let read = |json: &str| serde_json::from_str::<Holder>(json).expect("reads").previews;
        assert_eq!(read("{}"), None);
        assert_eq!(read(r#"{"previews": 5}"#), None);
        let json = r#"{"previews": [
            {"kind": "Image/PNG", "providers": ["ext:a", "core", "core", "bogus", "nextcloud"]},
            {"kind": "image/png", "providers": ["nextcloud"]},
            {"kind": "application/pdf", "providers": ["core", "nextcloud"]},
            {"kind": "no kind", "providers": []},
            7
        ]}"#;
        let kinds = read(json).expect("a list");
        assert_eq!(kinds.len(), 2);
        assert_eq!(of(&kinds, "image/png"), ["core", "nextcloud", "ext:a"]);
        assert_eq!(of(&kinds, "application/pdf"), ["nextcloud"]);
    }

    /// Review of #791: the list keeps at most [`MAX_KINDS`] kinds, both when a person adds one and when a file
    /// edited by hand is read.
    #[test]
    fn the_list_keeps_at_most_a_hundred_kinds() {
        let mut kinds = kinds();
        let room = MAX_KINDS - kinds.len();
        for n in 0..room {
            apply(&mut kinds, put(&format!(".k{n}"), "nextcloud", None)).expect("room");
        }
        assert_eq!(kinds.len(), MAX_KINDS);
        assert_eq!(apply(&mut kinds, put(".onemore", "nextcloud", None)), Err(ChangeError::TooMany));
        // The limit counts kinds: one already on the list takes another provider although the list is full.
        apply(&mut kinds, put(".k1", "ext:other", None)).expect("no new kind");
        // Whatever the list holds, the core still draws only its own kinds; that is no question of room.
        assert_eq!(apply(&mut kinds, put(".k0", "core", None)), Err(ChangeError::Unsupported), "core has its kinds");
        apply(&mut kinds, Change::RemoveKind { kind: ".k0".into() }).expect("remove");
        apply(&mut kinds, put(".onemore", "nextcloud", None)).expect("room again");

        #[derive(Deserialize)]
        struct Holder {
            #[serde(default, deserialize_with = "lenient")]
            previews: Option<Vec<KindProviders>>,
        }
        let entries: Vec<String> =
            (0..MAX_KINDS + 20).map(|n| format!(r#"{{"kind": ".r{n}", "providers": ["nextcloud"]}}"#)).collect();
        let json = format!(r#"{{"previews": [{}]}}"#, entries.join(","));
        let read = serde_json::from_str::<Holder>(&json).expect("reads").previews.expect("a list");
        assert_eq!(read.len(), MAX_KINDS, "a file edited by hand is cut when it is read");
    }

    /// Review (2) of #791: a server id written by hand must pass the same rule as an installed server
    /// ([`valid_server_id`]), or the app key reads a made-up text as the name of a provider.
    #[test]
    fn a_server_id_written_by_hand_follows_the_rule_of_an_installed_one() {
        #[derive(Deserialize)]
        struct Holder {
            #[serde(default, deserialize_with = "lenient")]
            previews: Option<Vec<KindProviders>>,
        }
        let read = |json: &str| serde_json::from_str::<Holder>(json).expect("reads").previews;
        let long = "a".repeat(MAX_SERVER_ID_CHARS + 1);
        let json = format!(
            r#"{{"previews": [{{"kind": "image/png", "providers":
                ["ext:good", "ext:Upper", "ext:1first", "ext:with space", "ext:under_score", "ext:", "ext:{long}"]}}]}}"#
        );
        let kinds = read(&json).expect("a list");
        assert_eq!(of(&kinds, "image/png"), ["ext:good"], "only an id an installed server could have");

        assert!(valid_server_id("good") && valid_server_id("art-craft") && valid_server_id("a1"));
        assert!(!valid_server_id("") && !valid_server_id("1first") && !valid_server_id("-first"));
        assert!(!valid_server_id("Upper") && !valid_server_id("under_score") && !valid_server_id(&long));
        assert_eq!(extension_of("ext:Upper"), None, "no id for a text that is no id");
        assert_eq!(extension_of("ext:good"), Some("good"));
    }
}
