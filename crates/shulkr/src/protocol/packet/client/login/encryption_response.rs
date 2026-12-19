use crate::protocol::{
    decode::{Decode, DecodeError, PacketRead},
    packet::{ClientPacket, Packet},
};

#[derive(Debug, Clone)]
pub struct EncryptionResponsePacket {
    pub public_key: Box<[u8]>,
    pub signature: [u8; 32],
}

impl Packet for EncryptionResponsePacket {}
impl ClientPacket for EncryptionResponsePacket {}

impl Decode for EncryptionResponsePacket {
    fn decode<R: PacketRead>(r: &mut R) -> Result<Self, DecodeError> {
        let public_key = r.read_boxed_slice()?;
        let signature = r.read_bytes(32)?;

        Ok(Self {
            public_key,
            signature: signature
                .try_into()
                .map_err(|bytes: Vec<u8>| DecodeError::NotEnoughBytes(bytes.len(), 32))?,
        })
    }
}
