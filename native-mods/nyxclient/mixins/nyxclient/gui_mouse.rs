fn nyxgui_mouse(game: &mut crate::game::Game<'_>, pressed: bool, right: bool) -> std::ops::ControlFlow<Result<()>> {
    if crate::game::nyxgui::mouse_hook(game, pressed, right) { std::ops::ControlFlow::Break(Ok(())) } else { std::ops::ControlFlow::Continue(()) }
}
