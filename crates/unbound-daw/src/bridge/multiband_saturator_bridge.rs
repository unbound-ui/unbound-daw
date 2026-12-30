use std::sync::atomic::{AtomicU8, AtomicU32, AtomicU64, Ordering};

use unbound_daw_core::harmonic_exciter_planner::COMMERCIAL_PRESET_COUNT;
use unbound_daw_core::multiband_saturator_bridge::{
    DEFAULT_SATURATOR_INPUT_AMP, apply_commercial_preset_to_studio,
    predict_selected_band_thd_report,
};
use unbound_daw_core::multiband_saturator_model::{
    AbSlot, AdaaOrder, CrossoverPhaseMode, SATURATOR_BAND_COUNT, SaturationTopology,
    SaturatorStudioState,
};
use unbound_daw_dsp::multiband_adaa_saturator_dsp::{
    DSP_BAND_COUNT, DSP_HARMONIC_BINS, DSP_SPECTRUM_BINS, DSP_SPLIT_COUNT, DspAdaaOrder,
    DspBandParams, DspCrossoverMode, DspSaturatorParams, DspTopology, MultibandAdaaSaturatorDsp,
    SaturatorMeterSnapshot,
};
use unbound_daw_dsp::nodes::multiband_saturator_adapter::dsp_params_from_core_state;

use crate::views::multiband_exciter_canvas_ui::{
    ExciterCanvasAction, ExciterCanvasViewState, apply_exciter_canvas_action,
};
use crate::views::saturator_topology_console_ui::{
    CONSOLE_PRESET_COUNT, SaturatorConsoleAction, SaturatorConsoleViewState,
    apply_saturator_console_action,
};

const PARAM_WORDS_PER_BAND: usize = 10;
const PARAM_WORD_COUNT: usize = 8 + DSP_BAND_COUNT * PARAM_WORDS_PER_BAND;
const TELEMETRY_WORD_COUNT: usize =
    DSP_BAND_COUNT * 4 + DSP_SPECTRUM_BINS * 2 + DSP_HARMONIC_BINS + 4;

struct AtomicParamSlot {
    words: [AtomicU32; PARAM_WORD_COUNT],
}

impl AtomicParamSlot {
    fn new(initial: &DspSaturatorParams) -> Self {
        let encoded = encode_params(initial);
        Self {
            words: std::array::from_fn(|i| AtomicU32::new(encoded[i])),
        }
    }

    fn write(&self, params: &DspSaturatorParams) {
        let encoded = encode_params(params);
        for (dst, &val) in self.words.iter().zip(encoded.iter()) {
            dst.store(val, Ordering::Relaxed);
        }
    }

    fn read(&self) -> DspSaturatorParams {
        let raw: [u32; PARAM_WORD_COUNT] =
            std::array::from_fn(|i| self.words[i].load(Ordering::Relaxed));
        decode_params(&raw)
    }
}

struct AtomicTelemetrySlot {
    words: [AtomicU32; TELEMETRY_WORD_COUNT],
}

impl AtomicTelemetrySlot {
    fn new(initial: &SaturatorMeterSnapshot) -> Self {
        let encoded = encode_telemetry(initial);
        Self {
            words: std::array::from_fn(|i| AtomicU32::new(encoded[i])),
        }
    }

    fn write(&self, snapshot: &SaturatorMeterSnapshot) {
        let encoded = encode_telemetry(snapshot);
        for (dst, &val) in self.words.iter().zip(encoded.iter()) {
            dst.store(val, Ordering::Relaxed);
        }
    }

    fn read(&self) -> SaturatorMeterSnapshot {
        let raw: [u32; TELEMETRY_WORD_COUNT] =
            std::array::from_fn(|i| self.words[i].load(Ordering::Relaxed));
        decode_telemetry(&raw)
    }
}

fn encode_topology(t: DspTopology) -> u32 {
    match t {
        DspTopology::Triode => 0,
        DspTopology::Pentode => 1,
        DspTopology::Jfet => 2,
        DspTopology::Transformer => 3,
        DspTopology::Wavefolder => 4,
        DspTopology::Bitcrusher => 5,
    }
}

fn decode_topology(v: u32) -> DspTopology {
    match v {
        0 => DspTopology::Triode,
        1 => DspTopology::Pentode,
        2 => DspTopology::Jfet,
        3 => DspTopology::Transformer,
        4 => DspTopology::Wavefolder,
        _ => DspTopology::Bitcrusher,
    }
}

