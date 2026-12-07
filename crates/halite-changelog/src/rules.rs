//! A project's rules (D86, D91): `.halite/changelog.toml`, its presets, and reading one commit
//! message with them.
//!
//! ```toml
//! preset = "conventional"      # conventional | gitmoji | keepachangelog | labels | plain | custom
//! sources = ["commits"]        # commits | changelog_md | pr | change_files
//! unmatched = "hold"           # hold (to sort) | other | hide
//! semver = true                # suggest the next version
//! tickets = '[A-Z]+-[0-9]+'    # ticket ids in messages
//!
//! [areas]                      # a scope or story id, shown as a name, or false to hide it
//! E37 = "Clubs"
//! ci = false
//!
//! [types]                      # a rule's `type` part to a category, or "drop"
//! deps = "changed"
//!
//! [labels]                     # pull request labels to a category, or "drop"
//! regression = "fixed"
//!
//! [[rule]]                     # checked before the preset's; the first that matches decides
//! pattern = '^(?<area>E\d+)-S\d+: (?<text>.+)$'
//! category = "added"
//!
//! [[drop]]                     # left out; checked before any rule
//! pattern = '^wip'
//! ```

use std::collections::BTreeMap;

use regex::Regex;
use serde::Deserialize;

use crate::model::{Category, Entry, Links, Source};

/// How commit messages are read.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Preset {
    /// Conventional Commits, Angular's types included: `feat(api)!: drop v1 tokens`.
    #[default]
    Conventional,
    /// gitmoji: `✨ Add export`, `:bug: Fix sign-in`.
    Gitmoji,
    /// Keep a Changelog headings: `### Fixed` in `CHANGELOG.md`, or `Fixed: …` subjects.
    Keepachangelog,
    /// Pull request labels (`bug` → Fixed); commits match nothing.
    Labels,
    /// Every commit is a change, under Changed.
    Plain,
    /// Only the file's own rules.
    Custom,
}

/// What to read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SourceKind {
    /// Commit messages or squash-merge titles.
    Commits,
    /// `CHANGELOG.md` (Keep a Changelog).
    ChangelogMd,
    /// Pull request titles and labels (read by Halite Deploy from GitHub or Forgejo).
    Pr,
    /// Change files, `.changes/*.md`.
    ChangeFiles,
}

/// What happens to a change nothing matches.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Unmatched {
    /// Held to sort in Halite Deploy (recommended): nothing is lost or published.
    #[default]
    Hold,
    /// Listed under Other.
    Other,
    /// Left out.
    Hide,
}

/// A category, or left out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    /// Listed under this category.
    Category(Category),
    /// Left out.
    Drop,
}

impl<'de> Deserialize<'de> for Target {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let s = String::deserialize(d)?;
        if s.eq_ignore_ascii_case("drop") {
            return Ok(Self::Drop);
        }
        Category::parse(&s).map(Self::Category).ok_or_else(|| {
            serde::de::Error::custom(format!(
                "unknown category {s:?}: use added, changed, deprecated, removed, fixed, security, performance, other or drop"
            ))
        })
    }
}

