use crate::smoother::{ParamSmoother, flush_denormal};

use super::rotary_cabinet::RotaryLeslieCabinet;
use super::scanner_vibrato::ScannerVibratoUnit;
use super::tonewheel_bank::TonewheelGeneratorBank;
use super::tube_preamp::TubePreampStage;
use super::{
    DspOrganRotaryParams, DspRotarySpeed, OrganRotaryMeterSnapshot, db_to_linear,
    sanitize_f32_range, sanitize_output_f32, sanitize_sample_f64,
};

#[derive(Debug, Clone)]
pub struct TonewheelRotaryDsp {
    params: DspOrganRotaryParams,
    tonewheel_bank: TonewheelGeneratorBank,
    scanner: ScannerVibratoUnit,
    tube_preamp: TubePreampStage,
    rotary: RotaryLeslieCabinet,
    output_trim_smoother: ParamSmoother,
    output_peak_l: f64,
    output_peak_r: f64,
    peak_release_coeff: f64,
}

impl TonewheelRotaryDsp {
    pub fn new(sample_rate: f32) -> Self {
        let sr = if sample_rate.is_finite() {
            f64::from(sample_rate).clamp(8_000.0, 384_000.0)
        } else {
            48_000.0
        };
        let params = DspOrganRotaryParams::default();
        let mut engine = Self {
            params,
            tonewheel_bank: TonewheelGeneratorBank::new(sr, params.tonewheel_model),
            scanner: ScannerVibratoUnit::new(sr),
            tube_preamp: TubePreampStage::new(sr),
            rotary: RotaryLeslieCabinet::new(sr),
            output_trim_smoother: ParamSmoother::new(1.0, 10.0, sr),
            output_peak_l: 0.0,
            output_peak_r: 0.0,
            peak_release_coeff: (-1.0 / (0.120 * sr)).exp(),
        };
        engine.update_params(&params);
        engine.reset();
        engine
    }

    pub fn reset(&mut self) {
        self.tonewheel_bank.reset();
        self.scanner.reset();
        self.tube_preamp.reset();
        self.rotary.reset();
        self.output_trim_smoother
            .reset(self.output_trim_smoother.target());
        self.output_peak_l = 0.0;
        self.output_peak_r = 0.0;
    }

    pub fn note_on(&mut self, midi_note: u8, velocity: f32) {
        self.tonewheel_bank.note_on(
            midi_note,
            velocity,
            self.params.percussion_enabled,
            self.params.percussion_third,
        );
    }

    pub fn note_off(&mut self, midi_note: u8) {
        self.tonewheel_bank.note_off(midi_note);
    }

    pub fn set_swell_pedal(&mut self, swell: f32) {
        let clean = sanitize_f32_range(swell, 0.0, 1.0, 1.0);
        self.params.swell_pedal = clean;
        self.tube_preamp.set_swell_pedal(clean);
    }

    pub fn set_rotary_speed(&mut self, speed: DspRotarySpeed) {
        self.params.rotary_speed = speed;
        self.rotary.set_speed(speed);
    }

    pub fn update_params(&mut self, params: &DspOrganRotaryParams) {
        let mut sanitized = *params;
        let mut i = 0;
        while i < sanitized.upper_drawbars.len() {
            sanitized.upper_drawbars[i] = sanitized.upper_drawbars[i].min(8);
            i += 1;
        }
        sanitized.key_click_level = sanitize_f32_range(params.key_click_level, 0.0, 1.0, 0.28);
        sanitized.tonewheel_leakage = sanitize_f32_range(params.tonewheel_leakage, 0.0, 1.0, 0.08);
        sanitized.tube_drive_db = sanitize_f32_range(params.tube_drive_db, 0.0, 24.0, 6.0);
        sanitized.swell_pedal = sanitize_f32_range(params.swell_pedal, 0.0, 1.0, 1.0);
        sanitized.output_trim_db = sanitize_f32_range(params.output_trim_db, -24.0, 18.0, 0.0);

        self.params = sanitized;
        self.tonewheel_bank.set_model(sanitized.tonewheel_model);
        self.scanner
            .set_mode(sanitized.scanner_mode, sanitized.scanner_enabled);
        self.tube_preamp.set_drive_db(sanitized.tube_drive_db);
        self.tube_preamp.set_swell_pedal(sanitized.swell_pedal);
        self.rotary.update_params(&sanitized);
        self.output_trim_smoother
            .set_target(db_to_linear(f64::from(sanitized.output_trim_db)));
    }

    pub fn process_block(
        &mut self,
        ext_in_l: &[f32],
        ext_in_r: &[f32],
        out_l: &mut [f32],
        out_r: &mut [f32],
    ) {
        let frames = out_l.len().min(out_r.len());

        let mut i = 0;
        while i < frames {
            let ext_l = if i < ext_in_l.len() {
                sanitize_sample_f64(ext_in_l[i])
            } else {
                0.0
            };
            let ext_r = if i < ext_in_r.len() {
                sanitize_sample_f64(ext_in_r[i])
            } else {
                0.0
            };

            let organ_raw = self.tonewheel_bank.process_sample(&self.params);
            let scanned = self.scanner.process_sample(organ_raw);
            let ext_mono = 0.5 * (ext_l + ext_r);
            let preamp_out = self.tube_preamp.process_sample(scanned + ext_mono);

            let dry_l = preamp_out + 0.5 * (ext_l - ext_r);
            let dry_r = preamp_out - 0.5 * (ext_l - ext_r);
            let (rot_l, rot_r) = self.rotary.process_sample(preamp_out, dry_l, dry_r);

            let trim = self.output_trim_smoother.next();
            let final_l = sanitize_output_f32(rot_l * trim);
            let final_r = sanitize_output_f32(rot_r * trim);
            out_l[i] = final_l;
            out_r[i] = final_r;

            let abs_l = f64::from(final_l.abs());
            let abs_r = f64::from(final_r.abs());
            self.output_peak_l = if abs_l > self.output_peak_l {
                abs_l
            } else {
                flush_denormal(self.output_peak_l * self.peak_release_coeff)
            };
            self.output_peak_r = if abs_r > self.output_peak_r {
                abs_r
            } else {
                flush_denormal(self.output_peak_r * self.peak_release_coeff)
            };
            i += 1;
        }
    }

    pub fn meter_snapshot(&self) -> OrganRotaryMeterSnapshot {
        OrganRotaryMeterSnapshot {
            harmonic_bar_levels: self.tonewheel_bank.harmonic_bar_levels(),
            horn_angle_rad: self.rotary.horn_angle_rad(),
            drum_angle_rad: self.rotary.drum_angle_rad(),
            horn_rpm: self.rotary.horn_rpm(),
            drum_rpm: self.rotary.drum_rpm(),
            tube_saturation_ratio: self.tube_preamp.saturation_ratio(),
            active_keys: self.tonewheel_bank.active_keys(),
            output_peak_l: self.output_peak_l.clamp(0.0, 4.0) as f32,
            output_peak_r: self.output_peak_r.clamp(0.0, 4.0) as f32,
        }
    }
}
