fn nyxextra_health(game: &mut crate::game::Game<'_>, id: i32, values: &[(u8, i32, horizon_protocol::entity_data::Value)]) {
    crate::game::nyxextra::health_packet(game, id, values);
}
