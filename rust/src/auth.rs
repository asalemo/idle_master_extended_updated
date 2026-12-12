use crate::Result;
use zeroize::Zeroizing;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Source {
    Auto,
    Saved,
    Desktop,
    Prompt,
}

pub fn obtain(source: Source) -> Result<Zeroizing<String>> {
    if source == Source::Desktop && !cfg!(windows) {
        return Err("Legacy sessions require Windows.");
    }
    if source != Source::Prompt
        && let Some(value) = vault::load(source == Source::Desktop)?
    {
        return Ok(value);
    }
    if source == Source::Saved {
        return Err("Saved Rust session unavailable.");
    }
    if source == Source::Desktop {
        return Err("Idle Master desktop session unavailable. Use --prompt.");
    }
    rpassword::prompt_password("Steam Community steamLoginSecure (hidden): ")
        .map(Zeroizing::new)
        .map_err(|_| "Interactive terminal required")
}

pub use vault::{forget, save};
pub(crate) use vault::{read_queue, write_queue};

pub fn from_pipe(input: impl std::io::BufRead) -> Result<Zeroizing<String>> {
    use std::io::BufRead;
    let mut value = Zeroizing::new(String::new());
    let error = "Invalid session input";
    input.take(16385).read_line(&mut value).map_err(|_| error)?;
    if value.pop() != Some('\n') || value.is_empty() || value.contains('\r') {
        return Err(error);
    }
    Ok(value)
}

