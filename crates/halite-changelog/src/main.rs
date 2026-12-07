//! `halite-changelog`: previews a project's changelog from its repository and uploads it to
//! Halite Deploy (epic E8).

use std::io::{BufRead, Write};
use std::path::PathBuf;
use std::process::ExitCode;

use halite_changelog::publish::{self, Target};
use halite_changelog::rules::{Matched, Rules};
use halite_changelog::{BuildError, Options, RULES_FILE, build, git::Repo, render, summary};

const USAGE: &str = "Usage:
  halite-changelog preview [--repo DIR] [--from REV] [--to REV] [--version V] [--config FILE] [--json]
      The release's changelog: from the previous tag (or --from) to --to (default HEAD).
      The version is the tag at --to, or Unreleased. --json prints the JSON Halite Deploy takes.
  halite-changelog publish (--changelog NAME | --project NAME) [--server URL] [--repo DIR] [--from REV] [--to REV] [--version V] [--config FILE]
      Uploads the release to Halite Deploy, as preview reads it. The upload token comes from
      HALITE_CHANGELOG_TOKEN; the address from --server or HALITE_DEPLOY_URL.
  halite-changelog check [--repo DIR] [--config FILE]
      Checks the rules file (default .halite/changelog.toml).
  halite-changelog test [--repo DIR] [--config FILE] [LINE...]
      How the rules read each commit message (or each line of standard input).
  halite-changelog --version";

#[derive(Debug, Default)]
struct Args {
    command: String,
    repo: Option<PathBuf>,
    from: Option<String>,
    to: Option<String>,
    version: Option<String>,
    config: Option<PathBuf>,
    changelog: Option<String>,
    project: Option<String>,
    server: Option<String>,
    json: bool,
    lines: Vec<String>,
}

fn parse(mut it: impl Iterator<Item = String>) -> Result<Args, String> {
    let mut a = Args { command: it.next().ok_or("say what to do")?, ..Args::default() };
    while let Some(arg) = it.next() {
        let mut value = |name: &str| it.next().ok_or_else(|| format!("{name} needs a value"));
        match arg.as_str() {
            "--repo" => a.repo = Some(value("--repo")?.into()),
            "--from" => a.from = Some(value("--from")?),
            "--to" => a.to = Some(value("--to")?),
            "--version" => a.version = Some(value("--version")?),
            "--config" => a.config = Some(value("--config")?.into()),
            "--changelog" => a.changelog = Some(value("--changelog")?),
            "--project" => a.project = Some(value("--project")?),
            "--server" => a.server = Some(value("--server")?),
            "--json" => a.json = true,
            s if s.starts_with("--") => return Err(format!("unknown option {s}")),
            _ if a.command == "test" => a.lines.push(arg),
            _ => return Err(format!("unexpected {arg:?}")),
        }
    }
    Ok(a)
}

