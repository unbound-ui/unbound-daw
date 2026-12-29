use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use unbound_daw_core::freeze::TrackFreezeState;
use unbound_daw_core::id::NoteId;
use unbound_daw_core::midi_record::TrackRecordArm;
use unbound_daw_core::model::{
    BusTarget, GainDb, MidiClip, MidiNote, MidiPitch, MidiVelocity, Pan, Project, Track,
};
use unbound_daw_core::patch::{
    NodeKindId, NonEmptyString, PatchEdge, PatchGraph, PatchNode, PortName, PortRef,
};
use unbound_daw_core::timebase::{
    BeatUnit, BpmMilli, PPQ, Tick, TickDuration, TickRange, TimeSignature, Timebase,
};
use unbound_daw_dsp::{
    DspNodeRegistry, NODE_KIND_DRUM_KIT, NODE_KIND_OUTPUT, NODE_KIND_SYNTH_BASS,
    NODE_KIND_SYNTH_LEAD, NODE_KIND_SYNTH_PAD, NODE_KIND_SYNTH_PLUCK, PORT_AUDIO_IN,
    PORT_AUDIO_OUT,
};

use crate::views::welcome_hub::types::WelcomeHubError;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DemoSongId {
    NeonNightDrive,
    MorningRainLofi,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DemoSongDescriptor {
    pub id: DemoSongId,
    pub title: &'static str,
    pub style_label: &'static str,
    pub bpm_milli: u32,
    pub time_sig_numerator: u8,
    pub time_sig_denominator: u8,
    pub bar_count: u64,
    pub track_count: usize,
    pub summary: &'static str,
    pub track_names: &'static [&'static str],
    pub accent_rgb: [u8; 3],
    pub preview_peaks: &'static [u8],
}

const NEON_PEAKS: &[u8] = &[
    34, 78, 52, 92, 66, 84, 48, 96, 72, 60, 88, 54, 94, 70, 62, 86, 46, 90, 68, 76, 58, 92, 64, 50,
];
const MORNING_PEAKS: &[u8] = &[
    24, 48, 36, 62, 44, 58, 32, 66, 46, 40, 56, 38, 64, 48, 42, 54, 30, 60, 44, 52, 36, 58, 42, 34,
];

const DEMO_SONG_CATALOG: [DemoSongDescriptor; 2] = [
    DemoSongDescriptor {
        id: DemoSongId::NeonNightDrive,
        title: "霓虹夜行 · 电子合成波",
        style_label: "电子合成波",
        bpm_milli: 124_000,
        time_sig_numerator: 4,
        time_sig_denominator: 4,
        bar_count: 4,
        track_count: 4,
        summary: "四小节高能量电子合成波示范工程，含完整鼓组、八分贝斯线、主旋律与宽广铺底和弦",
        track_names: &["电子鼓组", "律动贝斯", "霓虹主旋律", "空间铺底"],
        accent_rgb: [56, 189, 248],
        preview_peaks: NEON_PEAKS,
    },
    DemoSongDescriptor {
        id: DemoSongId::MorningRainLofi,
        title: "晨雨咖啡 · 舒缓节拍",
        style_label: "舒缓节拍",
        bpm_milli: 86_000,
        time_sig_numerator: 4,
        time_sig_denominator: 4,
        bar_count: 4,
        track_count: 4,
        summary: "四小节温暖爵士七和弦节拍小品，含轻柔摇摆鼓点、暖色低音、氛围铺底与拨弦旋律",
        track_names: &["轻柔鼓组", "暖色低音", "暖阳和弦", "拨弦旋律"],
        accent_rgb: [251, 191, 36],
        preview_peaks: MORNING_PEAKS,
    },
];

pub fn demo_song_catalog() -> &'static [DemoSongDescriptor] {
    &DEMO_SONG_CATALOG
}

pub fn demo_song_descriptor(id: DemoSongId) -> &'static DemoSongDescriptor {
    DEMO_SONG_CATALOG
        .iter()
        .find(|item| item.id == id)
        .unwrap_or(&DEMO_SONG_CATALOG[0])
}

pub fn build_demo_song_project(id: DemoSongId) -> Result<Project, WelcomeHubError> {
    match id {
        DemoSongId::NeonNightDrive => build_neon_night_drive(),
        DemoSongId::MorningRainLofi => build_morning_rain_lofi(),
    }
}

