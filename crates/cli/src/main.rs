mod bridge;
mod config;
mod cursor;
mod helper;
mod setup;

use anyhow::{bail, Context, Result};
use figfig_core::{runtime, ClientMessage, CompletionRequest, Engine, ServerMessage};
use helper::{ensure_running, exchange, require_ack};
use std::{path::PathBuf, time::Duration};
use tokio::net::UnixStream;

const HELP: &str = "figfig — local terminal autocomplete

  figfig setup          Install zsh integration (backs up .zshrc)
  figfig setup terminal Install and enable integrated-terminal cursor tracking
  figfig setup terminal --remove
                        Disable and remove shared cursor tracking
  figfig setup zed      Compatibility alias for setup terminal
  figfig init zsh       Print zsh integration
  figfig config         Show configuration
  figfig config get KEY
  figfig config set KEY VALUE
                        Keys: popup, history, max-candidates
  figfig config path    Show configuration file path
  figfig pause          Pause suggestions temporarily
  figfig resume         Resume suggestions
  figfig permissions    Open macOS permissions and wait for Accessibility access
  figfig doctor         Check helper connection and permissions
  figfig start          Ensure the background popup helper is running
  figfig stop           Stop the background helper
  figfig complete TEXT [DIR]  Inspect local completions

After setup, the helper starts automatically when you use zsh.
No settings window or menu bar application is required.";

const PERMISSIONS_HELP: &str = "Usage: figfig permissions

Open macOS System Settings and wait up to 2 minutes for you to enable figfig
under Accessibility. If permission is granted, refresh the popup helper.";

#[tokio::main]
async fn main() {
    if let Err(error) = run().await {
        eprintln!("figfig: {error:#}");
        std::process::exit(1);
    }
}

async fn run() -> Result<()> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("--version" | "-V") => println!("figfig {}", env!("CARGO_PKG_VERSION")),
        Some("init") if args.get(1).map(String::as_str) == Some("zsh") => {
            let exe = std::env::current_exe()?;
            println!(
                "typeset -g _FIGFIG_BIN={}",
                figfig_core::parser::shell_quote(&exe.to_string_lossy())
            );
            print!("{}", include_str!("../../../shell/figfig.zsh"));
        }
        Some("setup") if args.len() == 1 => setup::run()?,
        Some("setup")
            if matches!(args.get(1).map(String::as_str), Some("terminal" | "zed"))
                && args.len() == 2 =>
        {
            cursor::setup(false).await?
        }
        Some("setup")
            if matches!(args.get(1).map(String::as_str), Some("terminal" | "zed"))
                && args.get(2).map(String::as_str) == Some("--remove")
                && args.len() == 3 =>
        {
            cursor::setup(true).await?
        }
        Some("start") => {
            ensure_running().await?;
            println!("figfig popup helper is running in the background.");
        }
        Some("stop") => require_ack(exchange(ClientMessage::Shutdown).await?)?,
        Some("doctor") => doctor().await?,
        Some("config" | "settings") => configure(&args[1..]).await?,
        Some("pause" | "resume") => {
            ensure_running().await?;
            let paused = args[0] == "pause";
            require_ack(exchange(ClientMessage::SetPaused { paused }).await?)?;
            println!(
                "{}",
                if paused {
                    "Suggestions paused."
                } else {
                    "Suggestions resumed."
                }
            );
        }
        Some("permissions") => match &args[1..] {
            [] => permissions().await?,
            [flag] if matches!(flag.as_str(), "--help" | "-h") => println!("{PERMISSIONS_HELP}"),
            _ => bail!("Usage: figfig permissions"),
        },
        Some("bridge") => {
            let session_id = args.get(1).context("bridge requires a session ID")?;
            bridge::run(session_id.clone()).await?;
        }
        Some("complete") => complete(&args[1..])?,
        Some("--help" | "-h") | None => println!("{HELP}"),
        _ => bail!("Unknown command. Run figfig --help."),
    }
    Ok(())
}

async fn configure(args: &[String]) -> Result<()> {
    if let config::ConfigResult::Changed = config::run(args)? {
        // Persist preferences without starting the helper just to edit a file.
        if UnixStream::connect(runtime::socket_path()?).await.is_ok() {
            require_ack(exchange(ClientMessage::ReloadSettings).await?)?;
        }
        println!("Configuration saved.");
    }
    Ok(())
}

