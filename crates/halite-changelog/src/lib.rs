//! Changelogs from a repository's own commit style (Halite Deploy, epic E8; D86 to D88).
//!
//! A project's rules live in [`RULES_FILE`] ([`rules`]); a release is read from its commit
//! messages, its `CHANGELOG.md` and its change files ([`sources`]) into one model
//! ([`model`]), and the `halite-changelog` command line previews it. Text from commits and
//! files is kept as plain text: whoever shows it escapes it.

pub mod git;
pub mod model;
#[cfg(feature = "publish")]
pub mod publish;
pub mod render;
pub mod rules;
pub mod sources;
pub mod version;

use model::{Entry, MAX_HIGHLIGHTS, Release, RulesUsed};
use rules::{Matched, Rules, SourceKind};
use sources::ChangeFile;

/// Where a repository keeps its rules.
pub const RULES_FILE: &str = ".halite/changelog.toml";
/// Where a repository keeps its change files.
pub const CHANGES_DIR: &str = ".changes";

/// What to read.
#[derive(Debug, Clone)]
pub struct Options {
    /// The revision before the release (default: the previous tag).
    pub from: Option<String>,
    /// The release's revision (a tag, or `HEAD`).
    pub to: String,
    /// The version (default: the tag at `to`, or `Unreleased`).
    pub version: Option<String>,
    /// The rules file's text, if the repository has one.
    pub rules: Option<String>,
}

/// One commit as the rules read it, for previews.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Read {
    /// The commit's first line.
    pub line: String,
    /// What decided.
    pub matched: Matched,
    /// The entry, if it's listed.
    pub entry: Option<Entry>,
}

/// A release, with how each commit was read and anything to warn about.
#[derive(Debug, Clone)]
pub struct Built {
    /// The release.
    pub release: Release,
    /// Each commit, newest first.
    pub reads: Vec<Read>,
    /// Things skipped or cut.
    pub warnings: Vec<String>,
}

/// Why a release couldn't be read.
#[derive(Debug, thiserror::Error)]
pub enum BuildError {
    /// The rules file can't be used.
    #[error("{RULES_FILE}: {0}")]
    Rules(#[from] rules::RulesError),
    /// git failed.
    #[error(transparent)]
    Git(#[from] git::GitError),
    /// A change file can't be read.
    #[error(transparent)]
    ChangeFile(#[from] sources::ChangeFileError),
}

/// "18 of 20 read · 1 left out · 1 not matched".
#[must_use]
pub fn summary(reads: &[Read]) -> String {
    let left_out = reads.iter().filter(|r| r.entry.is_none() && r.matched != Matched::None).count();
    let not_matched = reads.iter().filter(|r| r.matched == Matched::None).count();
    let read = reads.len() - left_out - not_matched;
    format!("{read} of {} read · {left_out} left out · {not_matched} not matched", reads.len())
}

/// Reads a release from a repository.
///
/// # Errors
/// The rules or a change file can't be used, or git fails.
pub fn build(repo: &git::Repo, opts: &Options) -> Result<Built, BuildError> {
    let rules = opts.rules.as_deref().map(Rules::parse).transpose()?.unwrap_or_default();
    let version =
        opts.version.clone().or_else(|| repo.tag_at(&opts.to)).unwrap_or_else(|| "Unreleased".to_owned());
    let unreleased = version == "Unreleased";
    let previous = opts.from.clone().or_else(|| repo.tag_before(&opts.to, !version.contains('-')));
    let date = if unreleased { None } else { Some(repo.date(&opts.to)?) };
    let mut warnings = Vec::new();
    let mut reads = Vec::new();
    let mut entries: Vec<Entry> = Vec::new();
    let mut highlights = Vec::new();
    let mut written: Vec<Entry> = Vec::new();
    for source in &rules.sources {
        match source {
            SourceKind::Commits => {
                for c in repo.commits(previous.as_deref(), &opts.to)? {
                    let reading = rules.read_commit(&c.message, Some(&c.hash));
                    let line = c.message.lines().next().unwrap_or("").to_owned();
                    entries.extend(reading.entry.clone());
                    reads.push(Read { line, matched: reading.matched, entry: reading.entry });
                }
            }
            SourceKind::ChangelogMd => match repo.file_at(&opts.to, "CHANGELOG.md") {
                Some(text) => written.extend(sources::changelog_md(&text, &version, &rules)),
                None => warnings.push("There's no CHANGELOG.md at this version.".to_owned()),
            },
            SourceKind::ChangeFiles => {
                for path in repo.files_in(&opts.to, CHANGES_DIR) {
                    let name = path.rsplit('/').next().unwrap_or(&path);
                    let markdown = std::path::Path::new(name).extension().is_some_and(|x| x.eq_ignore_ascii_case("md"));
                    if !markdown || name.eq_ignore_ascii_case("README.md") {
                        continue;
                    }
                    let text = repo.file_at(&opts.to, &path).unwrap_or_default();
                    match sources::change_file(&path, &text, &rules)? {
                        ChangeFile::Entry(e) => written.push(e),
                        ChangeFile::Highlight(h) => highlights.push(h),
                        ChangeFile::Nothing => {}
                    }
                }
            }
            SourceKind::Pr => warnings.push(
                "Pull request titles and labels are read by Halite Deploy from GitHub or Forgejo; halite-changelog skips them."
                    .to_owned(),
            ),
        }
    }
    // A pull request written up in CHANGELOG.md or a change file isn't listed twice.
    entries.retain(|e| e.links.pr.is_none_or(|pr| !written.iter().any(|w| w.links.pr == Some(pr))));
    entries.extend(written);
    entries.sort_by_key(|e| e.category.map_or(u8::MAX, |c| c as u8));
    if highlights.len() > MAX_HIGHLIGHTS {
        warnings.push(format!(
            "Only the first {MAX_HIGHLIGHTS} highlights are kept; {} were written.",
            highlights.len()
        ));
        highlights.truncate(MAX_HIGHLIGHTS);
    }
    let listed: Vec<Entry> = entries.iter().filter(|e| e.category.is_some()).cloned().collect();
    let suggested = previous.as_deref().filter(|_| rules.semver).and_then(|p| version::suggest(p, &listed));
    let rules_used = opts.rules.as_deref().map(|text| RulesUsed {
        sha256: hex(ring::digest::digest(&ring::digest::SHA256, text.as_bytes()).as_ref()),
        read_at: version.clone(),
    });
    let release =
        Release { format: 1, version, date, previous, suggested, highlights, entries, rules: rules_used };
    Ok(Built { release, reads, warnings })
}

fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write;
    bytes.iter().fold(String::new(), |mut s, b| {
        let _ = write!(s, "{b:02x}");
        s
    })
}
