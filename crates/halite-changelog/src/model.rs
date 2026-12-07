//! One model for every changelog (D87): Keep a Changelog's categories plus Performance and
//! Other; entries with a breaking flag, an area, their text and links; releases with a
//! version, a date, highlights and entries.

use serde::{Deserialize, Serialize};

/// What kind of change an entry is, in the order changelogs show them (the design's pattern
/// 20).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Category {
    /// New features.
    Added,
    /// Changes to existing behaviour.
    Changed,
    /// Faster or lighter.
    Performance,
    /// Features that will be removed.
    Deprecated,
    /// Features removed.
    Removed,
    /// Bug fixes.
    Fixed,
    /// Vulnerabilities fixed.
    Security,
    /// Changes the project lists without a category ("List them under Other").
    Other,
}

impl Category {
    /// Every category, in display order.
    pub const ALL: [Self; 8] = [
        Self::Added,
        Self::Changed,
        Self::Performance,
        Self::Deprecated,
        Self::Removed,
        Self::Fixed,
        Self::Security,
        Self::Other,
    ];

    /// The name in files and the API (`added`, …).
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Added => "added",
            Self::Changed => "changed",
            Self::Deprecated => "deprecated",
            Self::Removed => "removed",
            Self::Fixed => "fixed",
            Self::Security => "security",
            Self::Performance => "performance",
            Self::Other => "other",
        }
    }

    /// The heading people read (`Added`, …).
    #[must_use]
    pub fn heading(self) -> &'static str {
        match self {
            Self::Added => "Added",
            Self::Changed => "Changed",
            Self::Deprecated => "Deprecated",
            Self::Removed => "Removed",
            Self::Fixed => "Fixed",
            Self::Security => "Security",
            Self::Performance => "Performance",
            Self::Other => "Other",
        }
    }

    /// The category a name or heading means, ignoring case (`Fixed`, `fixed`).
    #[must_use]
    pub fn parse(name: &str) -> Option<Self> {
        let name = name.trim();
        Self::ALL.into_iter().find(|c| c.as_str().eq_ignore_ascii_case(name))
    }
}

/// Where an entry was read from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Source {
    /// A commit message or squash-merge title.
    Commit,
    /// A pull request's title and labels.
    Pr,
    /// A change file (`.changes/*.md`).
    ChangeFile,
    /// The repository's `CHANGELOG.md`.
    ChangelogMd,
}

/// What an entry links to.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Links {
    /// The pull request's number.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pr: Option<u64>,
    /// Ticket ids, such as `HP-12`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tickets: Vec<String>,
    /// The commit's full hash.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub commit: Option<String>,
}

/// One change.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    /// Its category; `None` when nothing matched and the project holds such changes to sort.
    pub category: Option<Category>,
    /// Whether it breaks something that worked.
    #[serde(default)]
    pub breaking: bool,
    /// The area it belongs to, as shown (`Api`, `Clubs`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub area: Option<String>,
    /// The cleaned text.
    pub text: String,
    /// The line it was read from.
    pub original: String,
    /// Where it was read from.
    pub source: Source,
    /// What it links to.
    #[serde(default)]
    pub links: Links,
}

/// Which rules a release was read with: the rules file's SHA-256 and the version it was read
/// at ("read at v1.5.0").
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RulesUsed {
    /// The SHA-256 of `.halite/changelog.toml`, in hex.
    pub sha256: String,
    /// The version (tag or ref) it was read at.
    pub read_at: String,
}

/// One version's changes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Release {
    /// The format of this JSON; 1.
    pub format: u32,
    /// The version (the tag, like `v1.5.0`), or `Unreleased`.
    pub version: String,
    /// The tag's date, `YYYY-MM-DD`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub date: Option<String>,
    /// The version before it, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub previous: Option<String>,
    /// The next version the entries suggest (Semantic Versioning), when the project wants it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub suggested: Option<String>,
    /// Up to three highlights.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub highlights: Vec<String>,
    /// The changes, in category order.
    pub entries: Vec<Entry>,
    /// The rules file used, when the repository has one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rules: Option<RulesUsed>,
}

/// The most highlights a release has.
pub const MAX_HIGHLIGHTS: usize = 3;

/// The JSON format this crate writes and Halite Deploy accepts.
pub const FORMAT: u32 = 1;

/// Limits an uploaded release must keep to, so a broken or hostile upload can't fill the
/// database or a page.
pub mod limits {
    /// Characters in a version (`v1.5.0`).
    pub const VERSION: usize = 100;
    /// Characters in a highlight.
    pub const HIGHLIGHT: usize = 280;
    /// Entries in a release.
    pub const ENTRIES: usize = 5000;
    /// Characters in an entry's text.
    pub const TEXT: usize = 1000;
    /// Characters in the line an entry was read from.
    pub const ORIGINAL: usize = 4000;
    /// Characters in an area.
    pub const AREA: usize = 100;
    /// Tickets per entry.
    pub const TICKETS: usize = 20;
    /// Characters in a ticket id.
    pub const TICKET: usize = 100;
}

/// Why a release can't be accepted.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{field}: {message}")]
pub struct Invalid {
    /// Where (`version`, `entries[3].text`).
    pub field: String,
    /// What's wrong.
    pub message: String,
}

fn invalid(field: impl Into<String>, message: impl Into<String>) -> Invalid {
    Invalid { field: field.into(), message: message.into() }
}