#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum AreaName {
    Name(String),
    Shown(bool),
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RuleFile {
    pattern: String,
    category: Option<Target>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct DropFile {
    pattern: String,
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    #[serde(default)]
    preset: Preset,
    sources: Option<Vec<SourceKind>>,
    #[serde(default)]
    unmatched: Unmatched,
    semver: Option<bool>,
    tickets: Option<String>,
    #[serde(default)]
    areas: BTreeMap<String, AreaName>,
    #[serde(default)]
    types: BTreeMap<String, Target>,
    #[serde(default)]
    labels: BTreeMap<String, Target>,
    #[serde(default, rename = "rule")]
    rules: Vec<RuleFile>,
    #[serde(default, rename = "drop")]
    drops: Vec<DropFile>,
}

/// A rules file that can't be used, with where.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{}{message}", where_(field, *.index))]
pub struct RulesError {
    /// The setting (`rule`, `drop`, `tickets`), or empty for the file as a whole.
    pub field: &'static str,
    /// The rule's or drop's number, from 1.
    pub index: Option<usize>,
    /// What's wrong.
    pub message: String,
}

fn where_(field: &str, index: Option<usize>) -> String {
    match (field, index) {
        ("", _) => String::new(),
        (f, Some(i)) => format!("{f} {i}: "),
        (f, None) => format!("{f}: "),
    }
}

fn pattern(field: &'static str, index: Option<usize>, p: &str) -> Result<Regex, RulesError> {
    Regex::new(p).map_err(|e| RulesError {
        field,
        index,
        message: format!("This pattern isn't valid: {}", first_line(&e.to_string())),
    })
}

fn first_line(s: &str) -> String {
    s.lines().rev().find(|l| l.starts_with("error:")).unwrap_or(s).trim_start_matches("error: ").to_owned()
}

#[derive(Debug, Clone)]
struct Rule {
    pattern: Regex,
    category: Option<Target>,
}

/// Which rule decided, for previews ("Rule 2", "Leave out 1", "Not matched").
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Matched {
    /// The rule with this number (from 1; the file's rules come first).
    Rule(usize),
    /// The left-out pattern with this number (from 1; the file's come first).
    Drop(usize),
    /// A `Changelog:` trailer in the message.
    Trailer,
    /// Nothing matched.
    None,
}

/// How one line was read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reading {
    /// The entry, or `None` when it's left out or hidden.
    pub entry: Option<Entry>,
    /// What decided.
    pub matched: Matched,
}

/// A project's rules, ready to read with.
#[derive(Debug, Clone)]
pub struct Rules {
    /// How commit messages are read.
    pub preset: Preset,
    /// What to read.
    pub sources: Vec<SourceKind>,
    /// What happens to a change nothing matches.
    pub unmatched: Unmatched,
    /// Whether to suggest the next version.
    pub semver: bool,
    tickets: Option<Regex>,
    areas: BTreeMap<String, Option<String>>,
    types: BTreeMap<String, Target>,
    labels: BTreeMap<String, Target>,
    patterns: Vec<Rule>,
    drops: Vec<Regex>,
}

impl Default for Rules {
    fn default() -> Self {
        Self::from_file(File::default()).unwrap_or_else(|e| unreachable!("the default rules are valid: {e}"))
    }
}

/// Type names compare without case and without emoji variation selectors.
fn type_key(t: &str) -> String {
    t.trim().replace('\u{FE0F}', "").to_lowercase()
}

const CONVENTIONAL: &str = r"^(?<type>[A-Za-z]+)(?:\((?<area>[^)]*)\))?(?<breaking>!)?:\s*(?<text>.+)$";
const GITMOJI: &str = r"^(?<type>:[a-z0-9_+-]+:|[^\s\w]+)\s*(?:\((?<area>[^)]+)\)\s*:?\s*)?(?<text>.+)$";
const KEEPACHANGELOG: &str =
    r"^(?i)(?<type>added|changed|deprecated|removed|fixed|security|performance)\s*:\s*(?<text>.+)$";

fn preset_rules(preset: Preset) -> Vec<(&'static str, Option<Target>)> {
    match preset {
        Preset::Conventional => vec![(CONVENTIONAL, None)],
        Preset::Gitmoji => vec![(GITMOJI, None)],
        Preset::Keepachangelog => vec![(KEEPACHANGELOG, None)],
        Preset::Plain => vec![(r"^(?<text>.+)$", Some(Target::Category(Category::Changed)))],
        Preset::Labels | Preset::Custom => vec![],
    }
}

