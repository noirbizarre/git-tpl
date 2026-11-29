//! Local and per-user preferences, read from Git configuration.
//!
//! The split with `.config/git.tpl.toml` follows one rule: **would a new
//! contributor cloning this repository need it to be true?** The template
//! source, yes — a fresh clone must be understandable without any Git
//! configuration at all. `tpl.autoPush`, no — that is a statement about how one
//! person works. See `docs/architecture/adr/010-config-location.md`.

use crate::git::{GitBackend, GitError};

/// The remote used by `fetch` and `push` when none is configured.
pub const DEFAULT_REMOTE: &str = "origin";

/// Keys, namespaced under `tpl.` like every other Git extension.
mod keys {
    pub const REMOTE: &str = "tpl.remote";
    pub const AUTO_PUSH: &str = "tpl.autoPush";
    pub const INTERACTIVE: &str = "tpl.interactive";
    pub const TEST_COMMANDS: &str = "tpl.testCommands";
    pub const LOG_RELATIVE_DATE: &str = "tpl.log.relativeDate";
}

/// Read an arbitrary Git configuration value, to seed a prompt.
///
/// Deliberately outside `tpl.*`: a template asks for `user.name`, and Git's own
/// precedence — repository, user, system — decides what that is. The result may
/// only pre-fill a prompt. It never reaches the rendered tree except as an
/// answer a human accepted, which is recorded in `.config/git.tpl.toml` like
/// any other. See `docs/architecture/adr/006-no-runtime-context.md`.
///
/// An empty value counts as unset, so a blank `user.name` falls back to the
/// template's own default rather than pre-filling a prompt with nothing.
pub fn seed(repo: &dyn GitBackend, key: &str) -> Result<Option<String>, GitError> {
    Ok(repo
        .config_string(key)?
        .filter(|value| !value.trim().is_empty()))
}

/// Resolved preferences.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Preferences {
    /// The remote for `fetch` and `push`.
    pub remote: String,
    /// Whether to push the rendered ref when update creates a rendered commit.
    pub auto_push: bool,
    /// Whether to prompt for unanswered questions.
    pub interactive: bool,
    /// Whether `git tpl test` runs a case's `[commands]` at all. See ADR-027.
    pub test_commands: bool,
    /// Whether log dates are relative rather than absolute UTC dates.
    pub log_relative_date: bool,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            remote: DEFAULT_REMOTE.to_string(),
            // Both default to the least surprising thing. Pushing a ref nobody
            // asked to share, or silently accepting defaults for questions a
            // template just added, are each worse than the extra command.
            auto_push: false,
            interactive: true,
            // Opt-out, not opt-in: a suite whose setup/teardown silently
            // never ran would report false confidence, which is worse than
            // the machine it happens to run on having no sandboxing story.
            test_commands: true,
            log_relative_date: true,
        }
    }
}

impl Preferences {
    /// Preserve the personal command opt-out even without an invocation repository.
    pub fn global_test_commands<G: GitBackend>() -> Result<bool, GitError> {
        Ok(G::global_config_bool(keys::TEST_COMMANDS)?.unwrap_or(Self::default().test_commands))
    }

    /// Read preferences from a repository.
    ///
    /// libgit2's configuration snapshot applies Git's own precedence —
    /// repository, then user, then system — so `git config tpl.remote` and
    /// git-tpl always agree about what is in effect.
    pub fn load(repo: &dyn GitBackend) -> Result<Self, GitError> {
        let defaults = Self::default();
        Ok(Self {
            remote: repo
                .config_string(keys::REMOTE)?
                .filter(|s| !s.trim().is_empty())
                .unwrap_or(defaults.remote),
            auto_push: repo
                .config_bool(keys::AUTO_PUSH)?
                .unwrap_or(defaults.auto_push),
            interactive: repo
                .config_bool(keys::INTERACTIVE)?
                .unwrap_or(defaults.interactive),
            test_commands: repo
                .config_bool(keys::TEST_COMMANDS)?
                .unwrap_or(defaults.test_commands),
            log_relative_date: repo
                .config_bool(keys::LOG_RELATIVE_DATE)?
                .unwrap_or(defaults.log_relative_date),
        })
    }

    /// Apply command-line overrides, which win over everything.
    pub fn with_overrides(mut self, overrides: Overrides<'_>) -> Self {
        if let Some(remote) = overrides.remote {
            self.remote = remote.to_string();
        }
        // `--push` can only turn pushing on. There is no `--no-push`, because
        // `tpl.autoPush` is opt-in, so the only way to reach here with it set
        // is to have asked for it.
        if overrides.push {
            self.auto_push = true;
        }
        if overrides.non_interactive {
            self.interactive = false;
        }
        // `--skip-commands` can only disable, mirroring `non_interactive`
        // above and unlike `push`: there is no way to force `[commands]` back
        // on from the command line once `tpl.testCommands false` has said no
        // — running `git tpl test` at all is already all the consent this
        // needs (ADR-027), so a flag has nothing left to grant.
        if overrides.skip_commands {
            self.test_commands = false;
        }
        self
    }

