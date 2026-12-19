use crate::credentials::SecretStore;
use crate::error::{AppError, AppResult};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;
use chacha20poly1305::aead::rand_core::RngCore;
use chacha20poly1305::aead::{Aead, AeadCore, KeyInit, OsRng, Payload};
use chacha20poly1305::{ChaCha20Poly1305, Key, Nonce};
use secrecy::{ExposeSecret, SecretString};
use zeroize::Zeroizing;

pub const FIELD_DEK_REF: &str = "internal:field_dek";
const NONCE_LEN: usize = 12;
const KEY_LEN: usize = 32;

/// AEAD column encryption helper using ChaCha20-Poly1305 with random 96-bit nonces and AAD binding.
///
/// Format stored in BLOB column: `[12-byte nonce][ciphertext + 16-byte Poly1305 tag]`.
pub struct ColumnCipher {
    key: Zeroizing<[u8; KEY_LEN]>,
}

impl ColumnCipher {
    pub fn from_key_bytes(key: [u8; KEY_LEN]) -> Self {
        Self {
            key: Zeroizing::new(key),
        }
    }

    /// Loads or generates the 256-bit DEK stored strictly inside the configured `SecretStore`.
    pub fn load_or_create(store: &dyn SecretStore) -> AppResult<Self> {
        if let Some(existing) = store.get_internal(FIELD_DEK_REF)? {
            let decoded = BASE64
                .decode(existing.expose_secret().trim())
                .map_err(|_| AppError::internal("Stored field DEK is not valid base64"))?;
            let bytes: [u8; KEY_LEN] = decoded
                .try_into()
                .map_err(|_| AppError::internal("Stored field DEK must be 32 bytes"))?;
            return Ok(Self::from_key_bytes(bytes));
        }

        let mut bytes = Zeroizing::new([0u8; KEY_LEN]);
        OsRng.fill_bytes(bytes.as_mut());
        let encoded = Zeroizing::new(BASE64.encode(bytes.as_ref()));
        store.set(
            FIELD_DEK_REF,
            &SecretString::from(encoded.as_str().to_owned()),
        )?;
        Ok(Self::from_key_bytes(*bytes))
    }

    /// Encrypts plaintext bound to `aad` (convention: `table:row_id:column`).
    pub fn encrypt(&self, plaintext: &[u8], aad: &str) -> AppResult<Vec<u8>> {
        let cipher = ChaCha20Poly1305::new(Key::from_slice(self.key.as_ref()));
        let nonce = ChaCha20Poly1305::generate_nonce(&mut OsRng);
        let ciphertext = cipher
            .encrypt(
                &nonce,
                Payload {
                    msg: plaintext,
                    aad: aad.as_bytes(),
                },
            )
            .map_err(|_| AppError::internal("Column encryption failed"))?;

        let mut out = Vec::with_capacity(NONCE_LEN + ciphertext.len());
        out.extend_from_slice(nonce.as_slice());
        out.extend_from_slice(&ciphertext);
        Ok(out)
    }

    /// Decrypts a blob produced by `encrypt`, verifying the Poly1305 tag and exact `aad`.
    pub fn decrypt(&self, blob: &[u8], aad: &str) -> AppResult<Vec<u8>> {
        if blob.len() <= NONCE_LEN {
            return Err(AppError::validation(
                "Encrypted column payload is truncated",
            ));
        }
        let (nonce_bytes, ct) = blob.split_at(NONCE_LEN);
        let cipher = ChaCha20Poly1305::new(Key::from_slice(self.key.as_ref()));
        let nonce = Nonce::from_slice(nonce_bytes);
        cipher
            .decrypt(
                nonce,
                Payload {
                    msg: ct,
                    aad: aad.as_bytes(),
                },
            )
            .map_err(|_| AppError::internal("Column decryption or integrity check failed"))
    }
}
