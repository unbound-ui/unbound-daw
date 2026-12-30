use std::collections::{BTreeMap, BTreeSet};

use super::error::MidSideMatrixError;
use super::model::{
    AuditionSlot, MAX_BAND_COUNT, MAX_FREQ_HZ, MAX_GAIN_DB, MAX_PAN, MAX_PHASE_OFFSET_DEG,
    MAX_STEM_ROUTES, MAX_STEREO_WIDTH, MID_SIDE_BAND_MATRIX_SCHEMA_VERSION, MIN_FREQ_HZ,
    MIN_GAIN_DB, MIN_PAN, MIN_PHASE_OFFSET_DEG, MIN_STEREO_WIDTH, MatrixBandConfig,
    MidSideBandMatrixState, RouteDestination, StemLane, StemRouteRule,
};

#[must_use]
pub fn default_four_band_configs() -> Vec<MatrixBandConfig> {
    vec![
        MatrixBandConfig {
            band_id: 1,
            label: "超低频段".to_string(),
            low_hz: 20.0,
            high_hz: 120.0,
            mid_gain_db: 0.0,
            side_gain_db: 0.0,
            stereo_width: 0.0,
            mid_pan: 0.0,
            side_pan: 0.0,
            side_phase_deg: 0.0,
            side_phase_invert: false,
            mid_muted: false,
            side_muted: false,
            mid_solo: false,
            side_solo: false,
            enabled: true,
        },
        MatrixBandConfig {
            band_id: 2,
            label: "中低频段".to_string(),
            low_hz: 120.0,
            high_hz: 500.0,
            mid_gain_db: 0.0,
            side_gain_db: 0.0,
            stereo_width: 1.0,
            mid_pan: 0.0,
            side_pan: 0.0,
            side_phase_deg: 0.0,
            side_phase_invert: false,
            mid_muted: false,
            side_muted: false,
            mid_solo: false,
            side_solo: false,
            enabled: true,
        },
        MatrixBandConfig {
            band_id: 3,
            label: "中高频段".to_string(),
            low_hz: 500.0,
            high_hz: 4000.0,
            mid_gain_db: 0.0,
            side_gain_db: 0.0,
            stereo_width: 1.0,
            mid_pan: 0.0,
            side_pan: 0.0,
            side_phase_deg: 0.0,
            side_phase_invert: false,
            mid_muted: false,
            side_muted: false,
            mid_solo: false,
            side_solo: false,
            enabled: true,
        },
        MatrixBandConfig {
            band_id: 4,
            label: "空气频段".to_string(),
            low_hz: 4000.0,
            high_hz: 20_000.0,
            mid_gain_db: 0.0,
            side_gain_db: 0.0,
            stereo_width: 1.15,
            mid_pan: 0.0,
            side_pan: 0.0,
            side_phase_deg: 0.0,
            side_phase_invert: false,
            mid_muted: false,
            side_muted: false,
            mid_solo: false,
            side_solo: false,
            enabled: true,
        },
    ]
}

#[must_use]
pub fn default_stem_routes() -> Vec<StemRouteRule> {
    let mut routes = Vec::with_capacity(StemLane::ALL.len());
    for (idx, lane) in StemLane::ALL.iter().copied().enumerate() {
        routes.push(StemRouteRule {
            route_id: (idx as u32) + 1,
            source_lane: lane,
            band_id: None,
            destination: RouteDestination::Master,
            send_gain_db: 0.0,
            pan: 0.0,
            muted: false,
            solo: false,
            phase_invert: false,
            enabled: true,
        });
    }
    routes
}

#[must_use]
pub fn default_four_band_matrix(matrix_id: u64) -> MidSideBandMatrixState {
    let bands = default_four_band_configs();
    let routes = default_stem_routes();
    MidSideBandMatrixState {
        schema_version: MID_SIDE_BAND_MATRIX_SCHEMA_VERSION,
        matrix_id,
        active_slot: AuditionSlot::SlotA,
        slot_a_bands: bands.clone(),
        slot_b_bands: bands,
        slot_a_routes: routes.clone(),
        slot_b_routes: routes,
        undo_stack: Vec::new(),
        redo_stack: Vec::new(),
        next_snapshot_id: 1,
    }
}

fn check_gain_db(value: f32) -> Result<(), MidSideMatrixError> {
    if !value.is_finite() || !(MIN_GAIN_DB..=MAX_GAIN_DB).contains(&value) {
        return Err(MidSideMatrixError::InvalidGainDb {
            value_bits: value.to_bits(),
        });
    }
    Ok(())
}