fn encode_adaa(o: DspAdaaOrder) -> u32 {
    match o {
        DspAdaaOrder::Off => 0,
        DspAdaaOrder::FirstOrder => 1,
        DspAdaaOrder::SecondOrder => 2,
    }
}

fn decode_adaa(v: u32) -> DspAdaaOrder {
    match v {
        0 => DspAdaaOrder::Off,
        1 => DspAdaaOrder::FirstOrder,
        _ => DspAdaaOrder::SecondOrder,
    }
}

fn encode_params(p: &DspSaturatorParams) -> [u32; PARAM_WORD_COUNT] {
    let mut out = [0_u32; PARAM_WORD_COUNT];
    out[0] = p.split_hz[0].to_bits();
    out[1] = p.split_hz[1].to_bits();
    out[2] = p.split_hz[2].to_bits();
    out[3] = match p.crossover_mode {
        DspCrossoverMode::MinimumPhaseLr4 => 0,
        DspCrossoverMode::LinearPhaseFirLr4 => 1,
    };
    out[4] = u32::from(p.auto_level_compensation) | (u32::from(p.selected_band) << 8);
    out[5] = p.input_trim_db.to_bits();
    out[6] = p.output_trim_db.to_bits();
    out[7] = p.global_mix.to_bits();

    for (b, band) in p.bands.iter().enumerate() {
        let base = 8 + b * PARAM_WORDS_PER_BAND;
        let flags = encode_topology(band.topology)
            | (encode_adaa(band.adaa_order) << 8)
            | (u32::from(band.solo) << 16)
            | (u32::from(band.mute) << 17)
            | (u32::from(band.bypass) << 18);
        out[base] = flags;
        out[base + 1] = band.drive_db.to_bits();
        out[base + 2] = band.bias_dc.to_bits();
        out[base + 3] = band.dynamics_depth.to_bits();
        out[base + 4] = band.env_attack_ms.to_bits();
        out[base + 5] = band.env_release_ms.to_bits();
        out[base + 6] = band.ms_ratio.to_bits();
        out[base + 7] = band.band_mix.to_bits();
        out[base + 8] = band.output_trim_db.to_bits();
        out[base + 9] = 0;
    }
    out
}

fn decode_params(raw: &[u32; PARAM_WORD_COUNT]) -> DspSaturatorParams {
    let mut bands = [DspBandParams::default(); DSP_BAND_COUNT];
    for (b, band_slot) in bands.iter_mut().enumerate() {
        let base = 8 + b * PARAM_WORDS_PER_BAND;
        let flags = raw[base];
        *band_slot = DspBandParams {
            topology: decode_topology(flags & 0xFF),
            adaa_order: decode_adaa((flags >> 8) & 0xFF),
            drive_db: f32::from_bits(raw[base + 1]),
            bias_dc: f32::from_bits(raw[base + 2]),
            dynamics_depth: f32::from_bits(raw[base + 3]),
            env_attack_ms: f32::from_bits(raw[base + 4]),
            env_release_ms: f32::from_bits(raw[base + 5]),
            ms_ratio: f32::from_bits(raw[base + 6]),
            band_mix: f32::from_bits(raw[base + 7]),
            output_trim_db: f32::from_bits(raw[base + 8]),
            solo: ((flags >> 16) & 1) != 0,
            mute: ((flags >> 17) & 1) != 0,
            bypass: ((flags >> 18) & 1) != 0,
        };
    }
    DspSaturatorParams {
        split_hz: [
            f32::from_bits(raw[0]),
            f32::from_bits(raw[1]),
            f32::from_bits(raw[2]),
        ],
        crossover_mode: if raw[3] == 0 {
            DspCrossoverMode::MinimumPhaseLr4
        } else {
            DspCrossoverMode::LinearPhaseFirLr4
        },
        bands,
        auto_level_compensation: (raw[4] & 1) != 0,
        selected_band: ((raw[4] >> 8) & 0xFF) as u8,
        input_trim_db: f32::from_bits(raw[5]),
        output_trim_db: f32::from_bits(raw[6]),
        global_mix: f32::from_bits(raw[7]),
    }
}

