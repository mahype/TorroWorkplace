//! Signing a mail account in again (issue #1030): the words of a failing sign-in, as the mail window's bar,
//! the account menu, the sidebar and the account's page say them, and the form "Sign in again" (draft 5), which
//! "Change password" of an account's page uses too.
//!
//! The form sends the unchanged `accounts.connect_mail` (`ConnectCalDav` for a CalDAV account's "Change
//! password"), as the add-account dialog does: the core checks the servers and stores the password, the
//! account with its mail and settings stays. The password lives only in the form, as a [`Secret`], and is
//! cleared with every answer but the question about a certificate, which takes the form's place in the same
//! dialog ([`wizard::Certificates`]).

use chrono::{DateTime, Utc};
use iced::widget::text::Wrapping;
use iced::widget::{Space, checkbox, column, row, text, text_input};
use iced::{Alignment, Element, Fill, Theme};
use torro_core::account::Secret;
use torro_core::i18n::{tr, trf};
use torro_gui::datetime;
use torro_gui::dialog::frame as dialog_frame;
use torro_gui::theme::{self, palette, size, space};
use torro_gui::widgets;
use torro_gui::{style, typo};
use torro_ipc::{AccountInfo, Request, Response, SignInKind, SignInProblem};

use super::wizard;
use crate::parts::{dialog, field};

// ----- The words of a failing sign-in ----------------------------------------------------------------------

/// What fails at the sign-in of `account`'s mail, if anything does ([`torro_ipc::ServiceState::sign_in`]).
pub fn problem_of(account: &AccountInfo) -> Option<&SignInProblem> {
    account.mail.as_ref()?.mail.sign_in.as_ref()
}

/// Whether a person can mend `kind` by typing the password ("Sign in again"): a refused or a missing
/// password. An unreadable one is in the keychain already; only "Retry" helps there (decision of Sven).
pub fn signs_in_again(kind: SignInKind) -> bool {
    matches!(kind, SignInKind::Refused | SignInKind::Missing)
}

/// The title of the bar for one account: "Sign-in to {address} refused" and the like.
pub fn title(kind: SignInKind, address: &str) -> String {
    let text = match kind {
        SignInKind::Refused => "Sign-in to {address} refused",
        SignInKind::Unreadable => "Password for {address} can't be read",
        SignInKind::Missing => "No password saved for {address}",
    };
    trf(text, &[("address", &address)])
}

/// The sentence under the title: why no mail arrives and what helps. For an unreadable password it names
/// what the system asks: "Always Allow" on macOS, "Unlock" elsewhere.
pub fn explanation(kind: SignInKind) -> &'static str {
    match kind {
        SignInKind::Refused => {
            tr("The mail server no longer accepts the saved password, so no new mail arrives. Usually the password \
             was changed or an app password was revoked.")
        }
        SignInKind::Missing => tr("This device has no password for the account, so no new mail arrives."),
        SignInKind::Unreadable if cfg!(target_os = "macos") => {
            tr("Torro Workplace can't get the password from the keychain right now, so no new mail arrives. Click \
             “Retry” and choose “Always Allow” when macOS asks.")
        }
        SignInKind::Unreadable => {
            tr("Torro Workplace can't get the password from the keychain right now, so no new mail arrives. Click \
             “Retry” and choose “Unlock” when the system asks.")
        }
    }
}

/// The short state of the account menu, the sidebar and the account lists: "Sign-in refused".
pub fn short(kind: SignInKind) -> &'static str {
    match kind {
        SignInKind::Refused => tr("Sign-in refused"),
        SignInKind::Unreadable => tr("Password can't be read"),
        SignInKind::Missing => tr("No password saved"),
    }
}

/// The short state with the time it began: "Sign-in refused · since 08:12".
pub fn short_since(problem: &SignInProblem, now: DateTime<Utc>) -> String {
    trf("{status} · since {time}", &[("status", &short(problem.kind)), ("time", &clock(problem.since, now))])
}

/// The note of the bar for several accounts while one of them cannot read its password: what to choose
/// when the system asks.
pub fn keychain_note() -> &'static str {
    if cfg!(target_os = "macos") {
        tr("If macOS asks about the keychain, choose “Always Allow”.")
    } else {
        tr("If the system asks about the keychain, choose “Unlock”.")
    }
}