fn build_neon_night_drive() -> Result<Project, WelcomeHubError> {
    let desc = demo_song_descriptor(DemoSongId::NeonNightDrive);
    let total_ticks = PPQ * 4 * desc.bar_count;
    let timebase = Timebase::new(
        BpmMilli::new(desc.bpm_milli).map_err(demo_err)?,
        TimeSignature::new(desc.time_sig_numerator, BeatUnit::Quarter).map_err(demo_err)?,
    );
    let mut project = Project::new(NonEmptyString::new(desc.title).map_err(demo_err)?, timebase);
    project.loop_enabled = true;
    project.loop_region = Some(
        TickRange::from_start_and_duration(
            Tick::ZERO,
            TickDuration::new(total_ticks).map_err(demo_err)?,
        )
        .map_err(demo_err)?,
    );

    let step = PPQ / 4;
    let mut drum_notes = BTreeMap::new();
    for bar in 0..desc.bar_count {
        let bar_start = bar * PPQ * 4;
        for beat in 0..4 {
            let beat_tick = bar_start + beat * PPQ;
            push_note(&mut project, &mut drum_notes, beat_tick, step, 36, 114)?;
            if beat == 1 || beat == 3 {
                push_note(&mut project, &mut drum_notes, beat_tick, step, 38, 104)?;
            }
        }
        for eighth in 0..8 {
            let tick = bar_start + eighth * (PPQ / 2);
            let pitch = if eighth == 7 { 46 } else { 42 };
            let velocity = if eighth % 2 == 0 { 88 } else { 70 };
            push_note(&mut project, &mut drum_notes, tick, step, pitch, velocity)?;
        }
    }
    insert_instrument_track(
        &mut project,
        "电子鼓组",
        NODE_KIND_DRUM_KIT,
        0,
        0.0,
        0.0,
        "主鼓组循环",
        total_ticks,
        drum_notes,
    )?;

    let bass_roots: [u8; 4] = [33, 29, 36, 31];
    let mut bass_notes = BTreeMap::new();
    for (bar_idx, &root) in bass_roots.iter().enumerate() {
        let bar_start = (bar_idx as u64) * PPQ * 4;
        for eighth in 0..8 {
            let tick = bar_start + eighth * (PPQ / 2);
            let pitch = if eighth % 4 == 3 { root + 12 } else { root };
            push_note(&mut project, &mut bass_notes, tick, PPQ / 2 - 40, pitch, 98)?;
        }
    }
    insert_instrument_track(
        &mut project,
        "律动贝斯",
        NODE_KIND_SYNTH_BASS,
        2,
        -2.0,
        0.0,
        "八分脉冲贝斯",
        total_ticks,
        bass_notes,
    )?;

    let lead_phrase: [(u64, u64, u8, u8); 12] = [
        (0, PPQ / 2, 69, 102),
        (PPQ / 2, PPQ / 2, 72, 96),
        (PPQ, PPQ, 76, 106),
        (PPQ * 2, PPQ / 2, 74, 98),
        (PPQ * 3, PPQ, 72, 100),
        (PPQ * 4, PPQ / 2, 69, 100),
        (PPQ * 5, PPQ, 72, 104),
        (PPQ * 6, PPQ, 77, 108),
        (PPQ * 8, PPQ / 2, 76, 102),
        (PPQ * 9, PPQ, 79, 110),
        (PPQ * 11, PPQ, 76, 102),
        (PPQ * 12, PPQ * 2, 74, 104),
    ];
    let mut lead_notes = BTreeMap::new();
    for (start, dur, pitch, velocity) in lead_phrase {
        push_note(&mut project, &mut lead_notes, start, dur, pitch, velocity)?;
    }
    insert_instrument_track(
        &mut project,
        "霓虹主旋律",
        NODE_KIND_SYNTH_LEAD,
        4,
        -3.0,
        0.12,
        "夜行主题旋律",
        total_ticks,
        lead_notes,
    )?;

    let pad_chords: [[u8; 3]; 4] = [[57, 60, 64], [53, 57, 60], [60, 64, 67], [55, 59, 62]];
    let mut pad_notes = BTreeMap::new();
    for (bar_idx, chord) in pad_chords.iter().enumerate() {
        let bar_start = (bar_idx as u64) * PPQ * 4;
        for &pitch in chord {
            push_note(
                &mut project,
                &mut pad_notes,
                bar_start,
                PPQ * 4 - 60,
                pitch,
                74,
            )?;
        }
    }
    insert_instrument_track(
        &mut project,
        "空间铺底",
        NODE_KIND_SYNTH_PAD,
        7,
        -5.0,
        -0.12,
        "宽广和弦进行",
        total_ticks,
        pad_notes,
    )?;

    let registry = DspNodeRegistry::new();
    project.validate(&registry).map_err(demo_err)?;
    Ok(project)
}

