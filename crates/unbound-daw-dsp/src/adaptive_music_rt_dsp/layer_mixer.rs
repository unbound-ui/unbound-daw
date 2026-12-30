use crate::adaptive_music_rt_dsp::config::{
    ADAPTIVE_MAX_RTPC_SLOTS, ADAPTIVE_MAX_VERTICAL_LAYERS, LayerRtpcMapping, db_to_linear_f64,
    sanitize_sample_f64,
};
use crate::adaptive_music_rt_dsp::error::AdaptiveDspError;
use crate::smoother::ParamSmoother;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VerticalLayerState {
    pub base_gain_linear: f64,
    pub pan: f64,
    pub pan_gain_l: f64,
    pub pan_gain_r: f64,
    pub muted: bool,
    pub soloed: bool,
    pub rtpc_mapping: LayerRtpcMapping,
}

impl VerticalLayerState {
    pub const fn new() -> Self {
        Self {
            base_gain_linear: 1.0,
            pan: 0.0,
            pan_gain_l: 1.0,
            pan_gain_r: 1.0,
            muted: false,
            soloed: false,
            rtpc_mapping: LayerRtpcMapping::disabled(),
        }
    }

    pub fn set_pan(&mut self, pan: f32) -> Result<(), AdaptiveDspError> {
        if !pan.is_finite() || !(-1.0..=1.0).contains(&pan) {
            return Err(AdaptiveDspError::InvalidParameterValue {
                name: "pan",
                value: pan,
            });
        }
        let p = f64::from(pan);
        self.pan = p;
        if p == 0.0 {
            self.pan_gain_l = 1.0;
            self.pan_gain_r = 1.0;
        } else if p < 0.0 {
            self.pan_gain_l = 1.0;
            self.pan_gain_r = sanitize_sample_f64((1.0 + p).clamp(0.0, 1.0).sqrt());
        } else {
            self.pan_gain_l = sanitize_sample_f64((1.0 - p).clamp(0.0, 1.0).sqrt());
            self.pan_gain_r = 1.0;
        }
        Ok(())
    }
}

impl Default for VerticalLayerState {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Clone)]
pub struct LayerMixer {
    layers: [VerticalLayerState; ADAPTIVE_MAX_VERTICAL_LAYERS],
    rtpc_values: [f32; ADAPTIVE_MAX_RTPC_SLOTS],
}

impl LayerMixer {
    pub const fn new() -> Self {
        Self {
            layers: [VerticalLayerState::new(); ADAPTIVE_MAX_VERTICAL_LAYERS],
            rtpc_values: [0.0_f32; ADAPTIVE_MAX_RTPC_SLOTS],
        }
    }

    pub fn reset_runtime_state(
        &mut self,
        smoothers: &mut [ParamSmoother; ADAPTIVE_MAX_VERTICAL_LAYERS],
    ) {
        self.rtpc_values = [0.0_f32; ADAPTIVE_MAX_RTPC_SLOTS];
        for layer in &mut self.layers {
            layer.muted = false;
            layer.soloed = false;
        }
        self.snap_all_smoothers(smoothers);
    }

    pub fn set_layer_base_gain_db(
        &mut self,
        layer_index: usize,
        gain_db: f32,
        smoothers: &mut [ParamSmoother; ADAPTIVE_MAX_VERTICAL_LAYERS],
    ) -> Result<(), AdaptiveDspError> {
        if layer_index >= ADAPTIVE_MAX_VERTICAL_LAYERS {
            return Err(AdaptiveDspError::LayerIndexOutOfRange {
                layer: layer_index,
                max: ADAPTIVE_MAX_VERTICAL_LAYERS,
            });
        }
        if !gain_db.is_finite() || !(-96.0..=12.0).contains(&gain_db) {
            return Err(AdaptiveDspError::InvalidParameterValue {
                name: "base_gain_db",
                value: gain_db,
            });
        }
        self.layers[layer_index].base_gain_linear = db_to_linear_f64(gain_db);
        self.refresh_targets(smoothers);
        Ok(())
    }

    pub fn set_layer_pan(&mut self, layer_index: usize, pan: f32) -> Result<(), AdaptiveDspError> {
        if layer_index >= ADAPTIVE_MAX_VERTICAL_LAYERS {
            return Err(AdaptiveDspError::LayerIndexOutOfRange {
                layer: layer_index,
                max: ADAPTIVE_MAX_VERTICAL_LAYERS,
            });
        }
        self.layers[layer_index].set_pan(pan)
    }