fn check_pan(value: f32) -> Result<(), MidSideMatrixError> {
    if !value.is_finite() || !(MIN_PAN..=MAX_PAN).contains(&value) {
        return Err(MidSideMatrixError::InvalidPan {
            value_bits: value.to_bits(),
        });
    }
    Ok(())
}

fn check_width(value: f32) -> Result<(), MidSideMatrixError> {
    if !value.is_finite() || !(MIN_STEREO_WIDTH..=MAX_STEREO_WIDTH).contains(&value) {
        return Err(MidSideMatrixError::InvalidStereoWidth {
            value_bits: value.to_bits(),
        });
    }
    Ok(())
}

fn check_phase_deg(value: f32) -> Result<(), MidSideMatrixError> {
    if !value.is_finite() || !(MIN_PHASE_OFFSET_DEG..=MAX_PHASE_OFFSET_DEG).contains(&value) {
        return Err(MidSideMatrixError::InvalidPhaseOffset {
            value_bits: value.to_bits(),
        });
    }
    Ok(())
}

pub fn validate_band_config(band: &MatrixBandConfig) -> Result<(), MidSideMatrixError> {
    if band.label.trim().is_empty() {
        return Err(MidSideMatrixError::EmptyLabel);
    }
    if !band.low_hz.is_finite()
        || !band.high_hz.is_finite()
        || band.low_hz < MIN_FREQ_HZ
        || band.high_hz > MAX_FREQ_HZ
        || band.low_hz >= band.high_hz
    {
        return Err(MidSideMatrixError::InvalidBandFrequencyRange {
            band_id: band.band_id,
        });
    }
    check_gain_db(band.mid_gain_db)?;
    check_gain_db(band.side_gain_db)?;
    check_width(band.stereo_width)?;
    check_pan(band.mid_pan)?;
    check_pan(band.side_pan)?;
    check_phase_deg(band.side_phase_deg)?;
    Ok(())
}

pub fn validate_bands(bands: &[MatrixBandConfig]) -> Result<(), MidSideMatrixError> {
    if bands.is_empty() {
        return Err(MidSideMatrixError::EmptyBandSet);
    }
    if bands.len() > MAX_BAND_COUNT {
        return Err(MidSideMatrixError::TooManyBands(bands.len()));
    }
    let mut seen = BTreeSet::new();
    let mut prev: Option<(u32, f32)> = None;
    for band in bands {
        validate_band_config(band)?;
        if !seen.insert(band.band_id) {
            return Err(MidSideMatrixError::DuplicateBandId(band.band_id));
        }
        if let Some((prev_id, prev_high)) = prev
            && band.low_hz < prev_high
        {
            return Err(MidSideMatrixError::OverlappingBandRange {
                prev_id,
                next_id: band.band_id,
            });
        }
        prev = Some((band.band_id, band.high_hz));
    }
    Ok(())
}

pub fn validate_route_rule(
    rule: &StemRouteRule,
    valid_band_ids: &BTreeSet<u32>,
) -> Result<(), MidSideMatrixError> {
    if let Some(band_id) = rule.band_id
        && !valid_band_ids.contains(&band_id)
    {
        return Err(MidSideMatrixError::BandNotFound(band_id));
    }
    check_gain_db(rule.send_gain_db)?;
    check_pan(rule.pan)?;
    Ok(())
}

pub fn validate_routes(
    routes: &[StemRouteRule],
    bands: &[MatrixBandConfig],
) -> Result<(), MidSideMatrixError> {
    if routes.len() > MAX_STEM_ROUTES {
        return Err(MidSideMatrixError::TooManyRoutes(routes.len()));
    }
    let valid_band_ids: BTreeSet<u32> = bands.iter().map(|b| b.band_id).collect();
    let mut seen_routes = BTreeSet::new();
    for rule in routes {
        if !seen_routes.insert(rule.route_id) {
            return Err(MidSideMatrixError::DuplicateRouteId(rule.route_id));
        }
        validate_route_rule(rule, &valid_band_ids)?;
    }
    Ok(())
}

