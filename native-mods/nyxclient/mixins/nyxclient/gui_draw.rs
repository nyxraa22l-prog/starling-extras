fn nyxgui_draw(game: &mut crate::game::Game<'_>, batch: &mut horizon_client::hud::HudBatch) -> std::ops::ControlFlow<()> {
    crate::game::nyxgui::draw_hook(game, batch)
}
