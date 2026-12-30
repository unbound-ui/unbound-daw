use crate::tape_console_dsp::{
    ConsoleTopology, MAX_BIAS_TRIM_DB, MAX_HEAD_GAP_UM, MIN_BIAS_TRIM_DB, MIN_HEAD_GAP_UM,
    TapeConsoleStudioProcessor, TapeEqStandard, TapeFormula, TapeSpeedIps,
};

const fn fnv1a_64_const(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mut idx = 0usize;
    while idx < bytes.len() {
        hash ^= bytes[idx] as u64;
        hash = hash.wrapping_mul(0x0100_0000_01b3);
        idx += 1;
    }
    hash
}

const HASH_FORMULA: u64 = fnv1a_64_const(b"formula");
const HASH_SPEED: u64 = fnv1a_64_const(b"speed");
const HASH_EQ_STANDARD: u64 = fnv1a_64_const(b"eq_standard");
const HASH_TOPOLOGY: u64 = fnv1a_64_const(b"topology");
const HASH_INPUT_DRIVE_DB: u64 = fnv1a_64_const(b"input_drive_db");
const HASH_DRIVE_DB: u64 = fnv1a_64_const(b"drive_db");
const HASH_OUTPUT_TRIM_DB: u64 = fnv1a_64_const(b"output_trim_db");
const HASH_BIAS_TRIM_DB: u64 = fnv1a_64_const(b"bias_trim_db");
const HASH_HEAD_GAP_UM: u64 = fnv1a_64_const(b"head_gap_um");
const HASH_HEAD_BUMP_AMOUNT: u64 = fnv1a_64_const(b"head_bump_amount");
const HASH_WOW_DEPTH: u64 = fnv1a_64_const(b"wow_depth");
const HASH_FLUTTER_DEPTH: u64 = fnv1a_64_const(b"flutter_depth");
const HASH_NOISE_AMOUNT: u64 = fnv1a_64_const(b"noise_amount");
const HASH_CONSOLE_DRIVE_DB: u64 = fnv1a_64_const(b"console_drive_db");
const HASH_CROSSTALK_AMOUNT: u64 = fnv1a_64_const(b"crosstalk_amount");
const HASH_MIX: u64 = fnv1a_64_const(b"mix");
const HASH_DRY_WET: u64 = fnv1a_64_const(b"dry_wet");
const HASH_BYPASS: u64 = fnv1a_64_const(b"bypass");

fn formula_from_index(index: u16) -> TapeFormula {
    match index {
        0 => TapeFormula::Formula456,
        1 => TapeFormula::Formula900,
        2 => TapeFormula::FormulaGp9,
        _ => TapeFormula::Formula250,
    }
}

fn speed_from_index(index: u16) -> TapeSpeedIps {
    match index {
        0 => TapeSpeedIps::Ips7_5,
        1 => TapeSpeedIps::Ips15,
        _ => TapeSpeedIps::Ips30,
    }
}

fn eq_standard_from_index(index: u16) -> TapeEqStandard {
    match index {
        0 => TapeEqStandard::Nab,
        1 => TapeEqStandard::Ccir,
        _ => TapeEqStandard::Aes,
    }
}

fn topology_from_index(index: u16) -> ConsoleTopology {
    match index {
        0 => ConsoleTopology::BritishVca,
        1 => ConsoleTopology::AmericanDiscrete,
        _ => ConsoleTopology::TubeBus,
    }
}

pub(crate) fn tape_console_set_float(
    node: &mut TapeConsoleStudioProcessor,
    param_hash: u64,
    value: f64,
) -> bool {
    if !value.is_finite() {
        return false;
    }
    match param_hash {
        HASH_FORMULA => {
            node.set_formula(formula_from_index(value.round().clamp(0.0, 3.0) as u16));
            true
        }
        HASH_SPEED => {
            node.set_speed(speed_from_index(value.round().clamp(0.0, 2.0) as u16));
            true
        }
        HASH_EQ_STANDARD => {
            node.set_eq_standard(eq_standard_from_index(value.round().clamp(0.0, 2.0) as u16));
            true
        }
        HASH_TOPOLOGY => {
            node.set_topology(topology_from_index(value.round().clamp(0.0, 2.0) as u16));
            true
        }
        HASH_INPUT_DRIVE_DB | HASH_DRIVE_DB => {
            node.set_input_drive_db(value.clamp(-12.0, 24.0));
            true
        }
        HASH_OUTPUT_TRIM_DB => {
            node.set_output_trim_db(value.clamp(-24.0, 12.0));
            true
        }
        HASH_BIAS_TRIM_DB => {
            node.set_bias_trim_db(value.clamp(MIN_BIAS_TRIM_DB, MAX_BIAS_TRIM_DB));
            true
        }
        HASH_HEAD_GAP_UM => {
            node.set_head_gap_um(value.clamp(MIN_HEAD_GAP_UM, MAX_HEAD_GAP_UM));
            true
        }
        HASH_HEAD_BUMP_AMOUNT => {
            node.set_head_bump_amount(value.clamp(0.0, 2.0));
            true
        }
        HASH_WOW_DEPTH => {
            let flutter = node.config().flutter_depth;
            node.set_wow_flutter(value.clamp(0.0, 1.0), flutter);
            true
        }
        HASH_FLUTTER_DEPTH => {
            let wow = node.config().wow_depth;
            node.set_wow_flutter(wow, value.clamp(0.0, 1.0));
            true
        }
        HASH_NOISE_AMOUNT => {
            node.set_noise_amount(value.clamp(0.0, 1.0));
            true
        }
        HASH_CONSOLE_DRIVE_DB => {
            node.set_console_drive_db(value.clamp(-12.0, 18.0));
            true
        }
        HASH_CROSSTALK_AMOUNT => {
            node.set_crosstalk_amount(value.clamp(0.0, 1.0));
            true
        }
        HASH_MIX | HASH_DRY_WET => {
            node.set_dry_wet_mix(value.clamp(0.0, 1.0));
            true
        }
        HASH_BYPASS => {
            node.set_bypass(value >= 0.5);
            true
        }
        _ => false,
    }
}

pub(crate) fn tape_console_set_enum(
    node: &mut TapeConsoleStudioProcessor,
    param_hash: u64,
    index: u16,
) -> bool {
    match param_hash {
        HASH_FORMULA => {
            node.set_formula(formula_from_index(index));
            true
        }
        HASH_SPEED => {
            node.set_speed(speed_from_index(index));
            true
        }
        HASH_EQ_STANDARD => {
            node.set_eq_standard(eq_standard_from_index(index));
            true
        }
        HASH_TOPOLOGY => {
            node.set_topology(topology_from_index(index));
            true
        }
        _ => false,
    }
}
