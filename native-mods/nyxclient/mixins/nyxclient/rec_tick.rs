fn nyxrecorder_tick(game: &mut crate::game::Game<'_>) {
    use horizon_client_render::nyxrecorder as rec;
    // The server's own game ticks the mods too: only the window's chat is seen.
    if !game.native_window() {
        return;
    }
    if !game.native_on(rec::ID) && rec::is_recording() {
        rec::stop();
    }
    for message in rec::take_messages() {
        crate::game::nyxgui::toast("Recorder", &message);
    }
}
