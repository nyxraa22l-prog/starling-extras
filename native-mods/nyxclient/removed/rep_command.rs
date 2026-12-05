fn nyxreplay_command(game: &mut crate::game::Game<'_>, command: &str, ran: &mut bool) {
    crate::game::nyxreplay_glue::command(game, command, ran);
}
