use std::collections::BTreeMap;

use unbound_daw_core::id::BusId;
use unbound_daw_core::model::{BusKind, BusTarget, GainDb, MixerBus, Pan, Project};
use unbound_daw_core::patch::{FiniteF64, NonEmptyString, ParamKey, ParamValue, PatchGraph};

use crate::{
    DspError, NODE_KIND_FX_COMPRESSOR, NODE_KIND_FX_PARAMETRIC_EQ, NODE_KIND_FX_REVERB,
    NODE_KIND_FX_STEREO_DELAY, NODE_KIND_OUTPUT,
};

use super::{allocate_bus, allocate_edge, allocate_node, make_audio_edge, make_node};

pub(super) fn add_synth_group_bus(project: &mut Project) -> Result<BusId, DspError> {
    let bus_id = allocate_bus(project)?;
    let eq_id = allocate_node(project)?;
    let comp_id = allocate_node(project)?;
    let out_id = allocate_node(project)?;
    let edge_a = allocate_edge(project)?;
    let edge_b = allocate_edge(project)?;

    let mut eq_params = BTreeMap::new();
    eq_params.insert(
        ParamKey::new("low_freq_hz")?,
        ParamValue::Float(FiniteF64::new(120.0)?),
    );
    eq_params.insert(
        ParamKey::new("low_gain_db")?,
        ParamValue::Float(FiniteF64::new(-2.0)?),
    );
    eq_params.insert(
        ParamKey::new("high_freq_hz")?,
        ParamValue::Float(FiniteF64::new(8_000.0)?),
    );
    eq_params.insert(
        ParamKey::new("high_gain_db")?,
        ParamValue::Float(FiniteF64::new(1.5)?),
    );

    let mut comp_params = BTreeMap::new();
    comp_params.insert(
        ParamKey::new("threshold_db")?,
        ParamValue::Float(FiniteF64::new(-16.0)?),
    );
    comp_params.insert(
        ParamKey::new("ratio")?,
        ParamValue::Float(FiniteF64::new(2.5)?),
    );
    comp_params.insert(
        ParamKey::new("attack_ms")?,
        ParamValue::Float(FiniteF64::new(15.0)?),
    );
    comp_params.insert(
        ParamKey::new("release_ms")?,
        ParamValue::Float(FiniteF64::new(140.0)?),
    );

    let mut graph = PatchGraph::new(make_node(out_id, NODE_KIND_OUTPUT, BTreeMap::new())?);
    graph.nodes.insert(
        eq_id,
        make_node(eq_id, NODE_KIND_FX_PARAMETRIC_EQ, eq_params)?,
    );
    graph.nodes.insert(
        comp_id,
        make_node(comp_id, NODE_KIND_FX_COMPRESSOR, comp_params)?,
    );
    graph
        .edges
        .insert(edge_a, make_audio_edge(edge_a, eq_id, comp_id)?);
    graph
        .edges
        .insert(edge_b, make_audio_edge(edge_b, comp_id, out_id)?);

    project.buses.insert(
        bus_id,
        MixerBus {
            id: bus_id,
            name: NonEmptyString::new("Synth Bus")?,
            kind: BusKind::Group,
            mute: false,
            solo: false,
            gain_db: GainDb::new(-2.0)?,
            pan: Pan::new(0.0)?,
            output_target: BusTarget::Master,
            fx_chain: graph,
            extra_fields: BTreeMap::new(),
        },
    );
    Ok(bus_id)
}

pub(super) fn add_reverb_return_bus(project: &mut Project) -> Result<BusId, DspError> {
    let bus_id = allocate_bus(project)?;
    let rev_id = allocate_node(project)?;
    let out_id = allocate_node(project)?;
    let edge_a = allocate_edge(project)?;

    let mut rev_params = BTreeMap::new();
    rev_params.insert(
        ParamKey::new("room_size")?,
        ParamValue::Float(FiniteF64::new(0.76)?),
    );
    rev_params.insert(
        ParamKey::new("damping")?,
        ParamValue::Float(FiniteF64::new(0.42)?),
    );
    rev_params.insert(
        ParamKey::new("pre_delay_ms")?,
        ParamValue::Float(FiniteF64::new(18.0)?),
    );
    rev_params.insert(
        ParamKey::new("width")?,
        ParamValue::Float(FiniteF64::new(0.9)?),
    );
    rev_params.insert(
        ParamKey::new("mix")?,
        ParamValue::Float(FiniteF64::new(1.0)?),
    );

    let mut graph = PatchGraph::new(make_node(out_id, NODE_KIND_OUTPUT, BTreeMap::new())?);
    graph
        .nodes
        .insert(rev_id, make_node(rev_id, NODE_KIND_FX_REVERB, rev_params)?);
    graph
        .edges
        .insert(edge_a, make_audio_edge(edge_a, rev_id, out_id)?);

    project.buses.insert(
        bus_id,
        MixerBus {
            id: bus_id,
            name: NonEmptyString::new("Reverb Return")?,
            kind: BusKind::Return,
            mute: false,
            solo: false,
            gain_db: GainDb::new(-8.0)?,
            pan: Pan::new(0.0)?,
            output_target: BusTarget::Master,
            fx_chain: graph,
            extra_fields: BTreeMap::new(),
        },
    );
    Ok(bus_id)
}

