use crate::BLOCK_FRAMES;
use crate::RenderSeed;
use crate::smoother::ParamSmoother;

use super::limiter::{sanitize_f32, sanitize_f32_counted, soft_limit_f32};
use super::nodes::NodeRuntimeState;
use super::plan_layout::{
    CompiledCableEdge, CompiledPlanLayout, ExecutionSegment, ExecutionSegmentKind, MAX_MACROS,
    MAX_PARAMS_PER_NODE, MAX_PORTS_PER_NODE, MacroBindingSpec, MacroCurve, ModularNodeKind,
    PlanValidationError, SoftLimiterConfig,
};
use super::telemetry::{MAX_TELEMETRY_PORTS, ModularTelemetrySnapshot};

#[derive(Debug, Clone)]
pub struct ModularRackEngine {
    sample_rate_hz: f32,
    seed: RenderSeed,
    loaded: bool,
    nodes: Vec<NodeRuntimeState>,
    node_kinds: Vec<ModularNodeKind>,
    base_params: Vec<[f32; MAX_PARAMS_PER_NODE]>,
    macro_smoothers: [ParamSmoother; MAX_MACROS],
    macro_bindings: Vec<MacroBindingSpec>,
    edges: Vec<CompiledCableEdge>,
    incoming_edge_offsets: Vec<usize>,
    incoming_edge_indices: Vec<usize>,
    segments: Vec<ExecutionSegment>,
    node_output_block: Box<[f32]>,
    node_input_block: Box<[f32]>,
    node_output_sample: Box<[f32]>,
    feedback_prev: Box<[f32]>,
    feedback_edge_slots: Vec<usize>,
    sink_node_indices: Vec<usize>,
    telemetry_ports: Vec<(usize, usize)>,
    telemetry_peak_acc: Box<[f32]>,
    telemetry_sq_acc: Box<[f64]>,
    master_limiter: SoftLimiterConfig,
    feedback_limiter: SoftLimiterConfig,
    has_feedback_edges: bool,
}

impl Default for ModularRackEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl ModularRackEngine {
    pub fn new() -> Self {
        let default_smoother = ParamSmoother::new(0.0, 5.0, 48000.0);
        Self {
            sample_rate_hz: 48000.0,
            seed: RenderSeed::new(0),
            loaded: false,
            nodes: Vec::new(),
            node_kinds: Vec::new(),
            base_params: Vec::new(),
            macro_smoothers: [default_smoother; MAX_MACROS],
            macro_bindings: Vec::new(),
            edges: Vec::new(),
            incoming_edge_offsets: Vec::new(),
            incoming_edge_indices: Vec::new(),
            segments: Vec::new(),
            node_output_block: Vec::new().into_boxed_slice(),
            node_input_block: Vec::new().into_boxed_slice(),
            node_output_sample: Vec::new().into_boxed_slice(),
            feedback_prev: Vec::new().into_boxed_slice(),
            feedback_edge_slots: Vec::new(),
            sink_node_indices: Vec::new(),
            telemetry_ports: Vec::new(),
            telemetry_peak_acc: Vec::new().into_boxed_slice(),
            telemetry_sq_acc: Vec::new().into_boxed_slice(),
            master_limiter: SoftLimiterConfig::default(),
            feedback_limiter: SoftLimiterConfig::default(),
            has_feedback_edges: false,
        }
    }

