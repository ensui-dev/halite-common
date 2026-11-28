//! Shared plumbing for Halite apps.
//!
//! Every Halite app reports who it is and how healthy it is in the same shape, so
//! Halite Watch and the other apps can read any of them without per-app code.

use serde::Serialize;

/// The name and version of a running Halite binary.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct About {
    /// Binary name, e.g. `halite-agent`.
    pub name: &'static str,
    /// The binary's own version (its crate version).
    pub version: &'static str,
    /// The halite-core version it was built with.
    pub core_version: &'static str,
}

impl About {
    /// Describes a binary; call it as `About::new(env!("CARGO_PKG_NAME"), env!("CARGO_PKG_VERSION"))`.
    #[must_use]
    pub const fn new(name: &'static str, version: &'static str) -> Self {
        Self { name, version, core_version: env!("CARGO_PKG_VERSION") }
    }
}

impl std::fmt::Display for About {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} {} (halite-core {})", self.name, self.version, self.core_version)
    }
}

/// Overall health, as served by every app's `/healthz`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    /// Everything works.
    Ok,
    /// Working, with something wrong that needs attention.
    Degraded,
    /// Not working.
    Down,
}

/// One named check inside a health report (database, agent hub, …).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Check {
    /// Short machine name, e.g. `database`.
    pub name: &'static str,
    /// This check's status.
    pub status: Status,
    /// Human-readable detail, shown when the status isn't `ok`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
}

/// A health report; the overall status is the worst of its checks.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Health {
    /// Which binary is reporting.
    pub about: About,
    /// Worst status among the checks (`ok` when there are none).
    pub status: Status,
    /// The individual checks.
    pub checks: Vec<Check>,
}

impl Health {
    /// Builds a report from its checks, computing the overall status.
    #[must_use]
    pub fn new(about: About, checks: Vec<Check>) -> Self {
        let status = checks.iter().map(|c| c.status).max().unwrap_or(Status::Ok);
        Self { about, status, checks }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ABOUT: About = About::new("halite-test", "1.2.3");

    #[test]
    fn overall_status_is_the_worst_check() {
        let check = |status| Check { name: "x", status, detail: None };
        assert_eq!(Health::new(ABOUT, vec![]).status, Status::Ok);
        assert_eq!(
            Health::new(ABOUT, vec![check(Status::Ok), check(Status::Degraded)]).status,
            Status::Degraded
        );
        assert_eq!(
            Health::new(ABOUT, vec![check(Status::Down), check(Status::Degraded)]).status,
            Status::Down
        );
    }

    #[test]
    fn health_serializes_to_the_shared_shape() {
        let h = Health::new(
            ABOUT,
            vec![Check { name: "database", status: Status::Degraded, detail: Some("slow".into()) }],
        );
        let json = serde_json::to_value(&h).unwrap();
        assert_eq!(json["status"], "degraded");
        assert_eq!(json["about"]["name"], "halite-test");
        assert_eq!(json["checks"][0]["detail"], "slow");
        let ok = Health::new(ABOUT, vec![Check { name: "db", status: Status::Ok, detail: None }]);
        assert!(serde_json::to_value(&ok).unwrap()["checks"][0].get("detail").is_none());
    }

    #[test]
    fn about_displays_name_and_versions() {
        assert_eq!(
            ABOUT.to_string(),
            format!("halite-test 1.2.3 (halite-core {})", env!("CARGO_PKG_VERSION"))
        );
    }
}
