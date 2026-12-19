use crate::{
    auth::{self, AuthMode, GameProfile, SERVER_NAME, SessionKeys},
    network::{
        client::Connection,
        listener::login::velocity::{login_velocity, parse_velocity_response},
    },
    protocol::{
        ProtocolState,
        decode::{Decode as _, DecodeError},
        packet::{
            ApplyOptionsPacket, ConnectionOptions, EncryptionRequestPacket,
            EncryptionResponsePacket, LoginAcknowledgePacket, LoginPluginResponsePacket,
            LoginStartPacket, LoginSuccessPacket, OptionsAppliedPacket, SetCompressionPacket,
        },
    },
    version::PROTOCOL_VERSION,
};
use std::{io::Cursor, sync::Arc};

mod velocity;

const COMPRESSION_THRESHOLD: i32 = 256;

#[derive(Default)]
pub(crate) enum LoginPhase {
    #[default]
    Start,
    KeyExchange {
        salt: i64,
    },
    Velocity,
    Encrypting {
        keys: Box<SessionKeys>,
        game_profile: GameProfile,
    },
    Joining,
}

impl LoginPhase {
    fn take(&mut self) -> Self {
        std::mem::take(self)
    }
}

#[rustfmt::skip]
pub async fn handle_packet(client: Arc<Connection>, id: i32, data: &mut Cursor<&[u8]>) -> Result<(), DecodeError> {
    match id {
        0x00 => handle_login_start(client, LoginStartPacket::decode(data)?).await,
        0x01 => handle_encryption_response(client, EncryptionResponsePacket::decode(data)?).await,
        0x02 => handle_login_plugin_response(client, LoginPluginResponsePacket::decode(data)?).await,
        0x03 => handle_login_acknowledged(client, LoginAcknowledgePacket::decode(data)?).await,
        0x04 => handle_cookie_response(client),
        0x05 => handle_options_applied(client, OptionsAppliedPacket::decode(data)?).await,
        _ => return Err(DecodeError::UnkownPacket(id)),
    };
    Ok(())
}

async fn handle_login_start(client: Arc<Connection>, packet: LoginStartPacket) {
    let game_profile = GameProfile {
        uuid: packet.uuid,
        name: packet.name,
        properties: vec![],
    };
    *client.game_profile.lock() = Some(game_profile.clone());

    match client.server().auth_mode() {
        AuthMode::Offline => login_offline(client, game_profile).await,
        AuthMode::Online => login_online(&client),
        AuthMode::Velocity(_) => login_velocity(&client),
    }
}

async fn login_offline(client: Arc<Connection>, mut game_profile: GameProfile) {
    use uuid::Uuid;

    game_profile.uuid = Uuid::new_v3(
        &Uuid::NAMESPACE_OID,
        format!("OfflinePlayer:{}", game_profile.name).as_bytes(),
    );
    finish_login(client, game_profile).await;
}

fn login_online(conn: &Connection) {
    let salt = rand::random();
    *conn.login_phase.lock() = LoginPhase::KeyExchange { salt };

    conn.send_packet(&EncryptionRequestPacket {
        salt,
        server_name: SERVER_NAME.to_string(),
        public_key: conn.key_store.public_key.clone(),
        should_authenticate: true,
    });
}

async fn finish_login(client: Arc<Connection>, game_profile: GameProfile) {
    *client.game_profile.lock() = Some(game_profile.clone());
    *client.login_phase.lock() = LoginPhase::Joining;

    client.send_packet(&SetCompressionPacket {
        threshold: COMPRESSION_THRESHOLD,
    });
    client.send_packet(&LoginSuccessPacket {
        game_profile,
        session_id: uuid::Uuid::new_v4(),
        options: ConnectionOptions::COMPRESSION,
    });
}

async fn handle_encryption_response(client: Arc<Connection>, packet: EncryptionResponsePacket) {
    let LoginPhase::KeyExchange { salt } = client.login_phase.lock().take() else {
        return client.kick("Unexpected key packet");
    };

    let username = client.game_profile.lock().as_ref().unwrap().name.clone();
    let keys = client
        .key_store
        .exchange(&packet.public_key, &username, PROTOCOL_VERSION, salt)
        .ok()
        .filter(|keys| keys.verify(&packet.signature));
    let Some(keys) = keys else {
        tracing::warn!("Key exchange with {username} failed");
        return client.kick("Failed to exchange keys");
    };

    let game_profile = match auth::authenthicate(&username, keys.server_id(), None) {
        Ok(game_profile) => game_profile,
        Err(err) => {
            tracing::warn!("Failed to authenticate {username}: {err}");
            return client.kick("Failed to verify username");
        }
    };

    *client.login_phase.lock() = LoginPhase::Encrypting {
        keys: Box::new(keys),
        game_profile,
    };
    client.send_packet(&ApplyOptionsPacket {
        options: ConnectionOptions::ENCRYPTION,
    });
}

async fn handle_options_applied(client: Arc<Connection>, _packet: OptionsAppliedPacket) {
    let LoginPhase::Encrypting { keys, game_profile } = client.login_phase.lock().take() else {
        return client.kick("Unexpected options applied packet");
    };

    client.set_encryption(&keys).await;
    finish_login(client, game_profile).await;
}

async fn handle_login_acknowledged(client: Arc<Connection>, _packet: LoginAcknowledgePacket) {
    let LoginPhase::Joining = client.login_phase.lock().take() else {
        return client.kick("Unexpected login acknowledgement");
    };

    client.set_compression(COMPRESSION_THRESHOLD).await;
    client.set_state(ProtocolState::Config);
}

fn handle_cookie_response(_client: Arc<Connection>) {}

async fn handle_login_plugin_response(client: Arc<Connection>, packet: LoginPluginResponsePacket) {
    let LoginPhase::Velocity = client.login_phase.lock().take() else {
        return client.kick("Unexpected plugin response");
    };

    match parse_velocity_response(&client, packet) {
        Ok(game_profile) => finish_login(client, game_profile).await,
        Err(err) => {
            tracing::warn!("Velocity forwarding failed: {err:#}");
            client.kick("Failed to verify proxy connection.");
        }
    }
}
