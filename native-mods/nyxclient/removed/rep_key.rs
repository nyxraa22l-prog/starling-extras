fn nyxreplay_key(game: &mut crate::game::Game<'_>, key: &str, pressed: bool) {
    crate::game::nyxreplay_glue::key(game, key, pressed);
}