async fn permissions() -> Result<()> {
    ensure_running().await?;
    let Some(previous_pid) = helper::request_accessibility().await? else {
        println!("Accessibility permission is already granted.");
        return Ok(());
    };

    println!("Enable figfig in macOS System Settings under Accessibility or Device Control and Data Access.");
    let verify_with_doctor = "Run `figfig doctor` to check Accessibility";
    let app = helper::app_location().context(verify_with_doctor)?;
    if let Some(bundle) = app
        .canonicalize()
        .ok()
        .filter(|path| path.extension().is_some_and(|extension| extension == "app"))
    {
        println!(
            "If figfig is missing from the list, use + to add {}.",
            bundle.display()
        );
    }
    println!("Waiting up to 2 minutes for Accessibility permission…");
    tokio::time::timeout(Duration::from_secs(120), async {
        while !helper::check_accessibility(&app).await? {
            tokio::time::sleep(Duration::from_secs(1)).await;
        }
        Ok::<_, anyhow::Error>(())
    })
    .await
    .context("Timed out waiting for Accessibility permission")
    .and_then(|result| result)
    .context(verify_with_doctor)?;
    helper::restart_helper(previous_pid)
        .await
        .context(verify_with_doctor)?;
    match exchange(ClientMessage::Status)
        .await
        .context(verify_with_doctor)?
    {
        ServerMessage::Status {
            accessibility: true,
            ..
        } => {
            println!("Accessibility permission is granted. Run `figfig doctor` to verify.");
        }
        ServerMessage::Status {
            accessibility: false,
            ..
        } => {
            bail!("Accessibility is still unavailable after restarting the popup helper. {verify_with_doctor}.");
        }
        ServerMessage::Error { message } => bail!("{verify_with_doctor}: {message}"),
        _ => bail!("Unexpected helper status. {verify_with_doctor}."),
    }
    Ok(())
}

fn complete(args: &[String]) -> Result<()> {
    let buffer = args
        .first()
        .context("Usage: figfig complete 'git ch' [directory]")?;
    let cwd = args
        .get(1)
        .map(PathBuf::from)
        .unwrap_or(std::env::current_dir()?);
    let request = CompletionRequest {
        session_id: "cli".into(),
        revision: 1,
        buffer: buffer.clone(),
        cursor: buffer.chars().count(),
        cwd: cwd.to_string_lossy().into(),
        terminal_pid: 0,
        terminal_size: None,
    };
    let response = Engine::new().complete(&request, 12);
    println!("{}", serde_json::to_string_pretty(&response)?);
    Ok(())
}

async fn doctor() -> Result<()> {
    println!(
        "figfig {}\nRuntime: {}\nSettings: {}",
        env!("CARGO_PKG_VERSION"),
        runtime::runtime_dir()?.display(),
        runtime::settings_path().display()
    );
    let _ = runtime::load_settings()?;
    match exchange(ClientMessage::Status).await? {
        ServerMessage::Status {
            version,
            paused,
            accessibility,
            terminal,
            error,
            cursor_tracker_error,
            zed_window_popup,
        } => {
            println!("Protocol: {version}\nPaused: {paused}\nAccessibility: {accessibility}\nFocused terminal: {}", terminal.as_deref().unwrap_or("none"));
            let host = terminal
                .as_deref()
                .and_then(figfig_core::terminal::host_for_name);
            let electron = host.is_some_and(|host| host.family == "electron");
            let optional_tracker_error = if electron && accessibility {
                cursor_tracker_error.as_deref().or_else(|| {
                    // Older helpers report tracker state through the general diagnostic.
                    error
                        .as_deref()
                        .filter(|error| error.starts_with("Cursor Tracking is "))
                })
            } else {
                None
            };
            if let Some(error) = error
                .as_deref()
                .filter(|error| Some(*error) != optional_tracker_error)
            {
                println!("Position tracking: {error}");
            }
            if host.is_some_and(|host| host.family == "jetbrains") {
                println!("Cursor positioning: figfig Terminal plugin (JetBrains). See the installation guide to install the plugin.");
            } else if zed_window_popup {
                println!("Popup positioning: Zed window (cursor tracking unavailable).");
            } else if electron {
                println!("Cursor positioning: Accessibility; optional InputMethodKit fallback (`figfig setup terminal`).");
                if !accessibility {
                    bail!("Run figfig permissions to enable integrated-terminal focus detection.");
                }
                if let Some(error) = optional_tracker_error {
                    println!(
                        "Optional InputMethodKit fallback (if you choose to enable it): {error}"
                    );
                }
                return Ok(());
            } else if terminal
                .as_deref()
                .is_some_and(figfig_core::terminal::uses_cursor_tracker)
            {
                println!("Cursor positioning: InputMethodKit (requires `figfig setup terminal`).");
            } else if !accessibility {
                bail!("Run figfig permissions to enable terminal cursor positioning.");
            }
            if error.is_some() {
                bail!(
                    "Cursor positioning is unavailable; see the Position tracking diagnosis above."
                );
            }
        }
        ServerMessage::Error { message } => bail!("{message}"),
        _ => bail!("Unexpected application response"),
    }
    Ok(())
}