pub(super) fn add_delay_return_bus(project: &mut Project) -> Result<BusId, DspError> {
    let bus_id = allocate_bus(project)?;
    let delay_id = allocate_node(project)?;
    let out_id = allocate_node(project)?;
    let edge_a = allocate_edge(project)?;

    let mut delay_params = BTreeMap::new();
    delay_params.insert(
        ParamKey::new("delay_l_ms")?,
        ParamValue::Float(FiniteF64::new(250.0)?),
    );
    delay_params.insert(
        ParamKey::new("delay_r_ms")?,
        ParamValue::Float(FiniteF64::new(375.0)?),
    );
    delay_params.insert(
        ParamKey::new("feedback")?,
        ParamValue::Float(FiniteF64::new(0.32)?),
    );
    delay_params.insert(ParamKey::new("ping_pong")?, ParamValue::Bool(true));
    delay_params.insert(
        ParamKey::new("damping_hz")?,
        ParamValue::Float(FiniteF64::new(5_500.0)?),
    );
    delay_params.insert(
        ParamKey::new("mix")?,
        ParamValue::Float(FiniteF64::new(1.0)?),
    );

    let mut graph = PatchGraph::new(make_node(out_id, NODE_KIND_OUTPUT, BTreeMap::new())?);
    graph.nodes.insert(
        delay_id,
        make_node(delay_id, NODE_KIND_FX_STEREO_DELAY, delay_params)?,
    );
    graph
        .edges
        .insert(edge_a, make_audio_edge(edge_a, delay_id, out_id)?);

    project.buses.insert(
        bus_id,
        MixerBus {
            id: bus_id,
            name: NonEmptyString::new("Delay Return")?,
            kind: BusKind::Return,
            mute: false,
            solo: false,
            gain_db: GainDb::new(-10.0)?,
            pan: Pan::new(0.0)?,
            output_target: BusTarget::Master,
            fx_chain: graph,
            extra_fields: BTreeMap::new(),
        },
    );
    Ok(bus_id)
}

pub(super) fn build_master_fx(project: &mut Project) -> Result<PatchGraph, DspError> {
    let eq_id = allocate_node(project)?;
    let comp_id = allocate_node(project)?;
    let out_id = allocate_node(project)?;
    let edge_a = allocate_edge(project)?;
    let edge_b = allocate_edge(project)?;

    let mut eq_params = BTreeMap::new();
    eq_params.insert(
        ParamKey::new("low_freq_hz")?,
        ParamValue::Float(FiniteF64::new(80.0)?),
    );
    eq_params.insert(
        ParamKey::new("low_gain_db")?,
        ParamValue::Float(FiniteF64::new(0.5)?),
    );
    eq_params.insert(
        ParamKey::new("high_freq_hz")?,
        ParamValue::Float(FiniteF64::new(10_000.0)?),
    );
    eq_params.insert(
        ParamKey::new("high_gain_db")?,
        ParamValue::Float(FiniteF64::new(1.0)?),
    );

    let mut comp_params = BTreeMap::new();
    comp_params.insert(
        ParamKey::new("threshold_db")?,
        ParamValue::Float(FiniteF64::new(-12.0)?),
    );
    comp_params.insert(
        ParamKey::new("ratio")?,
        ParamValue::Float(FiniteF64::new(2.0)?),
    );
    comp_params.insert(
        ParamKey::new("attack_ms")?,
        ParamValue::Float(FiniteF64::new(15.0)?),
    );
    comp_params.insert(
        ParamKey::new("release_ms")?,
        ParamValue::Float(FiniteF64::new(120.0)?),
    );
    comp_params.insert(
        ParamKey::new("makeup_gain_db")?,
        ParamValue::Float(FiniteF64::new(0.0)?),
    );

    let mut graph = PatchGraph::new(make_node(out_id, NODE_KIND_OUTPUT, BTreeMap::new())?);
    graph.nodes.insert(
        eq_id,
        make_node(eq_id, NODE_KIND_FX_PARAMETRIC_EQ, eq_params)?,
    );
    graph.nodes.insert(
        comp_id,
        make_node(comp_id, NODE_KIND_FX_COMPRESSOR, comp_params)?,
    );
    graph
        .edges
        .insert(edge_a, make_audio_edge(edge_a, eq_id, comp_id)?);
    graph
        .edges
        .insert(edge_b, make_audio_edge(edge_b, comp_id, out_id)?);
    Ok(graph)
}