fn build_morning_rain_lofi() -> Result<Project, WelcomeHubError> {
    let desc = demo_song_descriptor(DemoSongId::MorningRainLofi);
    let total_ticks = PPQ * 4 * desc.bar_count;
    let timebase = Timebase::new(
        BpmMilli::new(desc.bpm_milli).map_err(demo_err)?,
        TimeSignature::new(desc.time_sig_numerator, BeatUnit::Quarter).map_err(demo_err)?,
    );
    let mut project = Project::new(NonEmptyString::new(desc.title).map_err(demo_err)?, timebase);
    project.loop_enabled = true;
    project.loop_region = Some(
        TickRange::from_start_and_duration(
            Tick::ZERO,
            TickDuration::new(total_ticks).map_err(demo_err)?,
        )
        .map_err(demo_err)?,
    );

    let step = PPQ / 4;
    let mut drum_notes = BTreeMap::new();
    for bar in 0..desc.bar_count {
        let bar_start = bar * PPQ * 4;
        push_note(&mut project, &mut drum_notes, bar_start, step, 36, 98)?;
        push_note(
            &mut project,
            &mut drum_notes,
            bar_start + PPQ * 2 + PPQ / 2,
            step,
            36,
            90,
        )?;
        push_note(&mut project, &mut drum_notes, bar_start + PPQ, step, 38, 92)?;
        push_note(
            &mut project,
            &mut drum_notes,
            bar_start + PPQ * 3,
            step,
            38,
            94,
        )?;
        for beat in 0..4 {
            let tick = bar_start + beat * PPQ + PPQ / 2;
            push_note(&mut project, &mut drum_notes, tick, step, 42, 68)?;
        }
    }
    insert_instrument_track(
        &mut project,
        "轻柔鼓组",
        NODE_KIND_DRUM_KIT,
        1,
        -1.5,
        0.0,
        "舒缓摇摆节奏",
        total_ticks,
        drum_notes,
    )?;

    let bass_roots: [u8; 4] = [38, 43, 36, 45];
    let mut bass_notes = BTreeMap::new();
    for (bar_idx, &root) in bass_roots.iter().enumerate() {
        let bar_start = (bar_idx as u64) * PPQ * 4;
        push_note(&mut project, &mut bass_notes, bar_start, PPQ * 2, root, 86)?;
        push_note(
            &mut project,
            &mut bass_notes,
            bar_start + PPQ * 2 + PPQ / 2,
            PPQ,
            root + 7,
            80,
        )?;
    }
    insert_instrument_track(
        &mut project,
        "暖色低音",
        NODE_KIND_SYNTH_BASS,
        3,
        -2.5,
        0.0,
        "暖色贝斯托底",
        total_ticks,
        bass_notes,
    )?;

    let pad_chords: [[u8; 4]; 4] = [
        [50, 53, 57, 60],
        [55, 59, 62, 65],
        [48, 52, 55, 59],
        [57, 60, 64, 67],
    ];
    let mut pad_notes = BTreeMap::new();
    for (bar_idx, chord) in pad_chords.iter().enumerate() {
        let bar_start = (bar_idx as u64) * PPQ * 4;
        for &pitch in chord {
            push_note(
                &mut project,
                &mut pad_notes,
                bar_start,
                PPQ * 4 - 80,
                pitch,
                68,
            )?;
        }
    }
    insert_instrument_track(
        &mut project,
        "暖阳和弦",
        NODE_KIND_SYNTH_PAD,
        8,
        -4.5,
        -0.15,
        "七和弦铺底",
        total_ticks,
        pad_notes,
    )?;

    let pluck_phrase: [(u64, u64, u8, u8); 10] = [
        (PPQ / 2, PPQ / 2, 69, 86),
        (PPQ * 2, PPQ, 72, 90),
        (PPQ * 3 + PPQ / 2, PPQ / 2, 74, 84),
        (PPQ * 5, PPQ, 71, 88),
        (PPQ * 7, PPQ, 67, 82),
        (PPQ * 8 + PPQ / 2, PPQ / 2, 67, 84),
        (PPQ * 10, PPQ, 71, 90),
        (PPQ * 11, PPQ, 72, 88),
        (PPQ * 13, PPQ, 69, 86),
        (PPQ * 14 + PPQ / 2, PPQ, 64, 80),
    ];
    let mut pluck_notes = BTreeMap::new();
    for (start, dur, pitch, velocity) in pluck_phrase {
        push_note(&mut project, &mut pluck_notes, start, dur, pitch, velocity)?;
    }
    insert_instrument_track(
        &mut project,
        "拨弦旋律",
        NODE_KIND_SYNTH_PLUCK,
        10,
        -3.0,
        0.18,
        "晨雨拨弦主题",
        total_ticks,
        pluck_notes,
    )?;

    let registry = DspNodeRegistry::new();
    project.validate(&registry).map_err(demo_err)?;
    Ok(project)
}

