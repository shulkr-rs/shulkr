use crate::auth::key_store::SERVER_NAME;
use hmac::{Hmac, KeyInit as _, Mac as _};
use sha2::Sha256;

const SALT: [i64; 3] = [
    3195254534265565831,
    8302438179253405948,
    6794457759077931664,
];
const SEPARATOR: u8 = b'+';
const AUTH_DIGEST_LEN: usize = 25;

#[derive(Clone)]
pub struct CipherKey {
    pub key: [u8; 16],
    pub iv: [u8; 16],
}

#[derive(Clone)]
pub struct SessionKeys {
    server_to_client: [u8; 16],
    client_to_server: [u8; 16],
    signature: [u8; 32],
    server_id: String,
}

impl SessionKeys {
    pub(crate) fn derive(
        shared_secret: &[u8],
        server_key: &[u8],
        client_key: &[u8],
        client_name: &str,
        protocol_version: i32,
        salt: i64,
    ) -> Self {
        let names = format!("a={SERVER_NAME};b={client_name}");
        let connection = format!("{names};protocol={protocol_version}");

        let mut full_salt = salt.to_be_bytes().to_vec();
        for part in SALT {
            full_salt.extend(part.to_be_bytes());
        }
        let prk = hmac(&full_salt, &[shared_secret]);

        let expand = |info: String| hmac(&prk, &[info.as_bytes(), &[1]]);
        let stream_key = |info: String| {
            let mut key = [0; 16];
            key.copy_from_slice(&expand(info)[..16]);
            key
        };

        let auth_key = expand(format!("authenticate;{names}"));
        let auth_digest = hmac(&auth_key, &[server_key, &[SEPARATOR], client_key]);

        let integrity_key = expand(format!("verify;{names}"));
        let signature = hmac(
            &integrity_key,
            &[
                &protocol_version.to_be_bytes(),
                &[SEPARATOR],
                &salt.to_be_bytes(),
                &[SEPARATOR],
                &[1], // authentication requested
                &[SEPARATOR],
                SERVER_NAME.as_bytes(),
                &[SEPARATOR],
                server_key,
                &[SEPARATOR],
                client_name.as_bytes(),
                &[SEPARATOR],
                client_key,
            ],
        );

        Self {
            server_to_client: stream_key(format!("a_to_b;{connection}")),
            client_to_server: stream_key(format!("b_to_a;{connection}")),
            signature,
            server_id: base32_hex(&auth_digest[..AUTH_DIGEST_LEN]),
        }
    }

    pub fn verify(&self, signature: &[u8]) -> bool {
        signature.len() == self.signature.len() && openssl::memcmp::eq(signature, &self.signature)
    }

    pub fn signature(&self) -> [u8; 32] {
        self.signature
    }

    pub fn server_id(&self) -> &str {
        &self.server_id
    }

    pub fn cipher_keys(&self) -> (CipherKey, CipherKey) {
        let mut random = JavaRandom::new(java_hash(&self.signature));
        let server_to_client = CipherKey {
            key: self.server_to_client,
            iv: random.next_iv(),
        };
        let client_to_server = CipherKey {
            key: self.client_to_server,
            iv: random.next_iv(),
        };

        (client_to_server, server_to_client)
    }
}

fn hmac(key: &[u8], parts: &[&[u8]]) -> [u8; 32] {
    let mut mac = Hmac::<Sha256>::new_from_slice(key).expect("HMAC accepts keys of any length");
    for part in parts {
        mac.update(part);
    }
    mac.finalize().into_bytes().into()
}

fn base32_hex(data: &[u8]) -> String {
    const ALPHABET: &[u8; 32] = b"0123456789ABCDEFGHIJKLMNOPQRSTUV";
    debug_assert!(data.len().is_multiple_of(5), "padding isn't supported");

    let mut out = String::with_capacity(data.len() / 5 * 8);
    for chunk in data.chunks(5) {
        let bits = chunk
            .iter()
            .fold(0u64, |bits, byte| (bits << 8) | u64::from(*byte));
        for i in (0..8).rev() {
            out.push(ALPHABET[(bits >> (i * 5)) as usize & 0x1F] as char);
        }
    }
    out
}

fn java_hash(data: &[u8]) -> i32 {
    data.iter().fold(1i32, |hash, byte| {
        hash.wrapping_mul(31).wrapping_add(i32::from(*byte as i8))
    })
}

struct JavaRandom(u64);

impl JavaRandom {
    const MULTIPLIER: u64 = 0x5DEECE66D;
    const MASK: u64 = (1 << 48) - 1;

    fn new(seed: i32) -> Self {
        Self((i64::from(seed) as u64 ^ Self::MULTIPLIER) & Self::MASK)
    }

    fn next_int(&mut self) -> i32 {
        self.0 = self.0.wrapping_mul(Self::MULTIPLIER).wrapping_add(0xB) & Self::MASK;
        (self.0 >> 16) as i32
    }

    fn next_iv(&mut self) -> [u8; 16] {
        let mut iv = [0; 16];
        for chunk in iv.chunks_mut(4) {
            chunk.copy_from_slice(&self.next_int().to_le_bytes());
        }
        iv
    }
}
