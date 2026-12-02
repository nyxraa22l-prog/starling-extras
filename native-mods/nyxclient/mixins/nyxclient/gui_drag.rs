fn nyxgui_drag(game: &mut crate::game::Game<'_>) -> std::ops::ControlFlow<Result<()>> {
    if crate::game::nyxgui::taken(game) { std::ops::ControlFlow::Break(Ok(())) } else { std::ops::ControlFlow::Continue(()) }
}
