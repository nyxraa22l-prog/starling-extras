fn nyxgui_optkey(game: &mut crate::game::Game<'_>, key: winit::keyboard::KeyCode, text: Option<&str>) -> std::ops::ControlFlow<Result<()>> {
    let _ = text;
    if crate::game::nyxgui::options_key(game, key) { std::ops::ControlFlow::Break(Ok(())) } else { std::ops::ControlFlow::Continue(()) }
}