fn preset_types(preset: Preset) -> Vec<(&'static str, Target)> {
    use Category::{Added, Changed, Deprecated, Fixed, Performance, Removed, Security};
    use Target::{Category as C, Drop};
    match preset {
        Preset::Conventional => vec![
            ("feat", C(Added)),
            ("fix", C(Fixed)),
            ("perf", C(Performance)),
            ("security", C(Security)),
            ("deprecate", C(Deprecated)),
            ("remove", C(Removed)),
            ("revert", C(Changed)),
            ("docs", Drop),
            ("style", Drop),
            ("refactor", Drop),
            ("test", Drop),
            ("tests", Drop),
            ("chore", Drop),
            ("ci", Drop),
            ("build", Drop),
        ],
        Preset::Gitmoji => vec![
            ("✨", C(Added)),
            (":sparkles:", C(Added)),
            ("🌐", C(Added)),
            (":globe_with_meridians:", C(Added)),
            ("🐛", C(Fixed)),
            (":bug:", C(Fixed)),
            ("🚑", C(Fixed)),
            (":ambulance:", C(Fixed)),
            ("🩹", C(Fixed)),
            (":adhesive_bandage:", C(Fixed)),
            ("⚡", C(Performance)),
            (":zap:", C(Performance)),
            ("🔒", C(Security)),
            (":lock:", C(Security)),
            ("🔥", C(Removed)),
            (":fire:", C(Removed)),
            ("🗑", C(Deprecated)),
            (":wastebasket:", C(Deprecated)),
            ("💥", C(Changed)),
            (":boom:", C(Changed)),
            ("💄", C(Changed)),
            (":lipstick:", C(Changed)),
            ("♿", C(Changed)),
            (":wheelchair:", C(Changed)),
            ("⏪", C(Changed)),
            (":rewind:", C(Changed)),
            ("📝", Drop),
            (":memo:", Drop),
            ("✅", Drop),
            (":white_check_mark:", Drop),
            ("🔧", Drop),
            (":wrench:", Drop),
            ("♻", Drop),
            (":recycle:", Drop),
            ("🎨", Drop),
            (":art:", Drop),
            ("👷", Drop),
            (":construction_worker:", Drop),
            ("🚨", Drop),
            (":rotating_light:", Drop),
            ("⬆", Drop),
            (":arrow_up:", Drop),
        ],
        Preset::Keepachangelog => Category::ALL.iter().map(|c| (c.as_str(), C(*c))).collect(),
        Preset::Labels | Preset::Plain | Preset::Custom => vec![],
    }
}

/// Types that mark a change as breaking by themselves (gitmoji's 💥).
const BREAKING_TYPES: [&str; 2] = ["💥", ":boom:"];

fn default_labels() -> Vec<(&'static str, Target)> {
    use Category::{Added, Deprecated, Fixed, Performance, Removed, Security};
    use Target::{Category as C, Drop};
    vec![
        ("enhancement", C(Added)),
        ("feature", C(Added)),
        ("bug", C(Fixed)),
        ("security", C(Security)),
        ("performance", C(Performance)),
        ("deprecation", C(Deprecated)),
        ("removal", C(Removed)),
        ("documentation", Drop),
        ("dependencies", Drop),
        ("skip-changelog", Drop),
        ("no-changelog", Drop),
    ]
}

const DEFAULT_DROPS: [&str; 3] =
    [r"^Merge (pull request|branch|remote-tracking branch) ", r"^(fixup|squash|amend)! ", r"^Revert "];

impl Rules {
    /// Reads a rules file (`.halite/changelog.toml`).
    ///
    /// # Errors
    /// The file isn't valid TOML, has an unknown setting or value, or a pattern that isn't a
    /// valid regular expression.
    pub fn parse(toml_text: &str) -> Result<Self, RulesError> {
        let file: File = toml::from_str(toml_text).map_err(|e| RulesError {
            field: "",
            index: None,
            message: e.to_string().trim().replace('\n', " "),
        })?;
        Self::from_file(file)
    }

