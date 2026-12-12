use super::{candidate, CommandSpec, OptionSpec, SubcommandSpec};
use crate::{generators::package_scripts, Candidate};
use std::{fs, path::Path};
use workspaces::{yarn_current_package, yarn_project_root, yarn_workspaces};

mod workspaces;

pub(super) fn complete(
    spec: &CommandSpec,
    words: &[String],
    prefix: &str,
    cwd: &Path,
) -> (Vec<Candidate>, bool) {
    let absolute_cwd = fs::canonicalize(cwd).ok();
    YarnCommand {
        options: &spec.options,
        subcommands: &spec.subcommands,
        generator: None,
        script_shorthand: true,
        forward_arguments: false,
    }
    .complete(words, prefix, absolute_cwd.as_deref().unwrap_or(cwd))
}

struct YarnArguments<'a> {
    positionals: &'a [String],
    expecting_value: bool,
    options_ended: bool,
    top_level: bool,
    binaries_only: bool,
}

impl<'a> YarnArguments<'a> {
    fn parse(words: &'a [String], options: &[OptionSpec], trailing_options: bool) -> Self {
        let mut args = Self {
            positionals: &[],
            expecting_value: false,
            options_ended: false,
            top_level: false,
            binaries_only: false,
        };
        for (index, word) in words.iter().enumerate() {
            if std::mem::take(&mut args.expecting_value) {
                continue;
            }
            if word == "--" {
                args.options_ended = true;
                if args.positionals.is_empty() {
                    args.positionals = &words[index + 1..];
                }
                break;
            }
            if word.starts_with('-') && word != "-" {
                let assignment = word.split_once('=');
                let name = assignment.map_or(word.as_str(), |(name, _)| name);
                args.expecting_value = assignment.is_none()
                    && options
                        .iter()
                        .any(|option| option.name == name && option.takes_value);
                args.top_level |= matches!(name, "-T" | "--top-level");
                args.binaries_only |= matches!(name, "-B" | "--binaries-only");
            } else if args.positionals.is_empty() {
                args.positionals = &words[index..];
                if !trailing_options {
                    break;
                }
            }
        }
        args
    }
}

struct YarnCommand<'a> {
    options: &'a [OptionSpec],
    subcommands: &'a [SubcommandSpec],
    generator: Option<&'a str>,
    script_shorthand: bool,
    forward_arguments: bool,
}

impl YarnCommand<'_> {
    fn complete(&self, words: &[String], prefix: &str, cwd: &Path) -> (Vec<Candidate>, bool) {
        let trailing_options =
            self.subcommands.is_empty() && self.generator.is_none() && !self.forward_arguments;
        let args = YarnArguments::parse(words, self.options, trailing_options);
        if args.expecting_value {
            return (Vec::new(), false);
        }
        if prefix.starts_with('-')
            && !args.options_ended
            && (args.positionals.is_empty() || trailing_options)
        {
            let options = self
                .options
                .iter()
                .map(|o| candidate(&o.name, &o.description, "option"));
            return (options.collect(), false);
        }
        if self.generator == Some("packageScripts") {
            if args.positionals.is_empty() && !args.binaries_only {
                let package = if args.top_level {
                    yarn_project_root(cwd)
                } else {
                    yarn_current_package(cwd)
                };
                return (package.map(package_scripts).unwrap_or_default(), true);
            }
            return (Vec::new(), true);
        }

        let workspaces;
        let (positionals, cwd) = if self.generator == Some("yarnWorkspaces") {
            workspaces = yarn_workspaces(cwd);
            let Some((name, rest)) = args.positionals.split_first() else {
                let names = workspaces
                    .keys()
                    .map(|name| candidate(name, "Yarn workspace", "subcommand"));
                return (names.collect(), false);
            };
            let Some(directory) = workspaces.get(name) else {
                return (Vec::new(), true);
            };
            (rest, directory.as_path())
        } else {
            (args.positionals, cwd)
        };

        if let Some((name, rest)) = positionals.split_first() {
            let Some(sub) = self.subcommands.iter().find(|sub| sub.name == *name) else {
                return (Vec::new(), true);
            };
            return Self {
                options: &sub.options,
                subcommands: &sub.subcommands,
                generator: sub.generator.as_deref(),
                script_shorthand: false,
                forward_arguments: sub.forward_arguments,
            }
            .complete(rest, prefix, cwd);
        }

        let mut candidates: Vec<_> = self
            .subcommands
            .iter()
            .map(|sub| candidate(&sub.name, &sub.description, "subcommand"))
            .collect();
        if self.script_shorthand {
            if let Some(package) = yarn_current_package(cwd) {
                candidates.extend(package_scripts(package));
            }
        }
        (candidates, true)
    }
}
