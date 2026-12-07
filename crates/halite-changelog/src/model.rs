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