    fn from_file(file: File) -> Result<Self, RulesError> {
        let mut rules = Vec::new();
        for (i, r) in file.rules.iter().enumerate() {
            let compiled = pattern("rule", Some(i + 1), &r.pattern)?;
            if r.category.is_none() && !compiled.capture_names().any(|n| n == Some("type")) {
                return Err(RulesError {
                    field: "rule",
                    index: Some(i + 1),
                    message: "Give it a category, or a part named type to look up in [types].".into(),
                });
            }
            rules.push(Rule { pattern: compiled, category: r.category });
        }
        for (p, category) in preset_rules(file.preset) {
            rules.push(Rule { pattern: pattern("rule", None, p)?, category });
        }
        let mut drops = Vec::new();
        for (i, d) in file.drops.iter().enumerate() {
            drops.push(pattern("drop", Some(i + 1), &d.pattern)?);
        }
        if file.preset != Preset::Custom {
            for p in DEFAULT_DROPS {
                drops.push(pattern("drop", None, p)?);
            }
        }
        let tickets = file.tickets.as_deref().map(|t| pattern("tickets", None, t)).transpose()?;
        let mut types: BTreeMap<String, Target> =
            preset_types(file.preset).into_iter().map(|(k, v)| (type_key(k), v)).collect();
        types.extend(file.types.into_iter().map(|(k, v)| (type_key(&k), v)));
        let mut labels: BTreeMap<String, Target> =
            default_labels().into_iter().map(|(k, v)| (k.to_lowercase(), v)).collect();
        labels.extend(file.labels.into_iter().map(|(k, v)| (k.to_lowercase(), v)));
        let areas = file
            .areas
            .into_iter()
            .map(|(k, v)| {
                let shown = match v {
                    AreaName::Name(n) => Some(n),
                    AreaName::Shown(true) => Some(k.clone()),
                    AreaName::Shown(false) => None,
                };
                (k.to_lowercase(), shown)
            })
            .collect();
        let sources = file.sources.unwrap_or_else(|| match file.preset {
            Preset::Keepachangelog => vec![SourceKind::ChangelogMd],
            Preset::Labels => vec![SourceKind::Pr],
            _ => vec![SourceKind::Commits],
        });
        if sources.is_empty() {
            return Err(RulesError {
                field: "sources",
                index: None,
                message: "Read at least one source.".into(),
            });
        }
        Ok(Self {
            preset: file.preset,
            sources,
            unmatched: file.unmatched,
            semver: file.semver.unwrap_or(true),
            tickets,
            areas,
            types,
            labels,
            patterns: rules,
            drops,
        })
    }

    /// The category a pull request label maps to, if any.
    #[must_use]
    pub fn label(&self, label: &str) -> Option<Target> {
        self.labels.get(&label.to_lowercase()).copied()
    }

    /// The area as shown: renamed by `[areas]`, hidden, or as written with a capital.
    #[must_use]
    pub fn area(&self, area: &str) -> Option<String> {
        let area = area.trim();
        if area.is_empty() {
            return None;
        }
        match self.areas.get(&area.to_lowercase()) {
            Some(shown) => shown.clone(),
            None => Some(capitalised(area)),
        }
    }

    /// Ticket ids in a text, by the project's `tickets` pattern, each once.
    #[must_use]
    pub fn tickets(&self, text: &str) -> Vec<String> {
        let mut found: Vec<String> = Vec::new();
        for m in self.tickets.iter().flat_map(|t| t.find_iter(text)) {
            if !found.iter().any(|f| f == m.as_str()) {
                found.push(m.as_str().to_owned());
            }
        }
        found
    }