fn check_text(field: &str, s: &str, max: usize, required: bool) -> Result<(), Invalid> {
    if required && s.trim().is_empty() {
        return Err(invalid(field, "is empty"));
    }
    if s.chars().count() > max {
        return Err(invalid(field, format!("is longer than {max} characters")));
    }
    if s.chars().any(|c| c.is_control() && c != '\t') {
        return Err(invalid(field, "has control characters"));
    }
    Ok(())
}

fn check_version(field: &str, v: &str) -> Result<(), Invalid> {
    check_text(field, v, limits::VERSION, true)?;
    if v.chars().any(char::is_whitespace) {
        return Err(invalid(field, "has spaces"));
    }
    Ok(())
}

fn is_date(d: &str) -> bool {
    let b = d.as_bytes();
    b.len() == 10
        && b[4] == b'-'
        && b[7] == b'-'
        && b.iter().enumerate().all(|(i, c)| i == 4 || i == 7 || c.is_ascii_digit())
        && matches!(d[5..7].parse::<u8>(), Ok(1..=12))
        && matches!(d[8..10].parse::<u8>(), Ok(1..=31))
}

impl Release {
    /// Checks a release against [`FORMAT`] and [`limits`], as Halite Deploy does before
    /// storing an upload.
    ///
    /// # Errors
    /// The first problem found.
    pub fn check(&self) -> Result<(), Invalid> {
        if self.format != FORMAT {
            return Err(invalid("format", format!("is {}, not {FORMAT}", self.format)));
        }
        check_version("version", &self.version)?;
        if let Some(d) = &self.date
            && !is_date(d)
        {
            return Err(invalid("date", "isn't a YYYY-MM-DD date"));
        }
        for (name, v) in [("previous", &self.previous), ("suggested", &self.suggested)] {
            if let Some(v) = v {
                check_version(name, v)?;
            }
        }
        if self.highlights.len() > MAX_HIGHLIGHTS {
            return Err(invalid("highlights", format!("has more than {MAX_HIGHLIGHTS}")));
        }
        for (i, h) in self.highlights.iter().enumerate() {
            check_text(&format!("highlights[{i}]"), h, limits::HIGHLIGHT, true)?;
        }
        if self.entries.len() > limits::ENTRIES {
            return Err(invalid("entries", format!("has more than {}", limits::ENTRIES)));
        }
        for (i, e) in self.entries.iter().enumerate() {
            let at = |f: &str| format!("entries[{i}].{f}");
            check_text(&at("text"), &e.text, limits::TEXT, true)?;
            check_text(&at("original"), &e.original, limits::ORIGINAL, false)?;
            if let Some(a) = &e.area {
                check_text(&at("area"), a, limits::AREA, true)?;
            }
            if e.links.tickets.len() > limits::TICKETS {
                return Err(invalid(at("links.tickets"), format!("has more than {}", limits::TICKETS)));
            }
            for t in &e.links.tickets {
                check_text(&at("links.tickets"), t, limits::TICKET, true)?;
            }
            if let Some(c) = &e.links.commit
                && !(matches!(c.len(), 40 | 64) && c.bytes().all(|b| b.is_ascii_hexdigit()))
            {
                return Err(invalid(at("links.commit"), "isn't a full commit hash"));
            }
        }
        if let Some(r) = &self.rules
            && !(r.sha256.len() == 64 && r.sha256.bytes().all(|b| b.is_ascii_hexdigit()))
        {
            return Err(invalid("rules.sha256", "isn't a SHA-256 in hex"));
        }
        if let Some(r) = &self.rules {
            check_version("rules.read_at", &r.read_at)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn release() -> Release {
        Release {
            format: FORMAT,
            version: "v1.5.0".into(),
            date: Some("2026-12-07".into()),
            previous: Some("v1.4.2".into()),
            suggested: None,
            highlights: vec!["Invite your club.".into()],
            entries: vec![Entry {
                category: Some(Category::Added),
                breaking: false,
                area: Some("Clubs".into()),
                text: "Club invitations".into(),
                original: "feat(clubs): club invitations (#40)".into(),
                source: Source::Commit,
                links: Links { pr: Some(40), tickets: vec!["HP-12".into()], commit: Some("a".repeat(40)) },
            }],
            rules: None,
        }
    }

    #[test]
    fn accepts_a_good_release() {
        assert_eq!(release().check(), Ok(()));
    }

    #[test]
    fn refuses_what_breaks_the_limits() {
        let field = |r: Release| r.check().unwrap_err().field;
        assert_eq!(field(Release { format: 2, ..release() }), "format");
        assert_eq!(field(Release { version: String::new(), ..release() }), "version");
        assert_eq!(field(Release { version: "v1 .0".into(), ..release() }), "version");
        assert_eq!(field(Release { date: Some("2026-13-01".into()), ..release() }), "date");
        assert_eq!(field(Release { highlights: vec!["x".into(); 4], ..release() }), "highlights");
        let mut r = release();
        r.entries[0].text = "a".repeat(limits::TEXT + 1);
        assert_eq!(field(r), "entries[0].text");
        let mut r = release();
        r.entries[0].links.commit = Some("xyz".into());
        assert_eq!(field(r), "entries[0].links.commit");
        let mut r = release();
        r.entries[0].text = "bell\u{7}".into();
        assert_eq!(field(r), "entries[0].text");
        let mut r = release();
        r.entries = vec![r.entries[0].clone(); limits::ENTRIES + 1];
        assert_eq!(field(r), "entries");
    }
}
