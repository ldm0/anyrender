use anyrender::{AlphaMask, ImageRenderer, PaintScene, Scene, recording::RenderCommand};
use anyrender_vello_cpu::VelloCpuImageRenderer;
use kurbo::{Affine, Rect};
use peniko::{Color, Fill, ImageAlphaType, ImageBrush, ImageData, ImageFormat, ImageQuality};

#[test]
fn replay_shares_coverage_and_applies_transform_and_tint() {
    let mask = AlphaMask::new(3, 2, vec![96, 7, 255, 0, 170, 61].into()).unwrap();
    let tint = Color::from_rgba8(83, 211, 171, 134);
    let draw_transform = Affine::translate((6.0, 7.0)) * Affine::scale_non_uniform(6.0, 3.0);
    let replay_transform = Affine::translate((2.5, 0.1)) * Affine::rotate(0.3);
    let mut scene = Scene::new();
    scene.draw_alpha_mask(&mask, tint, draw_transform);
    let mut recording = Scene::new();
    recording.append_scene(scene, replay_transform);
    let RenderCommand::AlphaMask(command) = &recording.commands[0] else {
        panic!("the mask should remain a shared A8 drawing command");
    };
    assert_eq!(
        command.mask.pixels().data().as_ptr(),
        mask.pixels().data().as_ptr()
    );
    assert_eq!(command.transform, replay_transform * draw_transform);

    let premul = tint.premultiply().to_rgba8();
    let data: Vec<_> = mask
        .pixels()
        .data()
        .iter()
        .flat_map(|&alpha| {
            [premul.r, premul.g, premul.b, premul.a]
                .map(|component| ((u16::from(component) * u16::from(alpha) + 127) / 255) as u8)
        })
        .collect();
    let rgba = ImageBrush::new(ImageData {
        data: data.into(),
        format: ImageFormat::Rgba8,
        alpha_type: ImageAlphaType::AlphaPremultiplied,
        width: u32::from(mask.width()),
        height: u32::from(mask.height()),
    })
    .with_quality(ImageQuality::Low);

    let mut renderer = VelloCpuImageRenderer::new(32, 30);
    let mut recorded = Vec::new();
    let rect = Rect::new(24.0, 0.0, 31.0, 8.0);
    renderer.render_to_vec(
        |scene| {
            scene.append_scene(recording, Affine::IDENTITY);
            scene.fill(Fill::NonZero, Affine::IDENTITY, Color::WHITE, None, &rect);
        },
        &mut recorded,
    );
    let mut reference = Vec::new();
    renderer.reset();
    renderer.render_to_vec(
        |scene| {
            scene.draw_image(rgba.as_ref(), replay_transform * draw_transform);
            scene.fill(Fill::NonZero, Affine::IDENTITY, Color::WHITE, None, &rect);
        },
        &mut reference,
    );
    assert!(
        recorded
            .chunks_exact(4)
            .any(|pixel| pixel[3] > 0 && pixel[3] < 255)
    );
    // Vello's U8 tint uses SIMD division with up to one unit of rounding error.
    let max_difference = recorded
        .iter()
        .zip(reference)
        .map(|(&a8, rgba)| a8.abs_diff(rgba))
        .max();
    assert!(
        max_difference <= Some(1),
        "excessive pixel difference: {max_difference:?}"
    );
}
