//! Draws the captcha image: background, rotated characters, lines and the finishing filters.

use ab_glyph::{Font, FontArc, PxScale, ScaleFont, point};
use image::codecs::jpeg::JpegEncoder;
use image::codecs::png::PngEncoder;
use image::imageops::{self, FilterType};
use image::{ExtendedColorType, ImageEncoder, Rgb, RgbImage};
use rand::Rng;

use super::color::Color;
use super::error::{ImageError, Result};
use super::options::{ImageFormat, Options};

const MAX_SIDE: u32 = 2000;

pub(crate) fn render(
    options: &Options,
    text: &str,
    fonts: &[FontArc],
    backgrounds: &[RgbImage],
    rng: &mut impl Rng,
) -> Result<RgbImage> {
    let (width, height) = (options.width, options.height);

    if width == 0 || height == 0 || width > MAX_SIDE || height > MAX_SIDE {
        return Err(ImageError::Size { width, height });
    }

    if fonts.is_empty() {
        return Err(ImageError::Font("the font list is empty".to_owned()));
    }

    let mut image = RgbImage::from_pixel(width, height, Rgb(options.background_color.0));

    if options.background_image {
        if backgrounds.is_empty() {
            paint_texture(&mut image, rng);
        } else {
            let background = &backgrounds[rng.random_range(0..backgrounds.len())];

            image = imageops::resize(background, width, height, FilterType::Triangle);
        }
    }

    if options.contrast != 0 {
        image = imageops::contrast(&image, options.contrast.clamp(-100, 100) as f32);
    }

    draw_text(&mut image, options, text, fonts, rng);
    draw_lines(&mut image, options, rng);

    if options.sharpen > 0 {
        let sharp = imageops::unsharpen(&image, 1.0, 0);
        let amount = (options.sharpen as f32 / 10.0).clamp(0.0, 3.0);

        for (pixel, sharp) in image.pixels_mut().zip(sharp.pixels()) {
            for channel in 0..3 {
                let base = f32::from(pixel.0[channel]);
                let value = base + (f32::from(sharp.0[channel]) - base) * amount;

                pixel.0[channel] = value.round().clamp(0.0, 255.0) as u8;
            }
        }
    }

    if options.invert {
        imageops::invert(&mut image);
    }

    if options.blur > 0 {
        image = imageops::blur(&image, options.blur as f32 * 0.5);
    }

    Ok(image)
}

pub(crate) fn encode(image: &RgbImage, format: ImageFormat, quality: u8) -> Result<Vec<u8>> {
    let mut out = Vec::new();

    match format {
        ImageFormat::Jpeg => JpegEncoder::new_with_quality(&mut out, quality.clamp(1, 100))
            .encode_image(image)
            .map_err(|error| ImageError::Encode(error.to_string()))?,
        ImageFormat::Png => PngEncoder::new(&mut out)
            .write_image(image.as_raw(), image.width(), image.height(), ExtendedColorType::Rgb8)
            .map_err(|error| ImageError::Encode(error.to_string()))?,
    }

    Ok(out)
}

fn blend(pixel: &mut Rgb<u8>, color: [u8; 3], alpha: f32) {
    let alpha = alpha.clamp(0.0, 1.0);

    if alpha <= 0.0 {
        return;
    }

    for channel in 0..3 {
        let base = f32::from(pixel.0[channel]);
        let value = base + (f32::from(color[channel]) - base) * alpha;

        pixel.0[channel] = value.round().clamp(0.0, 255.0) as u8;
    }
}

/// Soft translucent blobs and fine noise over the background colour.
fn paint_texture(image: &mut RgbImage, rng: &mut impl Rng) {
    let (width, height) = (image.width() as f32, image.height() as f32);

    for _ in 0..rng.random_range(10..=16) {
        let center = (rng.random_range(0.0..width), rng.random_range(0.0..height));
        let radius = (
            rng.random_range(width * 0.08..width * 0.3).max(4.0),
            rng.random_range(height * 0.25..height * 0.9).max(4.0),
        );
        let color = [
            rng.random_range(150..=255),
            rng.random_range(150..=255),
            rng.random_range(150..=255),
        ];
        let strength = rng.random_range(0.25..0.55);

        let x_start = (center.0 - radius.0).floor().max(0.0) as u32;
        let x_end = ((center.0 + radius.0).ceil().min(width)) as u32;
        let y_start = (center.1 - radius.1).floor().max(0.0) as u32;
        let y_end = ((center.1 + radius.1).ceil().min(height)) as u32;

        for y in y_start..y_end {
            for x in x_start..x_end {
                let dx = (x as f32 + 0.5 - center.0) / radius.0;
                let dy = (y as f32 + 0.5 - center.1) / radius.1;
                let distance = dx * dx + dy * dy;

                if distance < 1.0 {
                    blend(image.get_pixel_mut(x, y), color, strength * (1.0 - distance));
                }
            }
        }
    }

    for pixel in image.pixels_mut() {
        let noise: i16 = rng.random_range(-10..=10);

        for value in &mut pixel.0 {
            *value = (i16::from(*value) + noise).clamp(0, 255) as u8;
        }
    }
}

fn pick_color(options: &Options, rng: &mut impl Rng) -> Color {
    if options.font_colors.is_empty() {
        // Dark enough to read on the light textures.
        Color::rgb(
            rng.random_range(0..=150),
            rng.random_range(0..=150),
            rng.random_range(0..=150),
        )
    } else {
        options.font_colors[rng.random_range(0..options.font_colors.len())]
    }
}

