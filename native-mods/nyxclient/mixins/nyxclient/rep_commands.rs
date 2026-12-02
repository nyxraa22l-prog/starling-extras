fn nyxreplay_commands(commands: &mut Vec<&'static str>) {
    crate::game::nyxreplay_glue::commands(commands);
}
