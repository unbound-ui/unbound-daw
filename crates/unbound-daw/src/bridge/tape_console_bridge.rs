use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU32, AtomicU64, Ordering};

use unbound_daw_core::analog_calibration_planner::{
    AnalogCalibrationPlan, TrackLevelStats, VuReferenceLevel,
};
use unbound_daw_core::model::Project;
use unbound_daw_core::tape_console_model::{
    ConsoleTopology as CoreConsoleTopology, GROUP_LINK_SLOT_COUNT, GroupLinkDelta,
    TapeConsoleStudioState, TapeEqStandard as CoreTapeEqStandard, TapeFormula as CoreTapeFormula,
    TapeSpeedIps as CoreTapeSpeedIps, propagate_group_delta,
};
use unbound_daw_core::tape_console_studio_bridge::{
    DEFAULT_CALIBRATION_SAMPLE_RATE_HZ, apply_calibration_gain_staging,
    plan_tape_console_calibration,
};
use unbound_daw_dsp::RenderSeed;
use unbound_daw_dsp::tape_console_dsp::{
    ConsoleTopology as DspConsoleTopology, TELEMETRY_BH_POINTS, TELEMETRY_FREQ_POINTS,
    TapeConsoleDspConfig, TapeConsoleStudioProcessor, TapeConsoleTelemetryFrame,
    TapeEqStandard as DspTapeEqStandard, TapeFormula as DspTapeFormula,
    TapeSpeedIps as DspTapeSpeedIps,
};

use crate::views::console_bus_rack_ui::{
    ConsoleBusRackAction, ConsoleBusRackState, ConsoleTopologyKind, TapeFormulaTag,
    TapeSpeedSetting, apply_console_bus_rack_action,
};
use crate::views::tape_transport_deck_ui::{
    TapeFormulaVm, TapeSpeedIps as UiTapeSpeedIps, TapeTransportDeckAction, TapeTransportDeckState,
    apply_deck_action,
};

fn core_formula_to_dsp(formula: CoreTapeFormula) -> DspTapeFormula {
    match formula {
        CoreTapeFormula::Formula456 => DspTapeFormula::Formula456,
        CoreTapeFormula::Formula900 => DspTapeFormula::Formula900,
        CoreTapeFormula::FormulaGp9 => DspTapeFormula::FormulaGp9,
        CoreTapeFormula::Formula250 => DspTapeFormula::Formula250,
    }
}

fn core_speed_to_dsp(speed: CoreTapeSpeedIps) -> DspTapeSpeedIps {
    match speed {
        CoreTapeSpeedIps::Ips7_5 => DspTapeSpeedIps::Ips7_5,
        CoreTapeSpeedIps::Ips15 => DspTapeSpeedIps::Ips15,
        CoreTapeSpeedIps::Ips30 => DspTapeSpeedIps::Ips30,
    }
}

fn core_eq_to_dsp(eq: CoreTapeEqStandard) -> DspTapeEqStandard {
    match eq {
        CoreTapeEqStandard::Nab => DspTapeEqStandard::Nab,
        CoreTapeEqStandard::Ccir => DspTapeEqStandard::Ccir,
        CoreTapeEqStandard::Aes => DspTapeEqStandard::Aes,
    }
}

fn core_topology_to_dsp(topology: CoreConsoleTopology) -> DspConsoleTopology {
    match topology {
        CoreConsoleTopology::BritishVca => DspConsoleTopology::BritishVca,
        CoreConsoleTopology::AmericanDiscrete => DspConsoleTopology::AmericanDiscrete,
        CoreConsoleTopology::TubeBus => DspConsoleTopology::TubeBus,
    }
}

fn core_formula_to_ui(formula: CoreTapeFormula) -> TapeFormulaVm {
    match formula {
        CoreTapeFormula::Formula456 => TapeFormulaVm::Formula456,
        CoreTapeFormula::Formula900 => TapeFormulaVm::Formula900,
        CoreTapeFormula::FormulaGp9 => TapeFormulaVm::FormulaGp9,
        CoreTapeFormula::Formula250 => TapeFormulaVm::Formula250,
    }
}

fn ui_formula_to_core(formula: TapeFormulaVm) -> CoreTapeFormula {
    match formula {
        TapeFormulaVm::Formula456 => CoreTapeFormula::Formula456,
        TapeFormulaVm::Formula900 => CoreTapeFormula::Formula900,
        TapeFormulaVm::FormulaGp9 => CoreTapeFormula::FormulaGp9,
        TapeFormulaVm::Formula250 => CoreTapeFormula::Formula250,
    }
}

fn core_formula_to_rack_tag(formula: CoreTapeFormula) -> TapeFormulaTag {
    match formula {
        CoreTapeFormula::Formula456 => TapeFormulaTag::Formula456,
        CoreTapeFormula::Formula900 => TapeFormulaTag::Formula900,
        CoreTapeFormula::FormulaGp9 => TapeFormulaTag::FormulaGp9,
        CoreTapeFormula::Formula250 => TapeFormulaTag::Formula250,
    }
}

fn rack_tag_to_core_formula(tag: TapeFormulaTag) -> CoreTapeFormula {
    match tag {
        TapeFormulaTag::Formula456 => CoreTapeFormula::Formula456,
        TapeFormulaTag::Formula900 => CoreTapeFormula::Formula900,
        TapeFormulaTag::FormulaGp9 => CoreTapeFormula::FormulaGp9,
        TapeFormulaTag::Formula250 => CoreTapeFormula::Formula250,
    }
}

fn core_speed_to_deck(speed: CoreTapeSpeedIps) -> UiTapeSpeedIps {
    match speed {
        CoreTapeSpeedIps::Ips7_5 => UiTapeSpeedIps::Ips7_5,
        CoreTapeSpeedIps::Ips15 => UiTapeSpeedIps::Ips15,
        CoreTapeSpeedIps::Ips30 => UiTapeSpeedIps::Ips30,
    }
}

fn deck_speed_to_core(speed: UiTapeSpeedIps) -> CoreTapeSpeedIps {
    match speed {
        UiTapeSpeedIps::Ips7_5 => CoreTapeSpeedIps::Ips7_5,
        UiTapeSpeedIps::Ips15 => CoreTapeSpeedIps::Ips15,
        UiTapeSpeedIps::Ips30 => CoreTapeSpeedIps::Ips30,
    }
}

fn core_speed_to_rack(speed: CoreTapeSpeedIps) -> TapeSpeedSetting {
    match speed {
        CoreTapeSpeedIps::Ips7_5 => TapeSpeedSetting::Ips7_5,
        CoreTapeSpeedIps::Ips15 => TapeSpeedSetting::Ips15,
        CoreTapeSpeedIps::Ips30 => TapeSpeedSetting::Ips30,
    }
}

fn rack_speed_to_core(speed: TapeSpeedSetting) -> CoreTapeSpeedIps {
    match speed {
        TapeSpeedSetting::Ips7_5 => CoreTapeSpeedIps::Ips7_5,
        TapeSpeedSetting::Ips15 => CoreTapeSpeedIps::Ips15,
        TapeSpeedSetting::Ips30 => CoreTapeSpeedIps::Ips30,
    }
}

fn core_topology_to_rack(topology: CoreConsoleTopology) -> ConsoleTopologyKind {
    match topology {
        CoreConsoleTopology::BritishVca => ConsoleTopologyKind::BritishVca,
        CoreConsoleTopology::AmericanDiscrete => ConsoleTopologyKind::AmericanDiscrete,
        CoreConsoleTopology::TubeBus => ConsoleTopologyKind::TubeBus,
    }
}

fn rack_topology_to_core(topology: ConsoleTopologyKind) -> CoreConsoleTopology {
    match topology {
        ConsoleTopologyKind::BritishVca => CoreConsoleTopology::BritishVca,
        ConsoleTopologyKind::AmericanDiscrete => CoreConsoleTopology::AmericanDiscrete,
        ConsoleTopologyKind::TubeBus => CoreConsoleTopology::TubeBus,
    }
}

