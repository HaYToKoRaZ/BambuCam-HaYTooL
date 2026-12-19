//! Hassas yazici baglanti bilgileri (IP, seri no, erisim kodu) icin sifreli kasa:
//! - Dosya: .exe yaninda `BambuCam-HaYTooL.dat`
//! - Windows: Yerlesik Windows DPAPI (`CryptProtectData` / `CryptUnprotectData`) —
//!   yalnizca ayni Windows oturumu cozebilir, sifir harici bagimlilik.
//! - Linux/Unix: Makine + kullanici kimliginden turetilmis SHA-256 CTR + HMAC-SHA256
//!   dogrulamali sifreleme + `0600` (sadece dosya sahibi) izinleri.

use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

use crate::config::PrinterProfile;

const MAGIC_WIN: &[u8; 5] = b"BCV1W";
const MAGIC_UNIX: &[u8; 5] = b"BCV1U";

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct VaultData {
    #[serde(default)]
    pub ip: String,
    #[serde(default)]
    pub serial: String,
    #[serde(default)]
    pub access_code: String,
    #[serde(default)]
    pub bambu_conf_path: String,
    #[serde(default)]
    pub printers: Vec<PrinterProfile>,
}

pub fn load_vault(path: &Path) -> VaultData {
    let Ok(raw) = fs::read(path) else {
        return VaultData::default();
    };
    let Ok(plain) = decrypt_bytes(&raw) else {
        return VaultData::default();
    };
    serde_json::from_slice(&plain).unwrap_or_default()
}

pub fn save_vault(path: &Path, data: &VaultData) -> Result<(), String> {
    let plain = serde_json::to_vec(data).map_err(|e| format!("Vault JSON hatasi: {e}"))?;
    let encrypted = encrypt_bytes(&plain)?;

    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let tmp = path.with_extension("dat.tmp");
    fs::write(&tmp, &encrypted).map_err(|e| format!("Vault yazilamadi: {e}"))?;

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(&tmp, fs::Permissions::from_mode(0o600));
    }

    let _ = fs::remove_file(path);
    fs::rename(&tmp, path).map_err(|e| format!("Vault kaydedilemedi: {e}"))?;

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(path, fs::Permissions::from_mode(0o600));
    }

    Ok(())
}

#[cfg(windows)]
fn encrypt_bytes(plain: &[u8]) -> Result<Vec<u8>, String> {
    let ct = dpapi_protect(plain)?;
    let mut out = Vec::with_capacity(MAGIC_WIN.len() + ct.len());
    out.extend_from_slice(MAGIC_WIN);
    out.extend_from_slice(&ct);
    Ok(out)
}

#[cfg(windows)]
fn decrypt_bytes(raw: &[u8]) -> Result<Vec<u8>, String> {
    if raw.len() <= MAGIC_WIN.len() || &raw[..MAGIC_WIN.len()] != MAGIC_WIN {
        return Err("Gecersiz vault bicimi".to_string());
    }
    dpapi_unprotect(&raw[MAGIC_WIN.len()..])
}

