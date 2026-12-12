#![cfg_attr(windows, windows_subsystem = "windows")]
mod preflight;
mod qr;
mod updates;
use serde_json::Value;
use std::io::Write;
use std::{
    io::{BufRead, BufReader},
    process::{ChildStdin, Command, Stdio},
    sync::Mutex,
};
use tauri::{Manager, WebviewWindow};
use tauri::{State, ipc::Channel};
use zeroize::Zeroizing;

#[derive(Default)]
struct Session {
    busy: bool,
    token: Option<Zeroizing<String>>,
    pipe: Option<ChildStdin>,
}
type Control = Mutex<Session>;

#[tauri::command]
fn stop(window: WebviewWindow, state: State<'_, Control>) {
    if qr::signal(&window, false).is_err() {
        return;
    }
    if let Ok(mut session) = state.lock() {
        session.pipe.take();
    }
}

#[tauri::command]
fn clear_memory(window: WebviewWindow, state: State<'_, Control>) {
    if qr::main_only(&window).is_err() {
        return;
    }
    if let Ok(mut session) = state.lock() {
        session.token.take();
    }
}

#[tauri::command]
fn skip(window: WebviewWindow, state: State<'_, Control>, id: u32) -> Result<(), String> {
    qr::main_only(&window)?;
    let mut session = state.lock().map_err(|_| "Session indisponible")?;
    let pipe = session.pipe.as_mut().ok_or("Session inactive")?;
    writeln!(pipe, "skip {id}").map_err(|_| "Session inactive".to_owned())
}
fn validate(
    session: &str,
    action: &str,
    remember: bool,
    token: &str,
) -> Result<&'static str, &'static str> {
    if session == "new"
        && action == "preview"
        && !token.is_empty()
        && token.len() <= 16384
        && token.bytes().all(|c| c.is_ascii_graphic())
    {
        return Ok(if remember { "remember" } else { "manual" });
    }
    if token.is_empty() && !remember {
        match session {
            "demo" => return Ok("demo"),
            "memory" => return Ok("manual"),
            "rust" => return Ok("rust"),
            "desktop" if cfg!(windows) => return Ok("desktop"),
            _ => (),
        }
    }
    Err("Vérifiez la session sélectionnée et la saisie.")
}

fn recovery_flag(
    source: &str,
    action: &str,
    choice: Option<&str>,
) -> Result<Option<&'static str>, &'static str> {
    match (source, action, choice) {
        ("rust" | "demo", "preview" | "run" | "discard", Some("save")) => Ok(Some("--recovery")),
        ("rust" | "demo", "run", Some("resume")) => Ok(Some("--resume")),
        ("rust", "forget", None) | (_, "preview" | "run" | "diagnose", None) => Ok(None),
        _ => Err("Paramètres de reprise invalides."),
    }
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
async fn execute(
    selection: (Vec<u32>, bool),
    recovery: Option<String>,
    action: String,
    session: String,
    token: String,
    remember: bool,
    minutes: u16,
    events: Channel<Value>,
    window: WebviewWindow,
) -> Result<(), String> {
    qr::main_only(&window)?;
    let (session, token) = if session == "qr" {
        if recovery.is_some()
            || action != "preview"
            || !token.is_empty()
            || !(1..=1440).contains(&minutes)
        {
            return Err("Requête QR invalide.".into());
        }
        (
            "new".to_owned(),
            qr::authorize(window.clone(), events.clone()).await?,
        )
    } else {
        (session, Zeroizing::new(token))
    };
    let state = window.state::<Control>();
    let source = validate(&session, &action, remember, &token)?;
    let flag = recovery_flag(source, &action, recovery.as_deref())?;
    let fresh = session == "new";
    let memory = session == "memory";
    if !(1..=1440).contains(&minutes) {
        return Err("Paramètres invalides.".into());
    }
    if action == "run"
        && (selection.0.is_empty() || selection.0.len() > 40000 || selection.0.contains(&0))
    {
        return Err("Sélection invalide".into());
    }
    let mut child = {
        let mut session = state.lock().map_err(|_| "Session indisponible.")?;
        if session.busy {
            return Err("Une opération est déjà en cours.".into());
        }
        let secret = if memory {
            Some(
                session
                    .token
                    .as_ref()
                    .ok_or("Session temporaire expirée.")?
                    .as_str(),
            )
        } else if fresh {
            Some(token.as_str())
        } else {
            None
        };
        let mut cmd = Command::new(preflight::engine()?);
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x08000000);
        }
        if action == "forget" {
            cmd.arg("forget");
        } else {
            cmd.args(["__desktop", &action, &minutes.to_string(), source])
                .args(flag);
        }
        let mut child = cmd
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|_| "Moteur introuvable. Relancez la compilation.")?;
        if action == "run"
            && !child
                .stdin
                .as_mut()
                .is_some_and(|p| writeln!(p, "{}", serde_json::json!(selection)).is_ok())
        {
            let _ = child.kill();
            let _ = child.wait();
            return Err("Sélection invalide".into());
        }
        if let Some(value) = secret
            && !child
                .stdin
                .as_mut()
                .is_some_and(|p| writeln!(p, "{value}").is_ok())
        {
            let _ = child.kill();
            let _ = child.wait();
            return Err("Impossible de transmettre la session.".into());
        }
        session.busy = true;
        session.pipe = child.stdin.take();
        child
    };
    let result = tauri::async_runtime::spawn_blocking(move || {
        if let Some(output) = child.stdout.take() {
            for line in BufReader::new(output).lines().map_while(Result::ok) {
                if let Ok(data) = serde_json::from_str::<Value>(&line)
                    && data.get("type").is_some()
                    && events.send(data).is_err()
                {
                    let _ = child.kill();
                    break;
                }
            }
        }
        child.wait().is_ok_and(|s| s.success())
    })
    .await;
    let mut session = state.lock().map_err(|_| "Session indisponible.")?;
    session.busy = false;
    let stopped = session.pipe.take().is_none();
    if fresh && !stopped && !remember && matches!(result, Ok(true)) {
        session.token = Some(token);
    }
    if stopped || matches!(result, Ok(true)) {
        Ok(())
    } else {
        Err("Vérifiez votre session Steam et votre connexion, puis réessayez.".into())
    }
}