fn encode_telemetry(s: &SaturatorMeterSnapshot) -> [u32; TELEMETRY_WORD_COUNT] {
    let mut out = [0_u32; TELEMETRY_WORD_COUNT];
    let mut cur = 0usize;
    for &v in &s.band_in_db {
        out[cur] = v.to_bits();
        cur += 1;
    }
    for &v in &s.band_out_db {
        out[cur] = v.to_bits();
        cur += 1;
    }
    for &v in &s.band_env_mod {
        out[cur] = v.to_bits();
        cur += 1;
    }
    for &v in &s.band_auto_gain_db {
        out[cur] = v.to_bits();
        cur += 1;
    }
    for &v in &s.pre_spectrum_db {
        out[cur] = v.to_bits();
        cur += 1;
    }
    for &v in &s.post_spectrum_db {
        out[cur] = v.to_bits();
        cur += 1;
    }
    for &v in &s.harmonic_thd_db {
        out[cur] = v.to_bits();
        cur += 1;
    }
    out[cur] = s.total_thd_pct.to_bits();
    out[cur + 1] = s.active_point_in.to_bits();
    out[cur + 2] = s.active_point_out.to_bits();
    out[cur + 3] = s.global_auto_gain_db.to_bits();
    out
}

fn decode_telemetry(raw: &[u32; TELEMETRY_WORD_COUNT]) -> SaturatorMeterSnapshot {
    let mut snap = SaturatorMeterSnapshot::default();
    let mut cur = 0usize;
    for dst in &mut snap.band_in_db {
        *dst = f32::from_bits(raw[cur]);
        cur += 1;
    }
    for dst in &mut snap.band_out_db {
        *dst = f32::from_bits(raw[cur]);
        cur += 1;
    }
    for dst in &mut snap.band_env_mod {
        *dst = f32::from_bits(raw[cur]);
        cur += 1;
    }
    for dst in &mut snap.band_auto_gain_db {
        *dst = f32::from_bits(raw[cur]);
        cur += 1;
    }
    for dst in &mut snap.pre_spectrum_db {
        *dst = f32::from_bits(raw[cur]);
        cur += 1;
    }
    for dst in &mut snap.post_spectrum_db {
        *dst = f32::from_bits(raw[cur]);
        cur += 1;
    }
    for dst in &mut snap.harmonic_thd_db {
        *dst = f32::from_bits(raw[cur]);
        cur += 1;
    }
    snap.total_thd_pct = f32::from_bits(raw[cur]);
    snap.active_point_in = f32::from_bits(raw[cur + 1]);
    snap.active_point_out = f32::from_bits(raw[cur + 2]);
    snap.global_auto_gain_db = f32::from_bits(raw[cur + 3]);
    snap
}

pub struct MultibandSaturatorLockFreeBridge {
    param_slots: [AtomicParamSlot; 2],
    active_param_slot: AtomicU8,
    param_generation: AtomicU64,
    applied_generation: AtomicU64,
    telemetry_slots: [AtomicTelemetrySlot; 2],
    active_telemetry_slot: AtomicU8,
    telemetry_generation: AtomicU64,
}

impl Default for MultibandSaturatorLockFreeBridge {
    fn default() -> Self {
        Self::new()
    }
}

impl MultibandSaturatorLockFreeBridge {
    #[must_use]
    pub fn new() -> Self {
        let initial_params = DspSaturatorParams::default();
        let initial_telemetry = SaturatorMeterSnapshot::default();
        Self {
            param_slots: [
                AtomicParamSlot::new(&initial_params),
                AtomicParamSlot::new(&initial_params),
            ],
            active_param_slot: AtomicU8::new(0),
            param_generation: AtomicU64::new(0),
            applied_generation: AtomicU64::new(0),
            telemetry_slots: [
                AtomicTelemetrySlot::new(&initial_telemetry),
                AtomicTelemetrySlot::new(&initial_telemetry),
            ],
            active_telemetry_slot: AtomicU8::new(0),
            telemetry_generation: AtomicU64::new(0),
        }
    }

    pub fn publish_dsp_params(&self, params: &DspSaturatorParams) -> u64 {
        let next_slot = (self.active_param_slot.load(Ordering::Acquire) ^ 1) & 1;
        self.param_slots[usize::from(next_slot)].write(params);
        self.active_param_slot.store(next_slot, Ordering::Release);
        self.param_generation.fetch_add(1, Ordering::Release) + 1
    }

    pub fn publish_studio_state(&self, state: &SaturatorStudioState) -> u64 {
        let params = dsp_params_from_core_state(state);
        self.publish_dsp_params(&params)
    }

