//! Reading a release from a real git repository, and the command line.

use std::path::Path;
use std::process::Command;

use halite_changelog::model::Category;
use halite_changelog::{Options, build, git::Repo, summary};

fn git(dir: &Path, args: &[&str]) {
    let ok = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args([
            "-c",
            "user.name=Test",
            "-c",
            "user.email=test@example.invalid",
            "-c",
            "commit.gpgsign=false",
            "-c",
            "tag.gpgsign=false",
        ])
        .args(args)
        .env("GIT_COMMITTER_DATE", "2026-12-07T10:00:00Z")
        .env("GIT_AUTHOR_DATE", "2026-12-07T10:00:00Z")
        .status()
        .unwrap()
        .success();
    assert!(ok, "git {args:?}");
}

fn commit(dir: &Path, message: &str) {
    git(dir, &["commit", "-q", "--allow-empty", "-m", message]);
}

fn repo() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    git(d, &["init", "-q", "-b", "main"]);
    commit(d, "feat: first version");
    git(d, &["tag", "v1.4.2"]);
    commit(d, "feat(api)!: drop v1 tokens (#42)");
    git(d, &["tag", "v1.5.0-rc.1"]);
    commit(d, "fix: sign-in loop (#43)");
    commit(d, "chore: tidy");
    commit(d, "Rename things");
    std::fs::create_dir_all(d.join(".changes")).unwrap();
    std::fs::write(
        d.join(".changes/43.md"),
        "category: fixed\npr: 43\n\nThe sign-in loop on Safari is gone.",
    )
    .unwrap();
    std::fs::write(d.join(".changes/highlight.md"), "highlight: true\n\nTokens are safer.").unwrap();
    git(d, &["add", "."]);
    commit(d, "docs: change files");
    git(d, &["tag", "v1.5.0"]);
    dir
}

const RULES: &str = "sources = [\"commits\", \"change_files\"]\n";

#[test]
fn reads_a_release_from_tags_commits_and_change_files() {
    let dir = repo();
    let opts = Options { from: None, to: "v1.5.0".into(), version: None, rules: Some(RULES.into()) };
    let built = build(&Repo::new(dir.path()), &opts).unwrap();
    let r = &built.release;
    assert_eq!(r.version, "v1.5.0");
    assert_eq!(r.previous.as_deref(), Some("v1.4.2"), "candidates are skipped for a final version");
    assert_eq!(r.date.as_deref(), Some("2026-12-07"));
    assert_eq!(r.suggested.as_deref(), Some("v2.0.0"), "a breaking change");
    assert_eq!(r.highlights, ["Tokens are safer."]);
    let read: Vec<(Option<Category>, &str)> =
        r.entries.iter().map(|e| (e.category, e.text.as_str())).collect();
    assert_eq!(
        read,
        [
            (Some(Category::Removed), "Drop v1 tokens"),
            (Some(Category::Fixed), "The sign-in loop on Safari is gone."),
            (None, "Rename things"),
        ],
        "the change file replaces the commit for #43"
    );
    assert_eq!(r.rules.as_ref().unwrap().read_at, "v1.5.0");
    assert_eq!(summary(&built.reads), "2 of 5 read · 2 left out · 1 not matched");

    let hostile = Options { from: Some("--output=/tmp/x".into()), ..opts.clone() };
    let refused = build(&Repo::new(dir.path()), &hostile).unwrap_err().to_string();
    assert!(refused.contains("isn't a revision"), "{refused}");

    let rc = build(&Repo::new(dir.path()), &Options { to: "v1.5.0-rc.1".into(), ..opts.clone() }).unwrap();
    assert_eq!(rc.release.previous.as_deref(), Some("v1.4.2"));
    let unreleased = build(
        &Repo::new(dir.path()),
        &Options {
            to: "HEAD".into(),
            version: Some("Unreleased".into()),
            from: Some("v1.5.0".into()),
            ..opts
        },
    )
    .unwrap();
    assert_eq!(
        (unreleased.release.version.as_str(), unreleased.release.date.as_deref()),
        ("Unreleased", None)
    );
}

#[test]
fn the_command_line_previews_and_checks() {
    let dir = repo();
    let bin = env!("CARGO_BIN_EXE_halite-changelog");
    let run = |args: &[&str]| Command::new(bin).args(args).current_dir(dir.path()).output().unwrap();
    let out = run(&["preview", "--to", "v1.5.0"]);
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(out.status.success(), "{text}");
    assert!(text.starts_with("From v1.4.2 to v1.5.0. 2 of 5 read"), "{text}");
    assert!(text.contains("### Removed\n- **Breaking** Api: Drop v1 tokens (#42)"), "{text}");
    assert!(text.contains("### Fixed\n- Sign-in loop (#43)"), "only commits without a rules file: {text}");
    let out = run(&["preview", "--to", "v1.5.0", "--json"]);
    let json: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(json["format"], 1);
    assert_eq!(json["entries"][0]["category"], "removed");
    std::fs::create_dir_all(dir.path().join(".halite")).unwrap();
    std::fs::write(
        dir.path().join(".halite/changelog.toml"),
        "[[rule]]\npattern = '(oops'\ncategory = 'added'\n",
    )
    .unwrap();
    let out = run(&["check"]);
    assert_eq!(out.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&out.stderr).contains("rule 1: This pattern isn't valid"));
    assert_eq!(run(&["preview", "--nope"]).status.code(), Some(2));
}
