#![cfg_attr(windows, windows_subsystem = "windows")]
use serde_json::Value;
use std::{
    io::{BufRead, BufReader},
    process::{ChildStdin, Command, Stdio},
    sync::Mutex,
};
use tauri::{State, ipc::Channel};

#[derive(Default)]
struct Session {
    busy: bool,
    pipe: Option<ChildStdin>,
}
type Control = Mutex<Session>;

#[tauri::command]
fn stop(state: State<'_, Control>) {
    if let Ok(mut session) = state.lock() {
        session.pipe.take();
    }
}

#[tauri::command]
async fn execute(
    action: String,
    session: String,
    minutes: u16,
    events: Channel<Value>,
    state: State<'_, Control>,
) -> Result<(), String> {
    if !matches!(session.as_str(), "desktop" | "rust") {
        return Err("Session inconnue.".into());
    }
    let source = session;
    if !matches!(action.as_str(), "preview" | "run" | "diagnose") || !(1..=1440).contains(&minutes)
    {
        return Err("Paramètres invalides.".into());
    }
    let mut child = {
        let mut session = state.lock().map_err(|_| "Session indisponible.")?;
        if session.busy {
            return Err("Une opération est déjà en cours.".into());
        }
        let mut program = std::env::current_exe().map_err(|_| "Chemin du moteur indisponible.")?;
        program.set_file_name(format!("idle-master-cli{}", std::env::consts::EXE_SUFFIX));
        let mut cmd = Command::new(program);
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x08000000);
        }
        let mut child = cmd
            .args(["__desktop", &action, &minutes.to_string(), &source])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|_| "Moteur introuvable. Relancez la compilation Windows.")?;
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
    if stopped || matches!(result, Ok(true)) {
        Ok(())
    } else {
        Err("Vérifiez votre session Steam et votre connexion, puis réessayez.".into())
    }
}

fn main() {
    tauri::Builder::default()
        .manage(Control::default())
        .invoke_handler(tauri::generate_handler![execute, stop])
        .run(tauri::generate_context!())
        .expect("Desktop runtime failed");
}