fn draw_text(image: &mut RgbImage, options: &Options, text: &str, fonts: &[FontArc], rng: &mut impl Rng) {
    let characters: Vec<char> = text.chars().collect();

    if characters.is_empty() {
        return;
    }

    let (width, height) = (image.width() as f32, image.height() as f32);
    let padding = options.text_left_padding as f32;
    let cell = ((width - padding) / characters.len() as f32).max(1.0);
    let angle_limit = options.angle.unsigned_abs() as f32;

    for (index, character) in characters.iter().enumerate() {
        if character.is_whitespace() {
            continue;
        }

        let font = &fonts[rng.random_range(0..fonts.len())];
        let size = rng.random_range(height * 0.55..=height * 0.8).min(cell * 1.5).max(8.0);
        let angle = if angle_limit > 0.0 {
            rng.random_range(-angle_limit..=angle_limit)
        } else {
            0.0
        };
        let center_x = padding + cell * (index as f32 + 0.5);
        let center_y = if options.margin_top > 0 {
            options.margin_top as f32 + size * 0.4
        } else {
            height / 2.0 + rng.random_range(-height * 0.05..=height * 0.05)
        };
        let color = pick_color(options, rng);

        draw_glyph(image, font, *character, size, color, angle, (center_x, center_y));
    }
}

fn draw_glyph(
    image: &mut RgbImage,
    font: &FontArc,
    character: char,
    size: f32,
    color: Color,
    angle_degrees: f32,
    center: (f32, f32),
) {
    let scale = PxScale::from(size);
    let ascent = font.as_scaled(scale).ascent();
    let glyph = font
        .glyph_id(character)
        .with_scale_and_position(scale, point(0.0, ascent));
    let Some(outlined) = font.outline_glyph(glyph) else {
        return;
    };

    let bounds = outlined.px_bounds();
    let (glyph_width, glyph_height) = (bounds.width().ceil() as usize + 2, bounds.height().ceil() as usize + 2);
    let mut coverage = vec![0.0_f32; glyph_width * glyph_height];

    outlined.draw(|x, y, value| {
        if let Some(cell) = coverage.get_mut(y as usize * glyph_width + x as usize) {
            *cell = value;
        }
    });

    let (sin, cos) = angle_degrees.to_radians().sin_cos();
    let half = (glyph_width as f32 / 2.0, glyph_height as f32 / 2.0);
    let radius = (half.0 * half.0 + half.1 * half.1).sqrt() + 1.0;
    let sample = |x: f32, y: f32| -> f32 {
        let (x0, y0) = (x.floor(), y.floor());
        let (fx, fy) = (x - x0, y - y0);
        let at = |px: f32, py: f32| -> f32 {
            if px < 0.0 || py < 0.0 || px >= glyph_width as f32 || py >= glyph_height as f32 {
                0.0
            } else {
                coverage[py as usize * glyph_width + px as usize]
            }
        };

        at(x0, y0) * (1.0 - fx) * (1.0 - fy)
            + at(x0 + 1.0, y0) * fx * (1.0 - fy)
            + at(x0, y0 + 1.0) * (1.0 - fx) * fy
            + at(x0 + 1.0, y0 + 1.0) * fx * fy
    };

    let x_from = (center.0 - radius).floor().max(0.0) as u32;
    let x_to = ((center.0 + radius).ceil().max(0.0) as u32).min(image.width());
    let y_from = (center.1 - radius).floor().max(0.0) as u32;
    let y_to = ((center.1 + radius).ceil().max(0.0) as u32).min(image.height());

    for y in y_from..y_to {
        for x in x_from..x_to {
            let (rx, ry) = (x as f32 + 0.5 - center.0, y as f32 + 0.5 - center.1);
            let source_x = rx * cos + ry * sin + half.0 - 0.5;
            let source_y = -rx * sin + ry * cos + half.1 - 0.5;
            let value = sample(source_x, source_y);

            if value > 0.0 {
                blend(image.get_pixel_mut(x, y), color.0, value);
            }
        }
    }
}

fn draw_lines(image: &mut RgbImage, options: &Options, rng: &mut impl Rng) {
    let (width, height) = (image.width(), image.height());

    // `mews/captcha` draws `lines + 1` lines.
    for index in 0..=options.lines.min(100) {
        if options.lines == 0 {
            break;
        }

        let start = (
            (rng.random_range(0..=width) + index * rng.random_range(0..=height)) as f32,
            rng.random_range(0..=height) as f32,
        );
        let end = (rng.random_range(0..=width) as f32, rng.random_range(0..=height) as f32);

        draw_line(image, start, end, options.line_width.max(1) as f32, options.line_color);
    }
}

fn draw_line(image: &mut RgbImage, start: (f32, f32), end: (f32, f32), thickness: f32, color: Color) {
    let half = thickness / 2.0;
    let x_from = (start.0.min(end.0) - half - 1.0).floor().max(0.0) as u32;
    let x_to = ((start.0.max(end.0) + half + 1.0).ceil().max(0.0) as u32).min(image.width());
    let y_from = (start.1.min(end.1) - half - 1.0).floor().max(0.0) as u32;
    let y_to = ((start.1.max(end.1) + half + 1.0).ceil().max(0.0) as u32).min(image.height());
    let (dx, dy) = (end.0 - start.0, end.1 - start.1);
    let length_squared = dx * dx + dy * dy;

    for y in y_from..y_to {
        for x in x_from..x_to {
            let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
            let along = if length_squared == 0.0 {
                0.0
            } else {
                (((px - start.0) * dx + (py - start.1) * dy) / length_squared).clamp(0.0, 1.0)
            };
            let (nearest_x, nearest_y) = (start.0 + along * dx, start.1 + along * dy);
            let distance = ((px - nearest_x).powi(2) + (py - nearest_y).powi(2)).sqrt();

            blend(image.get_pixel_mut(x, y), color.0, half + 0.5 - distance);
        }
    }
}
