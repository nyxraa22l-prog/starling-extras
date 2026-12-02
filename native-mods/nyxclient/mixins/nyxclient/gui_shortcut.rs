fn nyxgui_shortcut(game: &mut crate::game::Game<'_>) -> std::ops::ControlFlow<bool> {
    if crate::game::nyxgui::taken(game) { std::ops::ControlFlow::Break(true) } else { std::ops::ControlFlow::Continue(()) }
}
