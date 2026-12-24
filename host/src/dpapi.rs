//! Menyegel rahasia agar tidak tersimpan sebagai teks biasa: DPAPI di Windows,
//! AES-256-GCM dengan kunci file 0600 di server Linux (`MW_SEAL_KEY_FILE`).

#[cfg(windows)]
mod imp {
    use base64::{engine::general_purpose::STANDARD, Engine as _};
    use std::{ffi::c_void, ptr};

    #[repr(C)]
    struct Blob {
        len: u32,
        data: *mut u8,
    }

    type Transform = unsafe extern "system" fn(
        *const Blob,
        *const c_void,
        *const Blob,
        *const c_void,
        *const c_void,
        u32,
        *mut Blob,
    ) -> i32;

    #[link(name = "crypt32")]
    extern "system" {
        fn CryptProtectData(
            input: *const Blob,
            description: *const c_void,
            entropy: *const Blob,
            reserved: *const c_void,
            prompt: *const c_void,
            flags: u32,
            output: *mut Blob,
        ) -> i32;
        fn CryptUnprotectData(
            input: *const Blob,
            description: *const c_void,
            entropy: *const Blob,
            reserved: *const c_void,
            prompt: *const c_void,
            flags: u32,
            output: *mut Blob,
        ) -> i32;
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn LocalFree(memory: *mut c_void) -> *mut c_void;
    }

    const UI_FORBIDDEN: u32 = 1;

    fn transform(function: Transform, input: &[u8]) -> Option<Vec<u8>> {
        let source = Blob { len: input.len().try_into().ok()?, data: input.as_ptr().cast_mut() };
        let mut out = Blob { len: 0, data: ptr::null_mut() };
        // SAFETY: `source` menunjuk data yang hidup selama panggilan dan hanya dibaca. Pada keberhasilan, Windows
        // mengisi `out` dengan memori sepanjang `len` yang disalin dulu, lalu dibebaskan dengan LocalFree.
        unsafe {
            if function(&source, ptr::null(), ptr::null(), ptr::null(), ptr::null(), UI_FORBIDDEN, &mut out)
                == 0
            {
                return None;
            }
            let bytes = std::slice::from_raw_parts(out.data, out.len as usize).to_vec();
            LocalFree(out.data.cast());
            Some(bytes)
        }
    }

    pub fn seal(text: &str) -> Option<String> {
        Some(STANDARD.encode(transform(CryptProtectData, text.as_bytes())?))
    }

    pub fn open(sealed: &str) -> Option<String> {
        String::from_utf8(transform(CryptUnprotectData, &STANDARD.decode(sealed).ok()?)?).ok()
    }
}

#[cfg(not(windows))]
mod imp {
    use aes_gcm::{
        aead::{Aead, KeyInit},
        Aes256Gcm, Nonce,
    };
    use base64::{engine::general_purpose::STANDARD, Engine as _};
    use std::{
        fs,
        io::Write,
        os::unix::fs::{OpenOptionsExt, PermissionsExt},
        path::PathBuf,
        sync::OnceLock,
    };

    const PREFIX: &str = "MWSEAL1:";

    fn key_file() -> PathBuf {
        if let Some(path) = std::env::var_os("MW_SEAL_KEY_FILE") {
            return path.into();
        }
        let base = std::env::var_os("MW_DATA_DIR").map(PathBuf::from).unwrap_or_else(|| {
            PathBuf::from(std::env::var_os("HOME").unwrap_or_default())
                .join(".local/share/muse-workspace-server")
        });
        base.join("seal.key")
    }

    /// Kunci 32 byte di file 0600, dibuat sekali. Tanpa kunci ini segel tidak terbaca,
    /// jadi file-nya ikut dicadangkan bersama data server.
    fn key() -> Option<[u8; 32]> {
        static KEY: OnceLock<Option<[u8; 32]>> = OnceLock::new();
        *KEY.get_or_init(|| {
            let path = key_file();
            if let Ok(bytes) = fs::read(&path) {
                return bytes.try_into().ok();
            }
            let mut fresh = [0u8; 32];
            getrandom::fill(&mut fresh).ok()?;
            fs::create_dir_all(path.parent()?).ok()?;
            let mut file =
                fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(&path).ok()?;
            file.write_all(&fresh).ok()?;
            file.sync_all().ok()?;
            let _ = fs::set_permissions(&path, fs::Permissions::from_mode(0o600));
            Some(fresh)
        })
    }

    pub fn seal(text: &str) -> Option<String> {
        let mut nonce = [0u8; 12];
        getrandom::fill(&mut nonce).ok()?;
        let cipher = Aes256Gcm::new(&key()?.into());
        let sealed = cipher.encrypt(Nonce::from_slice(&nonce), text.as_bytes()).ok()?;
        let mut out = nonce.to_vec();
        out.extend(sealed);
        Some(format!("{PREFIX}{}", STANDARD.encode(out)))
    }

    pub fn open(sealed: &str) -> Option<String> {
        let bytes = STANDARD.decode(sealed.strip_prefix(PREFIX)?).ok()?;
        let (nonce, sealed) = bytes.split_at_checked(12)?;
        let cipher = Aes256Gcm::new(&key()?.into());
        String::from_utf8(cipher.decrypt(Nonce::from_slice(nonce), sealed).ok()?).ok()
    }
}

pub use imp::{open, seal};

#[cfg(test)]
mod tests {
    use super::*;
    use base64::{engine::general_purpose::STANDARD, Engine as _};

    #[test]
    fn round_trip_hides_the_text() {
        let sealed = seal("sk-rahasia").unwrap();
        assert!(!sealed.contains("rahasia"));
        assert_eq!(open(&sealed).as_deref(), Some("sk-rahasia"));
        assert_eq!(open("bukan segel"), None);
        assert_eq!(open(&STANDARD.encode(b"rusak")), None);
    }
}
