fn nyxrecorder_key(game: &mut crate::game::Game<'_>, key: &str, pressed: bool) {
    use horizon_client_render::nyxrecorder as rec;
    if !pressed || !game.native_on(rec::ID) || !game.native_playing() {
        return;
    }
    if key != game.native_mod_key(rec::ID, rec::KEY, rec::DEFAULT_KEY) {
        return;
    }
    let message = rec::toggle();
    crate::game::nyxgui::toast("Recorder", &message);
}
