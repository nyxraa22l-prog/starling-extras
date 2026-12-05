fn nyxreplay_turn(game: &crate::game::Game<'_>) -> core::ops::ControlFlow<()> {
    crate::game::nyxreplay_glue::turn(game)
}
