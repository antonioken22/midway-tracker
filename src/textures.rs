use crate::model::SouvenirEntry;
use crate::slicer::{centered_ring_pixel, ICON_SIZE};
use egui::{ColorImage, Context, TextureHandle, TextureOptions};
use image::imageops::FilterType;
use image::{DynamicImage, ImageBuffer, Rgba, RgbaImage};
use std::collections::HashMap;
use std::path::Path;
use std::sync::OnceLock;

const COLORED_ATLAS_PNG: &[u8] = include_bytes!("../assets/colored_atlas.png");
const ITEM_ATLAS_PNG: &[u8] = include_bytes!("../assets/item_atlas.png");
static ATLAS_IMG: OnceLock<Option<RgbaImage>> = OnceLock::new();

fn get_atlas() -> Option<&'static RgbaImage> {
    ATLAS_IMG
        .get_or_init(|| image::load_from_memory(COLORED_ATLAS_PNG).ok().map(|i| i.to_rgba8()))
        .as_ref()
}

pub struct IconTextures {
    pub color: TextureHandle,
    pub gray: TextureHandle,
}

pub struct TextureCache {
    entries: HashMap<usize, IconTextures>,
    hover_ring: Option<TextureHandle>,
    item_atlas: Option<(TextureHandle, usize)>,
}

impl TextureCache {
    pub fn new() -> Self {
        Self {
            entries: HashMap::new(),
            hover_ring: None,
            item_atlas: None,
        }
    }

    pub fn item_atlas_id(&mut self, ctx: &Context) -> Option<(egui::TextureId, usize)> {
        if self.item_atlas.is_none() {
            if let Ok(img) = image::load_from_memory(ITEM_ATLAS_PNG) {
                let rgba = img.to_rgba8();
                let rows = (rgba.height() as usize) / 32;
                let ci = ColorImage::from_rgba_unmultiplied(
                    [rgba.width() as usize, rgba.height() as usize],
                    rgba.as_raw(),
                );
                let tex = ctx.load_texture("item_atlas", ci, TextureOptions::LINEAR);
                self.item_atlas = Some((tex, rows.max(1)));
            }
        }
        self.item_atlas.as_ref().map(|(t, r)| (t.id(), *r))
    }

    pub fn hover_ring_id(&mut self, ctx: &Context) -> egui::TextureId {
        if self.hover_ring.is_none() {
            let half = ICON_SIZE as f32 / 2.0;
            let ring_r = 20.6_f32;
            let half_w = 1.0_f32;
            let img = ImageBuffer::from_fn(ICON_SIZE, ICON_SIZE, |x, y| {
                let dx = (x as f32 + 0.5) - half;
                let dy = (y as f32 + 0.5) - half;
                let dist = (dx * dx + dy * dy).sqrt();
                let d = (dist - ring_r).abs();
                if d <= half_w + 0.8 {
                    let a = ((half_w + 0.8 - d) / 0.8).clamp(0.0, 1.0);
                    Rgba([228, 202, 130, (a * 230.0).round() as u8])
                } else {
                    Rgba([0, 0, 0, 0])
                }
            });
            let ci = ColorImage::from_rgba_unmultiplied(
                [ICON_SIZE as usize, ICON_SIZE as usize],
                img.as_raw(),
            );
            self.hover_ring = Some(ctx.load_texture("hover_ring", ci, TextureOptions::LINEAR));
        }
        self.hover_ring.as_ref().unwrap().id()
    }

    pub fn preload_all(&mut self, ctx: &Context, souvenirs: &[SouvenirEntry]) {
        for entry in souvenirs {
            self.get_or_load(ctx, entry);
        }
    }

    pub fn invalidate(&mut self, index: usize) {
        self.entries.remove(&index);
    }

    pub fn get_or_load(&mut self, ctx: &Context, entry: &SouvenirEntry) -> &IconTextures {
        if !self.entries.contains_key(&entry.index) {
            let pair = build_texture_pair(ctx, entry);
            self.entries.insert(entry.index, pair);
        }
        &self.entries[&entry.index]
    }
}

fn build_texture_pair(ctx: &Context, entry: &SouvenirEntry) -> IconTextures {
    let color_rgba = load_color_medallion(entry);
    let gray_rgba = load_gray_medallion(entry, &color_rgba);

    let color_ci = ColorImage::from_rgba_unmultiplied(
        [color_rgba.width() as usize, color_rgba.height() as usize],
        color_rgba.as_raw(),
    );
    let gray_ci = ColorImage::from_rgba_unmultiplied(
        [gray_rgba.width() as usize, gray_rgba.height() as usize],
        gray_rgba.as_raw(),
    );

    IconTextures {
        color: ctx.load_texture(
            format!("souvenir_color_{}", entry.index),
            color_ci,
            TextureOptions::LINEAR,
        ),
        gray: ctx.load_texture(
            format!("souvenir_gray_{}", entry.index),
            gray_ci,
            TextureOptions::LINEAR,
        ),
    }
}

