//! A release as Markdown, for previews.

use std::fmt::Write;

use crate::model::{Category, Entry, Release};

fn line(e: &Entry) -> String {
    let mut s = String::from("- ");
    if e.breaking {
        s.push_str("**Breaking** ");
    }
    if let Some(area) = &e.area {
        let _ = write!(s, "{area}: ");
    }
    s.push_str(&e.text);
    if let Some(pr) = e.links.pr {
        let _ = write!(s, " (#{pr})");
    }
    s
}

/// The release as Markdown: its heading, highlights, then each category's entries, then
/// the changes held to sort.
#[must_use]
pub fn markdown(r: &Release) -> String {
    let mut out = format!("## {}", r.version);
    if let Some(date) = &r.date {
        let _ = write!(out, " ({date})");
    }
    out.push('\n');
    if !r.highlights.is_empty() {
        out.push('\n');
        for h in &r.highlights {
            let _ = writeln!(out, "> {h}");
        }
    }
    for c in Category::ALL {
        let entries: Vec<&Entry> = r.entries.iter().filter(|e| e.category == Some(c)).collect();
        if !entries.is_empty() {
            let _ = writeln!(out, "\n### {}", c.heading());
            for e in entries {
                let _ = writeln!(out, "{}", line(e));
            }
        }
    }
    let held: Vec<&Entry> = r.entries.iter().filter(|e| e.category.is_none()).collect();
    if !held.is_empty() {
        let _ = writeln!(out, "\n### To sort (left out of the release until they have a category)");
        for e in held {
            let _ = writeln!(out, "{}", line(e));
        }
    }
    if r.entries.is_empty() {
        out.push_str("\nNo changes.\n");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Links, Source};

    #[test]
    fn renders_by_category() {
        let e = |category, breaking, area: Option<&str>, text: &str, pr| Entry {
            category,
            breaking,
            area: area.map(str::to_owned),
            text: text.into(),
            original: text.into(),
            source: Source::Commit,
            links: Links { pr, ..Links::default() },
        };
        let r = Release {
            format: 1,
            version: "v1.5.0".into(),
            date: Some("2026-12-07".into()),
            previous: None,
            suggested: None,
            highlights: vec!["Invite your club.".into()],
            entries: vec![
                e(Some(Category::Removed), true, Some("Api"), "Drop v1 tokens", Some(42)),
                e(Some(Category::Added), false, None, "Club invitations", None),
                e(None, false, None, "Tidy", None),
            ],
            rules: None,
        };
        assert_eq!(
            markdown(&r),
            "## v1.5.0 (2026-12-07)\n\n> Invite your club.\n\n### Added\n- Club invitations\n\n### Removed\n- **Breaking** Api: Drop v1 tokens (#42)\n\n### To sort (left out of the release until they have a category)\n- Tidy\n"
        );
    }
}
