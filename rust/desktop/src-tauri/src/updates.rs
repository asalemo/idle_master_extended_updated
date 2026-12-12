//! Stable releases from the project repository only. No account data or Steam client is involved.
use crate::qr::main_only;
use reqwest::{Client, Url, redirect::Policy};
use semver::Version;
use serde_json::{Value, json};
use std::time::Duration;
use tauri::WebviewWindow;

const API: &str = "https://api.github.com/repos/asalemo/idle-master-rust/releases/latest";
const REPO: &str = "https://github.com/asalemo/idle-master-rust";
const CURRENT: &str = env!("CARGO_PKG_VERSION");
type Result<T> = std::result::Result<T, ()>;

#[derive(Debug, PartialEq)]
struct Release {
    version: Version,
    signed: bool,
}

fn platform() -> Option<&'static str> {
    match (std::env::consts::OS, std::env::consts::ARCH) {
        ("windows", "x86_64") => Some("win32-x64.msi"),
        ("macos", "aarch64") => Some("darwin-arm64.dmg"),
        ("linux", "x86_64") => Some("linux-x64.deb"),
        _ => None,
    }
}

fn artifact(version: &Version, target: &str) -> String {
    format!("IdleMaster-{version}-{target}")
}
fn update_asset(version: &Version, target: &str) -> String {
    let suffix = if target == "darwin-arm64.dmg" {
        "darwin-arm64.app.tar.gz"
    } else {
        target
    };
    artifact(version, suffix)
}

fn select(doc: &Value, current: &str, target: &str) -> Result<Option<Release>> {
    if doc.get("draft") != Some(&Value::Bool(false))
        || doc.get("prerelease") != Some(&Value::Bool(false))
    {
        return Ok(None);
    }
    let tag = doc["tag_name"].as_str().ok_or(())?;
    let Some(tag) = tag.strip_prefix('v') else {
        return Ok(None);
    };
    let Ok(version) = Version::parse(tag) else {
        return Ok(None);
    };
    if !version.pre.is_empty()
        || !version.build.is_empty()
        || version.major < 2
        || version <= Version::parse(current).map_err(|_| ())?
    {
        return Ok(None);
    }
    let assets = doc["assets"].as_array().ok_or(())?;
    let has = |filename: &str| {
        assets.iter().any(|a| {
            a["state"] == "uploaded"
                && a["name"] == filename
                && a["size"].as_u64().is_some_and(|s| s > 0)
        })
    };
    if !has(&artifact(&version, target)) {
        return Ok(None);
    }
    let update = update_asset(&version, target);
    let signed = has(&update) && has(&format!("{update}.sig"));
    Ok(Some(Release { version, signed }))
}

// Keep requests independent of Steam cookies. GitHub redirects release files to its asset CDN.
fn allowed(url: &Url) -> bool {
    url.scheme() == "https"
        && url.username().is_empty()
        && url.password().is_none()
        && url.port().is_none()
        && matches!(
            url.host_str(),
            Some(
                "github.com"
                    | "api.github.com"
                    | "release-assets.githubusercontent.com"
                    | "objects.githubusercontent.com"
            )
        )
}
fn client() -> Result<Client> {
    Client::builder()
        .user_agent("IdleMasterRust-Updates")
        .https_only(true)
        .redirect(Policy::custom(|attempt| {
            if attempt.previous().len() < 4 && allowed(attempt.url()) {
                attempt.follow()
            } else {
                attempt.stop()
            }
        }))
        .connect_timeout(Duration::from_secs(5))
        .timeout(Duration::from_secs(60))
        .build()
        .map_err(|_| ())
}

fn missing_stable(url: &str, status: reqwest::StatusCode) -> bool {
    url == API && status == reqwest::StatusCode::NOT_FOUND
}

async fn get(c: &Client, url: &str, max: usize, seconds: u64) -> Result<Option<Vec<u8>>> {
    if !allowed(&Url::parse(url).map_err(|_| ())?) {
        return Err(());
    }
    let mut res = c
        .get(url)
        .timeout(Duration::from_secs(seconds))
        .send()
        .await
        .map_err(|_| ())?;
    // A project with only prereleases has no latest stable release yet.
    if missing_stable(url, res.status()) {
        return Ok(None);
    }
    if res.status() != reqwest::StatusCode::OK
        || res.content_length().is_some_and(|n| n > max as u64)
    {
        return Err(());
    }
    let mut data = Vec::new();
    while let Some(chunk) = res.chunk().await.map_err(|_| ())? {
        if chunk.len() > max - data.len() {
            return Err(());
        }
        data.extend_from_slice(&chunk);
    }
    Ok(Some(data))
}

async fn latest(c: &Client) -> Result<Option<Release>> {
    let Some(data) = get(c, API, 1024 * 1024, 12).await? else {
        return Ok(None);
    };
    select(
        &serde_json::from_slice(&data).map_err(|_| ())?,
        CURRENT,
        platform().ok_or(())?,
    )
}

#[cfg(any(windows, target_os = "macos"))]
fn install_key() -> Option<&'static str> {
    let key = option_env!("IDLE_UPDATE_PUBKEY")?.trim();
    if key.is_empty() {
        return None;
    }
    let exe = std::env::current_exe().ok()?;
    // Portable builds stay portable. A user must explicitly install the packaged version.
    #[cfg(windows)]
    let installed = exe.parent()?
        == std::path::Path::new(&std::env::var_os("LOCALAPPDATA")?).join("IdleMasterRustApp");
    #[cfg(target_os = "macos")]
    let installed = exe.starts_with("/Applications/Idle Master.app/Contents/MacOS");
    installed.then_some(key)
}

