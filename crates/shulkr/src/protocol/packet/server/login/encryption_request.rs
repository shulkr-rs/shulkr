use crate::protocol::{
    encode::{Encode, EncodeError, PacketWrite},
    packet::{Packet, ServerPacket},
};

#[derive(Debug, Clone)]
pub struct EncryptionRequestPacket {
    pub salt: i64,
    pub server_name: String,
    pub public_key: Box<[u8]>,
    pub should_authenticate: bool,
}

impl Packet for EncryptionRequestPacket {}
impl ServerPacket for EncryptionRequestPacket {}

impl Encode for EncryptionRequestPacket {
    fn encode<W: PacketWrite>(w: &mut W, this: &Self) -> Result<(), EncodeError> {
        w.write_i64(this.salt)?;
        w.write_string(&this.server_name)?;
        w.write_boxed_slice(&this.public_key)?;
        w.write_bool(this.should_authenticate)?;
        Ok(())
    }
}