#[cfg(windows)]
fn dpapi_protect(plain: &[u8]) -> Result<Vec<u8>, String> {
    use std::ptr;

    #[repr(C)]
    struct DataBlob {
        cb_data: u32,
        pb_data: *mut u8,
    }

    #[link(name = "crypt32")]
    extern "system" {
        fn CryptProtectData(
            p_data_in: *const DataBlob,
            sz_data_descr: *const u16,
            p_optional_entropy: *const DataBlob,
            pv_reserved: *mut core::ffi::c_void,
            p_prompt_struct: *const core::ffi::c_void,
            dw_flags: u32,
            p_data_out: *mut DataBlob,
        ) -> i32;
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn LocalFree(hmem: *mut core::ffi::c_void) -> *mut core::ffi::c_void;
    }

    const CRYPTPROTECT_UI_FORBIDDEN: u32 = 0x01;
    let entropy_bytes = b"BambuCam-HaYTooL-Vault-v1";
    let mut in_buf = plain.to_vec();
    let mut ent_buf = entropy_bytes.to_vec();

    let in_blob = DataBlob {
        cb_data: in_buf.len() as u32,
        pb_data: in_buf.as_mut_ptr(),
    };
    let ent_blob = DataBlob {
        cb_data: ent_buf.len() as u32,
        pb_data: ent_buf.as_mut_ptr(),
    };
    let mut out_blob = DataBlob {
        cb_data: 0,
        pb_data: ptr::null_mut(),
    };

    let ok = unsafe {
        CryptProtectData(
            &in_blob,
            ptr::null(),
            &ent_blob,
            ptr::null_mut(),
            ptr::null(),
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut out_blob,
        )
    };
    if ok == 0 || out_blob.pb_data.is_null() {
        return Err("Windows DPAPI sifreleme basarisiz".to_string());
    }
    let result = unsafe {
        let slice = std::slice::from_raw_parts(out_blob.pb_data, out_blob.cb_data as usize);
        let v = slice.to_vec();
        LocalFree(out_blob.pb_data as *mut core::ffi::c_void);
        v
    };
    Ok(result)
}

#[cfg(windows)]
fn dpapi_unprotect(cipher: &[u8]) -> Result<Vec<u8>, String> {
    use std::ptr;

    #[repr(C)]
    struct DataBlob {
        cb_data: u32,
        pb_data: *mut u8,
    }

    #[link(name = "crypt32")]
    extern "system" {
        fn CryptUnprotectData(
            p_data_in: *const DataBlob,
            ppsz_data_descr: *mut *mut u16,
            p_optional_entropy: *const DataBlob,
            pv_reserved: *mut core::ffi::c_void,
            p_prompt_struct: *const core::ffi::c_void,
            dw_flags: u32,
            p_data_out: *mut DataBlob,
        ) -> i32;
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn LocalFree(hmem: *mut core::ffi::c_void) -> *mut core::ffi::c_void;
    }

    const CRYPTPROTECT_UI_FORBIDDEN: u32 = 0x01;
    let entropy_bytes = b"BambuCam-HaYTooL-Vault-v1";
    let mut in_buf = cipher.to_vec();
    let mut ent_buf = entropy_bytes.to_vec();

    let in_blob = DataBlob {
        cb_data: in_buf.len() as u32,
        pb_data: in_buf.as_mut_ptr(),
    };
    let ent_blob = DataBlob {
        cb_data: ent_buf.len() as u32,
        pb_data: ent_buf.as_mut_ptr(),
    };
    let mut out_blob = DataBlob {
        cb_data: 0,
        pb_data: ptr::null_mut(),
    };

    let ok = unsafe {
        CryptUnprotectData(
            &in_blob,
            ptr::null_mut(),
            &ent_blob,
            ptr::null_mut(),
            ptr::null(),
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut out_blob,
        )
    };
    if ok == 0 || out_blob.pb_data.is_null() {
        return Err("Windows DPAPI sifre cozme basarisiz".to_string());
    }
    let result = unsafe {
        let slice = std::slice::from_raw_parts(out_blob.pb_data, out_blob.cb_data as usize);
        let v = slice.to_vec();
        LocalFree(out_blob.pb_data as *mut core::ffi::c_void);
        v
    };
    Ok(result)
}

// =========================================================================
// Linux / Unix: Makine + kullanici anahtari ile SHA-256 CTR + HMAC-SHA256
// =========================================================================

#[cfg(not(windows))]
fn derive_unix_key() -> [u8; 32] {
    let machine_id = fs::read_to_string("/etc/machine-id")
        .or_else(|_| fs::read_to_string("/var/lib/dbus/machine-id"))
        .unwrap_or_default();
    let user = std::env::var("USER").unwrap_or_default();
    let home = std::env::var("HOME").unwrap_or_default();
    let seed = format!(
        "BambuCam-HaYTooL-UnixVault-v1|{}|{}|{}",
        machine_id.trim(),
        user.trim(),
        home.trim()
    );
    sha256(seed.as_bytes())
}

