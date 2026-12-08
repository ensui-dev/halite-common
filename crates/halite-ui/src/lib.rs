//! Shared web interface for Halite apps (Maud + htmx): the page frames, components,
//! streamed page holes and the embedded static files. Moved here from Halite Deploy (then Halite CI/CD) for
//! Halite ID; each app supplies its name, navigation and signed-in user as data.
//!
//! - Every page links the hashed stylesheet; signed-in pages also load htmx and its
//!   preload and server-sent-events extensions from this origin.
//! - htmx is configured not to evaluate code (`allowEval`, `allowScriptTags` off), to
//!   talk only to this origin, not to keep pages in its history cache (they may hold
//!   private data) and not to inject its own inline styles (the CSP forbids them).
//! - `hx-boost` turns links and forms into in-page requests: no full reloads, and the
//!   same pages still work without JavaScript.
//! - htmx requests carry the session's CSRF token in `X-CSRF-Token`.
//! - Components escape every value (Maud does by default); [`icon::svg`] takes only
//!   `&'static` markup.

use axum::extract::FromRequestParts;
use axum::http::request::Parts;
pub use maud::{DOCTYPE, Markup, PreEscaped, html};

pub mod assets;
pub mod stream;
pub mod web;

use assets::{HL_FILL, HL_NAV, HTMX, HTMX_PRELOAD, HTMX_SSE, STYLESHEET};

/// htmx's configuration (read from a meta tag, so no inline script is needed).
/// `responseHandling` swaps error answers too: the apps answer a refused form with a page
/// saying why (400, 403, 409…), and htmx 2's default drops 4xx/5xx bodies, which made
/// such clicks look ignored. 204 still swaps nothing.
pub const HTMX_CONFIG: &str = r#"{"allowEval":false,"allowScriptTags":false,"selfRequestsOnly":true,"historyCacheSize":0,"includeIndicatorStyles":false,"defaultSwapStyle":"innerHTML","scrollIntoViewOnBoost":false,"responseHandling":[{"code":"204","swap":false},{"code":"[23]..","swap":true},{"code":"[45]..","swap":true,"error":true}]}"#;

/// A QR code of `text` as inline SVG (dark modules on a white quiet zone), for pairing
/// authenticator apps. Empty if the text is too long for a QR code.
#[must_use]
pub fn qr(text: &str) -> Markup {
    let Ok(code) = qrcode::QrCode::new(text.as_bytes()) else { return html! {} };
    let svg =
        code.render::<qrcode::render::svg::Color<'_>>().min_dimensions(200, 200).quiet_zone(true).build();
    let start = svg.find("<svg").unwrap_or(0);
    html! { div.qr role="img" aria-label="QR code for the authenticator app" { (maud::PreEscaped(&svg[start..])) } }
}

/// Line icons (24×24, drawn with `currentColor`), inlined so no extra requests are made.
pub mod icon {
    /// Overview: four tiles.
    pub const OVERVIEW: &str = r#"<rect x="3.5" y="3.5" width="7" height="7" rx="1.5"/><rect x="13.5" y="3.5" width="7" height="7" rx="1.5"/><rect x="3.5" y="13.5" width="7" height="7" rx="1.5"/><rect x="13.5" y="13.5" width="7" height="7" rx="1.5"/>"#;
    /// Projects: a package.
    pub const PROJECTS: &str =
        r#"<path d="M12 3 20 7.5v9L12 21l-8-4.5v-9z"/><path d="m4 7.5 8 4.5 8-4.5M12 12v9"/>"#;
    /// Servers: two stacked units.
    pub const SERVERS: &str = r#"<rect x="3.5" y="4" width="17" height="6.5" rx="1.5"/><rect x="3.5" y="13.5" width="17" height="6.5" rx="1.5"/><path d="M7.5 7.25h.01M7.5 16.75h.01"/>"#;
    /// History: a clock turning back.
    pub const HISTORY: &str =
        r#"<path d="M3.5 12a8.5 8.5 0 1 0 2.5-6"/><path d="M3.5 4v4h4"/><path d="M12 7.5V12l3 2"/>"#;
    /// Audit log: a shield with a check.
    pub const AUDIT: &str = r#"<path d="M12 3 19.5 6v5.5c0 4.5-3.2 8.2-7.5 9.5-4.3-1.3-7.5-5-7.5-9.5V6z"/><path d="m8.75 12 2.25 2.25 4.25-4.5"/>"#;
    /// Users: two people.
    pub const USERS: &str = r#"<circle cx="9" cy="8" r="3.5"/><path d="M2.5 20c.6-3.6 3.2-5.5 6.5-5.5s5.9 1.9 6.5 5.5"/><path d="M15.5 4.8a3.5 3.5 0 0 1 0 6.4M18 14.8c2 .8 3.2 2.6 3.5 5.2"/>"#;
    /// Your account: one person.
    pub const ACCOUNT: &str =
        r#"<circle cx="12" cy="8" r="4"/><path d="M4.5 20.5c.8-4 3.8-6.2 7.5-6.2s6.7 2.2 7.5 6.2"/>"#;
    /// Sign out: a door with an arrow.
    pub const SIGN_OUT: &str = r#"<path d="M14 4h4.5A1.5 1.5 0 0 1 20 5.5v13a1.5 1.5 0 0 1-1.5 1.5H14"/><path d="M10 8l-4 4 4 4M6 12h10"/>"#;
    /// Collapse or expand the side strip: a panel.
    pub const PANEL: &str = r#"<rect x="3.5" y="4" width="17" height="16" rx="2"/><path d="M9.5 4v16"/>"#;
    /// Open the menu on phones: three bars.
    pub const MENU: &str = r#"<path d="M4 7h16M4 12h16M4 17h16"/>"#;