/// The rules file's text: `--config`, else the repository's, else none (the defaults).
fn rules_text(a: &Args, dir: &std::path::Path) -> Result<Option<String>, String> {
    match &a.config {
        Some(path) => std::fs::read_to_string(path).map(Some).map_err(|e| format!("{}: {e}", path.display())),
        None => match std::fs::read_to_string(dir.join(RULES_FILE)) {
            Ok(text) => Ok(Some(text)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(format!("{RULES_FILE}: {e}")),
        },
    }
}

fn why(m: Matched) -> String {
    match m {
        Matched::Rule(i) => format!("Rule {i}"),
        Matched::Drop(i) => format!("Leave out {i}"),
        Matched::Trailer => "Changelog: trailer".to_owned(),
        Matched::None => "Not matched".to_owned(),
    }
}

fn run(a: &Args) -> Result<(), String> {
    let dir = a.repo.clone().unwrap_or_else(|| PathBuf::from("."));
    let text = rules_text(a, &dir)?;
    let mut out = std::io::stdout().lock();
    match a.command.as_str() {
        "check" => {
            let rules =
                text.as_deref().map(Rules::parse).transpose().map_err(|e| format!("{RULES_FILE}: {e}"))?;
            let said = match rules {
                Some(r) => format!("The rules are valid ({:?} preset).", r.preset).to_lowercase(),
                None => format!("There's no {RULES_FILE}: the defaults apply (Conventional Commits)."),
            };
            writeln!(out, "{}", capital(&said)).map_err(|e| e.to_string())
        }
        "test" => {
            let rules = text
                .as_deref()
                .map(Rules::parse)
                .transpose()
                .map_err(|e| format!("{RULES_FILE}: {e}"))?
                .unwrap_or_default();
            let lines: Vec<String> = if a.lines.is_empty() {
                std::io::stdin()
                    .lock()
                    .lines()
                    .map_while(Result::ok)
                    .filter(|l| !l.trim().is_empty())
                    .collect()
            } else {
                a.lines.clone()
            };
            for line in lines {
                let r = rules.read_commit(&line.replace("\\n", "\n"), None);
                let reads_as = match &r.entry {
                    None => "left out".to_owned(),
                    Some(e) => {
                        let category = e.category.map_or("held to sort", |c| c.heading());
                        let mut s = category.to_owned();
                        if e.breaking {
                            s.push_str(" · Breaking");
                        }
                        if let Some(area) = &e.area {
                            s = format!("{s} · {area}");
                        }
                        format!("{s} · {}", e.text)
                    }
                };
                writeln!(out, "{line}\n  → {reads_as} ({})", why(r.matched)).map_err(|e| e.to_string())?;
            }
            Ok(())
        }
        "publish" => publish_release(a, &dir, text),
        "preview" => {
            let opts = Options {
                from: a.from.clone(),
                to: a.to.clone().unwrap_or_else(|| "HEAD".to_owned()),
                version: a.version.clone(),
                rules: text,
            };
            let built = build(&Repo::new(&dir), &opts).map_err(|e: BuildError| e.to_string())?;
            for w in &built.warnings {
                eprintln!("halite-changelog: {w}");
            }
            if a.json {
                let json = serde_json::to_string_pretty(&built.release).map_err(|e| e.to_string())?;
                return writeln!(out, "{json}").map_err(|e| e.to_string());
            }
            let from = built.release.previous.as_deref().unwrap_or("the first commit");
            writeln!(out, "From {from} to {}. {}.", opts.to, summary(&built.reads))
                .map_err(|e| e.to_string())?;
            if let Some(next) = &built.release.suggested {
                writeln!(out, "Suggested version: {next}.").map_err(|e| e.to_string())?;
            }
            writeln!(out, "\n{}", render::markdown(&built.release)).map_err(|e| e.to_string())
        }
        other => Err(format!("unknown command {other:?}")),
    }
}

/// `publish`: builds the release as `preview` does and uploads it. A build failure is
/// reported to Halite Deploy before exiting, so admins see why nothing arrived.
fn publish_release(a: &Args, dir: &std::path::Path, rules: Option<String>) -> Result<(), String> {
    let target = match (&a.changelog, &a.project) {
        (Some(c), None) => Target::Changelog(c.clone()),
        (None, Some(p)) => Target::Project(p.clone()),
        _ => return Err("say which changelog: --changelog NAME (or --project NAME)".into()),
    };
    let (Target::Changelog(name) | Target::Project(name)) = &target;
    publish::check_name(name).map_err(|e| e.to_string())?;
    let server = a
        .server
        .clone()
        .or_else(|| std::env::var(publish::SERVER_VAR).ok())
        .ok_or_else(|| format!("say where Halite Deploy is: --server URL or {}", publish::SERVER_VAR))?;
    let server = publish::check_server(&server).map_err(|e| e.to_string())?;
    let token = publish::token_from_env().map_err(|e| e.to_string())?;
    let opts = Options {
        from: a.from.clone(),
        to: a.to.clone().unwrap_or_else(|| "HEAD".to_owned()),
        version: a.version.clone(),
        rules,
    };
    let built = match build(&Repo::new(dir), &opts) {
        Ok(b) => b,
        Err(e) => {
            let version = a.version.clone().unwrap_or_else(|| opts.to.clone());
            publish::report_failure(
                &server,
                &target,
                &token,
                &version,
                &format!("halite-changelog reported \"{e}\""),
            );
            return Err(e.to_string());
        }
    };
    for w in &built.warnings {
        eprintln!("halite-changelog: {w}");
    }
    publish::upload(&server, &target, &token, &built.release).map_err(|e| e.to_string())?;
    let n = built.release.entries.len();
    let mut out = std::io::stdout().lock();
    writeln!(
        out,
        "Uploaded {} to {name}: {n} change{}.",
        built.release.version,
        if n == 1 { "" } else { "s" }
    )
    .map_err(|e| e.to_string())
}

fn capital(s: &str) -> String {
    let mut c = s.chars();
    c.next().map_or_else(String::new, |f| f.to_uppercase().chain(c).collect())
}

fn main() -> ExitCode {
    let mut args = std::env::args().skip(1).peekable();
    match args.peek().map(String::as_str) {
        None | Some("-h" | "--help" | "help") => {
            println!("{USAGE}");
            return ExitCode::SUCCESS;
        }
        Some("--version") => {
            println!("halite-changelog {}", env!("CARGO_PKG_VERSION"));
            return ExitCode::SUCCESS;
        }
        _ => {}
    }
    let a = match parse(args) {
        Ok(a) => a,
        Err(e) => {
            eprintln!("halite-changelog: {e}\n\n{USAGE}");
            return ExitCode::from(2);
        }
    };
    match run(&a) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("halite-changelog: {e}");
            ExitCode::FAILURE
        }
    }
}