fn load_color_medallion(entry: &SouvenirEntry) -> RgbaImage {
    if let Some(custom) = &entry.custom_icon {
        let trimmed = custom.trim();
        if !trimmed.is_empty() {
            if let Some(img) = load_from_path_or_url(trimmed) {
                return style_as_medallion(&img);
            }
        }
    }

    // Originally obtained slots (0..144) reuse the exact sliced screenshot medallions.
    if entry.index < 145 && Path::new(&entry.sliced_icon).exists() {
        if let Ok(img) = image::open(&entry.sliced_icon) {
            return img.to_rgba8();
        }
    }

    // Originally unobtained slots (145..183) use their matched colored wiki icon with the exact ring.
    if Path::new(&entry.colored_icon).exists() {
        if let Ok(img) = image::open(&entry.colored_icon) {
            return style_as_medallion(&img);
        }
    }

    // Fallback to embedded 12x16 colored atlas so the single .exe works standalone anywhere.
    if let Some(atlas) = get_atlas() {
        let tile = 40_u32;
        let gx = ((entry.index % 12) as u32) * tile;
        let gy = ((entry.index / 12) as u32) * tile;
        if gx + tile <= atlas.width() && gy + tile <= atlas.height() {
            let sub = image::imageops::crop_imm(atlas, gx, gy, tile, tile).to_image();
            return style_as_medallion(&DynamicImage::ImageRgba8(sub));
        }
    }

    if let Ok(img) = image::open(&entry.sliced_icon) {
        return img.to_rgba8();
    }

    ImageBuffer::from_pixel(ICON_SIZE, ICON_SIZE, Rgba([50, 58, 68, 255]))
}

fn load_gray_medallion(entry: &SouvenirEntry, color_rgba: &RgbaImage) -> RgbaImage {
    if entry.index >= 145 && entry.custom_icon.is_none() && Path::new(&entry.sliced_icon).exists() {
        if let Ok(img) = image::open(&entry.sliced_icon) {
            return img.to_rgba8();
        }
    }

    ImageBuffer::from_fn(color_rgba.width(), color_rgba.height(), |x, y| {
        let p = *color_rgba.get_pixel(x, y);
        let lum = (0.299 * p[0] as f32 + 0.587 * p[1] as f32 + 0.114 * p[2] as f32) * 0.72;
        let v = lum.clamp(0.0, 255.0).round() as u8;
        Rgba([v, v, v, p[3]])
    })
}

fn load_from_path_or_url(source: &str) -> Option<DynamicImage> {
    if source.starts_with("http://") || source.starts_with("https://") {
        let resp = ureq::get(source).call().ok()?;
        let mut bytes = Vec::new();
        use std::io::Read;
        resp.into_reader().take(8 * 1024 * 1024).read_to_end(&mut bytes).ok()?;
        image::load_from_memory(&bytes).ok()
    } else {
        image::open(source).ok()
    }
}

/// Composites an icon inside the mathematically centered Dota 2 circular medallion ring.
fn style_as_medallion(img: &DynamicImage) -> RgbaImage {
    let inner_size = 38_u32;
    let resized = img
        .resize_exact(inner_size, inner_size, FilterType::Lanczos3)
        .to_rgba8();
    let offset = ((ICON_SIZE - inner_size) / 2) as f32;
    let half = ICON_SIZE as f32 / 2.0;
    let inner_r = 18.0_f32;
    let blend_w = 1.0_f32;

    ImageBuffer::from_fn(ICON_SIZE, ICON_SIZE, |x, y| {
        let dx = (x as f32 + 0.5) - half;
        let dy = (y as f32 + 0.5) - half;
        let dist = (dx * dx + dy * dy).sqrt();

        let sx = ((x as f32 - offset).round() as i32).clamp(0, inner_size as i32 - 1) as u32;
        let sy = ((y as f32 - offset).round() as i32).clamp(0, inner_size as i32 - 1) as u32;
        let src = *resized.get_pixel(sx, sy);

        if dist <= inner_r {
            return src;
        }

        let ring = centered_ring_pixel(dx, dy).unwrap_or([0, 0, 0, 0]);
        if dist <= inner_r + blend_w && ring[3] > 0 {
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
    })
}
