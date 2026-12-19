use crate::{
    entity::{EntityAnimation, EntityLike as _, EntityType, GameMode, Player},
    event::player::{PlayerAttackEvent, PlayerPickBlockEvent, PlayerPickEntityEvent},
    protocol::packet::{
        AcknowledgeBlockChangePacket, AttackPacket, EntityAnimationPacket, InteractPacket,
        PickItemFromBlockPacket, PickItemFromEntityPacket, PlayerActionPacket, PlayerDiggingState,
        PunchPacket, SetBlockDestroyStagePacket, UseItemOnPacket, UseItemPacket,
    },
    registry::Id,
    util::{BlockPosition, Viewable as _},
    world::block::placement::{BlockPlaceContext, REG, state_for_placement},
};

pub(crate) fn handle_attack(player: Player, packet: AttackPacket) {
    let server = player.server();
    let world = player.world();
    let entities = world.entities();

    let Some(entity) = entities.iter().find(|e| e.id() == packet.entity_id) else {
        return;
    };

    let event = &mut PlayerAttackEvent {
        player: player.clone(),
        entity: entity.clone(),
    };
    server.events().fire(event);
}

pub(crate) fn handle_interact(_player: Player, _packet: InteractPacket) {
    tracing::warn!("todo: handle_interact");
}

pub(crate) fn handle_pick_item_from_block(player: Player, packet: PickItemFromBlockPacket) {
    let server = player.server();
    server.events().fire(&mut PlayerPickBlockEvent {
        player: player.clone(),
        position: BlockPosition::from_long(packet.position),
        include_data: packet.include_data,
    });
}

pub(crate) fn handle_pick_item_from_entity(player: Player, packet: PickItemFromEntityPacket) {
    let server = player.server();
    server.events().fire(&mut PlayerPickEntityEvent {
        player: player.clone(),
        entity_type: EntityType::from_id(packet.entity_id as Id).expect("Invalid EntityType"),
        include_data: packet.include_data,
    });
}

pub(crate) fn handle_player_action(player: Player, packet: PlayerActionPacket) {
    let world = player.world();
    let status = packet.status;
    let position = packet.position;
    let face = packet.face;
    let sequence = packet.sequence;

    let destroy_stage = match status {
        PlayerDiggingState::StartDigging => {
            if player.game_mode() == GameMode::Creative {
                world.break_block(player.clone(), position, face);
                None
            } else {
                Some(0)
            }
        }
        PlayerDiggingState::CancelledDigging => Some(SetBlockDestroyStagePacket::CLEAR),
        PlayerDiggingState::FinishedDigging => {
            world.break_block(player.clone(), position, face);
            Some(SetBlockDestroyStagePacket::CLEAR)
        }
        PlayerDiggingState::DropItemStack
        | PlayerDiggingState::DropItem
        | PlayerDiggingState::ItemUpdated
        | PlayerDiggingState::CancelUseItem
        | PlayerDiggingState::SwapItemInHand
        | PlayerDiggingState::Stab => None,
    };

    if let Some(destroy_stage) = destroy_stage {
        player.broadcast_packet(&SetBlockDestroyStagePacket {
            entitiy_id: player.id(),
            location: position,
            destroy_stage,
        });
    }

    player.send_packet(&AcknowledgeBlockChangePacket {
        sequence_id: sequence,
    });
}

pub(crate) fn handle_punch(player: Player, _packet: PunchPacket) {
    player.broadcast_packet(&EntityAnimationPacket {
        entity_id: player.id(),
        animation: EntityAnimation::SwingMainArm,
    });
}

pub(crate) fn handle_use_item_on(player: Player, packet: UseItemOnPacket) {
    let world = player.world();

    let Some(item_stack) = player.get_item_in_hand(packet.hand) else {
        return;
    };

    let Some(block) = item_stack.material().data().block else {
        return;
    };

    let cx = BlockPlaceContext::new(
        Some(player.clone()),
        world.clone(),
        packet.hand,
        item_stack,
        packet.hit_result,
    );

    let Some(state) = state_for_placement(block, &cx) else {
        return;
    };

    for entity in world.entities() {
        let dimensions = entity.r#type().dimensions();
        let position = entity.position();

        if state.collision_shape().intersects(
            &dimensions,
            position.x() as f32,
            position.y() as f32,
            position.z() as f32,
        ) {
            return;
        }
    }

    let block_pos = cx.position();

    for player in player.server().players().lock().iter() {
        if player.game_mode() == GameMode::Spectator {
            continue;
        }

        let dimensions = player.r#type().dimensions();
        let position = player.position();

        let x = position.x() as f32 - block_pos.x() as f32;
        let y = position.y() as f32 - block_pos.y() as f32;
        let z = position.z() as f32 - block_pos.z() as f32;

        if state.collision_shape().intersects(&dimensions, x, y, z) {
            return;
        }
    }

    world.place_block(player.clone(), cx.position(), state);
    REG.after_place(block, state, &cx);

    player.send_packet(&AcknowledgeBlockChangePacket {
        sequence_id: packet.sequence,
    });
}

pub(crate) fn handle_use_item(_player: Player, _packet: UseItemPacket) {}