    /// An icon as inline SVG, hidden from screen readers (the text label names it). Takes
    /// only `&'static` markup: it is inserted unescaped, so request data can never reach it.
    #[must_use]
    pub fn svg(paths: &'static str) -> maud::Markup {
        maud::html! {
            svg.icon viewBox="0 0 24 24" width="20" height="20" fill="none" stroke="currentColor"
                stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true" focusable="false" {
                (maud::PreEscaped(paths))
            }
        }
    }
}

/// The brand mark: an isometric salt crystal (halite forms cubes).
fn mark() -> Markup {
    html! {
        svg.mark viewBox="0 0 32 32" width="26" height="26" aria-hidden="true" focusable="false" {
            path.mark-top d="M16 3 28 9.5 16 16 4 9.5z" {}
            path.mark-left d="M4 9.5 16 16v13L4 22.5z" {}
            path.mark-right d="M28 9.5 16 16v13l12-6.5z" {}
        }
    }
}

/// What an htmx request says about itself (headers htmx sends).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct HxRequest {
    /// The request was made by htmx.
    pub htmx: bool,
    /// It came from a boosted link or form.
    pub boosted: bool,
    /// The id of the element it will update, if any.
    pub target: Option<String>,
}

impl<S: Sync> FromRequestParts<S> for HxRequest {
    type Rejection = std::convert::Infallible;

    #[allow(clippy::unused_async_trait_impl)] // axum's trait asks for a future
    async fn from_request_parts(parts: &mut Parts, _: &S) -> Result<Self, Self::Rejection> {
        let header = |name: &str| parts.headers.get(name).and_then(|v| v.to_str().ok());
        Ok(Self {
            htmx: header("hx-request") == Some("true"),
            boosted: header("hx-boosted") == Some("true"),
            target: header("hx-target").map(|t| t.chars().take(100).collect()),
        })
    }
}

fn head(app: &str, title: &str, scripts: bool) -> Markup {
    html! {
        head {
            meta charset="utf-8";
            meta name="viewport" content="width=device-width, initial-scale=1";
            meta name="color-scheme" content="light dark";
            title { (title) " · " (app) }
            link rel="stylesheet" href=(STYLESHEET.path);
            @if scripts {
                meta name="htmx-config" content=(HTMX_CONFIG);
                // Not deferred: it must be defined before streamed holes arrive.
                script src=(HL_FILL.path) {}
                // Not deferred: applies the remembered menu state before the page paints.
                script src=(HL_NAV.path) {}
                script src=(HTMX.path) defer {}
                script src=(HTMX_PRELOAD.path) defer {}
                script src=(HTMX_SSE.path) defer {}
            }
        }
    }
}

/// A page for people who aren't signed in (sign-in, setup, errors): no scripts.
#[must_use]
pub fn public_page(app: &str, title: &str, content: &Markup) -> Markup {
    html! {
        (DOCTYPE)
        html lang="en" {
            (head(app, title, false))
            body { main #content { (content) } }
        }
    }
}

/// One entry of the side navigation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NavItem<'a> {
    /// Where it goes.
    pub href: &'a str,
    /// Its label (also the tooltip when the strip is collapsed).
    pub label: &'a str,
    /// Its icon (one of [`icon`]'s, or another `&'static` SVG body).
    pub icon: &'static str,
    /// Whether it's the current page.
    pub current: bool,
}