    pub fn load_compiled_plan(
        &mut self,
        plan: &CompiledPlanLayout,
        seed: RenderSeed,
    ) -> Result<(), PlanValidationError> {
        plan.validate()?;

        let node_count = plan.nodes.len();
        let edge_count = plan.edges.len();
        self.sample_rate_hz = sanitize_f32(plan.sample_rate_hz).max(1.0);
        self.seed = seed;
        self.master_limiter = plan.master_limiter;
        self.feedback_limiter = plan.feedback_limiter;

        let tau_ms = sanitize_f32(plan.macro_smoothing_tau_ms).max(0.1) as f64;
        for smoother in &mut self.macro_smoothers {
            *smoother = ParamSmoother::new(0.0, tau_ms, self.sample_rate_hz as f64);
        }

        self.nodes.clear();
        self.node_kinds.clear();
        self.base_params.clear();
        self.sink_node_indices.clear();
        self.nodes.reserve(node_count);
        self.node_kinds.reserve(node_count);
        self.base_params.reserve(node_count);

        for (idx, spec) in plan.nodes.iter().enumerate() {
            let salt = ((spec.node_id as u64) << 16) ^ (idx as u64).wrapping_add(1);
            self.nodes.push(NodeRuntimeState::new(
                spec.kind,
                self.sample_rate_hz,
                seed,
                salt,
            ));
            self.node_kinds.push(spec.kind);
            let mut safe_params = [0.0_f32; MAX_PARAMS_PER_NODE];
            for (p_idx, &v) in spec.base_params.iter().enumerate() {
                safe_params[p_idx] = sanitize_f32(v);
            }
            self.base_params.push(safe_params);
            if spec.kind == ModularNodeKind::OutputSink {
                self.sink_node_indices.push(idx);
            }
        }

        self.macro_bindings = plan.macro_bindings.clone();
        self.edges = plan.edges.clone();
        self.segments = plan.segments.clone();

        let mut counts = vec![0_usize; node_count];
        let mut fb_slots = vec![usize::MAX; edge_count];
        let mut fb_count = 0_usize;
        for (edge_idx, edge) in self.edges.iter().enumerate() {
            counts[edge.dst_node_idx] += 1;
            if edge.feedback_delay_edge {
                fb_slots[edge_idx] = fb_count;
                fb_count += 1;
            }
        }

        let mut offsets = vec![0_usize; node_count + 1];
        for i in 0..node_count {
            offsets[i + 1] = offsets[i] + counts[i];
        }
        let mut cursor = offsets[..node_count].to_vec();
        let mut indices = vec![0_usize; edge_count];
        for (edge_idx, edge) in self.edges.iter().enumerate() {
            let dst = edge.dst_node_idx;
            indices[cursor[dst]] = edge_idx;
            cursor[dst] += 1;
        }

        self.incoming_edge_offsets = offsets;
        self.incoming_edge_indices = indices;
        self.feedback_edge_slots = fb_slots;
        self.has_feedback_edges = fb_count > 0;

        let block_slots = node_count * MAX_PORTS_PER_NODE * BLOCK_FRAMES;
        let sample_slots = node_count * MAX_PORTS_PER_NODE;
        self.node_output_block = vec![0.0_f32; block_slots].into_boxed_slice();
        self.node_input_block = vec![0.0_f32; block_slots].into_boxed_slice();
        self.node_output_sample = vec![0.0_f32; sample_slots].into_boxed_slice();
        self.feedback_prev = vec![0.0_f32; fb_count].into_boxed_slice();

        let capped_ports = plan.telemetry_ports.len().min(MAX_TELEMETRY_PORTS);
        self.telemetry_ports = plan.telemetry_ports[..capped_ports].to_vec();
        self.telemetry_peak_acc = vec![0.0_f32; capped_ports].into_boxed_slice();
        self.telemetry_sq_acc = vec![0.0_f64; capped_ports].into_boxed_slice();

        self.loaded = true;
        Ok(())
    }

    pub fn reset_state(&mut self) {
        for (idx, node) in self.nodes.iter_mut().enumerate() {
            let salt = (idx as u64).wrapping_add(1) * 0x9E37_79B9;
            node.reset(self.sample_rate_hz, self.seed, salt);
        }
        for smoother in &mut self.macro_smoothers {
            smoother.reset(0.0);
        }
        self.node_output_block.fill(0.0);
        self.node_input_block.fill(0.0);
        self.node_output_sample.fill(0.0);
        self.feedback_prev.fill(0.0);
        self.telemetry_peak_acc.fill(0.0);
        self.telemetry_sq_acc.fill(0.0);
    }

    pub fn is_loaded(&self) -> bool {
        self.loaded
    }

    pub fn node_count(&self) -> usize {
        self.nodes.len()
    }

    pub fn edge_count(&self) -> usize {
        self.edges.len()
    }

