# 0033：DSP/MCP 超大模块拆解（< 600 LOC）与权威导出响度单源契约

**Status**: accepted

我们决定在 Epoch 6 Track B（Milestone `#17`，Spec Issue `#135`）中，对 `crates/unbound-daw-dsp` 与 `crates/unbound-daw-mcp` 现存的四个超大核心文件实施目录化拆解（`A6-2`），使全部非 UI 核心 `.rs` 源码严格控制在 `< 600` LOC 以内；同时在 `crates/unbound-daw-core/src/acoustic.rs` 中冻结权威导出响度单源结构 `ExportAcousticSummary`，从数据模型层根治导出完成胶囊与 ITU-R BS.1770 声学门禁报告之间的读数与单位口径漂移（`J6-8`）。具体确立五项架构决策：

1. **`crates/unbound-daw-dsp/src/plan.rs`（60,450 B / 1,600+ LOC）目录化拆解方案**：
   - **现状根因**：基线 `main` @ `1507ab08` 中，`plan.rs` 单文件承载了渲染运行时数据结构、音频图拓扑编译、实时热更新控制器以及全部 16 种白盒 DSP 节点工厂函数，认知负担重且在 Epoch 6 接入 `TempoIntegrator` 与 WSOLA 时间拉伸后会进一步膨胀。
   - **目标目录结构（全部子文件严格 `< 600` LOC、零公开 API 破坏）**：
     - `crates/unbound-daw-dsp/src/plan/mod.rs`（目标 `<= 320` LOC）：声明子模块 `compiler`、`factory`、`runtime`，保持 100% 既有公开符号重导出（`ChannelBlockMeter`、`CompiledBus`、`CompiledFxChain`、`CompiledNode`、`CompiledRenderPlan`、`CompiledSend`、`CompiledTrack`、`MasterDcBlocker`、`MidiEventKind`、`ScheduledMidiEvent`、`equal_power_pan_gains`），承载 `CompiledRenderPlan` 主结构体、`compile` / `compile_with_assets` 编排入口与全部实时热更新 setter（`set_track_gain_pan`、`set_track_send_gain`、`set_bus_gain_pan`、`set_node_float_param`、`set_modulator_rate`、`set_modulation_route_depth`、`set_automation_lane_enabled`、`apply_automation_lane_patch`、`set_node_bypass`、`release_sequence_notes`、`all_notes_off`、`hard_fade`）；
     - `crates/unbound-daw-dsp/src/plan/runtime.rs`（目标 `<= 420` LOC）：承载纯实时处理路径类型与方法——`MidiEventKind`、`ScheduledMidiEvent`、`ChannelBlockMeter`、`CompiledNode`、`CompiledSend`、`CompiledTrack`、`CompiledBus`、`CompiledFxChain`、`MasterDcBlocker` 与 `equal_power_pan_gains`；
     - `crates/unbound-daw-dsp/src/plan/compiler.rs`（目标 `<= 380` LOC）：承载非实时编译管线——`topo_sort_buses`、`compute_solo_mute_audibility`、`compile_patch_nodes`、`compile_track`、`compile_bus`、`compile_fx_chain`、`node_accepts_audio_input`，并在 Wave 1B 统一接入 `TempoIntegrator` 与 WSOLA 片段编译；
     - `crates/unbound-daw-dsp/src/plan/factory.rs`（目标 `<= 360` LOC）：承载 16 种白盒 DSP 节点实例化与参数解析——`param_float`、`param_bool`、`param_enum`、`parse_waveform` 与 `build_node_processor`。

