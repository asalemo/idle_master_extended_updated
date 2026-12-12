use crate::Control;
use std::{
    sync::{
        Mutex,
        mpsc::{self, Sender},
    },
    time::Duration,
};
use tauri::{
    Manager, Url, WebviewUrl, WebviewWindow, WebviewWindowBuilder, WindowEvent,
    webview::NewWindowResponse,
};
use zeroize::Zeroizing;

const LOGIN: &str = "https://steamcommunity.com/login/home/?goto=me%2Fbadges%2F";
const CANCELLED: &str = "Connexion Steam annulée.";
const RETRY: &str = "Connexion non confirmée. Validez dans Steam Guard avant de réessayer.";
const FAILED: &str = "Fenêtre privée indisponible. Utilisez la saisie manuelle.";
const TIMEOUT: Duration = Duration::from_secs(180);
pub type Pending = Mutex<Option<Sender<bool>>>;

fn allowed(url: &Url) -> bool {
    url.scheme() == "https"
        && url.username().is_empty()
        && url.password().is_none()
        && url.port().is_none()
        && matches!(
            url.host_str(),
            Some("steamcommunity.com" | "login.steampowered.com")
        )
}

fn wait_for_confirmation(rx: &mpsc::Receiver<bool>, timeout: Duration) -> Result<(), &'static str> {
    match rx.recv_timeout(timeout) {
        Ok(true) => Ok(()),
        Ok(false) | Err(mpsc::RecvTimeoutError::Disconnected) => Err(CANCELLED),
        Err(mpsc::RecvTimeoutError::Timeout) => {
            Err("Connexion expirée après 3 minutes. Relancez le QR code.")
        }
    }
}

pub fn main_only(window: &WebviewWindow) -> Result<(), String> {
    if window.label() != "main" {
        return Err("Fenêtre non autorisée.".into());
    }
    Ok(())
}

pub fn signal(window: &WebviewWindow, confirm: bool) -> Result<(), String> {
    main_only(window)?;
    if let Some(tx) = window
        .state::<Pending>()
        .lock()
        .map_err(|_| FAILED)?
        .as_ref()
    {
        let _ = tx.send(confirm);
    }
    Ok(())
}

#[tauri::command]
pub fn confirm_qr(window: WebviewWindow) -> Result<(), String> {
    signal(&window, true)
}

// Only the app's newly created, nonpersistent Steam window participates in this flow.
// The dashboard receives status events only. No account data is read from external browsers.
pub async fn authorize(
    window: WebviewWindow,
    events: tauri::ipc::Channel<serde_json::Value>,
) -> Result<Zeroizing<String>, String> {
    main_only(&window)?;
    let (tx, rx) = mpsc::channel();
    {
        let control = window.state::<Control>();
        let mut session = control.lock().map_err(|_| FAILED)?;
        if session.busy {
            return Err("Une opération est déjà en cours.".into());
        }
        *window.state::<Pending>().lock().map_err(|_| FAILED)? = Some(tx.clone());
        session.busy = true;
    }
    let app = window.app_handle().clone();
    let result = tauri::async_runtime::spawn_blocking(move || -> Result<_, &'static str> {
        let login = WebviewWindowBuilder::new(
            &app,
            "steam-sign-in",
            WebviewUrl::External(Url::parse(LOGIN).map_err(|_| FAILED)?),
        )
        .title("Steam Guard · steamcommunity.com · Revenir à Idle Master après validation")
        .inner_size(990., 740.)
        .incognito(true)
        .devtools(false)
        .on_navigation(allowed)
        .on_new_window(|_, _| NewWindowResponse::Deny)
        .on_download(|_, _| false)
        .build()
        .map_err(|_| FAILED)?;
        login.on_window_event(move |event| {
            if matches!(event, WindowEvent::Destroyed) {
                let _ = tx.send(false);
            }
        });
        let result = (|| {
            events
                .send(serde_json::json!({"type":"qr_ready"}))
                .map_err(|_| CANCELLED)?;
            wait_for_confirmation(&rx, TIMEOUT)?;
            let url = login.url().map_err(|_| CANCELLED)?;
            if !allowed(&url)
                || url.host_str() != Some("steamcommunity.com")
                || url.path().starts_with("/login")
            {
                return Err(RETRY);
            }
            let target = Url::parse("https://steamcommunity.com/").map_err(|_| FAILED)?;
            let cookies = login.cookies_for_url(target).map_err(|_| RETRY)?;
            let mut matching = cookies.iter().filter(|c| {
                c.name() == "steamLoginSecure"
                    && c.secure() == Some(true)
                    && c.domain()
                        .is_none_or(|d| d.trim_start_matches('.') == "steamcommunity.com")
            });
            let session = matching.next().ok_or(RETRY)?;
            if matching.next().is_some() {
                return Err(RETRY);
            }
            Ok(Zeroizing::new(session.value().to_owned()))
        })();
        let _ = login.destroy();
        result
    })
    .await;
    window.state::<Pending>().lock().map_err(|_| FAILED)?.take();
    window.state::<Control>().lock().map_err(|_| FAILED)?.busy = false;
    result.map_err(|_| FAILED)?.map_err(String::from)
}

#[test]
fn restrict_login_hosts() {
    assert!(allowed(&Url::parse(LOGIN).unwrap()));
    assert!(allowed(
        &Url::parse("https://login.steampowered.com/").unwrap()
    ));
    for url in [
        "http://steamcommunity.com/",
        "https://steamcommunity.com.evil.example/",
        "https://user@steamcommunity.com/",
        "https://steamcommunity.com:8443/",
        "tauri://localhost/",
    ] {
        assert!(!allowed(&Url::parse(url).unwrap()));
    }
}

#[test]
fn confirmation_is_required() {
    let (tx, rx) = mpsc::channel();
    assert!(
        wait_for_confirmation(&rx, Duration::ZERO)
            .unwrap_err()
            .contains("expirée")
    );
    tx.send(false).unwrap();
    assert_eq!(wait_for_confirmation(&rx, Duration::ZERO), Err(CANCELLED));
    tx.send(true).unwrap();
    assert_eq!(wait_for_confirmation(&rx, Duration::ZERO), Ok(()));
    drop(tx);
    assert_eq!(wait_for_confirmation(&rx, Duration::ZERO), Err(CANCELLED));
}