    pub fn feedback_edge_count(&self) -> usize {
        self.feedback_prev.len()
    }

    #[inline]
    fn eval_macro_curve(normalized: f32, curve: MacroCurve) -> f32 {
        let t = sanitize_f32(normalized).clamp(0.0, 1.0);
        match curve {
            MacroCurve::Linear => t,
            MacroCurve::Exponential => t * t,
            MacroCurve::Logarithmic => t.sqrt(),
        }
    }

    #[inline]
    fn compute_node_params(
        &self,
        node_idx: usize,
        smoothed_macros: &[f32; MAX_MACROS],
    ) -> [f32; MAX_PARAMS_PER_NODE] {
        let mut params = self.base_params[node_idx];
        for binding in &self.macro_bindings {
            if binding.target_node_idx == node_idx {
                let shaped =
                    Self::eval_macro_curve(smoothed_macros[binding.macro_index], binding.curve);
                let min_v = sanitize_f32(binding.min_val);
                let max_v = sanitize_f32(binding.max_val);
                params[binding.target_param_idx] = sanitize_f32(min_v + (max_v - min_v) * shaped);
            }
        }
        params
    }

    #[inline]
    fn block_slot(node_idx: usize, port_idx: usize, frame_idx: usize) -> usize {
        (node_idx * MAX_PORTS_PER_NODE + port_idx) * BLOCK_FRAMES + frame_idx
    }

    #[inline]
    fn sample_slot(node_idx: usize, port_idx: usize) -> usize {
        node_idx * MAX_PORTS_PER_NODE + port_idx
    }

    #[inline]
    fn process_acyclic_chunk(
        &mut self,
        chunk_frames: usize,
        macro_block: &[[f32; MAX_MACROS]; BLOCK_FRAMES],
        non_finite_count: &mut u64,
    ) {
        let seg_count = self.segments.len();
        for seg_idx in 0..seg_count {
            if self.segments[seg_idx].kind != ExecutionSegmentKind::AcyclicDag {
                continue;
            }
            let node_len = self.segments[seg_idx].node_indices.len();
            for n_pos in 0..node_len {
                let node_idx = self.segments[seg_idx].node_indices[n_pos];
                let edge_start = self.incoming_edge_offsets[node_idx];
                let edge_end = self.incoming_edge_offsets[node_idx + 1];

                for frame in 0..chunk_frames {
                    let mut inputs = [0.0_f32; MAX_PORTS_PER_NODE];
                    for e_pos in edge_start..edge_end {
                        let edge_idx = self.incoming_edge_indices[e_pos];
                        let edge = self.edges[edge_idx];
                        let gain = sanitize_f32_counted(edge.gain, non_finite_count);
                        let src_val = self.node_output_block
                            [Self::block_slot(edge.src_node_idx, edge.src_port, frame)];
                        inputs[edge.dst_port] = sanitize_f32_counted(
                            inputs[edge.dst_port] + src_val * gain,
                            non_finite_count,
                        );
                    }
                    let params = self.compute_node_params(node_idx, &macro_block[frame]);
                    let mut outputs = [0.0_f32; MAX_PORTS_PER_NODE];
                    self.nodes[node_idx].process_sample(&inputs, &params, &mut outputs);
                    for port in 0..MAX_PORTS_PER_NODE {
                        self.node_output_block[Self::block_slot(node_idx, port, frame)] =
                            sanitize_f32_counted(outputs[port], non_finite_count);
                    }
                }
            }
        }
    }