    pub fn apply_pending_params_rt(&self, dsp: &mut MultibandAdaaSaturatorDsp) -> bool {
        let target_gen = self.param_generation.load(Ordering::Acquire);
        let applied_gen = self.applied_generation.load(Ordering::Relaxed);
        if target_gen == applied_gen {
            return false;
        }
        let slot = usize::from(self.active_param_slot.load(Ordering::Acquire) & 1);
        let params = self.param_slots[slot].read();
        dsp.update_params(&params);
        self.applied_generation.store(target_gen, Ordering::Release);
        true
    }

    pub fn push_dsp_telemetry_rt(&self, snapshot: &SaturatorMeterSnapshot) -> u64 {
        let next_slot = (self.active_telemetry_slot.load(Ordering::Acquire) ^ 1) & 1;
        self.telemetry_slots[usize::from(next_slot)].write(snapshot);
        self.active_telemetry_slot
            .store(next_slot, Ordering::Release);
        self.telemetry_generation.fetch_add(1, Ordering::Release) + 1
    }

    #[must_use]
    pub fn pull_ui_telemetry(&self) -> SaturatorMeterSnapshot {
        let slot = usize::from(self.active_telemetry_slot.load(Ordering::Acquire) & 1);
        self.telemetry_slots[slot].read()
    }

    #[must_use]
    pub fn param_generation(&self) -> u64 {
        self.param_generation.load(Ordering::Acquire)
    }

    #[must_use]
    pub fn telemetry_generation(&self) -> u64 {
        self.telemetry_generation.load(Ordering::Acquire)
    }
}

#[must_use]
pub const fn topology_to_index(topology: SaturationTopology) -> u8 {
    match topology {
        SaturationTopology::Triode => 0,
        SaturationTopology::Pentode => 1,
        SaturationTopology::Jfet => 2,
        SaturationTopology::Transformer => 3,
        SaturationTopology::Wavefolder => 4,
        SaturationTopology::Bitcrusher => 5,
    }
}

#[must_use]
pub const fn index_to_topology(index: u8) -> SaturationTopology {
    match index % 6 {
        0 => SaturationTopology::Triode,
        1 => SaturationTopology::Pentode,
        2 => SaturationTopology::Jfet,
        3 => SaturationTopology::Transformer,
        4 => SaturationTopology::Wavefolder,
        _ => SaturationTopology::Bitcrusher,
    }
}

#[must_use]
pub const fn adaa_to_index(order: AdaaOrder) -> u8 {
    match order {
        AdaaOrder::Off => 0,
        AdaaOrder::FirstOrder => 1,
        AdaaOrder::SecondOrder => 2,
    }
}

#[must_use]
pub const fn index_to_adaa(index: u8) -> AdaaOrder {
    match index % 3 {
        0 => AdaaOrder::Off,
        1 => AdaaOrder::FirstOrder,
        _ => AdaaOrder::SecondOrder,
    }
}

#[must_use]
pub const fn console_preset_id_from_planner(planner_id: u16) -> u16 {
    planner_id.saturating_sub(1) % (CONSOLE_PRESET_COUNT as u16)
}

#[must_use]
pub const fn planner_preset_id_from_console(console_id: u16) -> u16 {
    (console_id % (COMMERCIAL_PRESET_COUNT as u16)) + 1
}

