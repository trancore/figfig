use anyhow::{bail, Context, Result};
use figfig_core::{
    runtime,
    transport::{write_frame, FrameReader},
    ClientMessage, ServerMessage, CHECK_ACCESSIBILITY_ARG,
};
use std::{
    io::ErrorKind,
    os::unix::process::CommandExt,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::Duration,
};
use tokio::{io::BufReader, net::UnixStream};

pub fn app_location() -> Result<PathBuf> {
    if let Some(path) = std::env::var_os("FIGFIG_APP") {
        return Ok(path.into());
    }
    let exe = std::env::current_exe()?.canonicalize()?;
    let bin = exe.parent().context("No executable directory")?;
    let candidates = [
        bin.join("../libexec/figfig.app"),
        bin.join("bundle/macos/figfig.app"),
        bin.join("figfig-desktop"),
    ];
    candidates
        .into_iter()
        .find(|p| p.exists())
        .context("Popup helper not found. Build with pnpm run build:release, or reinstall figfig.")
}

fn helper_executable(path: &Path) -> PathBuf {
    if path.extension().is_some_and(|s| s == "app") {
        path.join("Contents/MacOS/figfig-desktop")
    } else {
        path.to_owned()
    }
}

fn spawn_helper() -> Result<std::process::Child> {
    Command::new(helper_executable(&app_location()?))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .process_group(0)
        .spawn()
        .context("Could not start the popup helper")
}

pub async fn ensure_running() -> Result<()> {
    let path = runtime::socket_path()?;
    if UnixStream::connect(&path).await.is_ok() {
        return Ok(());
    }
    let mut child = spawn_helper()?;
    for _ in 0..100 {
        if UnixStream::connect(&path).await.is_ok() {
            return Ok(());
        }
        if let Some(status) = child.try_wait()? {
            // A simultaneous startup may have won the single-instance lock.
            if !status.success() {
                bail!("Popup helper exited with {status}");
            }
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    let _ = child.kill();
    let _ = child.wait();
    bail!("Popup helper did not start within 5 seconds")
}

pub fn require_ack(message: ServerMessage) -> Result<()> {
    match message {
        ServerMessage::Ack => Ok(()),
        ServerMessage::Error { message } => bail!("{message}"),
        _ => bail!("Unexpected helper response"),
    }
}

pub async fn request_accessibility() -> Result<Option<i32>> {
    let (response, stream) = exchange_with_stream(ClientMessage::RequestAccessibility).await?;
    match response {
        ServerMessage::Accessibility { granted: true } => Ok(None),
        ServerMessage::Accessibility { granted: false } => Ok(Some(peer_pid(&stream)?)),
        ServerMessage::Error { message } => bail!("{message}"),
        _ => bail!("Unexpected permission response"),
    }
}

pub async fn check_accessibility(app: &Path) -> Result<bool> {
    let output = tokio::time::timeout(
        Duration::from_secs(2),
        tokio::process::Command::new(helper_executable(app))
            .arg(CHECK_ACCESSIBILITY_ARG)
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .kill_on_drop(true)
            .output(),
    )
    .await
    .context("Accessibility check did not respond within 2 seconds")?
    .context("Could not run the Accessibility check")?;
    if !output.status.success() {
        bail!("Accessibility check exited with {}", output.status);
    }
    match output.stdout.as_slice() {
        b"true\n" => Ok(true),
        b"false\n" => Ok(false),
        _ => bail!("Unexpected Accessibility check output"),
    }
}

pub async fn restart_helper(previous_pid: i32) -> Result<()> {
    let path = runtime::socket_path()?;
    tokio::time::timeout(Duration::from_secs(5), async {
        if let Some(mut stream) = connect_to_process(&path, previous_pid).await? {
            let shutdown = exchange_on(&mut stream, ClientMessage::Shutdown)
                .await
                .and_then(require_ack);
            if let Err(error) = shutdown {
                // Another permissions command may have already stopped this process.
                if connect_to_process(&path, previous_pid).await?.is_some() {
                    return Err(error);
                }
            }
            while connect_to_process(&path, previous_pid).await?.is_some() {
                tokio::time::sleep(Duration::from_millis(50)).await;
            }
        }
        Ok(())
    })
    .await
    .context("Popup helper did not stop within 5 seconds")??;
    ensure_running().await
}

async fn connect_to_process(path: &Path, pid: i32) -> Result<Option<UnixStream>> {
    let stream = match UnixStream::connect(path).await {
        Ok(stream) => stream,
        Err(error)
            if matches!(
                error.kind(),
                ErrorKind::NotFound | ErrorKind::ConnectionRefused
            ) =>
        {
            return Ok(None);
        }
        Err(error) => return Err(error).context("Could not connect to the popup helper"),
    };
    match stream.peer_cred() {
        Ok(credentials) => {
            let peer_pid = credentials
                .pid()
                .context("Could not identify the popup helper process")?;
            Ok((peer_pid == pid).then_some(stream))
        }
        // The peer can finish shutting down between connect and the credential query.
        Err(error) if error.kind() == ErrorKind::NotConnected => Ok(None),
        Err(error) => Err(error).context("Could not identify the popup helper process"),
    }
}

fn peer_pid(stream: &UnixStream) -> Result<i32> {
    stream
        .peer_cred()?
        .pid()
        .context("Could not identify the popup helper process")
}

pub async fn exchange(message: ClientMessage) -> Result<ServerMessage> {
    let (response, _) = exchange_with_stream(message).await?;
    Ok(response)
}

async fn exchange_with_stream(message: ClientMessage) -> Result<(ServerMessage, UnixStream)> {
    let timeout = if matches!(&message, ClientMessage::SetupCursor { .. }) {
        Duration::from_secs(120)
    } else {
        Duration::from_secs(2)
    };
    tokio::time::timeout(timeout, async {
        let mut stream = UnixStream::connect(runtime::socket_path()?)
            .await
            .context("Popup helper is not running. It starts automatically in zsh; use figfig start to check it manually.")?;
        let response = exchange_on(&mut stream, message).await?;
        Ok((response, stream))
    })
    .await
    .context("Popup helper did not respond before the request timed out")?
}

async fn exchange_on(stream: &mut UnixStream, message: ClientMessage) -> Result<ServerMessage> {
    write_frame(stream, &message).await?;
    let mut reader = FrameReader::new(BufReader::new(stream));
    loop {
        let line = reader
            .next_frame()
            .await?
            .context("Popup helper closed the connection")?;
        let message = serde_json::from_slice(&line)?;
        if !matches!(message, ServerMessage::Preferences { .. }) {
            return Ok(message);
        }
    }
}