2. **`crates/unbound-daw-dsp/src/registry.rs`（45,483 B / 1,350+ LOC）目录化拆解方案**：
   - **现状根因**：`registry.rs` 将节点常量、元数据 Schema、注册表容器与全部 16 种乐器/效果器的参数描述表堆叠在同一文件中。
   - **目标目录结构（全部子文件严格 `< 600` LOC、零公开 API 破坏）**：
     - `crates/unbound-daw-dsp/src/registry/mod.rs`（目标 `<= 280` LOC）：保留全部公开常量（`NODE_KIND_*`、`PORT_*`、`ALL_NODE_KINDS`）、类型定义（`NodeCategory`、`ParamUnit`、`ParamCurve`、`DspParamMeta`、`DspNodeDescriptor`、`DspNodeRegistry`）、`NodeRegistry` trait 实现及共享 `pub(super)` 描述符构造辅助函数（`port`、`float_meta`、`bool_meta`、`enum_meta`、`instrument_ports`、`fx_ports`）；
     - `crates/unbound-daw-dsp/src/registry/instruments.rs`（目标 `<= 480` LOC）：承载 `build_output_descriptor` 与 7 种合成器/鼓组描述符构造器（`synth.poly`、`synth.bass`、`drum.kit`、`synth.lead`、`synth.pad`、`synth.pluck`、`synth.wind`）；
     - `crates/unbound-daw-dsp/src/registry/fx.rs`（目标 `<= 450` LOC）：承载 8 种白盒效果器描述符构造器（`fx.parametric_eq`、`fx.svf_filter`、`fx.compressor`、`fx.soft_limiter`、`fx.stereo_delay`、`fx.stereo_chorus`、`fx.stereo_imager`、`fx.reverb`）。

3. **`crates/unbound-daw-dsp/src/automation.rs`（34,410 B / 980+ LOC）目录化拆解方案**：
   - **现状根因**：`automation.rs` 耦合了自动化分段求值、三种调制源状态机（LFO / EnvelopeFollower / ADSR）与跨轨道调制矩阵编译器；Epoch 6 引入可变速度轨后，自动化时间戳编译与同步 BPM 调制器需消费 `TempoIntegrator`，单文件将突破 1,100 LOC。
   - **目标目录结构（全部子文件严格 `< 600` LOC、零公开 API 破坏）**：
     - `crates/unbound-daw-dsp/src/automation/mod.rs`（目标 `<= 100` LOC）：声明子模块 `lane`、`modulator`、`matrix` 并 100% 重导出既有公开符号（`AdsrModStage`、`CompiledAutomationLane`、`CompiledAutomationLanePatch`、`CompiledAutomationMatrix`、`CompiledAutomationSegment`、`CompiledModSource`、`CompiledModulatedTarget`、`CompiledModulationRoute`、`CompiledModulator`、`CompiledParamTarget`、`compile_automation_lane_patch`、`evaluate_segment_curve`、`find_send_idx`、`find_node_idx`）；
     - `crates/unbound-daw-dsp/src/automation/lane.rs`（目标 `<= 260` LOC）：承载 `CompiledParamTarget`、`CompiledAutomationSegment`、`CompiledAutomationLane`、`CompiledAutomationLanePatch`、`evaluate_segment_curve`、`compile_automation_lane_patch` 与 `compile_segments`；
     - `crates/unbound-daw-dsp/src/automation/modulator.rs`（目标 `<= 320` LOC）：承载 `AdsrModStage`、`CompiledModSource`、`CompiledModulator`、`CompiledModulationRoute`、`deterministic_sh_value` 与 `compile_mod_source`；
     - `crates/unbound-daw-dsp/src/automation/matrix.rs`（目标 `<= 360` LOC）：承载 `CompiledModulatedTarget`、`CompiledAutomationMatrix`、`resolve_target`、`resolve_node_param_bounds`、`find_send_idx` 与 `find_node_idx`。