#[cfg(not(any(windows, target_os = "macos")))]
fn install_key() -> Option<&'static str> {
    None
}

#[tauri::command]
pub async fn check_update(window: WebviewWindow) -> Result<Option<Value>> {
    main_only(&window).map_err(|_| ())?;
    Ok(latest(&client()?).await?.map(|release| {
        json!({
            "version": release.version.to_string(),
            "installable":release.signed && install_key().is_some()
        })
    }))
}

#[tauri::command]
pub fn open_releases(window: WebviewWindow) -> Result<()> {
    main_only(&window).map_err(|_| ())?;
    tauri_plugin_opener::open_url(format!("{REPO}/releases"), None::<&str>).map_err(|_| ())
}

#[cfg(any(windows, target_os = "macos"))]
mod signed {
    use super::*;
    use crate::Control;
    use tauri::Manager;
    use tauri_plugin_updater::UpdaterExt;

    struct Busy<'a>(&'a Control);
    impl Drop for Busy<'_> {
        fn drop(&mut self) {
            if let Ok(mut state) = self.0.lock() {
                state.busy = false
            }
        }
    }

    async fn apply(window: &WebviewWindow, wanted: String) -> Result<()> {
        let key = install_key().ok_or(())?;
        let c = client()?;
        let release = latest(&c)
            .await?
            .filter(|r| r.signed && r.version.to_string() == wanted)
            .ok_or(())?;
        let file = update_asset(&release.version, platform().ok_or(())?);
        let url = format!("{REPO}/releases/download/v{}/{file}", release.version);
        let signature =
            String::from_utf8(get(&c, &format!("{url}.sig"), 16384, 15).await?.ok_or(())?)
                .map_err(|_| ())?;
        // restore_update enforces a signed version, even if a release tag was rewritten.
        let update = window
            .app_handle()
            .updater_builder()
            .pubkey(key)
            .endpoints(vec![Url::parse(API).map_err(|_| ())?])
            .map_err(|_| ())?
            .build()
            .map_err(|_| ())?
            .restore_update(json!({"version":wanted,"url":url,"signature":signature.trim()}))
            .map_err(|_| ())?
            .ok_or(())?;
        let bytes = get(&c, &url, 128 * 1024 * 1024, 60).await?.ok_or(())?;
        update.verify(&bytes).map_err(|_| ())?;
        tauri::async_runtime::spawn_blocking(move || update.install(bytes).map_err(|_| ()))
            .await
            .map_err(|_| ())?
    }

    pub async fn install_update(window: WebviewWindow, version: String) -> Result<()> {
        main_only(&window).map_err(|_| ())?;
        let control = window.state::<Control>();
        {
            let mut session = control.lock().map_err(|_| ())?;
            if session.busy
                || session.pipe.is_some()
                || window.get_webview_window("steam-sign-in").is_some()
            {
                return Err(());
            }
            session.busy = true;
        }
        let _busy = Busy(&control);
        apply(&window, version).await
    }
}
#[tauri::command]
pub async fn install_update(window: WebviewWindow, version: String) -> Result<()> {
    #[cfg(any(windows, target_os = "macos"))]
    {
        signed::install_update(window, version).await
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        let _ = (window, version);
        Err(())
    }
}

#[cfg(any(windows, target_os = "macos"))]
pub fn configure(builder: tauri::Builder<tauri::Wry>) -> tauri::Builder<tauri::Wry> {
    match install_key() {
        Some(key) => builder.plugin(tauri_plugin_updater::Builder::new().pubkey(key).build()),
        None => builder,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture() -> Value {
        json!({"tag_name":"v2.0.0","draft":false,"prerelease":false,
          "assets":[{"name":"IdleMaster-2.0.0-win32-x64.msi","state":"uploaded","size":20},
            {"name":"IdleMaster-2.0.0-win32-x64.msi.sig","state":"uploaded","size":10}]})
    }
    #[test]
    fn stable_and_matching_asset_only() {
        let mut d = fixture();
        let pick = |d: &Value| select(d, "2.0.0-rc.1", "win32-x64.msi").unwrap();
        assert!(pick(&d).unwrap().signed);
        assert!(select(&d, "2.0.0", "win32-x64.msi").unwrap().is_none());
        assert!(select(&d, "2.0.0-rc.1", "linux-x64.deb").unwrap().is_none());
        d["assets"][1]["size"] = json!(0);
        assert!(!pick(&d).unwrap().signed);
        d["assets"][0]["state"] = json!("starter");
        assert!(pick(&d).is_none());
        for tag in [
            "v1.12.1",
            "v2.0.0-rc.3",
            "v3.0.0+build",
            "other",
            "v4.1.0/../",
        ] {
            let mut d = fixture();
            d["tag_name"] = json!(tag);
            assert!(pick(&d).is_none());
        }
        for field in ["draft", "prerelease"] {
            let mut d = fixture();
            d[field] = json!(true);
            assert!(pick(&d).is_none());
        }
    }
    #[test]
    fn only_a_missing_latest_release_is_empty() {
        use reqwest::StatusCode;
        assert!(missing_stable(API, StatusCode::NOT_FOUND));
        assert!(!missing_stable(REPO, StatusCode::NOT_FOUND));
        assert!(!missing_stable(API, StatusCode::FORBIDDEN));
        assert!(!missing_stable(API, StatusCode::TOO_MANY_REQUESTS));
    }
    #[test]
    fn no_external_redirects_or_credentials() {
        for value in [
            "http://github.com",
            "https://github.com.example.net",
            "https://github.com@localhost",
            "https://github.com:8080",
            "https://example.net",
        ] {
            assert!(!allowed(&Url::parse(value).unwrap()));
        }
        assert!(allowed(&Url::parse(API).unwrap()));
    }
}
