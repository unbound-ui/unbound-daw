use super::layer::CanvasLayerMask;

const SCROLL_QUANT_SCALE: f64 = 256.0;
const SCROLL_QUANT_LIMIT: f64 = 1_000_000_000_000.0;
const DIM_QUANT_SCALE: f64 = 16.0;
const DPI_QUANT_SCALE: f64 = 1000.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CacheFingerprintInput {
    pub project_revision: u64,
    pub scroll_x: f32,
    pub scroll_y: f32,
    pub zoom: f32,
    pub width_px: f32,
    pub height_px: f32,
    pub scale_factor: f32,
    pub theme_id: u16,
    pub lod_tier: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct CacheFingerprint {
    pub project_revision: u64,
    pub scroll_x_q: i64,
    pub scroll_y_q: i64,
    pub zoom_bits: u32,
    pub width_q: u32,
    pub height_q: u32,
    pub scale_q: u32,
    pub theme_id: u16,
    pub lod_tier: u8,
}

impl CacheFingerprint {
    #[must_use]
    pub fn from_input(input: CacheFingerprintInput) -> Self {
        Self {
            project_revision: input.project_revision,
            scroll_x_q: quantize_scroll(input.scroll_x),
            scroll_y_q: quantize_scroll(input.scroll_y),
            zoom_bits: canonical_zoom_bits(input.zoom),
            width_q: quantize_dimension(input.width_px),
            height_q: quantize_dimension(input.height_px),
            scale_q: quantize_scale(input.scale_factor),
            theme_id: input.theme_id,
            lod_tier: input.lod_tier,
        }
    }

    #[must_use]
    pub const fn matches_static(&self, other: &Self) -> bool {
        self.project_revision == other.project_revision
            && self.scroll_x_q == other.scroll_x_q
            && self.scroll_y_q == other.scroll_y_q
            && self.zoom_bits == other.zoom_bits
            && self.width_q == other.width_q
            && self.height_q == other.height_q
            && self.scale_q == other.scale_q
            && self.theme_id == other.theme_id
            && self.lod_tier == other.lod_tier
    }

    #[must_use]
    pub const fn invalidation_mask(&self, previous: &Self) -> CanvasLayerMask {
        if self.matches_static(previous) {
            CanvasLayerMask::NONE
        } else {
            CanvasLayerMask::ALL
        }
    }
}

#[must_use]
pub fn quantize_scroll(value: f32) -> i64 {
    if !value.is_finite() {
        return 0;
    }
    let scaled = (f64::from(value) * SCROLL_QUANT_SCALE).round();
    scaled.clamp(-SCROLL_QUANT_LIMIT, SCROLL_QUANT_LIMIT) as i64
}

#[must_use]
pub fn quantize_dimension(value: f32) -> u32 {
    if !value.is_finite() || value <= 0.0 {
        return 0;
    }
    let scaled = (f64::from(value) * DIM_QUANT_SCALE).round();
    scaled.clamp(0.0, f64::from(u32::MAX)) as u32
}

#[must_use]
pub fn quantize_scale(value: f32) -> u32 {
    if !value.is_finite() || value <= 0.0 {
        return DPI_QUANT_SCALE as u32;
    }
    let scaled = (f64::from(value) * DPI_QUANT_SCALE).round();
    scaled.clamp(1.0, f64::from(u32::MAX)) as u32
}

#[must_use]
pub fn canonical_zoom_bits(zoom: f32) -> u32 {
    if !zoom.is_finite() || zoom <= 0.0 {
        0.0_f32.to_bits()
    } else {
        zoom.to_bits()
    }
}
