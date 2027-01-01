//! Encryption for the link to the phone. Both ends hold the key from the QR code. Each connection
//! derives fresh keys from it and two random numbers, so recorded traffic cannot be replayed.
use aes_gcm::{Aes256Gcm, KeyInit, Nonce, aead::Aead};
use hmac::{Hmac, Mac};
use sha2::Sha256;

pub struct Cipher {
    seal: Aes256Gcm,
    open: Aes256Gcm,
    sent: u64,
    received: u64,
}

fn derive(secret: &[u8], label: &str, phone: &str, computer: &str) -> Aes256Gcm {
    let mut mac = <Hmac<Sha256> as Mac>::new_from_slice(secret).expect("any key length works");
    mac.update(format!("{label}|{phone}|{computer}").as_bytes());
    Aes256Gcm::new(&mac.finalize().into_bytes())
}

/// Messages are numbered, so each nonce is used once and reordered or repeated frames fail.
fn nonce(n: u64) -> [u8; 12] {
    let mut bytes = [0; 12];
    bytes[4..].copy_from_slice(&n.to_be_bytes());
    bytes
}

impl Cipher {
    pub fn for_computer(secret: &str, phone: &str, computer: &str) -> Self {
        Self {
            seal: derive(secret.as_bytes(), "computer", phone, computer),
            open: derive(secret.as_bytes(), "phone", phone, computer),
            sent: 0,
            received: 0,
        }
    }

    /// The phone's end, for testing.
    #[cfg(test)]
    pub fn for_phone(secret: &str, phone: &str, computer: &str) -> Self {
        let Self { seal, open, sent, received } = Self::for_computer(secret, phone, computer);
        Self { seal: open, open: seal, sent, received }
    }

    pub fn seal(&mut self, plain: &[u8]) -> Vec<u8> {
        let sealed = self.seal.encrypt(Nonce::from_slice(&nonce(self.sent)), plain).expect("message too large");
        self.sent += 1;
        sealed
    }

    /// `None` means the sender does not hold the key, or the message was altered.
    pub fn open(&mut self, sealed: &[u8]) -> Option<Vec<u8>> {
        let plain = self.open.decrypt(Nonce::from_slice(&nonce(self.received)), sealed).ok()?;
        self.received += 1;
        Some(plain)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_key_holder_is_understood_and_only_once() {
        let mut computer = Cipher::for_computer("secret", "a", "b");
        let phone = derive(b"secret", "phone", "a", "b");
        let message = phone.encrypt(Nonce::from_slice(&nonce(0)), &b"hi"[..]).unwrap();
        assert_eq!(Cipher::for_computer("wrong", "a", "b").open(&message), None);
        assert_eq!(computer.open(&message).as_deref(), Some(&b"hi"[..]));
        assert_eq!(computer.open(&message), None);
    }
}
