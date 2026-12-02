fn nyxgui_hud(game: &mut crate::game::Game<'_>, batch: &mut horizon_client::hud::HudBatch, corners: &mut horizon_client::extras_hud::Corners) {
    crate::game::nyxgui::hud(game, batch, corners);
    crate::game::nyxextra::hud(game, batch);
}