/// The quiet line of times under the sentence (draft 2): "Since 08:12 · last fetched 08:05"; while a retry
/// is `trying` what it waits for ("Checking the connection", "Waiting for macOS to ask"); after a retry that
/// failed when it was tried ("Tried again at 12:41: refused again · last fetched 08:05"). Without a fetch
/// that ever worked the second part is left out.
pub fn meta(problem: &SignInProblem, last_sync: Option<DateTime<Utc>>, trying: bool, now: DateTime<Utc>) -> String {
    if trying {
        return match problem.kind {
            SignInKind::Unreadable | SignInKind::Missing if cfg!(target_os = "macos") => {
                tr("Waiting for macOS to ask").to_string()
            }
            SignInKind::Unreadable | SignInKind::Missing => tr("Waiting for the system to ask").to_string(),
            SignInKind::Refused => tr("Checking the connection").to_string(),
        };
    }
    let first = match problem.last_attempt {
        Some(at) => {
            let text = match problem.kind {
                SignInKind::Refused => "Tried again at {time}: refused again",
                SignInKind::Unreadable => "Tried again at {time}: password still can't be read",
                SignInKind::Missing => "Tried again at {time}: still no password saved",
            };
            trf(text, &[("time", &clock(at, now))])
        }
        None => trf("Since {time}", &[("time", &clock(problem.since, now))]),
    };
    match last_sync {
        Some(at) => format!("{first} · {}", trf("last fetched {last}", &[("last", &clock(at, now))])),
        None => first,
    }
}

/// What a person reads about the answer to "Retry" (`accounts.retry_mail_sign_in`) where the account's line
/// of times does not say it: the core's words for a server that could not be reached, a changed certificate,
/// a keychain the person did not open, a try already on its way or an account gone, and why no answer came.
/// `None` for a retry that worked (the next list shows it) and for `auth`: the core answers it only when the
/// account's problem shows the try (refused again, still unreadable: "Tried again at"; or another problem).
pub fn retry_notice(answer: &Result<Response, String>) -> Option<String> {
    match answer {
        Ok(Response::Ok) => None,
        Ok(Response::Error { code, .. }) if code == "auth" => None,
        Ok(Response::Error { message, .. }) | Err(message) => Some(message.clone()),
        Ok(_) => Some(tr("Torro Workplace did not answer as expected. Try again.").to_string()),
    }
}

/// "Sign-in failing for 1 account", "Sign-in failing for 2 accounts": the account field's second line.
pub fn failing_count(count: usize) -> String {
    match count {
        1 => tr("Sign-in failing for 1 account").to_string(),
        n => trf("Sign-in failing for {count} accounts", &[("count", &n)]),
    }
}

/// `at` as a person reads it in a line of times: `08:12` today, else when it was (`Yesterday 08:12`,
/// `5 Oct`), in local time.
pub fn clock(at: DateTime<Utc>, now: DateTime<Utc>) -> String {
    let (local, today) = (datetime::to_local(at), datetime::to_local(now));
    match local.date() == today.date() {
        true => datetime::format_time(local.time()),
        false => datetime::format_moment(at, now),
    }
}

// ----- The form "Sign in again" ----------------------------------------------------------------------------

/// The id of the form's password field, for the caller to focus it when the dialog opens.
pub const FIELD: &str = "torro-sign-in-password";

/// What the form is opened for: "Sign in again" from a failing sign-in, or "Change password" on an account's
/// page. The fields are the same; the title, the sentence and the primary button differ.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Purpose {
    SignInAgain,
    #[default]
    ChangePassword,
}

/// The password, whether it shows, what went wrong and whether the request is on its way.
#[derive(Debug, Default)]
pub struct SignInForm {
    pub(super) password: Secret,
    pub(super) show: bool,
    pub(super) error: Option<String>,
    pub(super) sending: bool,
    /// The certificates trusted in this dialog and the one it asks about (task M11.4).
    pub(super) certificates: wizard::Certificates,
}

/// What a click or a key in the form says; the caller maps it to its own message.
#[derive(Debug, Clone)]
pub enum Event {
    Edited(Secret),
    Show(bool),
    Submit,
    Close,
    /// "Back" from the question about a certificate to the form.
    CertificateBack,
}

impl SignInForm {
    /// Whether the request is on its way: the field is locked and the button waits.
    pub fn sending(&self) -> bool {
        self.sending
    }

