use core::f64::consts::FRAC_PI_2;

use crate::BLOCK_FRAMES;
use crate::expression_map_rt_dsp::cc_smoother::{
    CcSampleTriple, flush_denormal_f32, sanitize_unit_f32, sanitize_unit_f64,
};
use crate::smoother::flush_denormal;

pub const MAX_DYNAMIC_LAYERS: usize = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CrossfadeLaw {
    EqualPower,
    Linear,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DynamicLayerConfig {
    pub layer_count: usize,
    pub law: CrossfadeLaw,
    pub min_expression_gain: f32,
    pub vibrato_depth_scale: f32,
}

impl Default for DynamicLayerConfig {
    fn default() -> Self {
        Self {
            layer_count: 4,
            law: CrossfadeLaw::EqualPower,
            min_expression_gain: 0.0_f32,
            vibrato_depth_scale: 1.0_f32,
        }
    }
}

impl DynamicLayerConfig {
    pub fn sanitized(self) -> Self {
        let layers = self.layer_count.clamp(1, MAX_DYNAMIC_LAYERS);
        let min_expr = flush_denormal_f32(if self.min_expression_gain.is_finite() {
            self.min_expression_gain.clamp(0.0_f32, 1.0_f32)
        } else {
            0.0_f32
        });
        let vib_scale = flush_denormal_f32(if self.vibrato_depth_scale.is_finite() {
            self.vibrato_depth_scale.clamp(0.0_f32, 1.0_f32)
        } else {
            1.0_f32
        });
        Self {
            layer_count: layers,
            law: self.law,
            min_expression_gain: min_expr,
            vibrato_depth_scale: vib_scale,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LayerCrossfadeGains {
    pub layer_gains: [f32; MAX_DYNAMIC_LAYERS],
    pub active_layers: usize,
    pub primary_layer: u8,
    pub secondary_layer: u8,
    pub primary_gain: f32,
    pub secondary_gain: f32,
    pub master_dynamic_gain: f32,
    pub vibrato_amount: f32,
}

impl LayerCrossfadeGains {
    pub fn effective_layer_gain(&self, layer_index: usize) -> f32 {
        if layer_index >= MAX_DYNAMIC_LAYERS {
            return 0.0_f32;
        }
        let raw = (self.layer_gains[layer_index] as f64) * (self.master_dynamic_gain as f64);
        sanitize_unit_f32(flush_denormal(raw))
    }
}

pub fn compute_layer_crossfade_gains(
    triple: CcSampleTriple,
    config: DynamicLayerConfig,
) -> LayerCrossfadeGains {
    let cfg = config.sanitized();
    let cc1 = sanitize_unit_f64(triple.cc1 as f64, 0.0);
    let cc11 = sanitize_unit_f64(triple.cc11 as f64, 0.0);
    let cc21 = sanitize_unit_f64(triple.cc21 as f64, 0.0);

    let mut layer_gains = [0.0_f32; MAX_DYNAMIC_LAYERS];
    let primary_layer: u8;
    let secondary_layer: u8;
    let primary_gain: f32;
    let secondary_gain: f32;

    if cfg.layer_count <= 1 {
        layer_gains[0] = 1.0_f32;
        primary_layer = 0;
        secondary_layer = 0;
        primary_gain = 1.0_f32;
        secondary_gain = 0.0_f32;
    } else {
        let max_seg = (cfg.layer_count - 1) as f64;
        let scaled = (cc1 * max_seg).clamp(0.0, max_seg);
        let lo = (scaled.floor() as usize).min(cfg.layer_count - 1);
        let hi = (lo + 1).min(cfg.layer_count - 1);
        let frac = if lo == hi {
            0.0
        } else {
            (scaled - (lo as f64)).clamp(0.0, 1.0)
        };

        let (g_lo, g_hi) = match cfg.law {
            CrossfadeLaw::Linear => (1.0 - frac, frac),
            CrossfadeLaw::EqualPower => {
                let angle = frac * FRAC_PI_2;
                (angle.cos(), angle.sin())
            }
        };

        let clean_lo = sanitize_unit_f32(g_lo);
        let clean_hi = sanitize_unit_f32(g_hi);

        if lo == hi {
            layer_gains[lo] = 1.0_f32;
            primary_layer = lo as u8;
            secondary_layer = lo as u8;
            primary_gain = 1.0_f32;
            secondary_gain = 0.0_f32;
        } else {
            layer_gains[lo] = clean_lo;
            layer_gains[hi] = clean_hi;
            primary_layer = lo as u8;
            secondary_layer = hi as u8;
            primary_gain = clean_lo;
            secondary_gain = clean_hi;
        }
    }

    let min_expr = cfg.min_expression_gain as f64;
    let expr = min_expr + (1.0 - min_expr) * cc11;
    let master_dynamic_gain = sanitize_unit_f32(flush_denormal(expr));
    let vibrato_amount = sanitize_unit_f32(flush_denormal(cc21 * (cfg.vibrato_depth_scale as f64)));

    LayerCrossfadeGains {
        layer_gains,
        active_layers: cfg.layer_count,
        primary_layer,
        secondary_layer,
        primary_gain,
        secondary_gain,
        master_dynamic_gain,
        vibrato_amount,
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChannelBlockControlEnvelope {
    pub cc1: [f32; BLOCK_FRAMES],
    pub cc11: [f32; BLOCK_FRAMES],
    pub cc21: [f32; BLOCK_FRAMES],
    pub dynamic_gain: [f32; BLOCK_FRAMES],
    pub primary_layer_gain: [f32; BLOCK_FRAMES],
    pub secondary_layer_gain: [f32; BLOCK_FRAMES],
    pub vibrato_amount: [f32; BLOCK_FRAMES],
    pub primary_layer_index: [u8; BLOCK_FRAMES],
    pub secondary_layer_index: [u8; BLOCK_FRAMES],
    pub active_slot_id: u32,
}

impl Default for ChannelBlockControlEnvelope {
    fn default() -> Self {
        Self::zeroed()
    }
}

impl ChannelBlockControlEnvelope {
    pub const fn zeroed() -> Self {
        Self {
            cc1: [0.0_f32; BLOCK_FRAMES],
            cc11: [0.0_f32; BLOCK_FRAMES],
            cc21: [0.0_f32; BLOCK_FRAMES],
            dynamic_gain: [0.0_f32; BLOCK_FRAMES],
            primary_layer_gain: [0.0_f32; BLOCK_FRAMES],
            secondary_layer_gain: [0.0_f32; BLOCK_FRAMES],
            vibrato_amount: [0.0_f32; BLOCK_FRAMES],
            primary_layer_index: [0_u8; BLOCK_FRAMES],
            secondary_layer_index: [0_u8; BLOCK_FRAMES],
            active_slot_id: 0,
        }
    }
}