/// What the frame of a signed-in page shows: the app, its navigation, who's signed in.
#[derive(Debug, Clone, Copy)]
pub struct Shell<'a> {
    /// The app's name, in the top bar and the title.
    pub app: &'a str,
    /// The main entries.
    pub nav: &'a [NavItem<'a>],
    /// Administration entries, shown as a separate group (empty for non-admins).
    pub admin_nav: &'a [NavItem<'a>],
    /// The signed-in user's login.
    pub login: &'a str,
    /// Their role, shown beside the login.
    pub role: &'a str,
    /// Where "your account" is, and whether it's the current page.
    pub account: NavItem<'a>,
    /// The session's CSRF token (forms and htmx requests send it back).
    pub csrf: &'a str,
}

fn nav_link(item: &NavItem<'_>) -> Markup {
    html! {
        li { a href=(item.href) preload aria-current=[item.current.then_some("page")] title=(item.label) { (icon::svg(item.icon)) span.label { (item.label) } } }
    }
}

/// A page for a signed-in user: top bar, collapsible side strip, sign-out, htmx.
#[must_use]
pub fn app_page(shell: &Shell<'_>, title: &str, content: &Markup) -> Markup {
    let csrf_header = format!(r#"{{"X-CSRF-Token":"{}"}}"#, shell.csrf);
    html! {
        (DOCTYPE)
        html lang="en" {
            (head(shell.app, title, true))
            body.app hx-boost="true" hx-ext="preload" hx-headers=(csrf_header) {
                a.skip href="#content" { "Skip to content" }
                header.bar {
                    button #hl-menu.icon-button type="button" aria-controls="hl-rail" aria-expanded="false" aria-label="Open the menu" title="Menu" {
                        (icon::svg(icon::MENU))
                    }
                    a.brand href="/" preload { (mark()) span { (shell.app) } }
                    div.who {
                        a.account href=(shell.account.href) preload aria-current=[shell.account.current.then_some("page")] title=(shell.account.label) {
                            (icon::svg(icon::ACCOUNT))
                            span.login { (shell.login) }
                            span.role { (shell.role) }
                        }
                        form method="post" action="/logout" {
                            input type="hidden" name="_csrf" value=(shell.csrf);
                            button.icon-button type="submit" aria-label="Sign out" title="Sign out" { (icon::svg(icon::SIGN_OUT)) }
                        }
                    }
                }
                nav #hl-rail.rail aria-label="Main" {
                    ul { @for item in shell.nav { (nav_link(item)) } }
                    @if !shell.admin_nav.is_empty() {
                        ul.admin aria-label="Administration" { @for item in shell.admin_nav { (nav_link(item)) } }
                    }
                    button #hl-rail-toggle.rail-toggle type="button" aria-controls="hl-rail" aria-expanded="true" aria-label="Collapse the menu" title="Collapse the menu" {
                        (icon::svg(icon::PANEL)) span.label { "Collapse" }
                    }
                }
                div.rail-backdrop aria-hidden="true" {}
                main #content { (content) }
                div #toasts aria-live="polite" {}
                (PreEscaped(stream::MARKER))
            }
        }
    }
}

/// A placeholder for a slow part of a page. Streamed pages fill it in the same response
/// (see [`stream`]); with `lazy` (in-page navigation) it loads its content from
/// `/fragments/<id>` as soon as it's on screen.
#[must_use]
pub fn hole(id: &str, skeleton: &Markup, lazy: bool) -> Markup {
    html! {
        @if lazy {
            div id=(id) .hole aria-busy="true" hx-get=(format!("/fragments/{id}")) hx-trigger="load" hx-swap="innerHTML" { (skeleton) }
        } @else {
            div id=(id) .hole aria-busy="true" { (skeleton) }
        }
    }
}

/// Grey placeholder lines while something loads.
#[must_use]
pub fn skeleton(lines: usize) -> Markup {
    html! { div.skeleton aria-hidden="true" { @for _ in 0..lines { span {} } } }
}

/// How a status should look.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    /// Healthy, succeeded, online.
    Good,
    /// Running, starting, needs attention.
    Warn,
    /// Failed, broken, offline.
    Bad,
    /// Neutral information.
    Neutral,
}

/// A small status label.
#[must_use]
pub fn badge(tone: Tone, text: &str) -> Markup {
    let class = match tone {
        Tone::Good => "badge good",
        Tone::Warn => "badge warn",
        Tone::Bad => "badge bad",
        Tone::Neutral => "badge",
    };
    html! { span class=(class) { (text) } }
}

/// A titled box.
#[must_use]
pub fn card(title: &str, body: &Markup) -> Markup {
    html! { section.card { h2 { (title) } (body) } }
}

