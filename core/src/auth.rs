use crate::{hex, model::Device, new_id, random};
use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;

/// Tanpa huruf dan angka yang mudah tertukar (I, L, O, U, 0, 1).
const ALPHABET: &[u8; 30] = b"ABCDEFGHJKMNPQRSTVWXYZ23456789";
const CODE_LEN: usize = 8;
const LIFETIME_MS: i64 = 600_000;
const MAX_TRIES: u8 = 5;

pub struct Pairing {
    code: String,
    expires_at_ms: i64,
    tries_left: u8,
}

impl Pairing {
    pub fn new(now_ms: i64) -> Self {
        let mut code = String::with_capacity(CODE_LEN);
        while code.len() < CODE_LEN {
            let [b] = random::<1>();
            // Nilai 240 ke atas dibuang agar tiap huruf berpeluang sama.
            if b < 240 {
                code.push(ALPHABET[b as usize % ALPHABET.len()] as char);
            }
        }
        Self { code, expires_at_ms: now_ms + LIFETIME_MS, tries_left: MAX_TRIES }
    }

    pub fn code(&self) -> &str {
        &self.code
    }

    /// Benar paling banyak sekali.
    pub fn redeem(&mut self, code: &str, now_ms: i64) -> bool {
        if self.tries_left == 0 || now_ms > self.expires_at_ms {
            return false;
        }
        let typed: String =
            code.chars().filter(char::is_ascii_alphanumeric).map(|c| c.to_ascii_uppercase()).collect();
        let ok = bool::from(typed.as_bytes().ct_eq(self.code.as_bytes()));
        self.tries_left = if ok { 0 } else { self.tries_left - 1 };
        ok
    }
}

/// Token polos hanya dikembalikan di sini; yang disimpan hanya hash-nya.
pub fn issue(name: &str, now_ms: i64) -> (String, Device) {
    let token = hex(&random::<32>());
    let device = Device {
        id: new_id(),
        name: name.to_string(),
        token_hash: hash(&token),
        created_at_ms: now_ms,
        admin: false,
    };
    (token, device)
}

fn hash(token: &str) -> String {
    hex(&Sha256::digest(token))
}

pub fn verify<'a>(devices: &'a [Device], token: &str) -> Option<&'a Device> {
    let hash = hash(token);
    devices.iter().find(|d| d.token_hash.as_bytes().ct_eq(hash.as_bytes()).into())
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: i64 = 1_000_000;

    #[test]
    fn code_shape() {
        let p = Pairing::new(NOW);
        assert_eq!(p.code().len(), 8);
        assert!(p.code().chars().all(|c| "ABCDEFGHJKMNPQRSTVWXYZ23456789".contains(c)));
        assert_ne!(p.code(), Pairing::new(NOW).code());
    }

    #[test]
    fn code_works_once() {
        let mut p = Pairing::new(NOW);
        let code = p.code().to_string();
        assert!(p.redeem(&code, NOW));
        assert!(!p.redeem(&code, NOW));
    }

    #[test]
    fn code_expires_after_10_minutes() {
        let mut p = Pairing::new(NOW);
        let code = p.code().to_string();
        assert!(!p.redeem(&code, NOW + 600_001));
        let mut p = Pairing::new(NOW);
        let code = p.code().to_string();
        assert!(p.redeem(&code, NOW + 600_000));
    }

    #[test]
    fn five_wrong_tries_kill_code() {
        let mut p = Pairing::new(NOW);
        let code = p.code().to_string();
        for _ in 0..5 {
            assert!(!p.redeem("SALAH", NOW));
        }
        assert!(!p.redeem(&code, NOW));
    }

    #[test]
    fn code_ignores_case_and_dash() {
        let mut p = Pairing::new(NOW);
        let typed = format!(" {}-{} ", &p.code()[..4], &p.code()[4..]).to_lowercase();
        assert!(p.redeem(&typed, NOW));
    }

    #[test]
    fn device_never_stores_token() {
        let (token, device) = issue("HP", NOW);
        assert_eq!(token.len(), 64);
        assert!(!serde_json::to_string(&device).unwrap().contains(&token));
    }

    #[test]
    fn removed_device_is_rejected() {
        let (token, device) = issue("HP", NOW);
        let (other, _) = issue("Lain", NOW);
        let devices = [device.clone()];
        assert_eq!(verify(&devices, &token), Some(&device));
        assert_eq!(verify(&devices, &other), None);
        assert_eq!(verify(&[], &token), None);
    }
}
