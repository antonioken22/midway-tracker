use image::{ImageBuffer, Rgba, RgbaImage};
use std::fs;
use std::path::Path;

pub const TOTAL_SOUVENIRS: usize = 184;
pub const GRID_COLS: usize = 12;
pub const ICON_SIZE: u32 = 48;

const GRID_X0: f32 = 39.30;
const GRID_Y0: f32 = 105.00;
const GRID_PITCH_X: f32 = 52.0;
const GRID_PITCH_Y: f32 = 52.08;

fn sample_bilinear(img: &RgbaImage, x: f32, y: f32) -> [u8; 4] {
    let (w, h) = img.dimensions();
    let x0 = (x.floor() as i32).clamp(0, w as i32 - 1) as u32;
    let y0 = (y.floor() as i32).clamp(0, h as i32 - 1) as u32;
    let x1 = (x0 + 1).min(w - 1);
    let y1 = (y0 + 1).min(h - 1);
    let fx = (x - x.floor()).clamp(0.0, 1.0);
    let fy = (y - y.floor()).clamp(0.0, 1.0);

    let p00 = img.get_pixel(x0, y0).0;
    let p10 = img.get_pixel(x1, y0).0;
    let p01 = img.get_pixel(x0, y1).0;
    let p11 = img.get_pixel(x1, y1).0;

    let w00 = (1.0 - fx) * (1.0 - fy);
    let w10 = fx * (1.0 - fy);
    let w01 = (1.0 - fx) * fy;
    let w11 = fx * fy;

    let mut out = [0_u8; 4];
    for c in 0..4 {
        out[c] = (p00[c] as f32 * w00
            + p10[c] as f32 * w10
            + p01[c] as f32 * w01
            + p11[c] as f32 * w11)
            .round()
            .clamp(0.0, 255.0) as u8;
    }
    out
}

/// Renders a mathematically centered Dota-style circular metallic ring pixel at (dx, dy) from center.
pub fn centered_ring_pixel(dx: f32, dy: f32) -> Option<[u8; 4]> {
    let dist = (dx * dx + dy * dy).sqrt();
    let inner_r = 18.0_f32;
    let ring_outer_r = 21.6_f32;
    let feather = 1.1_f32;

    // 4 cardinal notches centered at exact (0, +-21.6) and (+-21.6, 0)
    let notch_dist = [
        ((dx).powi(2) + (dy + 21.2).powi(2)).sqrt(),
        ((dx).powi(2) + (dy - 21.2).powi(2)).sqrt(),
        ((dx + 21.2).powi(2) + (dy).powi(2)).sqrt(),
        ((dx - 21.2).powi(2) + (dy).powi(2)).sqrt(),
    ]
    .into_iter()
    .fold(f32::INFINITY, f32::min);

    let in_notch = notch_dist <= 2.2;
    let effective_outer = if in_notch { 23.0 } else { ring_outer_r };

    if dist < inner_r {
        return None;
    }
    if dist > effective_outer + feather && !in_notch {
        return Some([0, 0, 0, 0]);
    }
    if in_notch && notch_dist > 2.2 {
        return Some([0, 0, 0, 0]);
    }

    let alpha = if in_notch {
        ((2.2 - notch_dist) / 0.8).clamp(0.0, 1.0)
    } else if dist > effective_outer {
        ((effective_outer + feather - dist) / feather).clamp(0.0, 1.0)
    } else {
        1.0
    };

    let t = ((dist - inner_r) / (ring_outer_r - inner_r)).clamp(0.0, 1.0);
    let shade = if in_notch && notch_dist < 1.0 {
        [34_u8, 36, 40]
    } else if t < 0.25 {
        [24, 26, 30]
    } else if t < 0.65 {
        [72, 69, 66]
    } else {
        [26, 29, 34]
    };

    Some([shade[0], shade[1], shade[2], (alpha * 255.0).round() as u8])
}

pub fn ensure_sliced_icons(source_jpg: &Path, out_dir: &Path) -> Result<(), String> {
    fs::create_dir_all(out_dir)
        .map_err(|e| format!("Failed to create {}: {e}", out_dir.display()))?;

    let all_exist = (0..TOTAL_SOUVENIRS)
        .all(|idx| out_dir.join(format!("slot_{idx:03}.png")).exists());
    if all_exist {
        return Ok(());
    }

    let img = image::open(source_jpg)
        .map_err(|e| format!("Failed to open {}: {e}", source_jpg.display()))?
        .to_rgba8();

    let half = (ICON_SIZE as f32) / 2.0;
    let inner_r = 18.0_f32;
    let blend_w = 1.0_f32;

    for idx in 0..TOTAL_SOUVENIRS {
        let out_path = out_dir.join(format!("slot_{idx:03}.png"));
        if out_path.exists() {
            continue;
        }
        let row = (idx / GRID_COLS) as f32;
        let col = (idx % GRID_COLS) as f32;
        let cx = GRID_X0 + col * GRID_PITCH_X;
        let cy = GRID_Y0 + row * GRID_PITCH_Y;

        let cropped: RgbaImage = ImageBuffer::from_fn(ICON_SIZE, ICON_SIZE, |px, py| {
            let dx = (px as f32 + 0.5) - half;
            let dy = (py as f32 + 0.5) - half;
            let dist = (dx * dx + dy * dy).sqrt();

            if dist <= inner_r {
                return Rgba(sample_bilinear(&img, cx + dx, cy + dy));
            }

            let ring = centered_ring_pixel(dx, dy).unwrap_or([0, 0, 0, 0]);
            if dist <= inner_r + blend_w && ring[3] > 0 {
                let src = sample_bilinear(&img, cx + dx, cy + dy);
                let t = ((dist - inner_r) / blend_w).clamp(0.0, 1.0);
                let mix = |a: u8, b: u8| ((a as f32) * (1.0 - t) + (b as f32) * t).round() as u8;
                return Rgba([
                    mix(src[0], ring[0]),
                    mix(src[1], ring[1]),
                    mix(src[2], ring[2]),
                    ring[3],
                ]);
            }

            Rgba(ring)
        });

        cropped
            .save(&out_path)
            .map_err(|e| format!("Failed to save {}: {e}", out_path.display()))?;
    }

    Ok(())
}
