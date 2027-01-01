//! Enkripsi rahasia yang disimpan di pengaturan. Di Windows memakai DPAPI (hanya akun
//! Windows yang sama yang bisa membukanya); di sistem lain disimpan apa adanya.

const PREFIX: &str = "dpapi:";

#[cfg(windows)]
fn crypt(data: &[u8], protect: bool) -> Option<Vec<u8>> {
    use windows_sys::Win32::Foundation::LocalFree;
    use windows_sys::Win32::Security::Cryptography::{
        CryptProtectData, CryptUnprotectData, CRYPT_INTEGER_BLOB,
    };
    let input = CRYPT_INTEGER_BLOB {
        cbData: u32::try_from(data.len()).ok()?,
        pbData: data.as_ptr().cast_mut(),
    };
    let mut output = CRYPT_INTEGER_BLOB {
        cbData: 0,
        pbData: std::ptr::null_mut(),
    };
    // SAFETY: input menunjuk `data` yang hidup selama panggilan; output dialokasikan Windows
    // dan dibebaskan dengan LocalFree setelah disalin.
    unsafe {
        let ok = if protect {
            CryptProtectData(
                &input,
                std::ptr::null(),
                std::ptr::null(),
                std::ptr::null(),
                std::ptr::null(),
                0,
                &mut output,
            )
        } else {
            CryptUnprotectData(
                &input,
                std::ptr::null_mut(),
                std::ptr::null(),
                std::ptr::null(),
                std::ptr::null(),
                0,
                &mut output,
            )
        };
        if ok == 0 || output.pbData.is_null() {
            return None;
        }
        let out = std::slice::from_raw_parts(output.pbData, output.cbData as usize).to_vec();
        LocalFree(output.pbData.cast());
        Some(out)
    }
}

/// Bentuk yang aman ditulis ke file.
pub fn seal(plain: &str) -> String {
    #[cfg(windows)]
    if !plain.is_empty() {
        if let Some(bytes) = crypt(plain.as_bytes(), true) {
            let hex: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
            return format!("{PREFIX}{hex}");
        }
    }
    plain.to_string()
}

/// Kebalikan `seal`. Data dari PC atau akun lain menjadi kosong.
pub fn open(stored: &str) -> String {
    let Some(hex) = stored.strip_prefix(PREFIX) else {
        return stored.to_string();
    };
    let bytes: Option<Vec<u8>> = (0..hex.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(hex.get(i..i + 2)?, 16).ok())
        .collect();
    #[cfg(windows)]
    if let Some(plain) = bytes.and_then(|b| crypt(&b, false)) {
        return String::from_utf8(plain).unwrap_or_default();
    }
    #[cfg(not(windows))]
    let _ = bytes;
    String::new()
}