    #[inline]
    fn process_feedback_chunk(
        &mut self,
        chunk_frames: usize,
        macro_block: &[[f32; MAX_MACROS]; BLOCK_FRAMES],
        feedback_clipped: &mut u64,
        non_finite_count: &mut u64,
    ) {
        let fb_cfg = self.feedback_limiter;
        let seg_count = self.segments.len();
        let edge_count = self.edges.len();

        for frame in 0..chunk_frames {
            for seg_idx in 0..seg_count {
                let node_len = self.segments[seg_idx].node_indices.len();
                for n_pos in 0..node_len {
                    let node_idx = self.segments[seg_idx].node_indices[n_pos];
                    let edge_start = self.incoming_edge_offsets[node_idx];
                    let edge_end = self.incoming_edge_offsets[node_idx + 1];

                    let mut inputs = [0.0_f32; MAX_PORTS_PER_NODE];
                    for e_pos in edge_start..edge_end {
                        let edge_idx = self.incoming_edge_indices[e_pos];
                        let edge = self.edges[edge_idx];
                        let gain = sanitize_f32_counted(edge.gain, non_finite_count);
                        let raw_val = if edge.feedback_delay_edge {
                            let fb_slot = self.feedback_edge_slots[edge_idx];
                            self.feedback_prev[fb_slot]
                        } else {
                            self.node_output_sample
                                [Self::sample_slot(edge.src_node_idx, edge.src_port)]
                        };
                        inputs[edge.dst_port] = sanitize_f32_counted(
                            inputs[edge.dst_port] + raw_val * gain,
                            non_finite_count,
                        );
                    }

                    let params = self.compute_node_params(node_idx, &macro_block[frame]);
                    let mut outputs = [0.0_f32; MAX_PORTS_PER_NODE];
                    self.nodes[node_idx].process_sample(&inputs, &params, &mut outputs);
                    for port in 0..MAX_PORTS_PER_NODE {
                        let clean = sanitize_f32_counted(outputs[port], non_finite_count);
                        self.node_output_sample[Self::sample_slot(node_idx, port)] = clean;
                        self.node_output_block[Self::block_slot(node_idx, port, frame)] = clean;
                    }
                }
            }

            for edge_idx in 0..edge_count {
                let fb_slot = self.feedback_edge_slots[edge_idx];
                if fb_slot != usize::MAX {
                    let edge = self.edges[edge_idx];
                    let src_val = self.node_output_sample
                        [Self::sample_slot(edge.src_node_idx, edge.src_port)];
                    self.feedback_prev[fb_slot] = soft_limit_f32(
                        src_val,
                        fb_cfg.threshold,
                        fb_cfg.drive,
                        fb_cfg.enabled,
                        feedback_clipped,
                        non_finite_count,
                    );
                }
            }
        }
    }