#[must_use]
pub fn build_dsp_config_from_studio_state(
    state: &TapeConsoleStudioState,
    plan: Option<&AnalogCalibrationPlan>,
    sample_rate_hz: f64,
    seed: RenderSeed,
) -> TapeConsoleDspConfig {
    let clean = state.sanitized();
    let output_trim_db = match plan {
        Some(p) if p.gain_staging.recommended_bus_trim_db.is_finite() => {
            f64::from(clean.output_trim_db) + p.gain_staging.recommended_bus_trim_db
        }
        _ => f64::from(clean.output_trim_db),
    }
    .clamp(-24.0, 12.0);
    let vu_ref_dbfs = plan
        .map(|p| p.profile.vu_reference.reference_dbfs())
        .unwrap_or(-18.0);
    let crosstalk_amount = match plan {
        Some(p) if !p.profile.crosstalk.enabled => 0.0,
        _ => f64::from(clean.crosstalk_amount),
    };

    TapeConsoleDspConfig {
        sample_rate_hz: if sample_rate_hz.is_finite() {
            sample_rate_hz.clamp(8_000.0, 384_000.0)
        } else {
            f64::from(DEFAULT_CALIBRATION_SAMPLE_RATE_HZ)
        },
        seed,
        formula: core_formula_to_dsp(clean.tape_formula),
        speed: core_speed_to_dsp(clean.tape_speed),
        eq_standard: core_eq_to_dsp(clean.bias_calibration.calibration_eq_curve),
        topology: core_topology_to_dsp(clean.console_topology),
        input_drive_db: f64::from(clean.drive_db),
        output_trim_db,
        bias_trim_db: f64::from(clean.bias_calibration.bias_trim_db),
        head_gap_um: f64::from(clean.bias_calibration.head_gap_um),
        head_bump_amount: 1.0,
        wow_depth: f64::from(clean.wow_flutter_amount),
        flutter_depth: f64::from(clean.wow_flutter_amount * 0.65),
        noise_amount: if clean.noise_enabled { 0.2 } else { 0.0 },
        console_drive_db: f64::from(clean.drive_db * 0.5),
        crosstalk_amount,
        dry_wet_mix: 1.0,
        calibration_ref_dbfs: vu_ref_dbfs,
        bypass: clean.bypass,
    }
}

fn formula_from_u8(tag: u8) -> DspTapeFormula {
    match tag {
        0 => DspTapeFormula::Formula456,
        1 => DspTapeFormula::Formula900,
        2 => DspTapeFormula::FormulaGp9,
        _ => DspTapeFormula::Formula250,
    }
}

fn formula_to_u8(formula: DspTapeFormula) -> u8 {
    match formula {
        DspTapeFormula::Formula456 => 0,
        DspTapeFormula::Formula900 => 1,
        DspTapeFormula::FormulaGp9 => 2,
        DspTapeFormula::Formula250 => 3,
    }
}

fn speed_from_u8(tag: u8) -> DspTapeSpeedIps {
    match tag {
        0 => DspTapeSpeedIps::Ips7_5,
        1 => DspTapeSpeedIps::Ips15,
        _ => DspTapeSpeedIps::Ips30,
    }
}

fn speed_to_u8(speed: DspTapeSpeedIps) -> u8 {
    match speed {
        DspTapeSpeedIps::Ips7_5 => 0,
        DspTapeSpeedIps::Ips15 => 1,
        DspTapeSpeedIps::Ips30 => 2,
    }
}

fn eq_from_u8(tag: u8) -> DspTapeEqStandard {
    match tag {
        0 => DspTapeEqStandard::Nab,
        1 => DspTapeEqStandard::Ccir,
        _ => DspTapeEqStandard::Aes,
    }
}

fn eq_to_u8(eq: DspTapeEqStandard) -> u8 {
    match eq {
        DspTapeEqStandard::Nab => 0,
        DspTapeEqStandard::Ccir => 1,
        DspTapeEqStandard::Aes => 2,
    }
}

fn topology_from_u8(tag: u8) -> DspConsoleTopology {
    match tag {
        0 => DspConsoleTopology::BritishVca,
        1 => DspConsoleTopology::AmericanDiscrete,
        _ => DspConsoleTopology::TubeBus,
    }
}

fn topology_to_u8(topology: DspConsoleTopology) -> u8 {
    match topology {
        DspConsoleTopology::BritishVca => 0,
        DspConsoleTopology::AmericanDiscrete => 1,
        DspConsoleTopology::TubeBus => 2,
    }
}

struct AtomicTelemetrySlot {
    vu_left_bits: AtomicU32,
    vu_right_bits: AtomicU32,
    bus_peak_left_bits: AtomicU32,
    bus_peak_right_bits: AtomicU32,
    bus_rms_left_bits: AtomicU32,
    bus_rms_right_bits: AtomicU32,
    bh_h_bits: [AtomicU32; TELEMETRY_BH_POINTS],
    bh_b_bits: [AtomicU32; TELEMETRY_BH_POINTS],
    freq_hz_bits: [AtomicU32; TELEMETRY_FREQ_POINTS],
    freq_db_bits: [AtomicU32; TELEMETRY_FREQ_POINTS],
    overload_left: AtomicBool,
    overload_right: AtomicBool,
    sample_cursor: AtomicU64,
}

impl AtomicTelemetrySlot {
    fn new() -> Self {
        let default = TapeConsoleTelemetryFrame::default();
        Self {
            vu_left_bits: AtomicU32::new(default.vu_left_db.to_bits()),
            vu_right_bits: AtomicU32::new(default.vu_right_db.to_bits()),
            bus_peak_left_bits: AtomicU32::new(default.bus_peak_left_dbfs.to_bits()),
            bus_peak_right_bits: AtomicU32::new(default.bus_peak_right_dbfs.to_bits()),
            bus_rms_left_bits: AtomicU32::new(default.bus_rms_left_dbfs.to_bits()),
            bus_rms_right_bits: AtomicU32::new(default.bus_rms_right_dbfs.to_bits()),
            bh_h_bits: core::array::from_fn(|_| AtomicU32::new(0.0_f32.to_bits())),
            bh_b_bits: core::array::from_fn(|_| AtomicU32::new(0.0_f32.to_bits())),
            freq_hz_bits: core::array::from_fn(|_| AtomicU32::new(0.0_f32.to_bits())),
            freq_db_bits: core::array::from_fn(|_| AtomicU32::new(0.0_f32.to_bits())),
            overload_left: AtomicBool::new(false),
            overload_right: AtomicBool::new(false),
            sample_cursor: AtomicU64::new(0),
        }
    }

    fn store(&self, frame: &TapeConsoleTelemetryFrame) {
        self.vu_left_bits
            .store(frame.vu_left_db.to_bits(), Ordering::Relaxed);
        self.vu_right_bits
            .store(frame.vu_right_db.to_bits(), Ordering::Relaxed);
        self.bus_peak_left_bits
            .store(frame.bus_peak_left_dbfs.to_bits(), Ordering::Relaxed);
        self.bus_peak_right_bits
            .store(frame.bus_peak_right_dbfs.to_bits(), Ordering::Relaxed);
        self.bus_rms_left_bits
            .store(frame.bus_rms_left_dbfs.to_bits(), Ordering::Relaxed);
        self.bus_rms_right_bits
            .store(frame.bus_rms_right_dbfs.to_bits(), Ordering::Relaxed);
        for i in 0..TELEMETRY_BH_POINTS {
            self.bh_h_bits[i].store(frame.bh_h_points[i].to_bits(), Ordering::Relaxed);
            self.bh_b_bits[i].store(frame.bh_b_points[i].to_bits(), Ordering::Relaxed);
        }
        for i in 0..TELEMETRY_FREQ_POINTS {
            self.freq_hz_bits[i].store(frame.freq_hz_points[i].to_bits(), Ordering::Relaxed);
            self.freq_db_bits[i].store(frame.freq_response_db[i].to_bits(), Ordering::Relaxed);
        }
        self.overload_left
            .store(frame.overload_left, Ordering::Relaxed);
        self.overload_right
            .store(frame.overload_right, Ordering::Relaxed);
        self.sample_cursor
            .store(frame.sample_cursor, Ordering::Relaxed);
    }

    fn load(&self) -> TapeConsoleTelemetryFrame {
        let mut bh_h_points = [0.0_f32; TELEMETRY_BH_POINTS];
        let mut bh_b_points = [0.0_f32; TELEMETRY_BH_POINTS];
        for i in 0..TELEMETRY_BH_POINTS {
            bh_h_points[i] = f32::from_bits(self.bh_h_bits[i].load(Ordering::Relaxed));
            bh_b_points[i] = f32::from_bits(self.bh_b_bits[i].load(Ordering::Relaxed));
        }
        let mut freq_hz_points = [0.0_f32; TELEMETRY_FREQ_POINTS];
        let mut freq_response_db = [0.0_f32; TELEMETRY_FREQ_POINTS];
        for i in 0..TELEMETRY_FREQ_POINTS {
            freq_hz_points[i] = f32::from_bits(self.freq_hz_bits[i].load(Ordering::Relaxed));
            freq_response_db[i] = f32::from_bits(self.freq_db_bits[i].load(Ordering::Relaxed));
        }
        TapeConsoleTelemetryFrame {
            vu_left_db: f32::from_bits(self.vu_left_bits.load(Ordering::Relaxed)),
            vu_right_db: f32::from_bits(self.vu_right_bits.load(Ordering::Relaxed)),
            bus_peak_left_dbfs: f32::from_bits(self.bus_peak_left_bits.load(Ordering::Relaxed)),
            bus_peak_right_dbfs: f32::from_bits(self.bus_peak_right_bits.load(Ordering::Relaxed)),
            bus_rms_left_dbfs: f32::from_bits(self.bus_rms_left_bits.load(Ordering::Relaxed)),
            bus_rms_right_dbfs: f32::from_bits(self.bus_rms_right_bits.load(Ordering::Relaxed)),
            bh_h_points,
            bh_b_points,
            freq_hz_points,
            freq_response_db,
            overload_left: self.overload_left.load(Ordering::Relaxed),
            overload_right: self.overload_right.load(Ordering::Relaxed),
            sample_cursor: self.sample_cursor.load(Ordering::Relaxed),
        }
    }
}