/// A table with a header row; `rows` are already-rendered cells.
#[must_use]
pub fn table(headers: &[&str], rows: &[Vec<Markup>]) -> Markup {
    html! {
        div.table-wrap {
            table {
                thead { tr { @for h in headers { th scope="col" { (h) } } } }
                tbody { @for row in rows { tr { @for cell in row { td { (cell) } } } } }
            }
        }
    }
}

/// What to show when a list is empty.
#[must_use]
pub fn empty(text: &str) -> Markup {
    html! { p.empty { (text) } }
}

/// "5 min ago"-style time, with the exact time on hover.
#[must_use]
pub fn ago(unix: Option<i64>, now: i64) -> Markup {
    let Some(t) = unix else { return html! { span.muted { "never" } } };
    let secs = now.saturating_sub(t).max(0);
    let text = match secs {
        0..60 => format!("{secs} s ago"),
        60..3600 => format!("{} min ago", secs / 60),
        3600..86_400 => format!("{} h ago", secs / 3600),
        86_400..172_800 => "yesterday".to_owned(),
        _ => format!("{} days ago", secs / 86_400),
    };
    html! { time datetime=(t.to_string()) title=(format!("Unix time {t}")) { (text) } }
}

#[cfg(test)]
mod tests {

    #[test]
    fn htmx_swaps_error_answers() {
        // Refused forms answer 4xx with a page saying why; htmx must show it.
        assert!(super::HTMX_CONFIG.contains(r#"{"code":"[45]..","swap":true,"error":true}"#));
        assert!(super::HTMX_CONFIG.contains(r#"{"code":"204","swap":false}"#));
    }

    use super::*;

    fn shell<'a>(nav: &'a [NavItem<'a>], admin: &'a [NavItem<'a>]) -> Shell<'a> {
        Shell {
            app: "Halite Test",
            nav,
            admin_nav: admin,
            login: "lee-m",
            role: "admin",
            account: NavItem { href: "/account", label: "Your account", icon: icon::ACCOUNT, current: false },
            csrf: "abc123",
        }
    }

    #[test]
    fn app_pages_load_htmx_safely_and_send_the_csrf_token() {
        let nav = [NavItem { href: "/", label: "Overview", icon: icon::OVERVIEW, current: true }];
        let page = app_page(&shell(&nav, &[]), "Overview", &html! { p { "hi" } }).into_string();
        assert!(page.contains("<title>Overview · Halite Test</title>"));
        assert!(page.contains(&format!(r#"<script src="{}" defer></script>"#, HTMX.path)));
        assert!(
            page.contains(&format!(r#"<script src="{}"></script>"#, HL_NAV.path)),
            "nav script loads before paint"
        );
        assert!(page.contains(r#"name="htmx-config""#) && page.contains("&quot;allowEval&quot;:false"));
        assert!(page.contains(r#"hx-headers="{&quot;X-CSRF-Token&quot;:&quot;abc123&quot;}""#));
        assert!(page.contains(r#"href="/" preload aria-current="page""#));
        assert!(!page.contains("Administration"), "no admin group without admin entries");
        assert!(!page.contains("<script>") && !page.contains("style="), "nothing the CSP would block");
    }

    #[test]
    fn admin_entries_form_their_own_group() {
        let nav = [NavItem { href: "/", label: "Overview", icon: icon::OVERVIEW, current: false }];
        let admin = [NavItem { href: "/users", label: "Users", icon: icon::USERS, current: true }];
        let page = app_page(&shell(&nav, &admin), "Users", &html! {}).into_string();
        assert!(page.contains(r#"<ul class="admin" aria-label="Administration">"#));
        assert!(page.contains(r#"href="/users" preload aria-current="page""#));
    }

    #[test]
    fn public_pages_have_no_scripts() {
        let page = public_page("Halite Test", "Sign in", &html! { p { "hi" } }).into_string();
        assert!(page.contains("<title>Sign in · Halite Test</title>") && !page.contains("<script"));
    }

    #[test]
    fn qr_is_inline_svg_without_styles_or_scripts() {
        let m = qr("otpauth://totp/Halite:lee-m?secret=ABCDEFGHIJKLMNOP&issuer=Halite").into_string();
        assert!(
            m.starts_with(r#"<div class="qr""#)
                && m.contains("<svg")
                && !m.contains("style=")
                && !m.contains("<?xml")
        );
    }

    #[test]
    fn times_read_as_ago() {
        assert_eq!(
            ago(Some(100), 130).into_string(),
            r#"<time datetime="100" title="Unix time 100">30 s ago</time>"#
        );
        assert!(ago(None, 0).into_string().contains("never"));
        assert!(ago(Some(0), 90_000).into_string().contains(">yesterday<"), "not \"1 days ago\"");
        assert!(ago(Some(0), 172_800).into_string().contains(">2 days ago<"));
    }
}
