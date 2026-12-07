//! Sources other than commit messages: a `CHANGELOG.md` in Keep a Changelog's format, and
//! change files (`.changes/*.md`).

use crate::model::{Category, Entry, Links, Source};
use crate::rules::{Rules, Unmatched, clean};

fn version_key(v: &str) -> String {
    v.trim().trim_start_matches(['v', 'V']).to_lowercase()
}

/// The entries of one version's section of a `CHANGELOG.md` (`## [1.5.0] - 2026-12-07`, or
/// `## [Unreleased]`), by its `### Added`-style headings. Headings that aren't a category
/// list under Other; `**Breaking**` at the start of an item marks it breaking.
#[must_use]
pub fn changelog_md(text: &str, version: &str, rules: &Rules) -> Vec<Entry> {
    let wanted = version_key(version);
    let mut entries = Vec::new();
    let mut in_version = false;
    let mut category = Category::Other;
    let mut item: Option<String> = None;
    let flush = |item: &mut Option<String>, category: Category, entries: &mut Vec<Entry>| {
        if let Some(line) = item.take() {
            entries.push(md_entry(&line, category, rules));
        }
    };
    for line in text.lines() {
        if let Some(heading) = line.strip_prefix("## ") {
            flush(&mut item, category, &mut entries);
            let name = heading.trim().trim_start_matches('[');
            let name = name.split([']', ' ']).next().unwrap_or("");
            in_version = version_key(name) == wanted;
            category = Category::Other;
        } else if !in_version {
        } else if let Some(heading) = line.strip_prefix("### ") {
            flush(&mut item, category, &mut entries);
            category = Category::parse(heading).unwrap_or(Category::Other);
        } else if let Some(rest) = line.strip_prefix("- ").or_else(|| line.strip_prefix("* ")) {
            flush(&mut item, category, &mut entries);
            item = Some(rest.trim().to_owned());
        } else if let Some(open) = item.as_mut().filter(|_| line.starts_with("  ") && !line.trim().is_empty())
        {
            open.push(' ');
            open.push_str(line.trim());
        } else if line.trim().is_empty() {
            flush(&mut item, category, &mut entries);
        }
    }
    flush(&mut item, category, &mut entries);
    entries
}

fn strip_breaking(line: &str) -> (bool, &str) {
    for marker in ["**Breaking**", "**BREAKING**", "BREAKING:", "Breaking:"] {
        if let Some(rest) = line.strip_prefix(marker) {
            return (true, rest.trim_start_matches([':', ' ', '·', '-']).trim_start());
        }
    }
    (false, line)
}

fn md_entry(line: &str, category: Category, rules: &Rules) -> Entry {
    let (breaking, rest) = strip_breaking(line);
    let (text, pr) = clean(rest);
    Entry {
        category: Some(category),
        breaking,
        area: None,
        text,
        original: line.to_owned(),
        source: Source::ChangelogMd,
        links: Links { pr, tickets: rules.tickets(line), commit: None },
    }
}

/// What a change file holds: an entry, a highlight, or nothing (left out).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChangeFile {
    /// A change.
    Entry(Entry),
    /// A highlight for the release (`highlight: true`).
    Highlight(String),
    /// Left out (`category: drop`) or hidden as unmatched.
    Nothing,
}

/// A change file problem, with the file's name.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{file}: {message}")]
pub struct ChangeFileError {
    /// The file.
    pub file: String,
    /// What's wrong.
    pub message: String,
}