    /// The refspec that fetches template refs into the remote's namespace.
    ///
    /// Passed per-invocation rather than written into `.git/config`, so that a
    /// plain `git fetch` stays plain — including for contributors who never run
    /// git-tpl and never configured anything.
    pub fn fetch_refspec(&self) -> String {
        format!("+refs/tpl/*:refs/remotes/{}/tpl/*", self.remote)
    }
}

/// What the command line said, for the preferences it can override.
///
/// A struct rather than three positional booleans: `fetch` and `push` accept
/// neither `--push` nor `--defaults`, and were passing `false, false` for
/// parameters that mean nothing to them — which reads as a decision when it is
/// an absence. `..Default::default()` says the absence out loud.
#[derive(Debug, Clone, Copy, Default)]
pub struct Overrides<'a> {
    /// `--remote <name>`.
    pub remote: Option<&'a str>,
    /// `--push`.
    pub push: bool,
    /// `--defaults`: there is nobody to prompt.
    pub non_interactive: bool,
    /// `--skip-commands`.
    pub skip_commands: bool,
}

/// The refspec that pushes one template ref.
///
/// Explicit and never forced: a rendered ref is history others may have merged
/// from, and overwriting it destroys the merge base their next update needs.
pub fn push_refspec(ref_name: &str) -> String {
    format!("{ref_name}:{ref_name}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::git::libgit2::LibGit2;

    fn repo() -> (tempfile::TempDir, LibGit2) {
        let dir = tempfile::tempdir().unwrap();
        let repo = LibGit2::init(dir.path()).unwrap();
        (dir, repo)
    }

    /// A fresh clone must work with no configuration at all.
    #[test]
    fn an_unconfigured_repository_gets_sensible_defaults() {
        let (_dir, repo) = repo();
        let preferences = Preferences::load(&repo).unwrap();

        assert_eq!(preferences.remote, "origin");
        assert!(!preferences.auto_push, "pushing must be opt-in");
        assert!(preferences.interactive);
        assert!(preferences.test_commands, "commands run unless disabled");
        assert!(preferences.log_relative_date);
    }

    #[test]
    fn configuration_overrides_the_defaults() {
        let (_dir, repo) = repo();
        repo.set_config_str("tpl.remote", "upstream").unwrap();
        repo.set_config_bool("tpl.autoPush", true).unwrap();
        repo.set_config_bool("tpl.interactive", false).unwrap();
        repo.set_config_bool("tpl.testCommands", false).unwrap();
        repo.set_config_bool("tpl.log.relativeDate", false).unwrap();

        let preferences = Preferences::load(&repo).unwrap();

        assert_eq!(preferences.remote, "upstream");
        assert!(preferences.auto_push);
        assert!(!preferences.interactive);
        assert!(!preferences.test_commands);
        assert!(!preferences.log_relative_date);
    }

    /// `--skip-commands` can turn `[commands]` off; nothing can force it back
    /// on once configuration has said no.
    #[test]
    fn skip_commands_can_only_disable() {
        let (_dir, repo) = repo();
        repo.set_config_bool("tpl.testCommands", false).unwrap();

        let preferences = Preferences::load(&repo).unwrap().with_overrides(Overrides {
            skip_commands: false,
            ..Default::default()
        });

        assert!(
            !preferences.test_commands,
            "an absent --skip-commands must not re-enable what configuration disabled"
        );
    }

    #[test]
    fn a_command_line_flag_beats_configuration() {
        let (_dir, repo) = repo();
        repo.set_config_str("tpl.remote", "upstream").unwrap();

        let preferences = Preferences::load(&repo).unwrap().with_overrides(Overrides {
            remote: Some("fork"),
            ..Default::default()
        });

        assert_eq!(preferences.remote, "fork");
    }

    #[test]
    fn an_empty_configured_remote_falls_back_to_the_default() {
        let (_dir, repo) = repo();
        repo.set_config_str("tpl.remote", "  ").unwrap();

        assert_eq!(Preferences::load(&repo).unwrap().remote, "origin");
    }

    /// Writing this into `.git/config` would change what a bare `git fetch`
    /// does for everyone who clones, which is precisely what must not happen.
    #[test]
    fn the_fetch_refspec_targets_the_remotes_namespace() {
        let preferences = Preferences {
            remote: "upstream".into(),
            ..Preferences::default()
        };
        assert_eq!(
            preferences.fetch_refspec(),
            "+refs/tpl/*:refs/remotes/upstream/tpl/*"
        );
    }

    /// No leading `+`. A rendered ref is history others may have merged from.
    #[test]
    fn the_push_refspec_is_never_forced() {
        let refspec = push_refspec("refs/tpl/demo");
        assert_eq!(refspec, "refs/tpl/demo:refs/tpl/demo");
        assert!(!refspec.starts_with('+'));
    }
}