4. **`crates/unbound-daw-mcp/src/service/mod.rs`（47,463 B / 1,270+ LOC）按域拆解方案**：
   - **现状根因**：ADR-0028 已将 Auto-Mix 编排独立拆分至 `service/automix.rs`，但 `service/mod.rs` 存量仍混合了 JSON-RPC 2.0 传输分发、事务/A/B 试听/历史回滚、声学遥测对比与 Audio-to-Patch 会话状态机。
   - **目标目录结构（全部子文件严格 `< 600` LOC、零公开 API 与 JSON Schema 破坏）**：
     - `crates/unbound-daw-mcp/src/service/mod.rs`（目标 `<= 260` LOC）：定义 `McpSessionHost` 结构体（内部字段以 `pub(super)` 仅向同域子模块开放）、构造器（`new`、`from_project`）、只读 accessor、JSON-RPC 2.0 入口与分发（`handle_json_rpc_line`、`handle_json_rpc_request`、`dispatch_rpc_method`、`call_tool`、`read_resource`）及内部公共辅助（`record_current_snapshot`、`snapshot_for_revision`、`build_transaction`、`verify_bus_revision`、`build_track_patch_conflict`）；
     - `crates/unbound-daw-mcp/src/service/preview.rs`（目标 `<= 260` LOC）：承载事务提交、A/B 试听生命周期与历史栈编排（`execute_commands`、`preview_begin`、`preview_apply`、`preview_switch_slot`、`preview_diff`、`preview_commit`、`preview_discard`、`history_undo`、`history_redo`、`history_rollback_to_revision`）；
     - `crates/unbound-daw-mcp/src/service/telemetry.rs`（目标 `<= 180` LOC）：承载离线渲染遥测与 A/B 声学对比（`render_snapshot_report`、`render_telemetry`、`compare_preview_acoustics`）；
     - `crates/unbound-daw-mcp/src/service/audio_to_patch.rs`（目标 `<= 420` LOC）：承载单次与多步 Audio-to-Patch 寻优编排（`auto_patch_optimize`、`audio_to_patch_start`、`audio_to_patch_step`、`audio_to_patch_status`、`audio_to_patch_preview`、`audio_to_patch_apply`、`audio_to_patch_rollback` 及预览挂载/同步辅助）；
     - `crates/unbound-daw-mcp/src/service/automix.rs`（既有，保持 `< 500` LOC）：继续承载 Auto-Mix 编排。

5. **权威导出响度单源结构 `ExportAcousticSummary`（解决 `J6-8`）**：
   - **现状根因**：当前桌面导出层（`crates/unbound-daw/src/bridge/export.rs`）中，`format_export_toast_detail` 拼接了 `detailed.integrated_lufs` 与 `detailed.core.peak_dbfs`（样本峰值 dBFS，文案写为 `dB`），而 `acoustic-report.json` 与 ITU-R BS.1770 声学门禁依据的是 `detailed.integrated_lufs`（LUFS）与 `detailed.true_peak_dbtp`（4× 过采样真峰值 dBTP），导致导出完成胶囊读数与门禁报告在数值口径、单位风格及静音门控展示上出现漂移。
   - **单源冻结契约（由 Wave 0 落盘于 `crates/unbound-daw-core/src/acoustic.rs` 并由 `lib.rs` 重导出）**：
     ```rust
     #[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
     pub struct ExportAcousticSummary {
         pub sample_rate_hz: u32,
         pub frame_count: usize,
         pub integrated_lufs: f64,
         pub lufs_gated: bool,
         pub true_peak_dbtp: f64,
         pub sample_peak_dbfs: f64,
         pub rms_dbfs: f64,
         pub clip_sample_count: u64,
         pub nan_inf_count: u64,
         pub gate_status: GateVerdictStatus,
     }

     impl ExportAcousticSummary {
         pub fn from_detailed_report(
             report: &DetailedAcousticReport,
             verdict: &AcousticGateVerdict,
         ) -> Self;

         pub fn from_detailed_report_with_policy(
             report: &DetailedAcousticReport,
             policy: &AcousticGatePolicy,
         ) -> Self;

         pub fn format_compact_loudness(&self) -> String;
     }
     ```
   - **统一展示规范**：
     - `ExportAcousticSummary::format_compact_loudness()` 为全仓唯一权威响度展示格式化函数：常规音频输出 `"{:.1} LUFS · {:.1} dBTP"`（直接使用 `self.integrated_lufs` 与 `self.true_peak_dbtp`）；当 `!self.lufs_gated || self.integrated_lufs <= SILENCE_DBFS + 0.5` 时输出 `"-∞ LUFS · {:.1} dBTP"`；
     - Track C 导出 Toast 胶囊与 Wave 2 `bridge/export.rs`（含 `ExportAcousticArtifact`）均直接消费 `ExportAcousticSummary`，严禁在 UI 层或桥接层重复拼接 `core.peak_dbfs` 或混用 `dB` 简写；
     - `unbound-daw-dsp::telemetry` 同步重导出 `ExportAcousticSummary`，供离线导出与 MCP 遥测统一引用。

