use unbound_daw_core::id::{PatchNodeId, TrackId};
use unbound_daw_core::patch::{ParamKey, ParamValue};
use unbound_daw_dsp::{NODE_KIND_FX_SVF_FILTER, NODE_KIND_OUTPUT};

use crate::bridge::ShellEngineBridge;
use crate::bridge::types::{SynthParamKey, SynthParamsSnapshot};

impl ShellEngineBridge {
    pub(crate) fn resolve_synth_param_target(
        &self,
        key: SynthParamKey,
    ) -> Option<(TrackId, PatchNodeId)> {
        let project = self.host.active_audio_snapshot();
        let registry = self.host.registry();
        let param_name = key.dsp_param_key();
        let track_ids = self.ordered_track_ids();

        let search_track = |track_id: TrackId| -> Option<(TrackId, PatchNodeId)> {
            let track = project.tracks.get(&track_id)?;
            if key.is_filter_param() {
                for node in track.patch.nodes.values() {
                    if node.kind.as_str() == NODE_KIND_FX_SVF_FILTER
                        && registry
                            .descriptor(&node.kind)
                            .and_then(|d| d.param(param_name))
                            .is_some()
                    {
                        return Some((track_id, node.id));
                    }
                }
            }
            for node in track.patch.nodes.values() {
                if node.kind.as_str() != NODE_KIND_OUTPUT
                    && registry
                        .descriptor(&node.kind)
                        .and_then(|d| d.param(param_name))
                        .is_some()
                {
                    return Some((track_id, node.id));
                }
            }
            None
        };

        if let Some(active_id) = track_ids.get(self.active_track_index).copied()
            && let Some(found) = search_track(active_id)
        {
            return Some(found);
        }

        for track_id in track_ids {
            if let Some(found) = search_track(track_id) {
                return Some(found);
            }
        }
        None
    }

    pub(crate) fn current_synth_params(&self) -> SynthParamsSnapshot {
        let project = self.host.active_audio_snapshot();
        let defaults = SynthParamsSnapshot::default();
        let read_key = |key: SynthParamKey, fallback: f64| -> f64 {
            let Some((track_id, node_id)) = self.resolve_synth_param_target(key) else {
                return fallback;
            };
            let Some(track) = project.tracks.get(&track_id) else {
                return fallback;
            };
            let Some(node) = track.patch.nodes.get(&node_id) else {
                return fallback;
            };
            let Ok(param_key) = ParamKey::new(key.dsp_param_key()) else {
                return fallback;
            };
            match node.params.get(&param_key) {
                Some(ParamValue::Float(val)) => val.get(),
                _ => self
                    .host
                    .registry()
                    .descriptor(&node.kind)
                    .and_then(|d| d.param(key.dsp_param_key()))
                    .and_then(|m| match m.default_value {
                        ParamValue::Float(v) => Some(v.get()),
                        _ => None,
                    })
                    .unwrap_or(fallback),
            }
        };

        SynthParamsSnapshot {
            cutoff_hz: read_key(SynthParamKey::CutoffHz, defaults.cutoff_hz),
            resonance: read_key(SynthParamKey::Resonance, defaults.resonance),
            attack_ms: read_key(SynthParamKey::AttackMs, defaults.attack_ms),
            decay_ms: read_key(SynthParamKey::DecayMs, defaults.decay_ms),
            sustain: read_key(SynthParamKey::Sustain, defaults.sustain),
            release_ms: read_key(SynthParamKey::ReleaseMs, defaults.release_ms),
        }
    }
}