fn main() {
    let builder = tauri::Builder::default();
    #[cfg(any(windows, target_os = "macos"))]
    let builder = updates::configure(builder);
    builder
        .manage(Control::default())
        .manage(qr::Pending::default())
        .on_window_event(|window, event| {
            if window.label() == "main"
                && matches!(event, tauri::WindowEvent::Destroyed)
                && let Some(login) = window.get_webview_window("steam-sign-in")
            {
                let _ = login.destroy();
            }
        })
        .invoke_handler(tauri::generate_handler![
            execute,
            preflight::check_files,
            updates::check_update,
            updates::open_releases,
            updates::install_update,
            skip,
            stop,
            clear_memory,
            qr::confirm_qr
        ])
        .run(tauri::generate_context!())
        .expect("Desktop runtime failed");
}

#[test]
fn explicit_session_sources() {
    assert_eq!(
        validate("new", "preview", true, "synthetic"),
        Ok("remember")
    );
    assert_eq!(validate("new", "preview", false, "synthetic"), Ok("manual"));
    assert!(validate("rust", "run", true, "test").is_err());
    assert!(validate("new", "run", false, "test").is_err());
    assert!(validate("new", "preview", false, "x\nstop").is_err());
    assert_eq!(
        validate("desktop", "preview", false, "").is_ok(),
        cfg!(windows)
    );
    assert_eq!(validate("memory", "run", false, ""), Ok("manual"));
}
#[test]
fn recovery_requires_explicit_saved_or_demo_scope() {
    for src in ["rust", "demo"] {
        assert_eq!(recovery_flag(src, "preview", None), Ok(None));
        assert_eq!(
            recovery_flag(src, "run", Some("resume")),
            Ok(Some("--resume"))
        );
        assert!(recovery_flag(src, "discard", None).is_err());
        assert!(recovery_flag(src, "preview", Some("resume")).is_err());
    }
    assert_eq!(recovery_flag("rust", "forget", None), Ok(None));
    for src in ["remember", "desktop", "manual", "demo"] {
        assert!(recovery_flag(src, "forget", None).is_err());
    }
    for src in ["remember", "desktop", "manual"] {
        assert!(recovery_flag(src, "run", Some("save")).is_err());
        assert!(recovery_flag(src, "discard", Some("save")).is_err());
    }
}