#[cfg(not(windows))]
fn random_nonce_16() -> [u8; 16] {
    let mut nonce = [0u8; 16];
    if let Ok(mut f) = fs::File::open("/dev/urandom") {
        use std::io::Read;
        if f.read_exact(&mut nonce).is_ok() {
            return nonce;
        }
    }
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let h = sha256(&now.to_le_bytes());
    nonce.copy_from_slice(&h[..16]);
    nonce
}

#[cfg(not(windows))]
fn encrypt_bytes(plain: &[u8]) -> Result<Vec<u8>, String> {
    let master = derive_unix_key();
    let nonce = random_nonce_16();
    Ok(unix_encrypt_with_key(&master, &nonce, plain))
}

#[cfg(not(windows))]
fn decrypt_bytes(raw: &[u8]) -> Result<Vec<u8>, String> {
    let master = derive_unix_key();
    unix_decrypt_with_key(&master, raw)
}

#[allow(dead_code)]
fn unix_encrypt_with_key(master: &[u8; 32], nonce: &[u8; 16], plain: &[u8]) -> Vec<u8> {
    let enc_key = hmac_sha256(master, b"enc");
    let mac_key = hmac_sha256(master, b"mac");
    let ct = sha256_ctr_xor(&enc_key, nonce, plain);

    let mut mac_input = Vec::with_capacity(MAGIC_UNIX.len() + nonce.len() + ct.len());
    mac_input.extend_from_slice(MAGIC_UNIX);
    mac_input.extend_from_slice(nonce);
    mac_input.extend_from_slice(&ct);
    let tag = hmac_sha256(&mac_key, &mac_input);

    let mut out = Vec::with_capacity(MAGIC_UNIX.len() + nonce.len() + tag.len() + ct.len());
    out.extend_from_slice(MAGIC_UNIX);
    out.extend_from_slice(nonce);
    out.extend_from_slice(&tag);
    out.extend_from_slice(&ct);
    out
}

#[allow(dead_code)]
fn unix_decrypt_with_key(master: &[u8; 32], raw: &[u8]) -> Result<Vec<u8>, String> {
    let header_len = MAGIC_UNIX.len() + 16 + 32;
    if raw.len() < header_len || &raw[..MAGIC_UNIX.len()] != MAGIC_UNIX {
        return Err("Gecersiz Unix vault bicimi".to_string());
    }
    let nonce: [u8; 16] = raw[5..21].try_into().unwrap();
    let tag = &raw[21..53];
    let ct = &raw[53..];

    let enc_key = hmac_sha256(master, b"enc");
    let mac_key = hmac_sha256(master, b"mac");

    let mut mac_input = Vec::with_capacity(MAGIC_UNIX.len() + nonce.len() + ct.len());
    mac_input.extend_from_slice(MAGIC_UNIX);
    mac_input.extend_from_slice(&nonce);
    mac_input.extend_from_slice(ct);
    let expected = hmac_sha256(&mac_key, &mac_input);

    // Sabit sureli (constant-time) HMAC karsilastirmasi
    let mut diff = 0u8;
    for (a, b) in tag.iter().zip(expected.iter()) {
        diff |= a ^ b;
    }
    if diff != 0 {
        return Err("Vault butunluk dogrulamasi basarisiz".to_string());
    }
    Ok(sha256_ctr_xor(&enc_key, &nonce, ct))
}

#[allow(dead_code)]
fn sha256_ctr_xor(key: &[u8; 32], nonce: &[u8; 16], data: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(data.len());
    let mut counter = 0u32;
    let mut block_in = [0u8; 32 + 16 + 4];
    block_in[..32].copy_from_slice(key);
    block_in[32..48].copy_from_slice(nonce);

    for chunk in data.chunks(32) {
        block_in[48..52].copy_from_slice(&counter.to_be_bytes());
        let ks = sha256(&block_in);
        for (i, &b) in chunk.iter().enumerate() {
            out.push(b ^ ks[i]);
        }
        counter = counter.wrapping_add(1);
    }
    out
}

