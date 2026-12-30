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
