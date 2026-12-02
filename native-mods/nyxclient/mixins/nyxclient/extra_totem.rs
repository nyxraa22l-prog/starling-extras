fn nyxextra_totem(game: &mut crate::game::Game<'_>, body: &Body, own: bool) {
    crate::game::nyxextra::totem(game, body.at, own);
}
