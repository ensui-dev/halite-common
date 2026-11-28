//! Shared web interface pieces for Halite apps.
//!
//! Components are plain functions returning [`Markup`]; Maud escapes every value
//! interpolated into them, so text from users can't inject HTML.

pub use maud::{DOCTYPE, Markup, html};

/// The page frame every Halite app uses: document head and a `#content` region.
///
/// htmx, the stylesheet and navigation arrive in story E4-S1; this is the skeleton
/// apps build on.
#[must_use]
pub fn layout(app: &str, title: &str, content: &Markup) -> Markup {
    html! {
        (DOCTYPE)
        html lang="en" {
            head {
                meta charset="utf-8";
                meta name="viewport" content="width=device-width, initial-scale=1";
                title { (title) " · " (app) }
            }
            body {
                main #content { (content) }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layout_puts_title_and_content_in_place() {
        let page = layout("Halite CI/CD", "Projects", &html! { p { "hello" } }).into_string();
        assert!(page.starts_with("<!DOCTYPE html>"));
        assert!(page.contains("<title>Projects · Halite CI/CD</title>"));
        assert!(page.contains(r#"<main id="content"><p>hello</p></main>"#));
    }

    #[test]
    fn layout_escapes_text() {
        let page = layout("<app>", "<script>alert(1)</script>", &html! {}).into_string();
        assert!(!page.contains("<script>"));
        assert!(page.contains("&lt;script&gt;alert(1)&lt;/script&gt;"));
    }
}