    /// Reads one commit message (subject, then an optional body with trailers).
    #[must_use]
    pub fn read_commit(&self, message: &str, commit: Option<&str>) -> Reading {
        let mut message_lines = message.lines();
        let subject = message_lines.next().unwrap_or("").trim().to_owned();
        let body: String = message_lines.collect::<Vec<_>>().join("\n");
        let trailers = trailers(&body);
        let mut links = Links { commit: commit.map(str::to_owned), ..Links::default() };
        links.tickets = self.tickets(message);
        for refs in trailers.iter().filter(|(k, _)| k.eq_ignore_ascii_case("refs")).map(|(_, v)| v) {
            for t in refs.split(',').map(str::trim).filter(|t| !t.is_empty()) {
                if !links.tickets.iter().any(|x| x == t) {
                    links.tickets.push(t.to_owned());
                }
            }
        }
        let trailer_breaking = trailers
            .iter()
            .any(|(k, _)| ["breaking change", "breaking-change"].iter().any(|b| k.eq_ignore_ascii_case(b)));
        let trailer_target =
            trailers.iter().find(|(k, _)| k.eq_ignore_ascii_case("changelog")).map(|(_, v)| {
                match v.trim().to_lowercase().as_str() {
                    "skip" | "none" | "drop" | "no" => Some(Target::Drop),
                    other => Category::parse(other).map(Target::Category),
                }
            });
        let make =
            |category: Option<Category>, area: Option<String>, text: &str, breaking: bool, links: Links| {
                let (text, pr) = clean(text);
                Entry {
                    category,
                    breaking: breaking || trailer_breaking,
                    area,
                    text,
                    original: subject.clone(),
                    source: Source::Commit,
                    links: Links { pr: pr.or(links.pr), ..links },
                }
            };
        if let Some(Some(target)) = trailer_target {
            return match target {
                Target::Drop => Reading { entry: None, matched: Matched::Trailer },
                Target::Category(c) => {
                    let mut read = self.match_subject(&subject);
                    let (area, text, breaking) =
                        read.take().map_or((None, subject.clone(), false), |m| (m.area, m.text, m.breaking));
                    Reading {
                        entry: Some(make(Some(c), area, &text, breaking, links)),
                        matched: Matched::Trailer,
                    }
                }
            };
        }
        if let Some(i) = self.drops.iter().position(|d| d.is_match(&subject)) {
            return Reading { entry: None, matched: Matched::Drop(i + 1) };
        }
        if let Some(m) = self.match_subject(&subject) {
            let matched = Matched::Rule(m.index);
            return match m.target {
                Target::Drop => Reading { entry: None, matched },
                Target::Category(c) => {
                    Reading { entry: Some(make(Some(c), m.area, &m.text, m.breaking, links)), matched }
                }
            };
        }
        let category = match self.unmatched {
            Unmatched::Hide => return Reading { entry: None, matched: Matched::None },
            Unmatched::Other => Some(Category::Other),
            Unmatched::Hold => None,
        };
        Reading { entry: Some(make(category, None, &subject, false, links)), matched: Matched::None }
    }

    /// The first rule that matches the subject and gives a category.
    fn match_subject(&self, subject: &str) -> Option<SubjectMatch> {
        for (i, rule) in self.patterns.iter().enumerate() {
            let Some(caps) = rule.pattern.captures(subject) else { continue };
            let part = |name: &str| caps.name(name).map(|m| m.as_str().trim()).filter(|s| !s.is_empty());
            let kind = part("type");
            let target = match (rule.category, kind) {
                (Some(t), _) => t,
                (None, Some(k)) => match self.types.get(&type_key(k)) {
                    Some(t) => *t,
                    None => continue,
                },
                (None, None) => continue,
            };
            let text = part("text").unwrap_or(subject).to_owned();
            let breaking = part("breaking").is_some()
                || kind.is_some_and(|k| BREAKING_TYPES.contains(&type_key(k).as_str()));
            let target = match target {
                Target::Category(Category::Added) if starts_with_removal(&text) => {
                    Target::Category(Category::Removed)
                }
                t => t,
            };
            return Some(SubjectMatch {
                index: i + 1,
                target,
                area: part("area").and_then(|a| self.area(a)),
                text,
                breaking,
            });
        }
        None
    }
}

struct SubjectMatch {
    index: usize,
    target: Target,
    area: Option<String>,
    text: String,
    breaking: bool,
}