pub fn validate_matrix_state(state: &MidSideBandMatrixState) -> Result<(), MidSideMatrixError> {
    if state.schema_version != MID_SIDE_BAND_MATRIX_SCHEMA_VERSION {
        return Err(MidSideMatrixError::UnsupportedSchemaVersion(
            state.schema_version,
        ));
    }
    validate_bands(&state.slot_a_bands)?;
    validate_bands(&state.slot_b_bands)?;
    validate_routes(&state.slot_a_routes, &state.slot_a_bands)?;
    validate_routes(&state.slot_b_routes, &state.slot_b_bands)?;
    Ok(())
}

#[must_use]
pub fn db_to_linear(gain_db: f32) -> f32 {
    if !gain_db.is_finite() {
        return 0.0;
    }
    if gain_db <= MIN_GAIN_DB {
        return 0.0;
    }
    let clamped = gain_db.min(MAX_GAIN_DB);
    10.0_f32.powf(clamped / 20.0)
}

#[must_use]
pub fn encode_ms(left: f32, right: f32) -> (f32, f32) {
    let l = sanitize_sample(left);
    let r = sanitize_sample(right);
    (0.5 * (l + r), 0.5 * (l - r))
}

#[must_use]
pub fn decode_ms(mid: f32, side: f32) -> (f32, f32) {
    let m = sanitize_sample(mid);
    let s = sanitize_sample(side);
    (m + s, m - s)
}

#[must_use]
pub fn sanitize_sample(value: f32) -> f32 {
    if !value.is_finite() || value.abs() < 1.0e-20 {
        0.0
    } else {
        value
    }
}

#[must_use]
pub fn any_band_solo_active(bands: &[MatrixBandConfig]) -> bool {
    bands
        .iter()
        .any(|b| b.enabled && (b.mid_solo || b.side_solo))
}

#[must_use]
pub fn band_effective_gains(bands: &[MatrixBandConfig], band_id: u32) -> Option<(f32, f32)> {
    let solo_active = any_band_solo_active(bands);
    let band = bands.iter().find(|b| b.band_id == band_id)?;
    if !band.enabled {
        return Some((0.0, 0.0));
    }
    let mid_gain = if band.mid_muted || (solo_active && !band.mid_solo) {
        0.0
    } else {
        db_to_linear(band.mid_gain_db)
    };
    let side_gain = if band.side_muted || (solo_active && !band.side_solo) {
        0.0
    } else {
        let sign = if band.side_phase_invert { -1.0 } else { 1.0 };
        sign * db_to_linear(band.side_gain_db)
            * band.stereo_width.clamp(MIN_STEREO_WIDTH, MAX_STEREO_WIDTH)
    };
    Some((mid_gain, side_gain))
}

#[must_use]
pub fn route_effective_gain(routes: &[StemRouteRule], route_id: u32) -> Option<f32> {
    let solo_active = routes.iter().any(|r| r.enabled && r.solo);
    let rule = routes.iter().find(|r| r.route_id == route_id)?;
    if !rule.enabled || rule.muted || (solo_active && !rule.solo) {
        return Some(0.0);
    }
    let sign = if rule.phase_invert { -1.0 } else { 1.0 };
    Some(sign * db_to_linear(rule.send_gain_db))
}

#[must_use]
pub fn active_bands(state: &MidSideBandMatrixState) -> &[MatrixBandConfig] {
    match state.active_slot {
        AuditionSlot::SlotB => &state.slot_b_bands,
        AuditionSlot::BypassDry | AuditionSlot::SlotA => &state.slot_a_bands,
    }
}

#[must_use]
pub fn active_routes(state: &MidSideBandMatrixState) -> &[StemRouteRule] {
    match state.active_slot {
        AuditionSlot::SlotB => &state.slot_b_routes,
        AuditionSlot::BypassDry | AuditionSlot::SlotA => &state.slot_a_routes,
    }
}

#[must_use]
pub fn route_matrix_for_lane(
    state: &MidSideBandMatrixState,
    lane: StemLane,
) -> Vec<(RouteDestination, f32)> {
    if state.active_slot == AuditionSlot::BypassDry {
        return vec![(RouteDestination::Master, 1.0)];
    }
    let routes = active_routes(state);
    let solo_active = routes.iter().any(|r| r.enabled && r.solo);
    let mut totals: BTreeMap<RouteDestination, f32> = BTreeMap::new();
    for rule in routes {
        if rule.source_lane != lane || !rule.enabled {
            continue;
        }
        let gain = if rule.muted || (solo_active && !rule.solo) {
            0.0
        } else {
            let sign = if rule.phase_invert { -1.0 } else { 1.0 };
            sign * db_to_linear(rule.send_gain_db)
        };
        let entry = totals.entry(rule.destination).or_insert(0.0);
        *entry += gain;
    }
    totals.into_iter().collect()
}