#[test]
fn bounded_session_frame() {
    let mut pipe = &b"example\nstop\n"[..];
    assert_eq!(from_pipe(&mut pipe).unwrap().as_str(), "example");
    assert_eq!(pipe, b"stop\n");
    assert!(from_pipe(&b"partial"[..]).is_err());
    assert!(from_pipe(&b"\n"[..]).is_err());
    assert!(from_pipe(format!("{}\n", "x".repeat(16385)).as_bytes()).is_err());
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
mod vault {
    use super::*;
    use keyring::{Entry, Error};
    const ERROR: &str = "System keyring unavailable or locked. Use a temporary session.";
    fn queue_entry() -> Result<Entry> {
        Entry::new("com.asalemo.idlemaster", "remaining-queue-v1").map_err(|_| ERROR)
    }
    pub fn read_queue() -> Result<Option<String>> {
        match queue_entry()?.get_password() {
            Ok(s) => Ok(Some(s)),
            Err(Error::NoEntry) => Ok(None),
            Err(_) => Err(ERROR),
        }
    }
    pub fn write_queue(data: Option<&str>) -> Result<()> {
        match data {
            Some(s) => queue_entry()?.set_password(s).map_err(|_| ERROR),
            None => match queue_entry()?.delete_credential() {
                Ok(()) | Err(Error::NoEntry) => Ok(()),
                Err(_) => Err(ERROR),
            },
        }
    }
    fn entry() -> Result<Entry> {
        Entry::new("com.asalemo.idlemaster", "steam-community").map_err(|_| ERROR)
    }
    pub fn load(_: bool) -> Result<Option<Zeroizing<String>>> {
        match entry()?.get_password() {
            Ok(value) => Ok(Some(Zeroizing::new(value))),
            Err(Error::NoEntry) => Ok(None),
            Err(_) => Err(ERROR),
        }
    }
    pub fn save(value: &str) -> Result<()> {
        entry()?.set_password(value).map_err(|_| ERROR)
    }
    pub fn forget() -> Result<()> {
        match entry()?.delete_credential() {
            Ok(()) | Err(Error::NoEntry) => Ok(()),
            Err(_) => Err(ERROR),
        }
    }
}

#[cfg(windows)]
mod vault {
    use super::*;
    use std::{
        fs,
        io::{ErrorKind, Write},
        path::PathBuf,
        ptr::{null, null_mut},
    };
    use windows_sys::Win32::{
        Foundation::LocalFree,
        Security::Cryptography::{
            CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptProtectData, CryptUnprotectData,
        },
    };
    use zeroize::Zeroize;

    const FAILURE: &str =
        "Windows session storage failed. Check your Windows account or use --prompt.";
    fn path(desktop: bool) -> Result<PathBuf> {
        let base = std::env::var_os("LOCALAPPDATA").ok_or(FAILURE)?;
        Ok(PathBuf::from(base).join(if desktop {
            "IdleMasterExtended/steam-session.bin"
        } else {
            "IdleMasterRust/session.bin"
        }))
    }

    fn transform(data: &[u8], encrypt: bool) -> Result<Zeroizing<Vec<u8>>> {
        let input = CRYPT_INTEGER_BLOB {
            cbData: data.len().try_into().map_err(|_| FAILURE)?,
            pbData: data.as_ptr().cast_mut(),
        };
        let mut output = CRYPT_INTEGER_BLOB {
            cbData: 0,
            pbData: null_mut(),
        };
        // DPAPI reads the input only. Windows owns the returned buffer until LocalFree.
        unsafe {
            let ok = if encrypt {
                CryptProtectData(
                    &input,
                    null(),
                    null(),
                    null(),
                    null(),
                    CRYPTPROTECT_UI_FORBIDDEN,
                    &mut output,
                )
            } else {
                CryptUnprotectData(
                    &input,
                    null_mut(),
                    null(),
                    null(),
                    null(),
                    CRYPTPROTECT_UI_FORBIDDEN,
                    &mut output,
                )
            };
            if ok == 0 || output.pbData.is_null() {
                return Err(FAILURE);
            }
            let bytes = std::slice::from_raw_parts_mut(output.pbData, output.cbData as usize);
            let result = Zeroizing::new(bytes.to_vec());
            bytes.zeroize();
            LocalFree(output.pbData.cast());
            Ok(result)
        }
    }

    pub fn read_queue() -> Result<Option<String>> {
        Ok(
            load_at(path(false)?.with_file_name("remaining-queue-v1.bin"), false)?
                .map(|s| s.to_string()),
        )
    }
    pub fn write_queue(data: Option<&str>) -> Result<()> {
        let file = path(false)?.with_file_name("remaining-queue-v1.bin");
        match data {
            Some(s) => save_at(file, s),
            None => forget_at(file),
        }
    }
    pub fn load(desktop: bool) -> Result<Option<Zeroizing<String>>> {
        load_at(path(desktop)?, desktop)
    }

    fn load_at(file: PathBuf, desktop: bool) -> Result<Option<Zeroizing<String>>> {
        let bytes = match fs::read(file) {
            Ok(bytes) => bytes,
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
            Err(_) => return Err(FAILURE),
        };
        let clear = transform(&bytes, false)?;
        let value = if desktop {
            // Borrow only the login field of Idle Master's three-element session array.
            let (_, login, _): (serde_json::Value, &str, serde_json::Value) =
                serde_json::from_slice(&clear).map_err(|_| FAILURE)?;
            login
        } else {
            std::str::from_utf8(&clear).map_err(|_| FAILURE)?
        };
        Ok(Some(Zeroizing::new(value.to_owned())))
    }

    pub fn save(value: &str) -> Result<()> {
        save_at(path(false)?, value)
    }

    fn save_at(file: PathBuf, value: &str) -> Result<()> {
        let encrypted = transform(value.as_bytes(), true)?;
        let dir = file.parent().ok_or(FAILURE)?;
        fs::create_dir_all(dir).map_err(|_| FAILURE)?;
        let mut tmp = tempfile::NamedTempFile::new_in(dir).map_err(|_| FAILURE)?;
        tmp.write_all(&encrypted).map_err(|_| FAILURE)?;
        tmp.persist(file).map_err(|_| FAILURE)?;
        Ok(())
    }

    pub fn forget() -> Result<()> {
        forget_at(path(false)?)
    }

    fn forget_at(file: PathBuf) -> Result<()> {
        match fs::remove_file(file) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(()),
            Err(_) => Err(FAILURE),
        }
    }

    #[test]
    fn save_replace_and_forget() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("test.bin");
        for value in ["synthetic one", "synthetic two"] {
            save_at(file.clone(), value).unwrap();
            assert_eq!(
                load_at(file.clone(), false).unwrap().unwrap().as_str(),
                value
            );
        }
        forget_at(file.clone()).unwrap();
        forget_at(file.clone()).unwrap();
        assert!(load_at(file, false).unwrap().is_none());
    }

    #[test]
    fn windows_roundtrip_and_integrity() {
        let data = b"synthetic test value";
        let mut encrypted = transform(data, true).unwrap();
        assert_ne!(&encrypted[..], data);
        assert_eq!(&transform(&encrypted, false).unwrap()[..], data);
        let last = encrypted.len() - 1;
        encrypted[last] ^= 1;
        assert!(transform(&encrypted, false).is_err());
    }
}