    /// Whether "Sign in" can go: a password is there and nothing is on its way.
    pub fn can_send(&self) -> bool {
        !self.sending && !self.password.is_blank()
    }

    /// Takes an [`Event`] that changes the form itself: the typed password (it clears an error), "Show
    /// password", "Back" from the certificate. `Submit` and `Close` are the caller's ([`SignInForm::submit`]).
    pub fn update(&mut self, event: &Event) {
        match event {
            Event::Edited(password) => {
                if !self.sending {
                    self.password = password.clone();
                    self.error = None;
                }
            }
            Event::Show(show) => self.show = *show,
            Event::CertificateBack => {
                if !self.sending {
                    self.certificates.dismiss();
                    self.password = Secret::default();
                }
            }
            Event::Submit | Event::Close => {}
        }
    }

    /// "Sign in": the request that signs `account` in again with the typed password, `None` while there is
    /// none or a request is on its way. On the question about a certificate it trusts that one first, and
    /// every certificate trusted in the dialog goes along. A mail account's request gets a copy, which
    /// [`SignInForm::answered`] clears with every answer but the question about a certificate; a CalDAV
    /// account's takes the password, so the form keeps none.
    pub fn submit(&mut self, account: &AccountInfo) -> Option<Request> {
        if !self.can_send() {
            return None;
        }
        self.certificates.trust();
        let password = match account.mail {
            Some(_) => self.password.clone(),
            None => std::mem::take(&mut self.password),
        };
        let request = super::password_request(account, password, self.certificates.trusted())?;
        self.sending = true;
        self.error = None;
        Some(request)
    }

    /// The answer to the form's request: `true` when the account is signed in again (the dialog closes and
    /// takes the password with it). A question about a certificate takes the form's place; an error stands
    /// under the field and the typed value stays (draft 5), so a typo is fixed without typing it all again.
    /// A refusal (code `auth`) says so in the form's own words, any other error in the core's.
    pub fn answered(&mut self, result: &Result<Response, String>) -> bool {
        self.sending = false;
        if self.certificates.ask(result) {
            return false;
        }
        self.error = match result {
            Ok(Response::Connected { .. } | Response::MailConnected { .. }) => {
                self.password = Secret::default();
                return true;
            }
            Ok(Response::Error { code, .. }) if code == "auth" => {
                Some(tr("The server refused this password. Check it and try again.").to_string())
            }
            Ok(Response::Error { message, .. }) | Err(message) => Some(message.clone()),
            Ok(_) => Some(tr("Torro Workplace did not answer as expected. Try again.").to_string()),
        };
        false
    }

    /// The form's error under the field, if there is one.
    pub fn error(&self) -> Option<&str> {
        self.error.as_deref()
    }
}

/// Who signs in where: the user name and the server of a mail account (its IMAP server) or of a CalDAV
/// account; `None` for any other account.
pub fn user_and_server(account: &AccountInfo) -> Option<(String, String)> {
    if let Some(mail) = &account.mail {
        return Some((super::login_name(account, mail), mail.imap.host.clone()));
    }
    let (server, login) = super::caldav_connection(account)?;
    Some((login.to_string(), server.to_string()))
}

