fn nyxreplay_tick(game: &mut crate::game::Game<'_>) {
    crate::game::nyxreplay_glue::tick(game);
}