pub struct TapeConsoleLockFreeBridge {
    param_generation: AtomicU64,
    applied_generation: AtomicU64,
    formula_tag: AtomicU8,
    speed_tag: AtomicU8,
    eq_tag: AtomicU8,
    topology_tag: AtomicU8,
    input_drive_bits: AtomicU32,
    output_trim_bits: AtomicU32,
    bias_trim_bits: AtomicU32,
    head_gap_bits: AtomicU32,
    wow_depth_bits: AtomicU32,
    flutter_depth_bits: AtomicU32,
    noise_amount_bits: AtomicU32,
    console_drive_bits: AtomicU32,
    crosstalk_amount_bits: AtomicU32,
    bypass: AtomicBool,
    telemetry_active_slot: AtomicU8,
    telemetry_generation: AtomicU64,
    telemetry_slots: [AtomicTelemetrySlot; 2],
}

impl Default for TapeConsoleLockFreeBridge {
    fn default() -> Self {
        Self::new()
    }
}

impl TapeConsoleLockFreeBridge {
    #[must_use]
    pub fn new() -> Self {
        let cfg = TapeConsoleDspConfig::default();
        Self {
            param_generation: AtomicU64::new(0),
            applied_generation: AtomicU64::new(0),
            formula_tag: AtomicU8::new(formula_to_u8(cfg.formula)),
            speed_tag: AtomicU8::new(speed_to_u8(cfg.speed)),
            eq_tag: AtomicU8::new(eq_to_u8(cfg.eq_standard)),
            topology_tag: AtomicU8::new(topology_to_u8(cfg.topology)),
            input_drive_bits: AtomicU32::new((cfg.input_drive_db as f32).to_bits()),
            output_trim_bits: AtomicU32::new((cfg.output_trim_db as f32).to_bits()),
            bias_trim_bits: AtomicU32::new((cfg.bias_trim_db as f32).to_bits()),
            head_gap_bits: AtomicU32::new((cfg.head_gap_um as f32).to_bits()),
            wow_depth_bits: AtomicU32::new((cfg.wow_depth as f32).to_bits()),
            flutter_depth_bits: AtomicU32::new((cfg.flutter_depth as f32).to_bits()),
            noise_amount_bits: AtomicU32::new((cfg.noise_amount as f32).to_bits()),
            console_drive_bits: AtomicU32::new((cfg.console_drive_db as f32).to_bits()),
            crosstalk_amount_bits: AtomicU32::new((cfg.crosstalk_amount as f32).to_bits()),
            bypass: AtomicBool::new(cfg.bypass),
            telemetry_active_slot: AtomicU8::new(0),
            telemetry_generation: AtomicU64::new(0),
            telemetry_slots: [AtomicTelemetrySlot::new(), AtomicTelemetrySlot::new()],
        }
    }

    pub fn publish_config(&self, cfg: &TapeConsoleDspConfig) -> u64 {
        self.formula_tag
            .store(formula_to_u8(cfg.formula), Ordering::Relaxed);
        self.speed_tag
            .store(speed_to_u8(cfg.speed), Ordering::Relaxed);
        self.eq_tag
            .store(eq_to_u8(cfg.eq_standard), Ordering::Relaxed);
        self.topology_tag
            .store(topology_to_u8(cfg.topology), Ordering::Relaxed);
        self.input_drive_bits
            .store((cfg.input_drive_db as f32).to_bits(), Ordering::Relaxed);
        self.output_trim_bits
            .store((cfg.output_trim_db as f32).to_bits(), Ordering::Relaxed);
        self.bias_trim_bits
            .store((cfg.bias_trim_db as f32).to_bits(), Ordering::Relaxed);
        self.head_gap_bits
            .store((cfg.head_gap_um as f32).to_bits(), Ordering::Relaxed);
        self.wow_depth_bits
            .store((cfg.wow_depth as f32).to_bits(), Ordering::Relaxed);
        self.flutter_depth_bits
            .store((cfg.flutter_depth as f32).to_bits(), Ordering::Relaxed);
        self.noise_amount_bits
            .store((cfg.noise_amount as f32).to_bits(), Ordering::Relaxed);
        self.console_drive_bits
            .store((cfg.console_drive_db as f32).to_bits(), Ordering::Relaxed);
        self.crosstalk_amount_bits
            .store((cfg.crosstalk_amount as f32).to_bits(), Ordering::Relaxed);
        self.bypass.store(cfg.bypass, Ordering::Relaxed);
        self.param_generation
            .fetch_add(1, Ordering::Release)
            .saturating_add(1)
    }

    pub fn publish_studio_state(
        &self,
        state: &TapeConsoleStudioState,
        plan: Option<&AnalogCalibrationPlan>,
        sample_rate_hz: f64,
        seed: RenderSeed,
    ) -> u64 {
        let cfg = build_dsp_config_from_studio_state(state, plan, sample_rate_hz, seed);
        self.publish_config(&cfg)
    }

    pub fn apply_pending_params_rt(&self, processor: &mut TapeConsoleStudioProcessor) -> bool {
        let target_gen = self.param_generation.load(Ordering::Acquire);
        let applied_gen = self.applied_generation.load(Ordering::Relaxed);
        if target_gen == applied_gen {
            return false;
        }
        processor.set_formula(formula_from_u8(self.formula_tag.load(Ordering::Relaxed)));
        processor.set_speed(speed_from_u8(self.speed_tag.load(Ordering::Relaxed)));
        processor.set_eq_standard(eq_from_u8(self.eq_tag.load(Ordering::Relaxed)));
        processor.set_topology(topology_from_u8(self.topology_tag.load(Ordering::Relaxed)));
        processor.set_input_drive_db(f64::from(f32::from_bits(
            self.input_drive_bits.load(Ordering::Relaxed),
        )));
        processor.set_output_trim_db(f64::from(f32::from_bits(
            self.output_trim_bits.load(Ordering::Relaxed),
        )));
        processor.set_bias_trim_db(f64::from(f32::from_bits(
            self.bias_trim_bits.load(Ordering::Relaxed),
        )));
        processor.set_head_gap_um(f64::from(f32::from_bits(
            self.head_gap_bits.load(Ordering::Relaxed),
        )));
        let wow = f64::from(f32::from_bits(self.wow_depth_bits.load(Ordering::Relaxed)));
        let flutter = f64::from(f32::from_bits(
            self.flutter_depth_bits.load(Ordering::Relaxed),
        ));
        processor.set_wow_flutter(wow, flutter);
        processor.set_noise_amount(f64::from(f32::from_bits(
            self.noise_amount_bits.load(Ordering::Relaxed),
        )));
        processor.set_console_drive_db(f64::from(f32::from_bits(
            self.console_drive_bits.load(Ordering::Relaxed),
        )));
        processor.set_crosstalk_amount(f64::from(f32::from_bits(
            self.crosstalk_amount_bits.load(Ordering::Relaxed),
        )));
        processor.set_bypass(self.bypass.load(Ordering::Relaxed));
        self.applied_generation.store(target_gen, Ordering::Release);
        true
    }

    pub fn push_dsp_telemetry_rt(&self, frame: &TapeConsoleTelemetryFrame) {
        let current = self.telemetry_active_slot.load(Ordering::Relaxed) & 1;
        let next = current ^ 1;
        self.telemetry_slots[usize::from(next)].store(frame);
        self.telemetry_active_slot.store(next, Ordering::Release);
        self.telemetry_generation.fetch_add(1, Ordering::Release);
    }

