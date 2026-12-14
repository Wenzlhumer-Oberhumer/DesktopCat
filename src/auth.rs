use std::sync::OnceLock;

const CRED_TARGET_APIKEY: &str = "Mochi/GeminiApiKey";
const CRED_TARGET_OAUTH_LEGACY: &str = "DesktopCat/GoogleOAuth";

#[cfg(target_os = "windows")]
mod win_cred {
    use windows::core::{PCWSTR, PWSTR};
    use windows::Win32::Security::Credentials::{
        CredDeleteW, CredFree, CredReadW, CredWriteW, CREDENTIALW, CRED_FLAGS,
        CRED_PERSIST_LOCAL_MACHINE, CRED_TYPE_GENERIC,
    };

    fn to_wide_nul(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    pub fn read_cred(target: &str) -> Option<String> {
        let wide_target = to_wide_nul(target);
        let mut pcred: *mut CREDENTIALW = std::ptr::null_mut();
        unsafe {
            if CredReadW(PCWSTR(wide_target.as_ptr()), CRED_TYPE_GENERIC, 0, &mut pcred).is_err() {
                return None;
            }
            if pcred.is_null() {
                return None;
            }
            let cred = &*pcred;
            let len = cred.CredentialBlobSize as usize;
            let out = if !cred.CredentialBlob.is_null() && len >= 2 {
                let bytes = std::slice::from_raw_parts(cred.CredentialBlob, len);
                let mut u16s = Vec::with_capacity(len / 2);
                for chunk in bytes.chunks_exact(2) {
                    u16s.push(u16::from_le_bytes([chunk[0], chunk[1]]));
                }
                String::from_utf16_lossy(&u16s).trim().to_string()
            } else {
                String::new()
            };
            CredFree(pcred as *const _);
            if out.is_empty() {
                None
            } else {
                Some(out)
            }
        }
    }

    pub fn write_cred(target: &str, blob: &str, username: &str) -> bool {
        let mut wide_target = to_wide_nul(target);
        let mut wide_user = to_wide_nul(username);
        // Python win32cred writes UTF-16-LE without trailing NUL
        let mut utf16_bytes: Vec<u8> = blob
            .trim()
            .encode_utf16()
            .flat_map(|u| u.to_le_bytes())
            .collect();

        let cred = CREDENTIALW {
            Flags: CRED_FLAGS(0),
            Type: CRED_TYPE_GENERIC,
            TargetName: PWSTR(wide_target.as_mut_ptr()),
            Comment: PWSTR::null(),
            LastWritten: Default::default(),
            CredentialBlobSize: utf16_bytes.len() as u32,
            CredentialBlob: if utf16_bytes.is_empty() {
                std::ptr::null_mut()
            } else {
                utf16_bytes.as_mut_ptr()
            },
            Persist: CRED_PERSIST_LOCAL_MACHINE,
            AttributeCount: 0,
            Attributes: std::ptr::null_mut(),
            TargetAlias: PWSTR::null(),
            UserName: PWSTR(wide_user.as_mut_ptr()),
        };

        unsafe { CredWriteW(&cred, 0).is_ok() }
    }

    pub fn delete_cred(target: &str) {
        let wide_target = to_wide_nul(target);
        unsafe {
            let _ = CredDeleteW(PCWSTR(wide_target.as_ptr()), CRED_TYPE_GENERIC, 0);
        }
    }
}

#[cfg(not(target_os = "windows"))]
mod win_cred {
    pub fn read_cred(_target: &str) -> Option<String> {
        None
    }
    pub fn write_cred(_target: &str, _blob: &str, _username: &str) -> bool {
        false
    }
    pub fn delete_cred(_target: &str) {}
}

pub struct AuthManager;

impl AuthManager {
    fn new() -> Self {
        if !crate::paths::is_test_mode() {
            win_cred::delete_cred(CRED_TARGET_OAUTH_LEGACY);
        }
        Self
    }

    pub fn get_api_key(&self) -> String {
        if let Ok(k) = std::env::var("DESKTOPCAT_TEST_GEMINI_KEY") {
            return k;
        }
        if crate::paths::is_test_mode() {
            return String::new();
        }
        win_cred::read_cred(CRED_TARGET_APIKEY).unwrap_or_default()
    }

    pub fn save_api_key(&self, key: &str) {
        if !crate::paths::is_test_mode() {
            let _ = win_cred::write_cred(CRED_TARGET_APIKEY, key.trim(), "Mochi");
        }
    }

    pub fn clear_api_key(&self) {
        if !crate::paths::is_test_mode() {
            win_cred::delete_cred(CRED_TARGET_APIKEY);
        }
    }

    pub fn has_auth(&self) -> bool {
        !self.get_api_key().is_empty()
    }

    pub fn get_auth_mode(&self) -> &'static str {
        if self.has_auth() {
            "apikey"
        } else {
            "none"
        }
    }
}

static GLOBAL_AUTH: OnceLock<AuthManager> = OnceLock::new();

pub fn get_auth_manager() -> &'static AuthManager {
    GLOBAL_AUTH.get_or_init(AuthManager::new)
}
