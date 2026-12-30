use super::{EPNO_PLANNER_KEY_COUNT, KeyModalSpec, PlannerEpnoModel};

const MIDI_MIN: u8 = 21;
const MIDI_A4: f64 = 69.0;
const A4_HZ: f64 = 440.0;
const MIN_TUNING_CENTS: f32 = -1200.0;
const MAX_TUNING_CENTS: f32 = 1200.0;

fn sanitize_tuning_cents(value: f32) -> f32 {
    if value.is_finite() {
        value.clamp(MIN_TUNING_CENTS, MAX_TUNING_CENTS)
    } else {
        0.0
    }
}

fn railsback_cents_for_model(model: PlannerEpnoModel, midi_note: u8) -> f64 {
    let scale = match model {
        PlannerEpnoModel::Stage1973Tine => 1.0,
        PlannerEpnoModel::MarkI1978Bark => 1.08,
        PlannerEpnoModel::Reed200AClassic => 0.85,
        PlannerEpnoModel::ClavinetD6Funk => 0.95,
    };
    let delta = f64::from(midi_note) - MIDI_A4;
    if delta == 0.0 {
        return 0.0;
    }
    let base = if delta < 0.0 {
        let u = (-delta) / 48.0;
        -12.0 * (0.35 * u + 0.65 * u * u * u)
    } else {
        let u = delta / 39.0;
        15.0 * (0.30 * u + 0.70 * u * u * u)
    };
    base * scale
}

fn model_modal_params(model: PlannerEpnoModel, pos: f64) -> (f32, f32, f32) {
    match model {
        PlannerEpnoModel::Stage1973Tine => {
            let bell_ratio = 6.27 + 0.73 * pos;
            let fund_decay = 6.5 * (0.70_f64 / 6.5).powf(pos);
            let bell_decay = 0.35 * (0.06_f64 / 0.35).powf(pos);
            (bell_ratio as f32, fund_decay as f32, bell_decay as f32)
        }
        PlannerEpnoModel::MarkI1978Bark => {
            let bell_ratio = 6.55 + 0.75 * pos;
            let fund_decay = 5.6 * (0.62_f64 / 5.6).powf(pos);
            let bell_decay = 0.30 * (0.055_f64 / 0.30).powf(pos);
            (bell_ratio as f32, fund_decay as f32, bell_decay as f32)
        }
        PlannerEpnoModel::Reed200AClassic => {
            let bell_ratio = 5.40 + 0.60 * pos;
            let fund_decay = 3.8 * (0.45_f64 / 3.8).powf(pos);
            let bell_decay = 0.24 * (0.045_f64 / 0.24).powf(pos);
            (bell_ratio as f32, fund_decay as f32, bell_decay as f32)
        }
        PlannerEpnoModel::ClavinetD6Funk => {
            let bell_ratio = 3.00 + 0.60 * pos;
            let fund_decay = 2.4 * (0.28_f64 / 2.4).powf(pos);
            let bell_decay = 0.28 * (0.065_f64 / 0.28).powf(pos);
            (bell_ratio as f32, fund_decay as f32, bell_decay as f32)
        }
    }
}

pub fn build_key_modal_table(
    model: PlannerEpnoModel,
    tuning_cents: f32,
) -> [KeyModalSpec; EPNO_PLANNER_KEY_COUNT] {
    let tuned_cents = f64::from(sanitize_tuning_cents(tuning_cents));
    let mut table = [KeyModalSpec {
        midi_note: MIDI_MIN,
        fundamental_hz: A4_HZ as f32,
        bell_ratio: 6.27,
        fundamental_decay_sec: 1.0,
        bell_decay_sec: 0.1,
        railsback_cents: 0.0,
    }; EPNO_PLANNER_KEY_COUNT];
    let denom = (EPNO_PLANNER_KEY_COUNT - 1) as f64;
    for (i, slot) in table.iter_mut().enumerate() {
        let midi_note = MIDI_MIN + i as u8;
        let pos = (i as f64) / denom;
        let railsback_cents = railsback_cents_for_model(model, midi_note);
        let semitones = (f64::from(midi_note) - MIDI_A4) / 12.0;
        let detune_octaves = (tuned_cents + railsback_cents) / 1200.0;
        let fundamental_hz = A4_HZ * 2.0_f64.powf(semitones + detune_octaves);
        let (bell_ratio, fundamental_decay_sec, bell_decay_sec) = model_modal_params(model, pos);
        *slot = KeyModalSpec {
            midi_note,
            fundamental_hz: if fundamental_hz.is_finite() {
                fundamental_hz as f32
            } else {
                A4_HZ as f32
            },
            bell_ratio,
            fundamental_decay_sec,
            bell_decay_sec,
            railsback_cents: railsback_cents as f32,
        };
    }
    table
}