    #[must_use]
    pub fn pull_ui_telemetry(&self) -> TapeConsoleTelemetryFrame {
        let active = self.telemetry_active_slot.load(Ordering::Acquire) & 1;
        self.telemetry_slots[usize::from(active)].load()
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

pub fn sync_views_from_studio_state(
    studio: &TapeConsoleStudioState,
    plan: Option<&AnalogCalibrationPlan>,
    deck: &mut TapeTransportDeckState,
    rack: &mut ConsoleBusRackState,
) {
    let clean = studio.sanitized();
    deck.formula = core_formula_to_ui(clean.tape_formula);
    deck.speed = core_speed_to_deck(clean.tape_speed);
    deck.bias_trim_db = clean.bias_calibration.bias_trim_db;
    deck.input_drive_db = clean.drive_db.clamp(-12.0, 12.0);
    deck.head_gap_um = clean.bias_calibration.head_gap_um;

    rack.topology = core_topology_to_rack(clean.console_topology);
    rack.speed_ips = core_speed_to_rack(clean.tape_speed);
    rack.formula_tag = core_formula_to_rack_tag(clean.tape_formula);
    rack.crosstalk_norm = clean.crosstalk_amount;
    rack.bias_trim_db = clean.bias_calibration.bias_trim_db;
    rack.input_drive_db = clean.drive_db.clamp(-12.0, 12.0);
    rack.output_makeup_db = clean.output_trim_db.clamp(-12.0, 12.0);
    rack.bypass_active = clean.bypass;

    for idx in 0..GROUP_LINK_SLOT_COUNT {
        rack.groups[idx].enabled = clean.groups[idx].enabled;
        rack.groups[idx].drive_trim_db = clean.groups[idx].drive_trim_db;
        rack.groups[idx].linked_track_count =
            u16::try_from(clean.groups[idx].member_tracks.len()).unwrap_or(u16::MAX);
    }

    if let Some(p) = plan {
        rack.vu_reference_dbfs = p.profile.vu_reference.reference_dbfs() as f32;
        rack.measured_thd_percent = p.harmonic_sweep.harmonics.thd_percent as f32;
    }
}

pub fn feed_telemetry_to_studio_views(
    frame: &TapeConsoleTelemetryFrame,
    plan: Option<&AnalogCalibrationPlan>,
    deck: &mut TapeTransportDeckState,
    rack: &mut ConsoleBusRackState,
    dt_sec: f32,
) {
    let dt = if dt_sec.is_finite() {
        dt_sec.clamp(0.001, 0.25)
    } else {
        1.0 / 60.0
    };
    let left_dbfs = if frame.bus_rms_left_dbfs.is_finite() {
        frame.bus_rms_left_dbfs
    } else {
        -60.0
    };
    let right_dbfs = if frame.bus_rms_right_dbfs.is_finite() {
        frame.bus_rms_right_dbfs
    } else {
        -60.0
    };
    apply_deck_action(
        deck,
        &TapeTransportDeckAction::AdvanceTime {
            dt_sec: dt,
            left_dbfs,
            right_dbfs,
        },
    );
    rack.measured_level_dbfs = 0.5 * (left_dbfs + right_dbfs);
    let bus_norm = ((rack.measured_level_dbfs + 48.0) / 48.0).clamp(0.0, 1.0);
    for slot in &mut rack.groups {
        if slot.enabled && !slot.bypassed {
            slot.bus_level_norm = bus_norm;
        } else {
            slot.bus_level_norm = 0.0;
        }
    }
    if let Some(p) = plan {
        rack.measured_thd_percent = p.harmonic_sweep.harmonics.thd_percent as f32;
        rack.delta_thd_percent = rack.measured_thd_percent - rack.snapshot_a.thd_percent;
        rack.delta_level_db = rack.measured_level_dbfs - rack.snapshot_a.output_level_dbfs;
    }
}

pub fn dispatch_deck_action_bridged(
    project: &Project,
    studio: &mut TapeConsoleStudioState,
    deck: &mut TapeTransportDeckState,
    rack: &mut ConsoleBusRackState,
    bridge: &TapeConsoleLockFreeBridge,
    action: &TapeTransportDeckAction,
    track_levels: Option<&[TrackLevelStats]>,
) -> Option<AnalogCalibrationPlan> {
    apply_deck_action(deck, action);
    studio.tape_formula = ui_formula_to_core(deck.formula);
    studio.tape_speed = deck_speed_to_core(deck.speed);
    studio.bias_calibration.bias_trim_db = deck.bias_trim_db;
    studio.drive_db = deck.input_drive_db;
    studio.sanitize_in_place();

    let plan = if matches!(action, TapeTransportDeckAction::TriggerCalibration) {
        let computed = plan_tape_console_calibration(
            project,
            studio,
            track_levels,
            VuReferenceLevel::Minus18Dbfs,
            DEFAULT_CALIBRATION_SAMPLE_RATE_HZ,
        );
        apply_calibration_gain_staging(studio, &computed);
        Some(computed)
    } else {
        None
    };

    sync_views_from_studio_state(studio, plan.as_ref(), deck, rack);
    bridge.publish_studio_state(
        studio,
        plan.as_ref(),
        f64::from(DEFAULT_CALIBRATION_SAMPLE_RATE_HZ),
        RenderSeed::new(0x7A9E_C050_2026_0717),
    );
    plan
}

pub fn dispatch_rack_action_bridged(
    project: &Project,
    studio: &mut TapeConsoleStudioState,
    deck: &mut TapeTransportDeckState,
    rack: &mut ConsoleBusRackState,
    bridge: &TapeConsoleLockFreeBridge,
    action: &ConsoleBusRackAction,
    track_levels: Option<&[TrackLevelStats]>,
) -> Option<AnalogCalibrationPlan> {
    apply_console_bus_rack_action(rack, action);
    studio.console_topology = rack_topology_to_core(rack.topology);
    studio.tape_speed = rack_speed_to_core(rack.speed_ips);
    studio.tape_formula = rack_tag_to_core_formula(rack.formula_tag);
    studio.crosstalk_amount = rack.crosstalk_norm;
    studio.bias_calibration.bias_trim_db = rack.bias_trim_db;
    studio.drive_db = rack.input_drive_db;
    studio.output_trim_db = rack.output_makeup_db;
    studio.bypass = rack.bypass_active;

    if let ConsoleBusRackAction::AdjustGroupDriveTrim {
        group_index,
        delta_db,
    } = action
    {
        let _ = propagate_group_delta(
            studio,
            *group_index,
            &GroupLinkDelta {
                drive_trim_delta_db: *delta_db,
                crosstalk_delta: 0.0,
                linked_tape_formula: None,
                linked_speed: None,
                linked_topology: None,
                noise_enabled: None,
            },
        );
    } else {
        for idx in 0..GROUP_LINK_SLOT_COUNT {
            studio.groups[idx].enabled = rack.groups[idx].enabled;
            studio.groups[idx].drive_trim_db = rack.groups[idx].drive_trim_db;
        }
    }
    studio.sanitize_in_place();

    let plan = if matches!(action, ConsoleBusRackAction::TriggerAutoGainStaging) {
        let computed = plan_tape_console_calibration(
            project,
            studio,
            track_levels,
            VuReferenceLevel::Minus18Dbfs,
            DEFAULT_CALIBRATION_SAMPLE_RATE_HZ,
        );
        apply_calibration_gain_staging(studio, &computed);
        Some(computed)
    } else {
        None
    };

    sync_views_from_studio_state(studio, plan.as_ref(), deck, rack);
    bridge.publish_studio_state(
        studio,
        plan.as_ref(),
        f64::from(DEFAULT_CALIBRATION_SAMPLE_RATE_HZ),
        RenderSeed::new(0x7A9E_C050_2026_0717),
    );
    plan
}

pub const DEFAULT_TAPE_CONSOLE_SEED: u64 = 0x7A9E_C050_2026_0717;
pub const MIN_BIAS_TRIM_DB: f32 = -3.0;
pub const MAX_BIAS_TRIM_DB: f32 = 3.0;
pub const MIN_HEAD_GAP_UM: f32 = 1.5;
pub const MAX_HEAD_GAP_UM: f32 = 6.0;
pub const MIN_DRIVE_DB: f32 = -12.0;
pub const MAX_DRIVE_DB: f32 = 12.0;
pub const MIN_OUTPUT_TRIM_DB: f32 = -12.0;
pub const MAX_OUTPUT_TRIM_DB: f32 = 12.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum TapeOversamplingMode {
    Off1x,
    Oversample2x,
    Oversample4x,
    #[default]
    Oversample4xAdaa,
}

impl TapeOversamplingMode {
    #[must_use]
    pub const fn factor(self) -> u8 {
        match self {
            Self::Off1x => 1,
            Self::Oversample2x => 2,
            Self::Oversample4x | Self::Oversample4xAdaa => 4,
        }
    }

    #[must_use]
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Off1x => "直通 1x",
            Self::Oversample2x => "2x 半带过采样",
            Self::Oversample4x => "4x 半带过采样",
            Self::Oversample4xAdaa => "4x 过采样 + ADAA 抗混叠",
        }
    }

    #[must_use]
    pub const fn to_u8(self) -> u8 {
        match self {
            Self::Off1x => 0,
            Self::Oversample2x => 1,
            Self::Oversample4x => 2,
            Self::Oversample4xAdaa => 3,
        }
    }