/// "drop v1 tokens" under a feature is a removal (`feat(api)!: drop v1 tokens` → Removed).
fn starts_with_removal(text: &str) -> bool {
    let first = text.split_whitespace().next().unwrap_or("").to_lowercase();
    matches!(first.as_str(), "drop" | "drops" | "remove" | "removes" | "delete" | "deletes")
}

/// `Key: value` lines of the message's last paragraph.
fn trailers(body: &str) -> Vec<(String, String)> {
    let last = body.trim().rsplit("\n\n").next().unwrap_or("");
    last.lines()
        .filter_map(|l| {
            let (k, v) = l.split_once(':')?;
            let k = k.trim();
            let ok = !k.is_empty()
                && (k.eq_ignore_ascii_case("breaking change")
                    || k.chars().all(|c| c.is_ascii_alphanumeric() || c == '-'));
            ok.then(|| (k.to_owned(), v.trim().to_owned()))
        })
        .collect()
}

/// The first letter in capitals, unless the first word looks like a name to keep as written
/// (`iOS`, `v2`, `config.toml`, `` `halite-agent` ``); plain words, hyphenated ones too, are
/// capitalised.
pub(crate) fn capitalised(s: &str) -> String {
    let first = s.split_whitespace().next().unwrap_or("");
    if !first.chars().all(|c| c.is_lowercase() || c == '-') {
        return s.to_owned();
    }
    let mut chars = s.chars();
    chars.next().map_or_else(String::new, |c| c.to_uppercase().chain(chars).collect())
}