#[expect(clippy::too_many_arguments)]
fn insert_instrument_track(
    project: &mut Project,
    track_name: &str,
    node_kind: &str,
    color_index: u8,
    gain_db: f64,
    pan: f64,
    clip_name: &str,
    clip_duration_ticks: u64,
    notes: BTreeMap<NoteId, MidiNote>,
) -> Result<(), WelcomeHubError> {
    let track_id = project.id_allocator.allocate_track().map_err(demo_err)?;
    let synth_id = project
        .id_allocator
        .allocate_patch_node()
        .map_err(demo_err)?;
    let out_id = project
        .id_allocator
        .allocate_patch_node()
        .map_err(demo_err)?;
    let edge_id = project
        .id_allocator
        .allocate_patch_edge()
        .map_err(demo_err)?;
    let clip_id = project.id_allocator.allocate_clip().map_err(demo_err)?;

    let out_node = PatchNode {
        id: out_id,
        kind: NodeKindId::new(NODE_KIND_OUTPUT).map_err(demo_err)?,
        bypass: false,
        params: BTreeMap::new(),
        extra_fields: BTreeMap::new(),
    };
    let synth_node = PatchNode {
        id: synth_id,
        kind: NodeKindId::new(node_kind).map_err(demo_err)?,
        bypass: false,
        params: BTreeMap::new(),
        extra_fields: BTreeMap::new(),
    };
    let edge = PatchEdge {
        id: edge_id,
        from: PortRef {
            node_id: synth_id,
            port: PortName::new(PORT_AUDIO_OUT).map_err(demo_err)?,
        },
        to: PortRef {
            node_id: out_id,
            port: PortName::new(PORT_AUDIO_IN).map_err(demo_err)?,
        },
        extra_fields: BTreeMap::new(),
    };

    let mut patch = PatchGraph::new(out_node);
    patch.nodes.insert(synth_id, synth_node);
    patch.edges.insert(edge_id, edge);

    let clip = MidiClip {
        id: clip_id,
        name: NonEmptyString::new(clip_name).map_err(demo_err)?,
        start: Tick::ZERO,
        duration: TickDuration::new(clip_duration_ticks).map_err(demo_err)?,
        notes,
        extra_fields: BTreeMap::new(),
    };
    let mut clips = BTreeMap::new();
    clips.insert(clip_id, clip);

    let track = Track {
        id: track_id,
        name: NonEmptyString::new(track_name).map_err(demo_err)?,
        mute: false,
        solo: false,
        gain_db: GainDb::new(gain_db).map_err(demo_err)?,
        pan: Pan::new(pan).map_err(demo_err)?,
        color_index,
        output_target: BusTarget::Master,
        sends: BTreeMap::new(),
        record_arm: TrackRecordArm::default(),
        patch,
        clips,
        audio_clips: BTreeMap::new(),
        freeze_state: TrackFreezeState::Unfrozen,
        extra_fields: BTreeMap::new(),
    };
    project.tracks.insert(track_id, track);
    Ok(())
}

fn push_note(
    project: &mut Project,
    notes: &mut BTreeMap<NoteId, MidiNote>,
    start_offset: u64,
    duration: u64,
    pitch: u8,
    velocity: u8,
) -> Result<(), WelcomeHubError> {
    let note_id = project.id_allocator.allocate_note().map_err(demo_err)?;
    notes.insert(
        note_id,
        MidiNote {
            id: note_id,
            start_offset: Tick::new(start_offset),
            duration: TickDuration::new(duration).map_err(demo_err)?,
            pitch: MidiPitch::new(pitch).map_err(demo_err)?,
            velocity: MidiVelocity::new(velocity).map_err(demo_err)?,
            extra_fields: BTreeMap::new(),
        },
    );
    Ok(())
}

fn demo_err(err: impl std::fmt::Display) -> WelcomeHubError {
    WelcomeHubError::ProjectBuild(err.to_string())
}