    #[must_use]
    pub const fn from_u8(tag: u8) -> Self {
        match tag {
            0 => Self::Off1x,
            1 => Self::Oversample2x,
            2 => Self::Oversample4x,
            _ => Self::Oversample4xAdaa,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum TapeAbCompareSlot {
    #[default]
    SlotA,
    SlotB,
}

impl TapeAbCompareSlot {
    #[must_use]
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::SlotA => "A 槽位",
            Self::SlotB => "B 槽位",
        }
    }

    #[must_use]
    pub const fn toggle(self) -> Self {
        match self {
            Self::SlotA => Self::SlotB,
            Self::SlotB => Self::SlotA,
        }
    }

    #[must_use]
    pub const fn to_u8(self) -> u8 {
        match self {
            Self::SlotA => 0,
            Self::SlotB => 1,
        }
    }

    #[must_use]
    pub const fn from_u8(tag: u8) -> Self {
        if tag == 0 { Self::SlotA } else { Self::SlotB }
    }
}

#[must_use]
pub const fn tape_formula_label_zh(formula: CoreTapeFormula) -> &'static str {
    match formula {
        CoreTapeFormula::Formula456 => "456 经典暖厚",
        CoreTapeFormula::Formula900 => "900 高输出",
        CoreTapeFormula::FormulaGp9 => "GP9 高磁通",
        CoreTapeFormula::Formula250 => "250 复古饱和",
    }
}

#[must_use]
pub const fn tape_speed_label_zh(speed: CoreTapeSpeedIps) -> &'static str {
    match speed {
        CoreTapeSpeedIps::Ips7_5 => "7.5 IPS 复古低速",
        CoreTapeSpeedIps::Ips15 => "15 IPS 黄金标准",
        CoreTapeSpeedIps::Ips30 => "30 IPS 宽频母带",
    }
}

#[must_use]
pub const fn console_topology_label_zh(topology: CoreConsoleTopology) -> &'static str {
    match topology {
        CoreConsoleTopology::BritishVca => "英式 VCA 控台",
        CoreConsoleTopology::AmericanDiscrete => "美式离散 A 类控台",
        CoreConsoleTopology::TubeBus => "电子管母线控台",
    }
}

const fn channel_group_default_label_zh(index: usize) -> &'static str {
    match index {
        0 => "通道组 1：鼓组母线",
        1 => "通道组 2：贝斯母线",
        2 => "通道组 3：吉他母线",
        3 => "通道组 4：键盘母线",
        4 => "通道组 5：主唱母线",
        5 => "通道组 6：和声母线",
        6 => "通道组 7：氛围效果",
        _ => "通道组 8：主输出母线",
    }
}

