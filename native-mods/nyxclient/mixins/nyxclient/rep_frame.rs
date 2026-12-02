fn nyxreplay_frame(game: &mut crate::game::Game<'_>, elapsed: std::time::Duration) {
    crate::game::nyxreplay_glue::frame(game, elapsed);
}