#[allow(dead_code)]
fn hmac_sha256(key: &[u8], msg: &[u8]) -> [u8; 32] {
    let mut k_block = [0u8; 64];
    if key.len() > 64 {
        let kh = sha256(key);
        k_block[..32].copy_from_slice(&kh);
    } else {
        k_block[..key.len()].copy_from_slice(key);
    }
    let mut ipad = [0x36u8; 64];
    let mut opad = [0x5cu8; 64];
    for i in 0..64 {
        ipad[i] ^= k_block[i];
        opad[i] ^= k_block[i];
    }
    let mut inner = Vec::with_capacity(64 + msg.len());
    inner.extend_from_slice(&ipad);
    inner.extend_from_slice(msg);
    let inner_hash = sha256(&inner);

    let mut outer = [0u8; 96];
    outer[..64].copy_from_slice(&opad);
    outer[64..96].copy_from_slice(&inner_hash);
    sha256(&outer)
}

/// Standart FIPS 180-4 SHA-256 (sifir harici bagimlilik).
#[allow(dead_code)]
fn sha256(data: &[u8]) -> [u8; 32] {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
        0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
        0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
        0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
        0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
        0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
        0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
    ];
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19,
    ];

    let bit_len = (data.len() as u64).wrapping_mul(8);
    let mut padded = data.to_vec();
    padded.push(0x80);
    while (padded.len() % 64) != 56 {
        padded.push(0);
    }
    padded.extend_from_slice(&bit_len.to_be_bytes());

    for chunk in padded.chunks_exact(64) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes(chunk[i * 4..i * 4 + 4].try_into().unwrap());
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16].wrapping_add(s0).wrapping_add(w[i - 7]).wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let t1 = hh.wrapping_add(s1).wrapping_add(ch).wrapping_add(K[i]).wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
    }

    let mut digest = [0u8; 32];
    for (i, word) in h.iter().enumerate() {
        digest[i * 4..i * 4 + 4].copy_from_slice(&word.to_be_bytes());
    }
    digest
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn platform_vault_roundtrip_and_tamper_rejected() {
        let tmp = std::env::temp_dir().join("bambucam_vault_test.dat");
        let _ = fs::remove_file(&tmp);
        let orig = VaultData {
            ip: "192.168.50.99".to_string(),
            serial: "01P0TEST1234".to_string(),
            access_code: "87654321".to_string(),
            bambu_conf_path: String::new(),
            printers: Vec::new(),
        };
        save_vault(&tmp, &orig).unwrap();
        let raw = fs::read(&tmp).unwrap();
        // Sifreli dosyada duz metin IP / seri / kod bulunmamali
        let raw_lossy = String::from_utf8_lossy(&raw);
        assert!(!raw_lossy.contains("192.168.50.99"));
        assert!(!raw_lossy.contains("01P0TEST1234"));
        assert!(!raw_lossy.contains("87654321"));

        let loaded = load_vault(&tmp);
        assert_eq!(loaded.ip, "192.168.50.99");
        assert_eq!(loaded.serial, "01P0TEST1234");
        assert_eq!(loaded.access_code, "87654321");

        // Bozulan ciphertext cozulmemeli
        let mut tampered = raw.clone();
        let last = tampered.len() - 1;
        tampered[last] ^= 0xFF;
        assert!(decrypt_bytes(&tampered).is_err());

        let _ = fs::remove_file(&tmp);
    }

    #[test]
    fn unix_authenticated_cipher_roundtrip_and_tamper_check() {
        let key = sha256(b"test-master-key");
        let nonce = *b"0123456789abcdef";
        let plain = b"{\"ip\":\"10.0.0.5\",\"access_code\":\"99887766\"}";
        let ct = unix_encrypt_with_key(&key, &nonce, plain);
        assert!(!String::from_utf8_lossy(&ct).contains("99887766"));
        let dec = unix_decrypt_with_key(&key, &ct).unwrap();
        assert_eq!(dec, plain);

        let mut bad = ct.clone();
        bad[30] ^= 0x01;
        assert!(unix_decrypt_with_key(&key, &bad).is_err());
    }
}
