fn nyxreplay_camera(game: &crate::game::Game<'_>) -> core::ops::ControlFlow<Option<(glam::DVec3, f32, f32)>> {
    crate::game::nyxreplay_glue::camera(game)
}