/// The text with its first letter in capitals and a trailing `(#123)` taken off as the pull
/// request's number.
pub(crate) fn clean(text: &str) -> (String, Option<u64>) {
    let text = text.trim();
    let (text, pr) = match text.rsplit_once("(#") {
        Some((before, after)) if after.ends_with(')') => match after[..after.len() - 1].parse::<u64>() {
            Ok(n) => (before.trim_end(), Some(n)),
            Err(_) => (text, None),
        },
        _ => (text, None),
    };
    (capitalised(text), pr)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(rules: &Rules, line: &str) -> Reading {
        rules.read_commit(line, None)
    }

    fn entry(rules: &Rules, line: &str) -> Entry {
        read(rules, line).entry.unwrap_or_else(|| panic!("{line} was left out"))
    }

    #[test]
    fn conventional_commits() {
        let r = Rules::default();
        let e = entry(&r, "feat(api)!: drop v1 tokens (#42)");
        assert_eq!(e.category, Some(Category::Removed), "the design's example");
        assert!(e.breaking);
        assert_eq!(e.area.as_deref(), Some("Api"));
        assert_eq!(e.text, "Drop v1 tokens");
        assert_eq!(e.links.pr, Some(42));
        assert_eq!(
            entry(&r, "feat: `halite-agent` project add").text,
            "`halite-agent` project add",
            "names kept"
        );
        assert_eq!(entry(&r, "fix: iOS sign-in").text, "iOS sign-in");
        assert_eq!(entry(&r, "fix: sign-in loop").text, "Sign-in loop");
        assert_eq!(entry(&r, "fix: sign-in loop").category, Some(Category::Fixed));
        assert_eq!(read(&r, "chore(deps): bump serde").matched, Matched::Rule(1));
        assert!(read(&r, "chore(deps): bump serde").entry.is_none());
        assert_eq!(read(&r, "Merge pull request #3 from a/b").matched, Matched::Drop(1));
        let held = read(&r, "Tidy things up");
        assert_eq!(held.matched, Matched::None);
        assert_eq!(held.entry.unwrap().category, None, "held to sort by default");
        assert_eq!(entry(&r, "wip: something").category, None, "unknown types don't match");
    }

    #[test]
    fn trailers_decide_too() {
        let r = Rules::parse("tickets = '[A-Z]+-[0-9]+'").unwrap();
        let e = entry(
            &r,
            "Rework sessions HP-3\n\nLonger text.\n\nChangelog: fixed\nBREAKING CHANGE: old cookies stop working\nRefs: HP-7, HP-3",
        );
        assert_eq!(e.category, Some(Category::Fixed));
        assert!(e.breaking);
        assert_eq!(e.links.tickets, ["HP-3", "HP-7"]);
        assert_eq!(read(&r, "feat: x\n\nChangelog: skip").matched, Matched::Trailer);
        assert!(read(&r, "feat: x\n\nChangelog: skip").entry.is_none());
    }

    #[test]
    fn gitmoji_keepachangelog_and_plain() {
        let g = Rules::parse("preset = 'gitmoji'").unwrap();
        assert_eq!(entry(&g, "✨ Add export").category, Some(Category::Added));
        assert_eq!(entry(&g, ":bug: fix the sign-in loop").text, "Fix the sign-in loop");
        assert_eq!(entry(&g, "⚡️ Faster lists").category, Some(Category::Performance), "variation selector");
        assert!(entry(&g, "💥 New config format").breaking);
        assert!(read(&g, "📝 Docs").entry.is_none());
        let k = Rules::parse("preset = 'keepachangelog'").unwrap();
        assert_eq!(k.sources, [SourceKind::ChangelogMd]);
        assert_eq!(entry(&k, "Security: patch the parser").category, Some(Category::Security));
        let p = Rules::parse("preset = 'plain'").unwrap();
        assert_eq!(entry(&p, "anything at all").category, Some(Category::Changed));
    }

    #[test]
    fn custom_rules_areas_and_unmatched() {
        let r = Rules::parse(
            r#"
            preset = "custom"
            unmatched = "other"
            [areas]
            E37 = "Clubs"
            ci = false
            [types]
            new = "added"
            [[rule]]
            pattern = '^(?<area>E\d+)-S\d+: (?<text>.+)$'
            category = "added"
            [[rule]]
            pattern = '^(?<type>\w+)/(?<area>\w+): (?<text>.+)$'
            [[drop]]
            pattern = '^wip'
            "#,
        )
        .unwrap();
        let e = entry(&r, "E37-S4: club invitations");
        assert_eq!((e.category, e.area.as_deref()), (Some(Category::Added), Some("Clubs")));
        assert_eq!(entry(&r, "new/ci: pipeline badge").area, None, "a hidden area");
        assert_eq!(read(&r, "new/ci: pipeline badge").matched, Matched::Rule(2));
        assert_eq!(read(&r, "wip stuff").matched, Matched::Drop(1));
        assert_eq!(
            entry(&r, "Merge branch 'x'").category,
            Some(Category::Other),
            "custom has no default drops"
        );
        let hidden = Rules::parse("unmatched = 'hide'").unwrap();
        assert!(read(&hidden, "Tidy").entry.is_none());
    }

    #[test]
    fn invalid_rules_say_where() {
        let e = Rules::parse("[[rule]]\npattern = '(unclosed'\ncategory = 'added'").unwrap_err();
        assert_eq!((e.field, e.index), ("rule", Some(1)));
        assert!(e.to_string().starts_with("rule 1: This pattern isn't valid: "), "{e}");
        let e = Rules::parse("[[rule]]\npattern = 'x'").unwrap_err();
        assert!(e.message.contains("part named type"), "{e}");
        assert!(Rules::parse("preset = 'nope'").is_err());
        assert!(Rules::parse("colour = 'red'").is_err(), "unknown settings are refused");
        assert!(Rules::parse("[types]\nfeat = 'shiny'").unwrap_err().message.contains("unknown category"));
        assert!(Rules::parse("sources = []").is_err());
    }

    #[test]
    fn labels_map_to_categories() {
        let r = Rules::parse("[labels]\nregression = 'fixed'").unwrap();
        assert_eq!(r.label("Bug"), Some(Target::Category(Category::Fixed)));
        assert_eq!(r.label("regression"), Some(Target::Category(Category::Fixed)));
        assert_eq!(r.label("skip-changelog"), Some(Target::Drop));
        assert_eq!(r.label("question"), None);
    }
}
