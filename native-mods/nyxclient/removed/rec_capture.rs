fn nyxrecorder_capture(device: &wgpu::Device, encoder: &mut wgpu::CommandEncoder, surface: &wgpu::Texture) {
    crate::nyxrecorder::capture(device, encoder, surface);
}
