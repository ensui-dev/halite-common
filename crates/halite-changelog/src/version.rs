//! Suggesting the next version (Semantic Versioning, D87): a breaking change means a new major
//! version (a new minor one before 1.0), something added a new minor one, anything else a
//! patch.

use crate::model::{Category, Entry};

/// The version after `previous` that `entries` suggest, keeping a leading `v`; `None` if
/// `previous` isn't `MAJOR.MINOR.PATCH` (a candidate like `v1.5.0-rc.1` isn't) or there's
/// nothing to release.
#[must_use]
pub fn suggest(previous: &str, entries: &[Entry]) -> Option<String> {
    if entries.is_empty() {
        return None;
    }
    let (prefix, rest) = previous.strip_prefix('v').map_or(("", previous), |r| ("v", r));
    let core = rest.split('+').next()?;
    let mut parts = core.split('.').map(|p| p.parse::<u64>().ok());
    let (major, minor, patch) = (parts.next()??, parts.next()??, parts.next()??);
    if parts.next().is_some() {
        return None;
    }
    let breaking = entries.iter().any(|e| e.breaking);
    let added = entries.iter().any(|e| e.category == Some(Category::Added));
    let (major, minor, patch) = match (breaking, added) {
        (true, _) if major > 0 => (major + 1, 0, 0),
        (true, _) | (false, true) => (major, minor + 1, 0),
        (false, false) => (major, minor, patch + 1),
    };
    Some(format!("{prefix}{major}.{minor}.{patch}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Links, Source};

    fn e(category: Category, breaking: bool) -> Entry {
        Entry {
            category: Some(category),
            breaking,
            area: None,
            text: "x".into(),
            original: "x".into(),
            source: Source::Commit,
            links: Links::default(),
        }
    }

    #[test]
    fn suggests_by_what_changed() {
        assert_eq!(suggest("v1.4.2", &[e(Category::Fixed, false)]).as_deref(), Some("v1.4.3"));
        assert_eq!(suggest("v1.4.2", &[e(Category::Added, false)]).as_deref(), Some("v1.5.0"));
        assert_eq!(suggest("1.4.2", &[e(Category::Fixed, true)]).as_deref(), Some("2.0.0"));
        assert_eq!(suggest("v0.6.0", &[e(Category::Removed, true)]).as_deref(), Some("v0.7.0"));
        assert_eq!(suggest("v1.5.0-rc.1", &[e(Category::Fixed, false)]), None, "after a candidate");
        assert_eq!(suggest("release-7", &[e(Category::Fixed, false)]), None);
        assert_eq!(suggest("v1.0.0", &[]), None);
    }
}
