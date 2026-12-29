use crate::patch::NonEmptyString;

use super::types::{
    GrooveGrid, GrooveId, GroovePoint, GroovePoolState, GrooveSourceKind, GrooveTemplate,
};

pub const FACTORY_GROOVE_COUNT: usize = 12;

pub fn factory_groove_presets() -> Vec<GrooveTemplate> {
    vec![
        build_mpc_16_swing("mpc_16_swing_54", "MPC 16th Swing 54%", 54),
        build_mpc_16_swing("mpc_16_swing_58", "MPC 16th Swing 58%", 58),
        build_mpc_16_swing("mpc_16_swing_62", "MPC 16th Swing 62%", 62),
        build_mpc_16_swing("mpc_16_swing_66", "MPC 16th Swing 66%", 66),
        build_mpc_16_swing("mpc_16_swing_71", "MPC 16th Swing 71%", 71),
        build_mpc_8_swing("mpc_8_swing_58", "MPC 8th Swing 58%", 58),
        build_mpc_8_swing("mpc_8_swing_66", "MPC 8th Swing 66%", 66),
        build_triplet_16t_shuffle(),
        build_sp1200_16(),
        build_tr808_16(),
        build_tr909_16(),
        build_linndrum_16(),
    ]
}

pub fn factory_groove_by_id(id: &str) -> Option<GrooveTemplate> {
    factory_groove_presets()
        .into_iter()
        .find(|template| template.id.as_str() == id)
}

pub fn groove_pool_with_factory() -> GroovePoolState {
    let mut state = GroovePoolState::default();
    for template in factory_groove_presets() {
        state.templates.insert(template.id.clone(), template);
    }
    state
}

fn build_mpc_16_swing(id: &str, name: &str, swing_percent: u32) -> GrooveTemplate {
    let pair_ticks = (GrooveGrid::Sixteenth.step_ticks() * 2) as f64;
    let offbeat_offset = (((f64::from(swing_percent) - 50.0) / 100.0) * pair_ticks).round() as i64;
    let accent_vel = [
        1.10, 0.84, 0.96, 0.86, 1.08, 0.84, 0.96, 0.88, 1.06, 0.84, 0.96, 0.86, 1.08, 0.85, 0.98,
        0.90,
    ];
    let points = (0..16)
        .map(|step| {
            let offset = if step % 2 == 1 { offbeat_offset } else { 0 };
            let dur = if step % 2 == 1 { 0.94 } else { 1.0 };
            GroovePoint::new(offset, accent_vel[step], dur)
        })
        .collect();
    make_factory_template(id, name, GrooveGrid::Sixteenth, points)
}

fn build_mpc_8_swing(id: &str, name: &str, swing_percent: u32) -> GrooveTemplate {
    let pair_ticks = (GrooveGrid::Eighth.step_ticks() * 2) as f64;
    let offbeat_offset = (((f64::from(swing_percent) - 50.0) / 100.0) * pair_ticks).round() as i64;
    let accent_vel = [1.10, 0.88, 1.04, 0.90, 1.08, 0.88, 1.04, 0.92];
    let points = (0..8)
        .map(|step| {
            let offset = if step % 2 == 1 { offbeat_offset } else { 0 };
            let dur = if step % 2 == 1 { 0.92 } else { 1.02 };
            GroovePoint::new(offset, accent_vel[step], dur)
        })
        .collect();
    make_factory_template(id, name, GrooveGrid::Eighth, points)
}

fn build_triplet_16t_shuffle() -> GrooveTemplate {
    let offsets = [
        0, 8, -4, 0, 10, -2, 0, 8, -4, 2, 12, -2, 0, 8, -4, 0, 10, -2, 0, 8, -4, 2, 12, -2,
    ];
    let vels = [
        1.12, 0.78, 0.94, 1.02, 0.76, 0.92, 1.08, 0.80, 0.96, 1.00, 0.78, 0.94, 1.10, 0.78, 0.94,
        1.02, 0.76, 0.92, 1.08, 0.80, 0.96, 1.00, 0.80, 0.96,
    ];
    let durs = [
        1.04, 0.88, 0.96, 1.00, 0.88, 0.96, 1.04, 0.88, 0.96, 1.00, 0.88, 0.96, 1.04, 0.88, 0.96,
        1.00, 0.88, 0.96, 1.04, 0.88, 0.96, 1.00, 0.88, 0.96,
    ];
    let points = (0..24)
        .map(|step| GroovePoint::new(offsets[step], vels[step], durs[step]))
        .collect();
    make_factory_template(
        "triplet_16t_shuffle",
        "16th Triplet Shuffle",
        GrooveGrid::SixteenthTriplet,
        points,
    )
}