/// Reads a change file: optional `key: value` lines (`category`, `area`, `breaking`, `pr`,
/// `refs`, `highlight`), a blank line, then the text. Without those lines, the whole file is
/// the text and the project's `unmatched` setting decides.
///
/// # Errors
/// An unknown key or category, or no text.
pub fn change_file(name: &str, text: &str, rules: &Rules) -> Result<ChangeFile, ChangeFileError> {
    let err = |message: String| ChangeFileError { file: name.to_owned(), message };
    let text = text.replace("\r\n", "\n");
    let (header, body) = match text.split_once("\n\n") {
        Some((h, b)) if h.lines().all(is_header) => (h, b),
        _ if text.lines().all(|l| is_header(l) || l.trim().is_empty()) && !text.trim().is_empty() => {
            return Err(err("there's no text after the settings".into()));
        }
        _ => ("", text.as_str()),
    };
    let body = body.split_whitespace().collect::<Vec<_>>().join(" ");
    if body.is_empty() {
        return Err(err("there's no text".into()));
    }
    let mut category = None;
    let mut dropped = false;
    let mut entry_links = Links { tickets: rules.tickets(&body), ..Links::default() };
    let (mut area, mut breaking, mut highlight) = (None, false, false);
    for line in header.lines() {
        let (key, value) = line.split_once(':').unwrap_or((line, ""));
        let value = value.trim();
        match key.trim().to_lowercase().as_str() {
            "category" if value.eq_ignore_ascii_case("drop") => dropped = true,
            "category" => {
                category =
                    Some(Category::parse(value).ok_or_else(|| err(format!("unknown category {value:?}")))?);
            }
            "area" => area = rules.area(value),
            "breaking" => breaking = matches!(value.to_lowercase().as_str(), "true" | "yes"),
            "highlight" => highlight = matches!(value.to_lowercase().as_str(), "true" | "yes"),
            "pr" => {
                let n = value
                    .trim_start_matches('#')
                    .parse()
                    .map_err(|_| err(format!("pr {value:?} isn't a number")))?;
                entry_links.pr = Some(n);
            }
            "refs" => {
                for t in value.split(',').map(str::trim).filter(|t| !t.is_empty()) {
                    if !entry_links.tickets.iter().any(|x| x == t) {
                        entry_links.tickets.push(t.to_owned());
                    }
                }
            }
            other => return Err(err(format!("unknown setting {other:?}"))),
        }
    }
    if dropped {
        return Ok(ChangeFile::Nothing);
    }
    if highlight {
        return Ok(ChangeFile::Highlight(body));
    }
    let category = match (category, rules.unmatched) {
        (Some(c), _) => Some(c),
        (None, Unmatched::Hide) => return Ok(ChangeFile::Nothing),
        (None, Unmatched::Other) => Some(Category::Other),
        (None, Unmatched::Hold) => None,
    };
    let (text, pr) = clean(&body);
    Ok(ChangeFile::Entry(Entry {
        category,
        breaking,
        area,
        text,
        original: body,
        source: Source::ChangeFile,
        links: Links { pr: entry_links.pr.or(pr), ..entry_links },
    }))
}

fn is_header(line: &str) -> bool {
    line.split_once(':').is_some_and(|(k, _)| {
        matches!(
            k.trim().to_lowercase().as_str(),
            "category" | "area" | "breaking" | "pr" | "refs" | "highlight"
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const CHANGELOG: &str = "# Changelog

## [Unreleased]
### Added
- Something coming

## [1.5.0] - 2026-12-07
### Added
- Club invitations (#40)
- **Breaking** · New config format,
  read from /etc
### Fixed
* Sign-in loop
### Notes
- Thanks

## [1.4.2] - 2026-11-30
### Fixed
- Older fix
";

    #[test]
    fn reads_one_version_of_a_changelog() {
        let r = Rules::default();
        let e = changelog_md(CHANGELOG, "v1.5.0", &r);
        let read: Vec<(Option<Category>, bool, &str)> =
            e.iter().map(|e| (e.category, e.breaking, e.text.as_str())).collect();
        assert_eq!(
            read,
            [
                (Some(Category::Added), false, "Club invitations"),
                (Some(Category::Added), true, "New config format, read from /etc"),
                (Some(Category::Fixed), false, "Sign-in loop"),
                (Some(Category::Other), false, "Thanks"),
            ]
        );
        assert_eq!(e[0].links.pr, Some(40));
        assert_eq!(changelog_md(CHANGELOG, "Unreleased", &r)[0].text, "Something coming");
        assert_eq!(changelog_md(CHANGELOG, "v9.0.0", &r).len(), 0);
    }

    #[test]
    fn reads_change_files() {
        let r = Rules::default();
        let ChangeFile::Entry(e) = change_file(
            "40.md",
            "category: added\narea: api\nbreaking: yes\npr: #40\n\nNew tokens\nfor apps.",
            &r,
        )
        .unwrap() else {
            panic!()
        };
        assert_eq!(e.category, Some(Category::Added));
        assert_eq!((e.area.as_deref(), e.breaking, e.links.pr), (Some("Api"), true, Some(40)));
        assert_eq!(e.text, "New tokens for apps.");
        let ChangeFile::Entry(plain) = change_file("x.md", "Just text: with a colon", &r).unwrap() else {
            panic!()
        };
        assert_eq!(plain.category, None, "held to sort");
        assert_eq!(
            change_file("h.md", "highlight: true\n\nInvite your club.", &r).unwrap(),
            ChangeFile::Highlight("Invite your club.".into())
        );
        assert_eq!(change_file("d.md", "category: drop\n\nInternal", &r).unwrap(), ChangeFile::Nothing);
        assert!(
            change_file("e.md", "category: shiny\n\nText", &r)
                .unwrap_err()
                .to_string()
                .starts_with("e.md: unknown category")
        );
        assert!(change_file("n.md", "category: added\n", &r).is_err());
    }
}
