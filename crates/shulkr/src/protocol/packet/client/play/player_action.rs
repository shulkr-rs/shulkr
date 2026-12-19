use crate::{
    protocol::{
        decode::{Decode, DecodeError, PacketRead},
        packet::{ClientPacket, Packet},
    },
    util::{BlockPosition, Direction},
};
use shulkr_macros::Enumeration;

#[derive(Debug, Clone)]
pub struct PlayerActionPacket {
    pub status: PlayerDiggingState,
    pub position: BlockPosition,
    pub face: Direction,
    pub sequence: i32,
}

impl Packet for PlayerActionPacket {}
impl ClientPacket for PlayerActionPacket {}

impl Decode for PlayerActionPacket {
    #[rustfmt::skip]
    fn decode<R: PacketRead>(r: &mut R) -> Result<Self, DecodeError> {
        let status = PlayerDiggingState::try_from(r.read_varint()?)?;
        let position = r.read_position()?;
        let face = Direction::try_from(i32::from(r.read_u8()?))?;

        Ok(Self {
            status,
            position,
            face,
            sequence: r.read_varint()?,
        })
    }
}

#[derive(Enumeration)]
pub enum PlayerDiggingState {
    StartDigging,
    CancelledDigging,
    FinishedDigging,
    DropItemStack,
    DropItem,
    ItemUpdated,
    CancelUseItem,
    SwapItemInHand,
    Stab,
}
