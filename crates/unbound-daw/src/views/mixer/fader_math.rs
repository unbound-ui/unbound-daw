use serde_json::Value;
use unbound_daw_core::diff::DiffOverlaySnapshot;
use unbound_daw_core::id::TrackId;

use crate::views::mixer::{MIXER_FADER_MAX_DB, MIXER_FADER_MIN_DB};

pub fn fader_db_to_norm(gain_db: f64) -> f32 {
    if !gain_db.is_finite() || gain_db <= MIXER_FADER_MIN_DB {
        return 0.0;
    }
    let clamped = gain_db.clamp(MIXER_FADER_MIN_DB, MIXER_FADER_MAX_DB);
    if clamped >= 0.0 {
        let t = clamped / MIXER_FADER_MAX_DB;
        (0.78 + 0.22 * t) as f32
    } else if clamped >= -12.0 {
        let t = (clamped + 12.0) / 12.0;
        (0.50 + 0.28 * t) as f32
    } else if clamped >= -24.0 {
        let t = (clamped + 24.0) / 12.0;
        (0.28 + 0.22 * t) as f32
    } else {
        let t = (clamped - MIXER_FADER_MIN_DB) / (-24.0 - MIXER_FADER_MIN_DB);
        (0.28 * t) as f32
    }
}

pub fn fader_norm_to_db(norm: f32) -> f64 {
    if !norm.is_finite() || norm <= 0.0 {
        return MIXER_FADER_MIN_DB;
    }
    let n = f64::from(norm.clamp(0.0, 1.0));
    if n >= 0.78 {
        ((n - 0.78) / 0.22) * MIXER_FADER_MAX_DB
    } else if n >= 0.50 {
        -12.0 + ((n - 0.50) / 0.28) * 12.0
    } else if n >= 0.28 {
        -24.0 + ((n - 0.28) / 0.22) * 12.0
    } else {
        MIXER_FADER_MIN_DB + (n / 0.28) * (-24.0 - MIXER_FADER_MIN_DB)
    }
}

pub fn step_fader_db(current_db: f64, wheel_steps: f32, fine_shift: bool) -> f64 {
    let step = if fine_shift { 0.1 } else { 1.0 };
    let delta = if wheel_steps.is_finite() {
        f64::from(wheel_steps) * step
    } else {
        0.0
    };
    (current_db + delta).clamp(MIXER_FADER_MIN_DB, MIXER_FADER_MAX_DB)
}

pub fn step_pan(current_pan: f64, wheel_steps: f32, fine_shift: bool) -> f64 {
    let step = if fine_shift { 0.02 } else { 0.1 };
    let delta = if wheel_steps.is_finite() {
        f64::from(wheel_steps) * step
    } else {
        0.0
    };
    (current_pan + delta).clamp(-1.0, 1.0)
}

pub fn step_send_db(current_db: f64, wheel_steps: f32, fine_shift: bool) -> f64 {
    step_fader_db(current_db, wheel_steps, fine_shift)
}

pub fn clamp_wet_dry(value: f32) -> f32 {
    if !value.is_finite() {
        return 1.0;
    }
    value.clamp(0.0, 1.0)
}

pub fn step_wet_dry(current: f32, wheel_steps: f32, fine_shift: bool) -> f32 {
    let base = clamp_wet_dry(current);
    if !wheel_steps.is_finite() {
        return base;
    }
    let step = if fine_shift { 0.01 } else { 0.05 };
    (base + wheel_steps * step).clamp(0.0, 1.0)
}

pub fn wet_dry_to_percent(value: f32) -> u8 {
    (clamp_wet_dry(value) * 100.0).round() as u8
}

pub fn send_drag_delta_to_db(start_db: f64, delta_px: f32, travel_px: f32) -> f64 {
    if !delta_px.is_finite() || !travel_px.is_finite() || travel_px <= 1.0 {
        return start_db.clamp(MIXER_FADER_MIN_DB, MIXER_FADER_MAX_DB);
    }
    let start_norm = fader_db_to_norm(start_db);
    let next_norm = (start_norm + delta_px / travel_px).clamp(0.0, 1.0);
    fader_norm_to_db(next_norm)
}

pub fn format_gain_diff_badge(before_db: f64, after_db: f64) -> String {
    format!("{before_db:+.1} → {after_db:+.1} dB")
}

pub fn find_track_gain_diff(
    overlay: &DiffOverlaySnapshot,
    track_id: TrackId,
) -> Option<(f64, f64)> {
    let tid = track_id.get().to_string();
    for item in &overlay.param_overlays {
        if item.scope == "track" && item.entity_id == tid && item.path == "gain_db" {
            let before = item.before.as_ref().and_then(Value::as_f64)?;
            let after = item.after.as_ref().and_then(Value::as_f64)?;
            return Some((before, after));
        }
    }
    None
}