6. **安全、依赖与测试入口不可妥协红线**：
   - 全仓维持 **0 `unsafe`**、**0 `extern`**、**0 解释性源码注释**（严禁 `.rs` 中出现 `//`、`///`、`//!`、`/* */`）；
   - `unbound-daw-dsp` 与 `unbound-daw-mcp` 维持绝对零 `unbound-ui` / GPU / WebView / `cpal` / `tokio` / `midir` / `rfd` 依赖；
   - 严格维持单一集成测试入口 `crates/unbound-daw-dsp/tests/integration/main.rs` 与 `crates/unbound-daw-mcp/tests/integration/main.rs`（满足 `forbid_scattered_dirs` 门禁），新增拆解等价性回归测试分别以子模块形式并入（`mod e6_dsp_modular_parity;`、`mod e6_mcp_service_modular_parity;`），禁止在 `tests/` 根目录散落独立 `.rs` 测试二进制。

## Considered Options

- **仅将超大文件简单按行号机械切分为 `part1.rs` / `part2.rs`**：虽然可满足 `< 600` LOC 检查，但破坏领域内聚性，后续新增 `TempoMap` / WSOLA 或新 MCP 工具时仍需跨多个无语义文件修改；按“运行时 / 编译管线 / 节点工厂”与“传输分发 / 试听历史 / 遥测 / 寻优会话”职责域拆解，边界稳定且便于并行评审。
- **在桌面 UI 层（`crates/unbound-daw/src/views/layout/toast.rs`）单独修正 `dB` → `dBTP` 格式化字符串而不新增 `ExportAcousticSummary`**：无法防止 `bridge/export.rs`、`acoustic-report.json` 与未来 MCP 导出工具各自重新拼装字段导致再次漂移；将 `ExportAcousticSummary` 下沉至 `unbound-daw-core/src/acoustic.rs` 并在 Wave 0 冻结，可确保跨四层（`core` / `dsp` / `mcp` / `desktop`）永久单一真源。
- **在 Wave 1B 同时拆解 `unbound-daw-core/src/{bus,diff,model}.rs`**：违反 Epoch 6 Horizon Plan 的独占文件围栏（`core` 拆分归属 Track A / Milestone `#16`），会直接导致 Wave 1A 与 Wave 1B 合并冲突；严格遵循围栏隔离，Track B 仅拆解 `dsp` 与 `mcp`。

## Consequences

- `crates/unbound-daw-dsp/src/**` 与 `crates/unbound-daw-mcp/src/**` 全部源码文件严格 `< 600` LOC，核心编译路径、实时执行路径与协议编排路径职责清晰分离，为 Wave 1B 接入 `TempoIntegrator` 与 WSOLA 留出充裕的模块空间。
- 公开模块路径、重导出符号与 JSON-RPC 2.0 Schema 100% 向后兼容，154/154 既有测试零改动通过。
- `ExportAcousticSummary` 在 Wave 0 冻结后，Track C 与 Wave 2 可直接并行消费统一响度口径，彻底闭环 `J6-8`。