fn build_sp1200_16() -> GrooveTemplate {
    let offsets = [0, 34, -3, 38, 2, 36, -2, 40, 0, 34, -4, 39, 3, 35, -2, 42];
    let vels = [
        1.16, 0.78, 0.95, 0.84, 1.14, 0.76, 0.94, 0.86, 1.12, 0.78, 0.96, 0.84, 1.15, 0.77, 0.95,
        0.88,
    ];
    let durs = [
        0.98, 0.90, 0.96, 0.90, 0.98, 0.90, 0.96, 0.92, 0.98, 0.90, 0.96, 0.90, 0.98, 0.90, 0.96,
        0.92,
    ];
    let points = (0..16)
        .map(|step| GroovePoint::new(offsets[step], vels[step], durs[step]))
        .collect();
    make_factory_template(
        "vintage_sp1200_16",
        "SP-1200 Crunch 16th",
        GrooveGrid::Sixteenth,
        points,
    )
}

fn build_tr808_16() -> GrooveTemplate {
    let offsets = [0, 12, -2, 16, 1, 14, -1, 18, 0, 13, -2, 17, 2, 14, -1, 19];
    let vels = [
        1.14, 0.82, 0.98, 0.85, 1.10, 0.80, 1.00, 0.88, 1.12, 0.82, 0.98, 0.86, 1.10, 0.81, 1.02,
        0.90,
    ];
    let durs = [
        1.00, 0.95, 0.98, 0.95, 1.00, 0.95, 0.98, 0.95, 1.00, 0.95, 0.98, 0.95, 1.00, 0.95, 0.98,
        0.95,
    ];
    let points = (0..16)
        .map(|step| GroovePoint::new(offsets[step], vels[step], durs[step]))
        .collect();
    make_factory_template(
        "vintage_tr808_16",
        "TR-808 Electro 16th",
        GrooveGrid::Sixteenth,
        points,
    )
}

fn build_tr909_16() -> GrooveTemplate {
    let offsets = [0, 22, 4, 24, -1, 21, 5, 25, 0, 22, 4, 24, -1, 22, 6, 26];
    let vels = [
        1.12, 0.84, 1.06, 0.86, 1.10, 0.84, 1.06, 0.88, 1.12, 0.84, 1.06, 0.86, 1.10, 0.85, 1.08,
        0.90,
    ];
    let durs = [
        1.00, 0.92, 1.02, 0.92, 1.00, 0.92, 1.02, 0.92, 1.00, 0.92, 1.02, 0.92, 1.00, 0.92, 1.02,
        0.92,
    ];
    let points = (0..16)
        .map(|step| GroovePoint::new(offsets[step], vels[step], durs[step]))
        .collect();
    make_factory_template(
        "vintage_tr909_16",
        "TR-909 House 16th",
        GrooveGrid::Sixteenth,
        points,
    )
}

fn build_linndrum_16() -> GrooveTemplate {
    let offsets = [0, 24, -2, 26, 2, 24, -1, 27, 0, 24, -2, 26, 2, 25, -1, 28];
    let vels = [
        1.10, 0.85, 0.96, 0.86, 1.16, 0.84, 0.95, 0.88, 1.08, 0.85, 0.96, 0.86, 1.16, 0.84, 0.96,
        0.90,
    ];
    let durs = [
        1.00, 0.94, 0.98, 0.94, 1.00, 0.94, 0.98, 0.94, 1.00, 0.94, 0.98, 0.94, 1.00, 0.94, 0.98,
        0.94,
    ];
    let points = (0..16)
        .map(|step| GroovePoint::new(offsets[step], vels[step], durs[step]))
        .collect();
    make_factory_template(
        "vintage_linndrum_16",
        "LinnDrum Pop 16th",
        GrooveGrid::Sixteenth,
        points,
    )
}

fn make_factory_template(
    id: &str,
    name: &str,
    grid: GrooveGrid,
    points: Vec<GroovePoint>,
) -> GrooveTemplate {
    let groove_id = match GrooveId::new(id) {
        Ok(valid) => valid,
        Err(_) => unreachable!(),
    };
    let display_name = match NonEmptyString::new(name) {
        Ok(valid) => valid,
        Err(_) => unreachable!(),
    };
    GrooveTemplate {
        id: groove_id,
        name: display_name,
        grid,
        source: GrooveSourceKind::Factory,
        points,
    }
}