#[must_use]
pub fn process_band_ms_sample(
    bands: &[MatrixBandConfig],
    band_id: u32,
    left: f32,
    right: f32,
) -> (f32, f32) {
    let Some((mid_gain, side_gain)) = band_effective_gains(bands, band_id) else {
        return (0.0, 0.0);
    };
    let (mid, side) = encode_ms(left, right);
    decode_ms(mid * mid_gain, side * side_gain)
}

#[must_use]
pub fn fnv1a_64_bytes(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    hash
}

pub fn canonical_state_digest_bytes(
    state: &MidSideBandMatrixState,
) -> Result<Vec<u8>, MidSideMatrixError> {
    validate_matrix_state(state)?;
    let mut out = Vec::new();
    out.extend_from_slice(&state.schema_version.to_le_bytes());
    out.extend_from_slice(&state.matrix_id.to_le_bytes());
    out.push(state.active_slot.code());
    encode_bands_digest(&mut out, &state.slot_a_bands);
    encode_bands_digest(&mut out, &state.slot_b_bands);
    encode_routes_digest(&mut out, &state.slot_a_routes);
    encode_routes_digest(&mut out, &state.slot_b_routes);
    Ok(out)
}

fn encode_bands_digest(out: &mut Vec<u8>, bands: &[MatrixBandConfig]) {
    out.extend_from_slice(&(bands.len() as u32).to_le_bytes());
    for band in bands {
        out.extend_from_slice(&band.band_id.to_le_bytes());
        out.extend_from_slice(&(band.label.len() as u32).to_le_bytes());
        out.extend_from_slice(band.label.as_bytes());
        out.extend_from_slice(&band.low_hz.to_bits().to_le_bytes());
        out.extend_from_slice(&band.high_hz.to_bits().to_le_bytes());
        out.extend_from_slice(&band.mid_gain_db.to_bits().to_le_bytes());
        out.extend_from_slice(&band.side_gain_db.to_bits().to_le_bytes());
        out.extend_from_slice(&band.stereo_width.to_bits().to_le_bytes());
        out.extend_from_slice(&band.mid_pan.to_bits().to_le_bytes());
        out.extend_from_slice(&band.side_pan.to_bits().to_le_bytes());
        out.extend_from_slice(&band.side_phase_deg.to_bits().to_le_bytes());
        out.push(u8::from(band.side_phase_invert));
        out.push(u8::from(band.mid_muted));
        out.push(u8::from(band.side_muted));
        out.push(u8::from(band.mid_solo));
        out.push(u8::from(band.side_solo));
        out.push(u8::from(band.enabled));
    }
}

fn encode_routes_digest(out: &mut Vec<u8>, routes: &[StemRouteRule]) {
    out.extend_from_slice(&(routes.len() as u32).to_le_bytes());
    for rule in routes {
        out.extend_from_slice(&rule.route_id.to_le_bytes());
        out.push(rule.source_lane.code());
        match rule.band_id {
            Some(id) => {
                out.push(1);
                out.extend_from_slice(&id.to_le_bytes());
            }
            None => out.push(0),
        }
        match rule.destination {
            RouteDestination::Master => out.push(0),
            RouteDestination::SubBus(idx) => {
                out.push(1);
                out.extend_from_slice(&idx.to_le_bytes());
            }
            RouteDestination::DirectStemOut(idx) => {
                out.push(2);
                out.extend_from_slice(&idx.to_le_bytes());
            }
            RouteDestination::SidechainSend(idx) => {
                out.push(3);
                out.extend_from_slice(&idx.to_le_bytes());
            }
        }
        out.extend_from_slice(&rule.send_gain_db.to_bits().to_le_bytes());
        out.extend_from_slice(&rule.pan.to_bits().to_le_bytes());
        out.push(u8::from(rule.muted));
        out.push(u8::from(rule.solo));
        out.push(u8::from(rule.phase_invert));
        out.push(u8::from(rule.enabled));
    }
}

pub fn compute_state_fnv1a64(state: &MidSideBandMatrixState) -> Result<u64, MidSideMatrixError> {
    let bytes = canonical_state_digest_bytes(state)?;
    Ok(fnv1a_64_bytes(&bytes))
}
