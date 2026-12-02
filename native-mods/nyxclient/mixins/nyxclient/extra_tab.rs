fn nyxextra_tab(game: &mut crate::game::Game<'_>, batch: &mut horizon_client::hud::HudBatch) -> std::ops::ControlFlow<()> {
    if crate::game::nyxextra::tab_list(game, batch) { std::ops::ControlFlow::Break(()) } else { std::ops::ControlFlow::Continue(()) }
}
