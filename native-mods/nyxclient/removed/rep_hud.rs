fn nyxreplay_hud(game: &crate::game::Game<'_>, batch: &mut horizon_client::hud::HudBatch, corners: &mut horizon_client::extras_hud::Corners) {
    crate::game::nyxreplay_glue::hud(game, batch, corners);
}