/// The dialog of the form (draft 5) over the whole window: the title, the sentence, the quiet line "User …
/// · Server …", the masked field "Password" over its whole width with the help under it, "Show password",
/// and the foot – at the left why "Sign in" cannot go yet, at the right "Cancel" and the primary button.
/// While the request is out the field is locked and the button says "Signing in". An error stands under
/// the field in `error_text`, the field's frame in `error`, the typed value stays. A question about a
/// certificate takes the form's place in the same dialog. A click next to it cancels.
pub fn view<'a>(form: &'a SignInForm, account: &'a AccountInfo, purpose: Purpose) -> Element<'a, Event> {
    if let Some(asked) = form.certificates.shown() {
        return super::certificate_dialog(
            asked,
            account,
            form.sending,
            Event::Submit,
            Event::CertificateBack,
            Event::Close,
        );
    }
    let (title, sentence, action) = match purpose {
        Purpose::SignInAgain => (
            tr("Sign in again"),
            trf(
                "Enter the password for {address}. The account stays, with all its mail and settings.",
                &[("address", &account.label)],
            ),
            tr("Sign in"),
        ),
        Purpose::ChangePassword => (
            tr("Change password"),
            trf("Enter the new password for {account}.", &[("account", &account.label)]),
            tr("Change password"),
        ),
    };
    let mut head = column![
        typo::text(typo::title(), title),
        typo::text(typo::body(), sentence).style(theme::text_2).wrapping(Wrapping::WordOrGlyph),
    ]
    .spacing(space::xs());
    if let Some((user, server)) = user_and_server(account) {
        let line = trf("User {login} · Server {server}", &[("login", &user), ("server", &server)]);
        head = head.push(typo::text(typo::meta(), line).style(theme::text_3).wrapping(Wrapping::WordOrGlyph));
    }
    let failed = form.error.is_some();
    let mut input = field("", form.password.expose()).id(FIELD).secure(!form.show).style(move |t: &Theme, status| {
        let normal = style::text_input(t, status);
        match failed {
            true => text_input::Style { border: normal.border.color(palette(t).error), ..normal },
            false => normal,
        }
    });
    if !form.sending {
        input = input.on_input(|password| Event::Edited(Secret::new(password))).on_submit(Event::Submit);
    }
    let mut password = column![
        typo::text(typo::caption(), tr("Password")).style(theme::text_2),
        input,
        typo::text(typo::meta(), tr("If your provider uses app passwords, enter the app password here."))
            .style(theme::text_2),
    ]
    .spacing(space::xs());
    if let Some(error) = &form.error {
        password = password.push(
            typo::text(typo::meta(), error.as_str())
                .style(|t: &Theme| text::Style { color: Some(palette(t).error_text) })
                .wrapping(Wrapping::WordOrGlyph),
        );
    }
    let show = checkbox(form.show)
        .label(tr("Show password"))
        .size(style::CHECK_SIZE)
        .text_size(typo::body().size)
        .text_line_height(typo::body().line_height)
        .font(typo::body().font)
        .spacing(space::s())
        .style(|t: &Theme, status| style::checkbox(palette(t).text_2)(t, status))
        .on_toggle(Event::Show);
    let body = column![password, show].spacing(space::l());
    let reason: Element<'a, Event> = match form.can_send() || form.sending {
        true => Space::new().width(Fill).into(),
        false => typo::text(typo::meta(), tr("Enter the password first."))
            .style(theme::text_3)
            .width(Fill)
            .wrapping(Wrapping::WordOrGlyph)
            .into(),
    };
    let primary = match form.sending {
        true => widgets::busy_button(tr("Signing in"), style::button::primary),
        // It stays pressable while the field is empty; the reason at the left says why nothing happens.
        false => widgets::text_button(None, action, style::button::primary, Some(Event::Submit)),
    };
    let foot =
        row![reason, widgets::text_button(None, tr("Cancel"), style::button::secondary, Some(Event::Close)), primary,]
            .spacing(space::s())
            .align_y(Alignment::Center);
    dialog(dialog_frame(head, body, foot, space::l()), size::form_max().min(widgets::DIALOG_WIDTH), Event::Close)
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeDelta;
    use torro_ipc::ServiceState;

    fn problem(kind: SignInKind, now: DateTime<Utc>) -> SignInProblem {
        SignInProblem { kind, since: now - TimeDelta::minutes(30), last_attempt: None }
    }

    /// The demo's first mail account with `problem` on its mail.
    fn account(problem: Option<SignInProblem>) -> AccountInfo {
        let mut data = super::super::demo::demo_data();
        data.accounts.retain(|account| account.kind == "mail");
        let mut account = data.accounts.remove(0);
        if let Some(mail) = account.mail.as_mut() {
            mail.mail = ServiceState { sign_in: problem, ..mail.mail.clone() };
        }
        account
    }

    #[test]
    fn each_kind_has_its_words_and_only_a_refused_or_missing_password_is_typed_again() {
        let address = "anna@firma.de";
        assert_eq!(title(SignInKind::Refused, address), trf("Sign-in to {address} refused", &[("address", &address)]));
        assert_eq!(
            title(SignInKind::Unreadable, address),
            trf("Password for {address} can't be read", &[("address", &address)])
        );
        assert_eq!(
            title(SignInKind::Missing, address),
            trf("No password saved for {address}", &[("address", &address)])
        );
        assert!(signs_in_again(SignInKind::Refused) && signs_in_again(SignInKind::Missing));
        assert!(!signs_in_again(SignInKind::Unreadable), "no password field for an unreadable password");
        assert_eq!(short(SignInKind::Refused), tr("Sign-in refused"));
        assert_eq!(failing_count(1), tr("Sign-in failing for 1 account"));
        assert_eq!(failing_count(2), trf("Sign-in failing for {count} accounts", &[("count", &2)]));
    }

    #[test]
    fn the_line_of_times_says_since_when_what_a_retry_waits_for_and_when_it_failed() {
        let now = Utc::now();
        let mut refused = problem(SignInKind::Refused, now);
        let fetched = Some(now - TimeDelta::minutes(40));
        let since = trf("Since {time}", &[("time", &clock(refused.since, now))]);
        let last = trf("last fetched {last}", &[("last", &clock(now - TimeDelta::minutes(40), now))]);
        assert_eq!(meta(&refused, fetched, false, now), format!("{since} · {last}"));
        assert_eq!(meta(&refused, None, false, now), since, "no fetch that worked: no second part");
        assert_eq!(meta(&refused, fetched, true, now), tr("Checking the connection"));
        refused.last_attempt = Some(now);
        let again = trf("Tried again at {time}: refused again", &[("time", &clock(now, now))]);
        assert_eq!(meta(&refused, fetched, false, now), format!("{again} · {last}"));
        let unreadable = problem(SignInKind::Unreadable, now);
        let waiting = if cfg!(target_os = "macos") {
            tr("Waiting for macOS to ask")
        } else {
            tr("Waiting for the system to ask")
        };
        assert_eq!(meta(&unreadable, fetched, true, now), waiting);
    }

    #[test]
    fn the_form_signs_in_with_the_same_servers_and_says_a_refusal_in_its_own_words() {
        let account = account(Some(problem(SignInKind::Refused, Utc::now())));
        let mut form = SignInForm::default();
        assert!(form.submit(&account).is_none(), "no password yet");
        form.update(&Event::Edited(Secret::new("  ")));
        assert!(form.submit(&account).is_none(), "blank");
        form.update(&Event::Edited(Secret::new("new-secret")));
        let Some(Request::ConnectMail { address, imap, password, .. }) = form.submit(&account) else {
            panic!("expected ConnectMail");
        };
        let mail = account.mail.as_ref().expect("a mail account");
        assert_eq!((address.as_str(), &imap, password.expose()), (mail.address.as_str(), &mail.imap, "new-secret"));
        assert!(form.sending() && form.submit(&account).is_none(), "once while it is on its way");
        form.update(&Event::Edited(Secret::new("other")));
        assert_eq!(form.password.expose(), "new-secret", "the field is locked while sending");

        let refused = Response::Error { code: "auth".into(), message: "The IMAP server refused the password.".into() };
        assert!(!form.answered(&Ok(refused)));
        assert_eq!(form.error(), Some(tr("The server refused this password. Check it and try again.")));
        assert!(form.password.expose() == "new-secret" && !form.sending(), "the typed value stays, the form waits");
        let _ = view(&form, &account, Purpose::SignInAgain);

        form.update(&Event::Edited(Secret::new("right")));
        assert!(form.error().is_none(), "an edit clears the error");
        assert!(form.submit(&account).is_some());
        let keychain = "The password could not be saved in the keychain.";
        assert!(!form.answered(&Ok(Response::Error { code: "error".into(), message: keychain.into() })));
        assert_eq!(form.error(), Some(keychain), "the core's own words for any other error");
        form.update(&Event::Edited(Secret::new("right")));
        assert!(form.submit(&account).is_some());
        let connected = Response::MailConnected {
            account: account.clone(),
            calendars: false,
            tasks: false,
            open_roles: Vec::new(),
        };
        assert!(form.answered(&Ok(connected)), "signed in: the dialog closes");
    }

    #[test]
    fn the_form_builds_in_every_state() {
        let account = account(None);
        let mut form = SignInForm::default();
        for purpose in [Purpose::SignInAgain, Purpose::ChangePassword] {
            let _ = view(&form, &account, purpose);
        }
        form.update(&Event::Show(true));
        form.update(&Event::Edited(Secret::new("secret")));
        let _ = form.submit(&account);
        let _ = view(&form, &account, Purpose::SignInAgain);
        assert!(!format!("{form:?}").contains("secret\""), "the password never shows in a log");
    }
}