pub fn sync_views_from_studio_state(
    studio: &SaturatorStudioState,
    canvas: &mut ExciterCanvasViewState,
    console: &mut SaturatorConsoleViewState,
) {
    let engine = studio.active_engine();
    let sel_band = studio.selected_band.min((SATURATOR_BAND_COUNT - 1) as u8);

    canvas.split_hz = engine.split_hz;
    canvas.selected_band = sel_band;
    console.selected_band = sel_band;
    console.active_slot = match studio.active_slot {
        AbSlot::SlotA => 0,
        AbSlot::SlotB => 1,
    };
    console.linear_phase = matches!(engine.crossover_mode, CrossoverPhaseMode::LinearPhaseFirLr4);
    console.auto_level_comp = engine.auto_level_compensation;

    let console_pid = console_preset_id_from_planner(engine.active_preset_id);
    console.active_preset_id = console_pid;
    console.active_category_index = (console_pid / 4) as u8;

    for idx in 0..SATURATOR_BAND_COUNT {
        let src = &engine.bands[idx];
        canvas.bands[idx].drive_db = src.drive_db;
        canvas.bands[idx].bias_dc = src.bias_dc;
        canvas.bands[idx].solo = src.solo;
        canvas.bands[idx].mute = src.mute;
        canvas.bands[idx].bypass = src.bypass;

        console.bands[idx].topology_index = topology_to_index(src.topology);
        console.bands[idx].adaa_order_index = adaa_to_index(src.adaa_order);
        console.bands[idx].drive_db = src.drive_db;
        console.bands[idx].bias_dc = src.bias_dc;
        console.bands[idx].dynamics_depth = src.dynamics_depth;
        console.bands[idx].ms_ratio = src.ms_ratio;
        console.bands[idx].band_mix = src.band_mix;
        console.bands[idx].output_trim_db = src.output_trim_db;
        console.bands[idx].solo = src.solo;
        console.bands[idx].mute = src.mute;
        console.bands[idx].bypass = src.bypass;
    }

    let report = predict_selected_band_thd_report(studio, DEFAULT_SATURATOR_INPUT_AMP);
    for (idx, dst_y) in canvas.transfer_curve_y.iter_mut().enumerate() {
        let src_idx = (idx * 2).min(report.transfer_curve_y.len().saturating_sub(1));
        let y = report.transfer_curve_y[src_idx];
        *dst_y = if y.is_finite() {
            y.clamp(-1.0, 1.0)
        } else {
            0.0
        };
    }
    canvas.harmonic_db = report.harmonic_db;
    canvas.total_thd_pct = report.total_thd_pct;
    canvas.even_thd_pct = report.even_thd_pct;
    canvas.odd_thd_pct = report.odd_thd_pct;
}

pub fn feed_telemetry_to_canvas(
    snapshot: &SaturatorMeterSnapshot,
    canvas: &mut ExciterCanvasViewState,
) {
    canvas.pre_spectrum_db = snapshot.pre_spectrum_db;
    canvas.post_spectrum_db = snapshot.post_spectrum_db;
    canvas.harmonic_db = snapshot.harmonic_thd_db;
    if snapshot.total_thd_pct.is_finite() {
        canvas.total_thd_pct = snapshot.total_thd_pct.max(0.0);
    }
    if snapshot.active_point_in.is_finite() {
        canvas.active_point_in = snapshot.active_point_in.clamp(-1.0, 1.0);
    }
    if snapshot.active_point_out.is_finite() {
        canvas.active_point_out = snapshot.active_point_out.clamp(-1.0, 1.0);
    }
    if snapshot.global_auto_gain_db.is_finite() {
        canvas.auto_level_comp_db = snapshot.global_auto_gain_db.clamp(-24.0, 24.0);
    }
    for idx in 0..DSP_BAND_COUNT {
        if snapshot.band_in_db[idx].is_finite() {
            canvas.bands[idx].in_db = snapshot.band_in_db[idx];
        }
        if snapshot.band_out_db[idx].is_finite() {
            canvas.bands[idx].out_db = snapshot.band_out_db[idx];
        }
        if snapshot.band_env_mod[idx].is_finite() {
            canvas.bands[idx].env_mod = snapshot.band_env_mod[idx];
        }
    }
}

pub fn dispatch_canvas_action_bridged(
    studio: &mut SaturatorStudioState,
    canvas: &mut ExciterCanvasViewState,
    console: &mut SaturatorConsoleViewState,
    bridge: &MultibandSaturatorLockFreeBridge,
    action: ExciterCanvasAction,
) {
    apply_exciter_canvas_action(canvas, action);
    match action {
        ExciterCanvasAction::SelectBand(idx) => {
            studio.selected_band = idx.min((SATURATOR_BAND_COUNT - 1) as u8);
        }
        ExciterCanvasAction::DragSplitHz { split_index, .. } => {
            let idx = usize::from(split_index).min(DSP_SPLIT_COUNT - 1);
            studio.active_engine_mut().split_hz[idx] = canvas.split_hz[idx];
        }
        ExciterCanvasAction::ToggleBandSolo(idx) => {
            let i = usize::from(idx).min(SATURATOR_BAND_COUNT - 1);
            let band = &mut studio.active_engine_mut().bands[i];
            band.solo = canvas.bands[i].solo;
            band.mute = canvas.bands[i].mute;
        }
        ExciterCanvasAction::ToggleBandMute(idx) => {
            let i = usize::from(idx).min(SATURATOR_BAND_COUNT - 1);
            let band = &mut studio.active_engine_mut().bands[i];
            band.mute = canvas.bands[i].mute;
            band.solo = canvas.bands[i].solo;
        }
    }
    studio.sanitize();
    sync_views_from_studio_state(studio, canvas, console);
    let _ = bridge.publish_studio_state(studio);
}