fn sanitize_range(value: f32, min: f32, max: f32, fallback: f32) -> f32 {
    if value.is_finite() {
        value.clamp(min, max)
    } else {
        fallback
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ConsoleChannelGroupState {
    pub group_index: u8,
    pub label_zh: &'static str,
    pub enabled: bool,
    pub bypassed: bool,
    pub topology: CoreConsoleTopology,
    pub drive_trim_db: f32,
    pub crosstalk_amount: f32,
}

impl ConsoleChannelGroupState {
    #[must_use]
    pub fn default_for_index(index: usize) -> Self {
        let clamped_idx = index.min(GROUP_LINK_SLOT_COUNT.saturating_sub(1));
        Self {
            group_index: clamped_idx as u8,
            label_zh: channel_group_default_label_zh(clamped_idx),
            enabled: true,
            bypassed: false,
            topology: CoreConsoleTopology::BritishVca,
            drive_trim_db: 0.0,
            crosstalk_amount: 0.15,
        }
    }

    #[must_use]
    pub fn sanitized(&self) -> Self {
        Self {
            group_index: self
                .group_index
                .min(GROUP_LINK_SLOT_COUNT.saturating_sub(1) as u8),
            label_zh: self.label_zh,
            enabled: self.enabled,
            bypassed: self.bypassed,
            topology: self.topology,
            drive_trim_db: sanitize_range(self.drive_trim_db, MIN_DRIVE_DB, MAX_DRIVE_DB, 0.0),
            crosstalk_amount: sanitize_range(self.crosstalk_amount, 0.0, 1.0, 0.15),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TapeConsoleParamSnapshot {
    pub formula: CoreTapeFormula,
    pub speed: CoreTapeSpeedIps,
    pub eq_standard: CoreTapeEqStandard,
    pub bias_trim_db: f32,
    pub head_gap_um: f32,
    pub saturation_drive_db: f32,
    pub output_trim_db: f32,
    pub crosstalk_amount: f32,
    pub wow_flutter_amount: f32,
    pub noise_enabled: bool,
    pub topology: CoreConsoleTopology,
    pub oversampling: TapeOversamplingMode,
    pub dry_wet_mix: f32,
    pub bypass: bool,
}

impl Default for TapeConsoleParamSnapshot {
    fn default() -> Self {
        Self {
            formula: CoreTapeFormula::Formula456,
            speed: CoreTapeSpeedIps::Ips15,
            eq_standard: CoreTapeEqStandard::Nab,
            bias_trim_db: 0.0,
            head_gap_um: 3.0,
            saturation_drive_db: 0.0,
            output_trim_db: 0.0,
            crosstalk_amount: 0.15,
            wow_flutter_amount: 0.08,
            noise_enabled: false,
            topology: CoreConsoleTopology::BritishVca,
            oversampling: TapeOversamplingMode::Oversample4xAdaa,
            dry_wet_mix: 1.0,
            bypass: false,
        }
    }
}

impl TapeConsoleParamSnapshot {
    #[must_use]
    pub fn sanitized(&self) -> Self {
        Self {
            formula: self.formula,
            speed: self.speed,
            eq_standard: self.eq_standard,
            bias_trim_db: sanitize_range(
                self.bias_trim_db,
                MIN_BIAS_TRIM_DB,
                MAX_BIAS_TRIM_DB,
                0.0,
            ),
            head_gap_um: sanitize_range(self.head_gap_um, MIN_HEAD_GAP_UM, MAX_HEAD_GAP_UM, 3.0),
            saturation_drive_db: sanitize_range(
                self.saturation_drive_db,
                MIN_DRIVE_DB,
                MAX_DRIVE_DB,
                0.0,
            ),
            output_trim_db: sanitize_range(
                self.output_trim_db,
                MIN_OUTPUT_TRIM_DB,
                MAX_OUTPUT_TRIM_DB,
                0.0,
            ),
            crosstalk_amount: sanitize_range(self.crosstalk_amount, 0.0, 1.0, 0.15),
            wow_flutter_amount: sanitize_range(self.wow_flutter_amount, 0.0, 1.0, 0.08),
            noise_enabled: self.noise_enabled,
            topology: self.topology,
            oversampling: self.oversampling,
            dry_wet_mix: sanitize_range(self.dry_wet_mix, 0.0, 1.0, 1.0),
            bypass: self.bypass,
        }
    }

    #[must_use]
    pub fn from_studio_state(
        state: &TapeConsoleStudioState,
        oversampling: TapeOversamplingMode,
        dry_wet_mix: f32,
    ) -> Self {
        let clean = state.sanitized();
        Self {
            formula: clean.tape_formula,
            speed: clean.tape_speed,
            eq_standard: clean.bias_calibration.calibration_eq_curve,
            bias_trim_db: clean.bias_calibration.bias_trim_db,
            head_gap_um: clean.bias_calibration.head_gap_um,
            saturation_drive_db: clean.drive_db,
            output_trim_db: clean.output_trim_db,
            crosstalk_amount: clean.crosstalk_amount,
            wow_flutter_amount: clean.wow_flutter_amount,
            noise_enabled: clean.noise_enabled,
            topology: clean.console_topology,
            oversampling,
            dry_wet_mix,
            bypass: clean.bypass,
        }
        .sanitized()
    }

    pub fn apply_to_studio_state(&self, state: &mut TapeConsoleStudioState) {
        let clean = self.sanitized();
        state.tape_formula = clean.formula;
        state.tape_speed = clean.speed;
        state.bias_calibration.calibration_eq_curve = clean.eq_standard;
        state.bias_calibration.bias_trim_db = clean.bias_trim_db;
        state.bias_calibration.head_gap_um = clean.head_gap_um;
        state.drive_db = clean.saturation_drive_db;
        state.output_trim_db = clean.output_trim_db;
        state.crosstalk_amount = clean.crosstalk_amount;
        state.wow_flutter_amount = clean.wow_flutter_amount;
        state.noise_enabled = clean.noise_enabled;
        state.console_topology = clean.topology;
        state.bypass = clean.bypass;
        state.sanitize_in_place();
    }

    #[must_use]
    pub fn to_dsp_config(&self, sample_rate_hz: f64, seed: RenderSeed) -> TapeConsoleDspConfig {
        let clean = self.sanitized();
        TapeConsoleDspConfig {
            sample_rate_hz: if sample_rate_hz.is_finite() {
                sample_rate_hz.clamp(8_000.0, 384_000.0)
            } else {
                f64::from(DEFAULT_CALIBRATION_SAMPLE_RATE_HZ)
            },
            seed,
            formula: core_formula_to_dsp(clean.formula),
            speed: core_speed_to_dsp(clean.speed),
            eq_standard: core_eq_to_dsp(clean.eq_standard),
            topology: core_topology_to_dsp(clean.topology),
            input_drive_db: f64::from(clean.saturation_drive_db),
            output_trim_db: f64::from(clean.output_trim_db),
            bias_trim_db: f64::from(clean.bias_trim_db),
            head_gap_um: f64::from(clean.head_gap_um),
            head_bump_amount: 1.0,
            wow_depth: f64::from(clean.wow_flutter_amount),
            flutter_depth: f64::from(clean.wow_flutter_amount * 0.65),
            noise_amount: if clean.noise_enabled { 0.2 } else { 0.0 },
            console_drive_db: f64::from(clean.saturation_drive_db * 0.5),
            crosstalk_amount: f64::from(clean.crosstalk_amount),
            dry_wet_mix: f64::from(clean.dry_wet_mix),
            calibration_ref_dbfs: -18.0,
            bypass: clean.bypass,
        }
    }

    #[must_use]
    pub fn summary_zh(&self) -> String {
        let clean = self.sanitized();
        let bypass_text = if clean.bypass {
            "已旁通"
        } else {
            "生效中"
        };
        format!(
            "{}｜{}｜{}｜过采样：{}｜干湿比：{:.0}%｜饱和：{:.1} dB｜偏磁：{:.1} dB｜串扰：{:.0}%｜状态：{}",
            tape_formula_label_zh(clean.formula),
            tape_speed_label_zh(clean.speed),
            console_topology_label_zh(clean.topology),
            clean.oversampling.label_zh(),
            clean.dry_wet_mix * 100.0,
            clean.saturation_drive_db,
            clean.bias_trim_db,
            clean.crosstalk_amount * 100.0,
            bypass_text,
        )
    }
}

pub struct TapeConsoleAtomicFlavorMirror {
    oversampling_tag: AtomicU8,
    active_slot_tag: AtomicU8,
    active_group_index: AtomicU8,
    dry_wet_mix_bits: AtomicU32,
    bypass: AtomicBool,
    revision: AtomicU64,
}

impl Default for TapeConsoleAtomicFlavorMirror {
    fn default() -> Self {
        Self::new()
    }
}

impl TapeConsoleAtomicFlavorMirror {
    #[must_use]
    pub fn new() -> Self {
        Self {
            oversampling_tag: AtomicU8::new(TapeOversamplingMode::default().to_u8()),
            active_slot_tag: AtomicU8::new(TapeAbCompareSlot::default().to_u8()),
            active_group_index: AtomicU8::new(0),
            dry_wet_mix_bits: AtomicU32::new(1.0_f32.to_bits()),
            bypass: AtomicBool::new(false),
            revision: AtomicU64::new(0),
        }
    }

    pub fn store_state(
        &self,
        oversampling: TapeOversamplingMode,
        slot: TapeAbCompareSlot,
        group_index: usize,
        dry_wet_mix: f32,
        bypass: bool,
    ) {
        let clamped_mix = sanitize_range(dry_wet_mix, 0.0, 1.0, 1.0);
        let clamped_group = group_index.min(GROUP_LINK_SLOT_COUNT.saturating_sub(1)) as u8;
        self.oversampling_tag
            .store(oversampling.to_u8(), Ordering::Relaxed);
        self.active_slot_tag.store(slot.to_u8(), Ordering::Relaxed);
        self.active_group_index
            .store(clamped_group, Ordering::Relaxed);
        self.dry_wet_mix_bits
            .store(clamped_mix.to_bits(), Ordering::Relaxed);
        self.bypass.store(bypass, Ordering::Relaxed);
        self.revision.fetch_add(1, Ordering::Release);
    }

    #[must_use]
    pub fn oversampling(&self) -> TapeOversamplingMode {
        TapeOversamplingMode::from_u8(self.oversampling_tag.load(Ordering::Acquire))
    }

    #[must_use]
    pub fn active_slot(&self) -> TapeAbCompareSlot {
        TapeAbCompareSlot::from_u8(self.active_slot_tag.load(Ordering::Acquire))
    }

    #[must_use]
    pub fn active_group_index(&self) -> usize {
        usize::from(self.active_group_index.load(Ordering::Acquire))
    }

    #[must_use]
    pub fn dry_wet_mix(&self) -> f32 {
        f32::from_bits(self.dry_wet_mix_bits.load(Ordering::Acquire))
    }

    #[must_use]
    pub fn is_bypassed(&self) -> bool {
        self.bypass.load(Ordering::Acquire)
    }

    #[must_use]
    pub fn revision(&self) -> u64 {
        self.revision.load(Ordering::Acquire)
    }
}

pub struct TapeConsoleBridge {
    active_slot: TapeAbCompareSlot,
    slot_a: TapeConsoleParamSnapshot,
    slot_b: TapeConsoleParamSnapshot,
    active_channel_group: usize,
    channel_groups: [ConsoleChannelGroupState; GROUP_LINK_SLOT_COUNT],
    atomic_bridge: TapeConsoleLockFreeBridge,
    flavor_mirror: TapeConsoleAtomicFlavorMirror,
    status_zh: String,
}

impl Default for TapeConsoleBridge {
    fn default() -> Self {
        Self::new()
    }
}

impl TapeConsoleBridge {
    #[must_use]
    pub fn new() -> Self {
        let default_a = TapeConsoleParamSnapshot::default();
        let default_b = TapeConsoleParamSnapshot {
            formula: CoreTapeFormula::Formula900,
            speed: CoreTapeSpeedIps::Ips30,
            topology: CoreConsoleTopology::AmericanDiscrete,
            saturation_drive_db: 2.0,
            ..TapeConsoleParamSnapshot::default()
        };
        let channel_groups = core::array::from_fn(ConsoleChannelGroupState::default_for_index);
        let bridge = Self {
            active_slot: TapeAbCompareSlot::SlotA,
            slot_a: default_a,
            slot_b: default_b,
            active_channel_group: 0,
            channel_groups,
            atomic_bridge: TapeConsoleLockFreeBridge::new(),
            flavor_mirror: TapeConsoleAtomicFlavorMirror::new(),
            status_zh: String::from("模拟磁带与控台桥接已就绪"),
        };
        bridge.sync_flavor_mirror();
        bridge
    }

    fn active_snapshot_mut(&mut self) -> &mut TapeConsoleParamSnapshot {
        match self.active_slot {
            TapeAbCompareSlot::SlotA => &mut self.slot_a,
            TapeAbCompareSlot::SlotB => &mut self.slot_b,
        }
    }

    fn sync_flavor_mirror(&self) {
        let snap = self.active_snapshot();
        self.flavor_mirror.store_state(
            snap.oversampling,
            self.active_slot,
            self.active_channel_group,
            snap.dry_wet_mix,
            snap.bypass,
        );
    }

    #[must_use]
    pub fn active_slot(&self) -> TapeAbCompareSlot {
        self.active_slot
    }

    #[must_use]
    pub fn active_snapshot(&self) -> &TapeConsoleParamSnapshot {
        match self.active_slot {
            TapeAbCompareSlot::SlotA => &self.slot_a,
            TapeAbCompareSlot::SlotB => &self.slot_b,
        }
    }

    #[must_use]
    pub fn slot_snapshot(&self, slot: TapeAbCompareSlot) -> &TapeConsoleParamSnapshot {
        match slot {
            TapeAbCompareSlot::SlotA => &self.slot_a,
            TapeAbCompareSlot::SlotB => &self.slot_b,
        }
    }

    pub fn set_active_slot(&mut self, slot: TapeAbCompareSlot) {
        self.active_slot = slot;
        self.status_zh = format!("已切换至{}", slot.label_zh());
        self.sync_flavor_mirror();
    }

    pub fn toggle_ab_slot(&mut self) -> TapeAbCompareSlot {
        let next = self.active_slot.toggle();
        self.set_active_slot(next);
        next
    }

    pub fn copy_active_to_other_slot(&mut self) {
        let copied = *self.active_snapshot();
        match self.active_slot {
            TapeAbCompareSlot::SlotA => {
                self.slot_b = copied;
                self.status_zh = String::from("已将 A 槽位参数复制到 B 槽位");
            }
            TapeAbCompareSlot::SlotB => {
                self.slot_a = copied;
                self.status_zh = String::from("已将 B 槽位参数复制到 A 槽位");
            }
        }
    }

    pub fn set_tape_formula(&mut self, formula: CoreTapeFormula) {
        self.active_snapshot_mut().formula = formula;
        self.status_zh = format!("已切换磁带配方：{}", tape_formula_label_zh(formula));
        self.sync_flavor_mirror();
    }

    pub fn set_tape_speed(&mut self, speed: CoreTapeSpeedIps) {
        self.active_snapshot_mut().speed = speed;
        self.status_zh = format!("已切换带速：{}", tape_speed_label_zh(speed));
        self.sync_flavor_mirror();
    }

    pub fn set_bias_trim_db(&mut self, bias_trim_db: f32) {
        let clamped = sanitize_range(bias_trim_db, MIN_BIAS_TRIM_DB, MAX_BIAS_TRIM_DB, 0.0);
        self.active_snapshot_mut().bias_trim_db = clamped;
        self.status_zh = format!("已更新偏磁校准：{clamped:.1} dB");
        self.sync_flavor_mirror();
    }

    pub fn set_head_gap_um(&mut self, head_gap_um: f32) {
        let clamped = sanitize_range(head_gap_um, MIN_HEAD_GAP_UM, MAX_HEAD_GAP_UM, 3.0);
        self.active_snapshot_mut().head_gap_um = clamped;
        self.status_zh = format!("已更新磁头间隙：{clamped:.1} μm");
        self.sync_flavor_mirror();
    }

    pub fn set_saturation_drive_db(&mut self, drive_db: f32) {
        let clamped = sanitize_range(drive_db, MIN_DRIVE_DB, MAX_DRIVE_DB, 0.0);
        self.active_snapshot_mut().saturation_drive_db = clamped;
        self.status_zh = format!("已更新磁饱和驱动：{clamped:.1} dB");
        self.sync_flavor_mirror();
    }

    pub fn set_output_trim_db(&mut self, output_trim_db: f32) {
        let clamped = sanitize_range(output_trim_db, MIN_OUTPUT_TRIM_DB, MAX_OUTPUT_TRIM_DB, 0.0);
        self.active_snapshot_mut().output_trim_db = clamped;
        self.status_zh = format!("已更新输出补偿：{clamped:.1} dB");
        self.sync_flavor_mirror();
    }

    pub fn set_crosstalk_amount(&mut self, crosstalk_amount: f32) {
        let clamped = sanitize_range(crosstalk_amount, 0.0, 1.0, 0.15);
        self.active_snapshot_mut().crosstalk_amount = clamped;
        self.status_zh = format!("已更新邻道串扰：{:.0}%", clamped * 100.0);
        self.sync_flavor_mirror();
    }

    pub fn set_oversampling_mode(&mut self, mode: TapeOversamplingMode) {
        self.active_snapshot_mut().oversampling = mode;
        self.status_zh = format!("已切换过采样模式：{}", mode.label_zh());
        self.sync_flavor_mirror();
    }

    pub fn set_dry_wet_mix(&mut self, mix: f32) {
        let clamped = sanitize_range(mix, 0.0, 1.0, 1.0);
        self.active_snapshot_mut().dry_wet_mix = clamped;
        self.status_zh = format!("已更新干湿混合比：{:.0}%", clamped * 100.0);
        self.sync_flavor_mirror();
    }

    pub fn set_bypass(&mut self, bypass: bool) {
        self.active_snapshot_mut().bypass = bypass;
        self.status_zh = if bypass {
            String::from("已开启模拟风味旁通")
        } else {
            String::from("已恢复模拟风味处理")
        };
        self.sync_flavor_mirror();
    }

    pub fn toggle_bypass(&mut self) -> bool {
        let next = !self.active_snapshot().bypass;
        self.set_bypass(next);
        next
    }

    #[must_use]
    pub fn active_channel_group(&self) -> usize {
        self.active_channel_group
    }

    #[must_use]
    pub fn channel_group(&self, group_index: usize) -> Option<&ConsoleChannelGroupState> {
        self.channel_groups.get(group_index)
    }

    pub fn select_channel_group(&mut self, group_index: usize) -> Result<(), &'static str> {
        let Some(group) = self.channel_groups.get(group_index) else {
            return Err("通道组索引超出有效范围");
        };
        self.active_channel_group = group_index;
        self.active_snapshot_mut().topology = group.topology;
        self.status_zh = format!("已切换至{}", group.label_zh);
        self.sync_flavor_mirror();
        Ok(())
    }

    pub fn set_channel_group_enabled(
        &mut self,
        group_index: usize,
        enabled: bool,
    ) -> Result<(), &'static str> {
        let Some(group) = self.channel_groups.get_mut(group_index) else {
            return Err("通道组索引超出有效范围");
        };
        group.enabled = enabled;
        self.status_zh = if enabled {
            format!("已启用{}", group.label_zh)
        } else {
            format!("已停用{}", group.label_zh)
        };
        Ok(())
    }

    pub fn set_channel_group_topology(
        &mut self,
        group_index: usize,
        topology: CoreConsoleTopology,
    ) -> Result<(), &'static str> {
        let Some(group) = self.channel_groups.get_mut(group_index) else {
            return Err("通道组索引超出有效范围");
        };
        group.topology = topology;
        let label = group.label_zh;
        if group_index == self.active_channel_group {
            self.active_snapshot_mut().topology = topology;
        }
        self.status_zh = format!("已将{}切换为{}", label, console_topology_label_zh(topology));
        self.sync_flavor_mirror();
        Ok(())
    }

    pub fn set_channel_group_drive_trim_db(
        &mut self,
        group_index: usize,
        drive_trim_db: f32,
    ) -> Result<(), &'static str> {
        let Some(group) = self.channel_groups.get_mut(group_index) else {
            return Err("通道组索引超出有效范围");
        };
        group.drive_trim_db = sanitize_range(drive_trim_db, MIN_DRIVE_DB, MAX_DRIVE_DB, 0.0);
        self.status_zh = format!(
            "已更新{}驱动偏移：{:.1} dB",
            group.label_zh, group.drive_trim_db
        );
        Ok(())
    }

    pub fn sync_to_studio_state(&self, studio: &mut TapeConsoleStudioState) {
        self.active_snapshot().apply_to_studio_state(studio);
        for idx in 0..GROUP_LINK_SLOT_COUNT {
            let g = self.channel_groups[idx].sanitized();
            studio.groups[idx].enabled = g.enabled;
            studio.groups[idx].linked_topology = Some(g.topology);
            studio.groups[idx].drive_trim_db = g.drive_trim_db;
            studio.groups[idx].crosstalk_amount = g.crosstalk_amount;
        }
        studio.sanitize_in_place();
    }

    pub fn publish_to_lock_free(&self, sample_rate_hz: f64, seed: RenderSeed) -> u64 {
        let cfg = self.active_snapshot().to_dsp_config(sample_rate_hz, seed);
        self.sync_flavor_mirror();
        self.atomic_bridge.publish_config(&cfg)
    }

    pub fn apply_pending_params_rt(&self, processor: &mut TapeConsoleStudioProcessor) -> bool {
        self.atomic_bridge.apply_pending_params_rt(processor)
    }

    #[must_use]
    pub fn status_summary_zh(&self) -> &str {
        &self.status_zh
    }

    #[must_use]
    pub fn atomic_bridge(&self) -> &TapeConsoleLockFreeBridge {
        &self.atomic_bridge
    }

    #[must_use]
    pub fn flavor_mirror(&self) -> &TapeConsoleAtomicFlavorMirror {
        &self.flavor_mirror
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn has_cjk(text: &str) -> bool {
        text.chars()
            .any(|ch| ('\u{4E00}'..='\u{9FFF}').contains(&ch))
    }

    #[test]
    fn default_bridge_initializes_with_chinese_labels_and_valid_ranges() {
        let bridge = TapeConsoleBridge::new();
        assert_eq!(bridge.active_slot(), TapeAbCompareSlot::SlotA);
        assert_eq!(bridge.active_channel_group(), 0);
        assert_eq!(
            bridge.active_snapshot().oversampling,
            TapeOversamplingMode::Oversample4xAdaa
        );
        assert!(!bridge.active_snapshot().bypass);
        assert!((bridge.active_snapshot().dry_wet_mix - 1.0).abs() < 1e-6);
        assert!(has_cjk(bridge.status_summary_zh()));
        assert!(has_cjk(&bridge.active_snapshot().summary_zh()));
    }

    #[test]
    fn parameter_snapshot_sanitizes_nan_inf_and_out_of_bounds() {
        let raw = TapeConsoleParamSnapshot {
            bias_trim_db: f32::NAN,
            head_gap_um: 99.0,
            saturation_drive_db: f32::INFINITY,
            output_trim_db: -80.0,
            crosstalk_amount: -5.0,
            wow_flutter_amount: 4.5,
            dry_wet_mix: f32::NEG_INFINITY,
            ..TapeConsoleParamSnapshot::default()
        };
        let clean = raw.sanitized();
        assert!(clean.bias_trim_db.is_finite());
        assert!((clean.bias_trim_db - 0.0).abs() < 1e-6);
        assert!((clean.head_gap_um - MAX_HEAD_GAP_UM).abs() < 1e-6);
        assert!((clean.saturation_drive_db - 0.0).abs() < 1e-6);
        assert!((clean.output_trim_db - MIN_OUTPUT_TRIM_DB).abs() < 1e-6);
        assert!((clean.crosstalk_amount - 0.0).abs() < 1e-6);
        assert!((clean.wow_flutter_amount - 1.0).abs() < 1e-6);
        assert!((clean.dry_wet_mix - 1.0).abs() < 1e-6);
    }

    #[test]
    fn oversampling_mode_switches_and_syncs_atomic_mirror() {
        let mut bridge = TapeConsoleBridge::new();
        let modes = [
            TapeOversamplingMode::Off1x,
            TapeOversamplingMode::Oversample2x,
            TapeOversamplingMode::Oversample4x,
            TapeOversamplingMode::Oversample4xAdaa,
        ];
        for mode in modes {
            bridge.set_oversampling_mode(mode);
            assert_eq!(bridge.active_snapshot().oversampling, mode);
            assert_eq!(bridge.flavor_mirror().oversampling(), mode);
            assert!(matches!(mode.factor(), 1 | 2 | 4));
            assert!(has_cjk(mode.label_zh()));
        }
    }

    #[test]
    fn ab_compare_slot_isolation_toggle_and_copy() {
        let mut bridge = TapeConsoleBridge::new();
        bridge.set_tape_formula(CoreTapeFormula::Formula250);
        bridge.set_bias_trim_db(2.2);
        bridge.set_saturation_drive_db(4.5);
        bridge.set_crosstalk_amount(0.42);

        let toggled = bridge.toggle_ab_slot();
        assert_eq!(toggled, TapeAbCompareSlot::SlotB);
        assert_eq!(
            bridge.active_snapshot().formula,
            CoreTapeFormula::Formula900
        );
        assert_eq!(
            bridge.flavor_mirror().active_slot(),
            TapeAbCompareSlot::SlotB
        );

        bridge.set_tape_speed(CoreTapeSpeedIps::Ips7_5);
        bridge.set_oversampling_mode(TapeOversamplingMode::Oversample2x);
        bridge.copy_active_to_other_slot();

        assert_eq!(
            bridge.slot_snapshot(TapeAbCompareSlot::SlotA).speed,
            CoreTapeSpeedIps::Ips7_5
        );
        assert_eq!(
            bridge.slot_snapshot(TapeAbCompareSlot::SlotA).oversampling,
            TapeOversamplingMode::Oversample2x
        );
    }

    #[test]
    fn dry_wet_mix_and_bypass_toggle_update_dsp_config_and_mirror() {
        let mut bridge = TapeConsoleBridge::new();
        bridge.set_dry_wet_mix(0.35);
        assert!((bridge.active_snapshot().dry_wet_mix - 0.35).abs() < 1e-6);
        assert!((bridge.flavor_mirror().dry_wet_mix() - 0.35).abs() < 1e-6);

        let bypassed = bridge.toggle_bypass();
        assert!(bypassed);
        assert!(bridge.flavor_mirror().is_bypassed());

        let cfg = bridge
            .active_snapshot()
            .to_dsp_config(48_000.0, RenderSeed::new(DEFAULT_TAPE_CONSOLE_SEED));
        assert!(cfg.bypass);
        assert!((cfg.dry_wet_mix - 0.35).abs() < 1e-6);
    }

    #[test]
    fn channel_group_selection_and_validation_rejects_out_of_range() {
        let mut bridge = TapeConsoleBridge::new();
        assert!(bridge.select_channel_group(GROUP_LINK_SLOT_COUNT).is_err());
        assert!(
            bridge
                .set_channel_group_enabled(GROUP_LINK_SLOT_COUNT, false)
                .is_err()
        );
        assert!(
            bridge
                .set_channel_group_topology(GROUP_LINK_SLOT_COUNT, CoreConsoleTopology::TubeBus)
                .is_err()
        );
        assert!(
            bridge
                .set_channel_group_drive_trim_db(GROUP_LINK_SLOT_COUNT, 3.0)
                .is_err()
        );
        assert!(bridge.select_channel_group(3).is_ok());
        assert_eq!(bridge.active_channel_group(), 3);
        assert_eq!(bridge.flavor_mirror().active_group_index(), 3);
    }

    #[test]
    fn channel_group_topology_enable_and_drive_trim_update() {
        let mut bridge = TapeConsoleBridge::new();
        assert!(bridge.select_channel_group(2).is_ok());
        assert!(
            bridge
                .set_channel_group_topology(2, CoreConsoleTopology::TubeBus)
                .is_ok()
        );
        assert_eq!(
            bridge.active_snapshot().topology,
            CoreConsoleTopology::TubeBus
        );
        assert!(bridge.set_channel_group_enabled(2, false).is_ok());
        assert!(bridge.set_channel_group_drive_trim_db(2, 20.0).is_ok());
        if let Some(group) = bridge.channel_group(2) {
            assert!(!group.enabled);
            assert_eq!(group.topology, CoreConsoleTopology::TubeBus);
            assert!((group.drive_trim_db - MAX_DRIVE_DB).abs() < 1e-6);
        } else {
            assert!(bridge.channel_group(2).is_some());
        }
    }

    #[test]
    fn snapshot_round_trips_with_core_studio_state() {
        let mut bridge = TapeConsoleBridge::new();
        bridge.set_tape_formula(CoreTapeFormula::FormulaGp9);
        bridge.set_tape_speed(CoreTapeSpeedIps::Ips30);
        bridge.set_bias_trim_db(-1.5);
        bridge.set_head_gap_um(4.2);
        bridge.set_saturation_drive_db(3.0);
        bridge.set_output_trim_db(-2.0);
        bridge.set_crosstalk_amount(0.28);
        assert!(
            bridge
                .set_channel_group_topology(1, CoreConsoleTopology::AmericanDiscrete)
                .is_ok()
        );

        let mut studio = TapeConsoleStudioState::default();
        bridge.sync_to_studio_state(&mut studio);
        let recovered = TapeConsoleParamSnapshot::from_studio_state(
            &studio,
            bridge.active_snapshot().oversampling,
            bridge.active_snapshot().dry_wet_mix,
        );
        assert_eq!(recovered.formula, CoreTapeFormula::FormulaGp9);
        assert_eq!(recovered.speed, CoreTapeSpeedIps::Ips30);
        assert!((recovered.bias_trim_db + 1.5).abs() < 1e-5);
        assert!((recovered.head_gap_um - 4.2).abs() < 1e-5);
        assert!((recovered.saturation_drive_db - 3.0).abs() < 1e-5);
        assert!((recovered.output_trim_db + 2.0).abs() < 1e-5);
        assert!((recovered.crosstalk_amount - 0.28).abs() < 1e-5);
        assert_eq!(
            studio.groups[1].linked_topology,
            Some(CoreConsoleTopology::AmericanDiscrete)
        );
    }

    #[test]
    fn lock_free_publish_and_apply_pending_params_rt() {
        let mut bridge = TapeConsoleBridge::new();
        bridge.set_tape_formula(CoreTapeFormula::Formula900);
        bridge.set_saturation_drive_db(5.0);
        let rev_before = bridge.flavor_mirror().revision();
        let generation =
            bridge.publish_to_lock_free(48_000.0, RenderSeed::new(DEFAULT_TAPE_CONSOLE_SEED));
        assert!(generation >= 1);
        assert!(bridge.flavor_mirror().revision() > rev_before);

        let cfg = bridge
            .active_snapshot()
            .to_dsp_config(48_000.0, RenderSeed::new(DEFAULT_TAPE_CONSOLE_SEED));
        let mut processor = TapeConsoleStudioProcessor::new(cfg);
        assert!(bridge.apply_pending_params_rt(&mut processor));
        assert!(!bridge.apply_pending_params_rt(&mut processor));
    }

    #[test]
    fn all_chinese_copy_strings_are_non_empty_and_contain_cjk() {
        let formulas = [
            CoreTapeFormula::Formula456,
            CoreTapeFormula::Formula900,
            CoreTapeFormula::FormulaGp9,
            CoreTapeFormula::Formula250,
        ];
        for formula in formulas {
            assert!(has_cjk(tape_formula_label_zh(formula)));
        }
        let speeds = [
            CoreTapeSpeedIps::Ips7_5,
            CoreTapeSpeedIps::Ips15,
            CoreTapeSpeedIps::Ips30,
        ];
        for speed in speeds {
            assert!(has_cjk(tape_speed_label_zh(speed)));
        }
        let topologies = [
            CoreConsoleTopology::BritishVca,
            CoreConsoleTopology::AmericanDiscrete,
            CoreConsoleTopology::TubeBus,
        ];
        for topology in topologies {
            assert!(has_cjk(console_topology_label_zh(topology)));
        }
        for idx in 0..GROUP_LINK_SLOT_COUNT {
            assert!(has_cjk(channel_group_default_label_zh(idx)));
        }
        assert!(has_cjk(TapeAbCompareSlot::SlotA.label_zh()));
        assert!(has_cjk(TapeAbCompareSlot::SlotB.label_zh()));
    }
}
