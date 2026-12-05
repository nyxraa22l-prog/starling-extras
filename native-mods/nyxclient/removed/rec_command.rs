fn nyxrecorder_command(game: &mut crate::game::Game<'_>, command: &str, ran: &mut bool) {
    use horizon_client_render::nyxrecorder as rec;
    if *ran || !game.native_on(rec::ID) {
        return;
    }
    if let Some(message) = rec::command(command) {
        crate::game::nyxgui::toast("Recorder", &message);
        *ran = true;
    }
}
