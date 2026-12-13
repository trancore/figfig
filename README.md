# figfig

[日本語](README.ja.md)

figfig adds Fig-style popup completions and inline suggestions based on your zsh history. Use the `figfig` CLI to install the shell integration, change settings, or pause completions.

figfig was built using vibe coding.

**Requires macOS 13 or later and zsh 5.9 or later.** figfig recognizes Terminal.app, iTerm2, and the integrated terminals in VS Code, Cursor, Zed, and major JetBrains IDEs. See [Compatibility](website/i18n/en/docusaurus-plugin-content-docs/current/reference/compatibility.md) for host-specific requirements and verification status.

## Install

Install from the `trancore/tap` Homebrew tap. See [GitHub Releases](https://github.com/trancore/figfig/releases) for available versions.

```sh
brew install trancore/tap/figfig
figfig setup
figfig permissions
```

The Homebrew formula builds figfig from source, so it requires the Xcode Command Line Tools. Homebrew installs Node.js, pnpm, and Rust as build dependencies.

`figfig setup` appends the shell integration to `.zshrc` and backs up the existing file as `.zshrc.figfig-backup`. Running setup again does not add a duplicate line. If you set `ZDOTDIR`, setup uses the `.zshrc` in that directory.

`figfig permissions` opens macOS System Settings. Enable figfig under Accessibility. The command automatically restarts the popup helper when it detects the permission. Once the command finishes, run `figfig doctor` and check for `Accessibility: true`. If it still reports `Accessibility: false` after you enable figfig, run `figfig stop && figfig start` and check again.

Open a new zsh session. The shell starts the popup helper automatically in the background.

To try it, type `git ch` in your terminal and use ↑ / ↓ to select a suggestion.

If you manage `.zshrc` yourself, add the following line at the end of the file in place of running `figfig setup`.

```sh
eval "$(figfig init zsh)"
```

## Integrated terminals

VS Code and Cursor use Accessibility to position the popup. Use `figfig setup terminal` to enable the optional cursor tracker. `figfig doctor` reports an unconfigured tracker without failing once Accessibility is granted.

In Zed, Accessibility access lets figfig position the popup below the input in the bottom terminal. Use `figfig setup terminal` to enable the cursor tracker and place the popup next to the cursor. The older `figfig setup zed` command is also available. Use `figfig setup terminal --remove` to remove the shared tracker.

JetBrains IDEs use the figfig Terminal plugin. Run `python3 scripts/build-jetbrains-plugin.py` to generate `target/editors/figfig-terminal.zip`, then install the ZIP from the IDE's Plugins settings. See [the JetBrains installation steps](website/i18n/en/docusaurus-plugin-content-docs/current/getting-started/installation.md#use-jetbrains-integrated-terminals).

## Settings and controls

```sh
figfig config                       # Show current settings as JSON
figfig config get history           # Check the history suggestion setting
figfig config set history false     # Turn off history suggestions
figfig config set popup true        # Turn on the popup
figfig config set max-candidates 6  # Set the candidate limit (3–12)
figfig config path                  # Show the settings file path
figfig pause                        # Pause
figfig resume                       # Resume
figfig doctor                       # Diagnose connection, permissions, and positioning
```

figfig saves settings in `~/Library/Application Support/figfig/settings.json` and notifies connected shells of changes. A pause lasts until the current helper exits. The legacy `figfig settings` command still shows the current settings.

Use `figfig start` and `figfig stop` to manage the helper manually. Opening a new shell after stopping the helper starts it again. To keep figfig disabled, change the settings or the initialization line in `.zshrc`.

| Key | Popup visible | Normal behavior |
| --- | --- | --- |
| ↑ / ↓ | Select a suggestion | Original history or cursor action |
| Tab | Insert the selected suggestion | No action while figfig popup completions are enabled |
| Enter | Insert the selected suggestion | Original zsh action |
| Esc | Dismiss the popup | Original zsh action |
| → at the end of the line | Accept the history suggestion | Original zsh action |

Tab or Enter inserts the selected suggestion. When there are more suggestions at the new cursor position, they appear automatically. Press Enter when the list is empty, or press Esc and then Enter, to run the command. A directory is inserted as `src`, and selecting a child extends it to a path such as `src/components`.

Tab returns to its original zsh behavior when the popup is disabled, figfig is paused, or the helper disconnects.

The popup shows one suggestion per row and uses seven colors for labels and icons by candidate type. A tinted background and a left-edge marker identify the selection. The selected suggestion's description appears in the footer. See [Basic usage](website/i18n/en/docusaurus-plugin-content-docs/current/guides/usage.md) for the color key and keyboard controls.

figfig completes command names, paths, and common subcommands and options for git, brew, npm, pnpm, Yarn, and docker. It also suggests local Git branches and package scripts. For Yarn, it completes workspace names and scripts in the selected workspace.

```sh
figfig complete 'git ch'        # Inspect completion results as JSON
figfig complete 'pnpm run ' .   # Inspect package.json script suggestions
figfig complete 'yarn workspace ' /path/to/monorepo
```

## Build from source

You need Node.js 24.15 or later in the 24.x series, or Node.js 26 or later, along with pnpm 12.21.0, Rust 1.90 or later, and the Xcode Command Line Tools. The `packageManager` field pins pnpm, while `pnpm-lock.yaml` and `Cargo.lock` pin dependencies.

```sh
pnpm install --frozen-lockfile --ignore-scripts
pnpm run build:release
./target/release/figfig setup
./target/release/figfig permissions
```

The build produces the CLI at `target/release/figfig` and the popup helper at `target/release/bundle/macos/figfig.app`. The CLI starts the helper internally. The Homebrew formula installs the CLI in `bin/figfig` and the helper in `libexec`.

For development, `pnpm run dev` starts the popup helper. To preview the rendering in a browser, run `pnpm run dev:ui` and open `http://localhost:1420/?preview=1`.

## Limitations and privacy

- figfig uses no AI, sign-in, network requests during completion, telemetry, or separate history store.
- The shell sends its input buffer and working directory to the local helper over a user-only Unix socket. zsh handles history internally.
- Git branch lookup is read-only. Completion does not run the input or execute package scripts.
- Unsupported syntax, including command substitutions and redirections, produces no suggestions. Completion is limited to figfig’s built-in definitions and generators.
- Use `figfig doctor` to diagnose popup display problems. In Zed, figfig can use the cursor row and column reported by the bottom terminal and its estimated bounds to position the popup. When the cursor cell is unavailable, figfig places the popup at the bottom of the frontmost Zed window.
- The initial release supports local zsh sessions in the listed terminals. SSH sessions, tmux, and other shells or terminals are outside that scope.
- The helper uses local ad-hoc signing. It has no Developer ID signature or notarization, so an update may require granting Accessibility access again.

See the [release guide](website/i18n/en/docusaurus-plugin-content-docs/current/releasing.md), [verification notes](website/i18n/en/docusaurus-plugin-content-docs/current/verification.md), and [architecture overview](website/i18n/en/docusaurus-plugin-content-docs/current/architecture.md).

## Tests and command definitions

```sh
pnpm run check
pnpm test
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo build -p figfig-cli --locked
pnpm run test:shell
```

The CLI and zsh integration tests use temporary HOME and ZDOTDIR paths, test background processes, a PTY, and Unix sockets. They leave your `.zshrc` and macOS permissions intact.

Edit the TypeScript command definitions in `specs/index.ts` and run `pnpm run specs` to generate `assets/specs.json` for Rust. The generated JSON is part of the source tree, so figfig can run without Node.js or pnpm after installation. For tests and local development, use `FIGFIG_CONFIG_DIR`, `FIGFIG_RUNTIME_DIR`, and `FIGFIG_APP` to override the corresponding paths.

## Documentation site

The Docusaurus site is available in English and Japanese. The Japanese source lives in `docs/`, the English source and UI translations in `website/i18n/en/`, and the site configuration in `website/`.

```sh
pnpm --dir website install --frozen-lockfile --ignore-scripts
pnpm run docs:dev
```

Open `http://localhost:3000/` for Japanese. For English, run `pnpm run docs:dev --locale en` and open `http://localhost:3000/en/`. See the [documentation site guide](website/i18n/en/docusaurus-plugin-content-docs/current/development/documentation.md) for build and GitHub Pages publishing instructions.

## Contributing

See the [contribution guide](CONTRIBUTING.md) to report a bug, suggest a feature, or open a pull request. If the popup does not appear, see [Troubleshooting](website/i18n/en/docusaurus-plugin-content-docs/current/guides/troubleshooting.md).

## License

[MIT License](LICENSE)