    pub fn process_block(
        &mut self,
        frames: usize,
        macro_values: &[f32; MAX_MACROS],
        out_left: &mut [f32],
        out_right: &mut [f32],
        telemetry: &mut ModularTelemetrySnapshot,
    ) {
        let total = frames.min(out_left.len()).min(out_right.len());
        if !self.loaded || total == 0 {
            for i in 0..total {
                out_left[i] = 0.0;
                out_right[i] = 0.0;
            }
            return;
        }

        let mut fb_clipped = 0_u64;
        let mut master_clipped = 0_u64;
        let mut non_finite = 0_u64;

        for (m_idx, &raw_macro) in macro_values.iter().enumerate() {
            let safe_macro = sanitize_f32_counted(raw_macro, &mut non_finite).clamp(0.0, 1.0);
            self.macro_smoothers[m_idx].set_target(safe_macro as f64);
        }

        let port_count = self.telemetry_ports.len();
        self.telemetry_peak_acc.fill(0.0);
        self.telemetry_sq_acc.fill(0.0);

        let mut offset = 0_usize;
        let master_cfg = self.master_limiter;

        while offset < total {
            let chunk_frames = (total - offset).min(BLOCK_FRAMES);
            let mut macro_block = [[0.0_f32; MAX_MACROS]; BLOCK_FRAMES];
            for macro_row in macro_block.iter_mut().take(chunk_frames) {
                for (m_idx, slot) in macro_row.iter_mut().enumerate() {
                    *slot = sanitize_f32_counted(
                        self.macro_smoothers[m_idx].next() as f32,
                        &mut non_finite,
                    );
                }
            }

            if self.has_feedback_edges {
                self.process_feedback_chunk(
                    chunk_frames,
                    &macro_block,
                    &mut fb_clipped,
                    &mut non_finite,
                );
            } else {
                self.process_acyclic_chunk(chunk_frames, &macro_block, &mut non_finite);
            }

            for frame in 0..chunk_frames {
                let mut sum_l = 0.0_f32;
                let mut sum_r = 0.0_f32;
                for &sink_idx in &self.sink_node_indices {
                    sum_l += self.node_output_block[Self::block_slot(sink_idx, 0, frame)];
                    sum_r += self.node_output_block[Self::block_slot(sink_idx, 1, frame)];
                }
                let final_l = soft_limit_f32(
                    sum_l,
                    master_cfg.threshold,
                    master_cfg.drive,
                    master_cfg.enabled,
                    &mut master_clipped,
                    &mut non_finite,
                );
                let final_r = soft_limit_f32(
                    sum_r,
                    master_cfg.threshold,
                    master_cfg.drive,
                    master_cfg.enabled,
                    &mut master_clipped,
                    &mut non_finite,
                );
                let dst_idx = offset + frame;
                out_left[dst_idx] = final_l;
                out_right[dst_idx] = final_r;
                telemetry.push_scope_sample(final_l, final_r);

                for t_slot in 0..port_count {
                    let (n_idx, p_idx) = self.telemetry_ports[t_slot];
                    let v = self.node_output_block[Self::block_slot(n_idx, p_idx, frame)];
                    let abs_v = v.abs();
                    if abs_v > self.telemetry_peak_acc[t_slot] {
                        self.telemetry_peak_acc[t_slot] = abs_v;
                    }
                    self.telemetry_sq_acc[t_slot] += (v as f64) * (v as f64);
                }
            }

            offset += chunk_frames;
        }

        let inv_n = 1.0 / (total as f64);
        telemetry.active_port_count = port_count;
        for t_slot in 0..port_count {
            let (n_idx, p_idx) = self.telemetry_ports[t_slot];
            let peak = sanitize_f32(self.telemetry_peak_acc[t_slot]);
            let rms = sanitize_f32((self.telemetry_sq_acc[t_slot] * inv_n).sqrt() as f32);
            telemetry.update_port_level(t_slot, n_idx, p_idx, peak, rms);
        }
        telemetry.total_frames_processed = telemetry
            .total_frames_processed
            .saturating_add(total as u64);
        telemetry.feedback_clipped_samples = telemetry
            .feedback_clipped_samples
            .saturating_add(fb_clipped);
        telemetry.master_clipped_samples = telemetry
            .master_clipped_samples
            .saturating_add(master_clipped);
        telemetry.sanitized_non_finite_count = telemetry
            .sanitized_non_finite_count
            .saturating_add(non_finite);
    }

    pub fn render_offline(
        &mut self,
        total_frames: usize,
        macro_values: &[f32; MAX_MACROS],
        telemetry: &mut ModularTelemetrySnapshot,
    ) -> (Vec<f32>, Vec<f32>) {
        let mut out_left = vec![0.0_f32; total_frames];
        let mut out_right = vec![0.0_f32; total_frames];
        let mut offset = 0_usize;
        while offset < total_frames {
            let chunk = (total_frames - offset).min(BLOCK_FRAMES);
            self.process_block(
                chunk,
                macro_values,
                &mut out_left[offset..offset + chunk],
                &mut out_right[offset..offset + chunk],
                telemetry,
            );
            offset += chunk;
        }
        (out_left, out_right)
    }

    pub fn render_offline_automated(
        &mut self,
        total_frames: usize,
        macro_trajectory: &[[f32; MAX_MACROS]],
        telemetry: &mut ModularTelemetrySnapshot,
    ) -> (Vec<f32>, Vec<f32>) {
        let mut out_left = vec![0.0_f32; total_frames];
        let mut out_right = vec![0.0_f32; total_frames];
        let default_macros = [0.0_f32; MAX_MACROS];
        let mut offset = 0_usize;
        while offset < total_frames {
            let chunk = (total_frames - offset).min(BLOCK_FRAMES);
            let macros = macro_trajectory
                .get(offset / BLOCK_FRAMES)
                .unwrap_or(&default_macros);
            self.process_block(
                chunk,
                macros,
                &mut out_left[offset..offset + chunk],
                &mut out_right[offset..offset + chunk],
                telemetry,
            );
            offset += chunk;
        }
        (out_left, out_right)
    }
}
