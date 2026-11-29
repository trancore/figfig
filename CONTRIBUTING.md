# Contributing to figfig

[日本語](CONTRIBUTING.ja.md)

We welcome bug reports, feature suggestions, and pull requests. You can contribute fixes, command completions, tests, and documentation.

## Report a bug or suggest a feature

Search [GitHub Issues](https://github.com/trancore/figfig/issues) for existing reports before opening a new issue.

Include these details in a bug report.

- Your figfig, macOS, zsh, and terminal versions. For an integrated terminal, include the editor or IDE version.
- The shortest sequence that reproduces the problem, including what you typed or pressed.
- What you expected to happen and what happened instead.
- Relevant `figfig doctor` output for popup, permission, or connection problems. Remove personal information such as usernames and local paths before sharing.

For a feature suggestion, describe what you are trying to do and give an example of the behavior you would like. For setup and display problems, see [Troubleshooting](website/i18n/en/docusaurus-plugin-content-docs/current/guides/troubleshooting.md).

## Open a pull request

1. Fork the repository on GitHub, clone your fork, and create a branch from `main`.
2. Follow the [development and build guide](website/i18n/en/docusaurus-plugin-content-docs/current/development/build.md) to set up your environment and run the checks relevant to your change.
3. If you edit `specs/index.ts`, run `pnpm run specs` and include the updated `assets/specs.json` in the same pull request. See [command definitions](website/i18n/en/docusaurus-plugin-content-docs/current/development/specifications.md) for examples.
4. Push your branch to your fork and open a pull request against `trancore/figfig`'s `main`. Explain what changed and why, link any related issue, and list the checks you ran and their results.
