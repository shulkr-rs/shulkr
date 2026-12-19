use crate::auth::{Error, SessionKeys};
use openssl::{
    derive::Deriver,
    pkey::{Id, PKey, Private},
};

pub(crate) const SERVER_NAME: &str = "server";

#[derive(Debug)]
pub struct KeyStore {
    pub private_key: PKey<Private>,
    pub public_key: Box<[u8]>,
}

impl Default for KeyStore {
    fn default() -> Self {
        Self::new()
    }
}

impl KeyStore {
    pub fn new() -> Self {
        Self::from_private_key(PKey::generate_x25519().unwrap())
    }

    fn from_private_key(private_key: PKey<Private>) -> Self {
        let public_key = private_key.public_key_to_der().unwrap().into_boxed_slice();

        Self {
            private_key,
            public_key,
        }
    }

    pub fn exchange(
        &self,
        client_key: &[u8],
        client_name: &str,
        protocol_version: i32,
        salt: i64,
    ) -> Result<SessionKeys, Error> {
        let client_key =
            PKey::public_key_from_der(client_key).map_err(|_| Error::KeyExchangeError)?;
        if client_key.id() != Id::X25519 {
            return Err(Error::KeyExchangeError);
        }

        let shared_secret = Deriver::new(&self.private_key)
            .and_then(|mut deriver| {
                deriver.set_peer(&client_key)?;
                deriver.derive_to_vec()
            })
            .map_err(|_| Error::KeyExchangeError)?;
        let client_key = client_key
            .public_key_to_der()
            .map_err(|_| Error::KeyExchangeError)?;

        Ok(SessionKeys::derive(
            &shared_secret,
            &self.public_key,
            &client_key,
            client_name,
            protocol_version,
            salt,
        ))
    }
}
