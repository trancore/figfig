use crate::helper::{self, ensure_running, exchange};
use anyhow::{bail, Context, Result};
use figfig_core::{ClientMessage, ServerMessage};
use std::time::Duration;

const HELP: &str = "Usage: figfig permissions

Open macOS System Settings and wait up to 2 minutes for you to enable figfig
under Accessibility. If permission is granted, refresh the popup helper.";
const GRANT_TIMEOUT: Duration = Duration::from_secs(120);
const VERIFY_WITH_DOCTOR: &str = "Run `figfig doctor` to check Accessibility";

pub async fn run(args: &[String]) -> Result<()> {
    match args {
        [] => request().await,
        [flag] if matches!(flag.as_str(), "--help" | "-h") => {
            println!("{HELP}");
            Ok(())
        }
        _ => bail!("Usage: figfig permissions"),
    }
}

async fn request() -> Result<()> {
    ensure_running().await?;
    let Some(previous_pid) = helper::request_accessibility().await? else {
        println!("Accessibility permission is already granted.");
        return Ok(());
    };

    println!("Enable figfig in macOS System Settings under Accessibility or Device Control and Data Access.");
    let app = helper::app_location().context(VERIFY_WITH_DOCTOR)?;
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
    helper::wait_for_accessibility(&app, GRANT_TIMEOUT)
        .await
        .context(VERIFY_WITH_DOCTOR)?;
    helper::restart_helper(previous_pid)
        .await
        .context(VERIFY_WITH_DOCTOR)?;

    let status = exchange(ClientMessage::Status)
        .await
        .context(VERIFY_WITH_DOCTOR)?;
    match status {
        ServerMessage::Status {
            accessibility: true,
            ..
        } => {
            println!("Accessibility permission is granted. Run `figfig doctor` to verify.");
            Ok(())
        }
        ServerMessage::Status {
            accessibility: false,
            ..
        } => {
            bail!("Accessibility is still unavailable after restarting the popup helper. {VERIFY_WITH_DOCTOR}.");
        }
        ServerMessage::Error { message } => bail!("{VERIFY_WITH_DOCTOR}: {message}"),
        _ => bail!("Unexpected helper status. {VERIFY_WITH_DOCTOR}."),
    }
}
