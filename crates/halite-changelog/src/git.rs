//! Reading a repository with the `git` command.

use std::path::{Path, PathBuf};
use std::process::Command;

/// A git command that failed.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("git {command}: {message}")]
pub struct GitError {
    /// The command's arguments.
    pub command: String,
    /// What git said.
    pub message: String,
}

/// A repository on disk.
#[derive(Debug, Clone)]
pub struct Repo {
    dir: PathBuf,
}

/// One commit: its full hash and message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Commit {
    /// The full hash.
    pub hash: String,
    /// The whole message.
    pub message: String,
}

impl Repo {
    /// The repository in `dir`.
    #[must_use]
    pub fn new(dir: &Path) -> Self {
        Self { dir: dir.to_owned() }
    }

    fn run(&self, args: &[&str]) -> Result<String, GitError> {
        let out = Command::new("git")
            .arg("-C")
            .arg(&self.dir)
            .args(args)
            .output()
            .map_err(|e| GitError { command: args.join(" "), message: e.to_string() })?;
        if out.status.success() {
            Ok(String::from_utf8_lossy(&out.stdout).into_owned())
        } else {
            Err(GitError {
                command: args.join(" "),
                message: String::from_utf8_lossy(&out.stderr).trim().to_owned(),
            })
        }
    }

    /// The tag pointing at `rev`, if any (the newest when several do).
    #[must_use]
    pub fn tag_at(&self, rev: &str) -> Option<String> {
        let tags = self.run(&["tag", "--points-at", rev, "--sort=-creatordate"]).ok()?;
        tags.lines().next().map(str::to_owned)
    }

    /// The newest tag before `rev`: reachable from it, not pointing at it. With
    /// `finals_only`, candidates (tags with a `-`, like `v1.5.0-rc.1`) are skipped, so a final
    /// version's changes reach back to the previous final version.
    #[must_use]
    pub fn tag_before(&self, rev: &str, finals_only: bool) -> Option<String> {
        let from = if self.tag_at(rev).is_some() { format!("{rev}^") } else { rev.to_owned() };
        let mut args = vec!["describe", "--tags", "--abbrev=0"];
        if finals_only {
            args.extend(["--exclude", "*-*"]);
        }
        args.push(&from);
        self.run(&args).ok().map(|t| t.trim().to_owned())
    }

    /// The commit date of `rev`, `YYYY-MM-DD`.
    ///
    /// # Errors
    /// `rev` doesn't exist.
    pub fn date(&self, rev: &str) -> Result<String, GitError> {
        Ok(self.run(&["log", "-1", "--format=%cs", rev, "--"])?.trim().to_owned())
    }

    /// The commits after `from` up to `to` (all of them without `from`), newest first,
    /// leaving out merge commits.
    ///
    /// # Errors
    /// A revision doesn't exist.
    pub fn commits(&self, from: Option<&str>, to: &str) -> Result<Vec<Commit>, GitError> {
        let range = from.map_or_else(|| to.to_owned(), |f| format!("{f}..{to}"));
        let out = self.run(&["log", "--no-merges", "--format=%H%x00%B%x1e", &range, "--"])?;
        Ok(out
            .split('\u{1e}')
            .filter_map(|c| {
                let (hash, message) = c.trim_start_matches('\n').split_once('\0')?;
                Some(Commit { hash: hash.to_owned(), message: message.trim().to_owned() })
            })
            .collect())
    }

    /// A file's contents at `rev`, or `None` if it isn't there.
    #[must_use]
    pub fn file_at(&self, rev: &str, path: &str) -> Option<String> {
        self.run(&["show", &format!("{rev}:{path}")]).ok()
    }

    /// The files directly in `dir` at `rev`.
    #[must_use]
    pub fn files_in(&self, rev: &str, dir: &str) -> Vec<String> {
        self.run(&["ls-tree", "--name-only", rev, &format!("{}/", dir.trim_end_matches('/'))])
            .map_or_else(|_| Vec::new(), |out| out.lines().map(str::to_owned).collect())
    }
}
