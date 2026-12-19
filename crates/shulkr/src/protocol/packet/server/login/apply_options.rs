use crate::protocol::{
    encode::{Encode, EncodeError, PacketWrite},
    packet::{Packet, ServerPacket},
};
use bitflags::bitflags;

bitflags! {
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct ConnectionOptions: u8 {
        const ENCRYPTION = 1;
        const COMPRESSION = 2;
    }
}

#[derive(Debug, Clone)]
pub struct ApplyOptionsPacket {
    pub options: ConnectionOptions,
}

impl Packet for ApplyOptionsPacket {}
impl ServerPacket for ApplyOptionsPacket {}

impl Encode for ApplyOptionsPacket {
    fn encode<W: PacketWrite>(w: &mut W, this: &Self) -> Result<(), EncodeError> {
        w.write_u8(this.options.bits())?;
        Ok(())
    }
}