pub fn dispatch_console_action_bridged(
    studio: &mut SaturatorStudioState,
    canvas: &mut ExciterCanvasViewState,
    console: &mut SaturatorConsoleViewState,
    bridge: &MultibandSaturatorLockFreeBridge,
    action: SaturatorConsoleAction,
) {
    apply_saturator_console_action(console, action);
    match action {
        SaturatorConsoleAction::SelectBand(idx) => {
            studio.selected_band = idx.min((SATURATOR_BAND_COUNT - 1) as u8);
        }
        SaturatorConsoleAction::SetTopology(band, topo) => {
            let i = usize::from(band).min(SATURATOR_BAND_COUNT - 1);
            studio.active_engine_mut().bands[i].topology = index_to_topology(topo);
        }
        SaturatorConsoleAction::SetAdaaOrder(band, order) => {
            let i = usize::from(band).min(SATURATOR_BAND_COUNT - 1);
            studio.active_engine_mut().bands[i].adaa_order = index_to_adaa(order);
        }
        SaturatorConsoleAction::SetDriveDb(band, val) => {
            let i = usize::from(band).min(SATURATOR_BAND_COUNT - 1);
            studio.active_engine_mut().bands[i].drive_db = val;
        }
        SaturatorConsoleAction::SetBiasDc(band, val) => {
            let i = usize::from(band).min(SATURATOR_BAND_COUNT - 1);
            studio.active_engine_mut().bands[i].bias_dc = val;
        }
        SaturatorConsoleAction::SetDynamicsDepth(band, val) => {
            let i = usize::from(band).min(SATURATOR_BAND_COUNT - 1);
            studio.active_engine_mut().bands[i].dynamics_depth = val;
        }
        SaturatorConsoleAction::SetMsRatio(band, val) => {
            let i = usize::from(band).min(SATURATOR_BAND_COUNT - 1);
            studio.active_engine_mut().bands[i].ms_ratio = val;
        }
        SaturatorConsoleAction::SetBandMix(band, val) => {
            let i = usize::from(band).min(SATURATOR_BAND_COUNT - 1);
            studio.active_engine_mut().bands[i].band_mix = val;
        }
        SaturatorConsoleAction::SetOutputTrimDb(band, val) => {
            let i = usize::from(band).min(SATURATOR_BAND_COUNT - 1);
            studio.active_engine_mut().bands[i].output_trim_db = val;
        }
        SaturatorConsoleAction::ToggleAutoLevelComp => {
            studio.active_engine_mut().auto_level_compensation = console.auto_level_comp;
        }
        SaturatorConsoleAction::ToggleLinearPhase => {
            studio.active_engine_mut().crossover_mode = if console.linear_phase {
                CrossoverPhaseMode::LinearPhaseFirLr4
            } else {
                CrossoverPhaseMode::MinimumPhaseLr4
            };
        }
        SaturatorConsoleAction::SwitchAbSlot(slot) => {
            let next = if slot % 2 == 0 {
                AbSlot::SlotA
            } else {
                AbSlot::SlotB
            };
            studio.switch_slot(next);
        }
        SaturatorConsoleAction::CopyActiveSlotToOther => {
            studio.copy_active_to_inactive();
            let other = match studio.active_slot {
                AbSlot::SlotA => AbSlot::SlotB,
                AbSlot::SlotB => AbSlot::SlotA,
            };
            studio.switch_slot(other);
        }
        SaturatorConsoleAction::SelectPreset(console_pid) => {
            let planner_id = planner_preset_id_from_console(console_pid);
            let _ = apply_commercial_preset_to_studio(studio, planner_id);
        }
        SaturatorConsoleAction::StepPreset(_) => {
            let planner_id = planner_preset_id_from_console(console.active_preset_id);
            let _ = apply_commercial_preset_to_studio(studio, planner_id);
        }
    }
    studio.sanitize();
    sync_views_from_studio_state(studio, canvas, console);
    let _ = bridge.publish_studio_state(studio);
}