    pub fn set_layer_rtpc_mapping(
        &mut self,
        layer_index: usize,
        mapping: LayerRtpcMapping,
        smoothers: &mut [ParamSmoother; ADAPTIVE_MAX_VERTICAL_LAYERS],
    ) -> Result<(), AdaptiveDspError> {
        if layer_index >= ADAPTIVE_MAX_VERTICAL_LAYERS {
            return Err(AdaptiveDspError::LayerIndexOutOfRange {
                layer: layer_index,
                max: ADAPTIVE_MAX_VERTICAL_LAYERS,
            });
        }
        self.layers[layer_index].rtpc_mapping = mapping;
        self.snap_all_smoothers(smoothers);
        Ok(())
    }

    #[inline]
    pub fn set_rtpc_value(
        &mut self,
        rtpc_slot: usize,
        value_norm: f32,
        smoothers: &mut [ParamSmoother; ADAPTIVE_MAX_VERTICAL_LAYERS],
    ) {
        if rtpc_slot >= ADAPTIVE_MAX_RTPC_SLOTS || !value_norm.is_finite() {
            return;
        }
        self.rtpc_values[rtpc_slot] = value_norm.clamp(0.0, 1.0);
        self.refresh_targets(smoothers);
    }

    #[inline]
    pub fn set_layer_mute(
        &mut self,
        layer_index: usize,
        muted: bool,
        smoothers: &mut [ParamSmoother; ADAPTIVE_MAX_VERTICAL_LAYERS],
    ) {
        if layer_index >= ADAPTIVE_MAX_VERTICAL_LAYERS {
            return;
        }
        self.layers[layer_index].muted = muted;
        self.refresh_targets(smoothers);
    }

    #[inline]
    pub fn set_layer_solo(
        &mut self,
        layer_index: usize,
        soloed: bool,
        smoothers: &mut [ParamSmoother; ADAPTIVE_MAX_VERTICAL_LAYERS],
    ) {
        if layer_index >= ADAPTIVE_MAX_VERTICAL_LAYERS {
            return;
        }
        self.layers[layer_index].soloed = soloed;
        self.refresh_targets(smoothers);
    }

    #[inline]
    pub fn rtpc_value(&self, rtpc_slot: usize) -> f32 {
        if rtpc_slot < ADAPTIVE_MAX_RTPC_SLOTS {
            self.rtpc_values[rtpc_slot]
        } else {
            0.0
        }
    }

    #[inline]
    pub fn layer(&self, layer_index: usize) -> Option<&VerticalLayerState> {
        self.layers.get(layer_index)
    }

    #[inline]
    pub fn step_smoothers(
        &self,
        smoothers: &mut [ParamSmoother; ADAPTIVE_MAX_VERTICAL_LAYERS],
    ) -> [f64; ADAPTIVE_MAX_VERTICAL_LAYERS] {
        let mut gains = [0.0_f64; ADAPTIVE_MAX_VERTICAL_LAYERS];
        for i in 0..ADAPTIVE_MAX_VERTICAL_LAYERS {
            gains[i] = sanitize_sample_f64(smoothers[i].next());
        }
        gains
    }

    #[inline]
    pub fn compute_target_gain(&self, layer_index: usize, any_solo: bool) -> f64 {
        let layer = &self.layers[layer_index];
        if layer.muted || (any_solo && !layer.soloed) {
            return 0.0;
        }
        let rtpc_gain = if layer.rtpc_mapping.enabled {
            let slot = layer.rtpc_mapping.rtpc_slot;
            let raw = if slot < ADAPTIVE_MAX_RTPC_SLOTS {
                self.rtpc_values[slot]
            } else {
                0.0
            };
            layer.rtpc_mapping.evaluate(raw)
        } else {
            1.0
        };
        sanitize_sample_f64((layer.base_gain_linear * rtpc_gain).clamp(0.0, 4.0))
    }

    #[inline]
    pub fn refresh_targets(&self, smoothers: &mut [ParamSmoother; ADAPTIVE_MAX_VERTICAL_LAYERS]) {
        let any_solo = self.layers.iter().any(|l| l.soloed);
        for (i, smoother) in smoothers.iter_mut().enumerate() {
            let target = self.compute_target_gain(i, any_solo);
            smoother.set_target(target);
        }
    }

    pub fn snap_all_smoothers(
        &self,
        smoothers: &mut [ParamSmoother; ADAPTIVE_MAX_VERTICAL_LAYERS],
    ) {
        let any_solo = self.layers.iter().any(|l| l.soloed);
        for (i, smoother) in smoothers.iter_mut().enumerate() {
            let target = self.compute_target_gain(i, any_solo);
            smoother.reset(target);
        }
    }
}

impl Default for LayerMixer {
    fn default() -> Self {
        Self::new()
    }
}
