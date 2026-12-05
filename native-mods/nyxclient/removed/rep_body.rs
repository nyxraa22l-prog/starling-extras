fn nyxreplay_body(game: &crate::game::Game<'_>) -> core::ops::ControlFlow<bool> {
    crate::game::nyxreplay_glue::body(game)
}
