# 0013：统一声学门禁单一权威契约、外部 MCP 乐观并发冲突裁决与结构化 Diff 幽灵态导出

**Status**: accepted

我们决定在 Epoch 3 Wave 0 将声学遥测与门禁契约收敛至 `unbound-daw-core` 作为全仓单一权威源，彻底消除 `unbound-daw-dsp` 与 `unbound-daw-mcp` 的双套定义及阈值漂移，并在同一共享核心层增补面向外部独立 MCP stdio 客户端的乐观并发冲突裁决（`RevisionConflict`）与供桌面 UI 零耦合消费的结构化 Diff 幽灵态快照（`DiffOverlaySnapshot`）。具体确立四项不可变架构决策：

1. **统一声学遥测与门禁契约沉淀至 `crates/unbound-daw-core/src/acoustic.rs`（单一权威源）**：
   - **问题根源**：Epoch 2 阶段 `crates/unbound-daw-dsp/src/telemetry.rs`（L79）与 `crates/unbound-daw-mcp/src/telemetry_gate.rs`（L51）分别维护了互不兼容的 `AcousticGatePolicy`：前者采用必填数值字段（`clean_mix`: `-0.05 dBTP` / `0.005` DC / `0` 削波样本；`saturated_creative`: `+0.5 dBTP` / `0.01` DC / `64` 削波样本 + `max_step_delta`），后者采用 `AcousticGateProfile` + 全 `Option<...>` 字段（`clean_mix`: `-1.0 dBTP` / `0.02` DC / `[-24, -6] LUFS`；`saturated_sound_design`: `-0.1 dBTP` / `0.5%` 削波比 / `[-24, -3] LUFS` + `band_assertions`）；且 `McpSessionHost::render_snapshot_report` 曾以 `peak_dbfs` 近似填充 `true_peak_dbtp`，未直接消费 4x 过采样真峰值与 6 频段谱分布，导致 DSP 离线门禁、MCP Agent 自验与桌面导出胶囊口径分叉。
   - **单一权威数据模型（零 DSP/音频/UI 依赖）**：在 Wave 0 新增 `crates/unbound-daw-core/src/acoustic.rs`（仅依赖 `serde` 与 `thiserror`），统一定义并重导出：
     - 基准常量：`SILENCE_DBFS = -144.0`、`DEFAULT_MIN_RMS_DBFS = -60.0`、`DEFAULT_MAX_DC_OFFSET = 0.02`、`CLEAN_MIX_MAX_TRUE_PEAK_DBTP = -1.0`、`CLEAN_MIX_MIN_LUFS = -24.0`、`CLEAN_MIX_MAX_LUFS = -6.0`、`SATURATED_MAX_TRUE_PEAK_DBTP = -0.1`、`SATURATED_MAX_CLIP_RATIO = 0.005`、`SATURATED_MIN_LUFS = -24.0`、`SATURATED_MAX_LUFS = -3.0`；
     - 权威报告契约：`BandEnergies`（3 频段）、`SpectralBandProfile`（6 频段 `sub_bass`/`bass`/`low_mid`/`high_mid`/`presence`/`brilliance`）、`SpectralTimbreFeatures`（Epoch 3 扩展特征：`spectral_centroid_hz`、`spectral_rolloff_85_hz`、`attack_time_ms`、`decay_time_ms`、`envelope_crest_factor`、`fundamental_hz: Option<f64>`、`fundamental_confidence: f64`，由主线 `#8` 填充）、`AcousticReport`（保留既有全部 12 字段）及 `DetailedAcousticReport`（含 `core`、`sample_rate_hz`、`integrated_lufs`、`lufs_gated`、`true_peak_abs`、`true_peak_dbtp`、`clip_ratio`、`spectral_bands`、`#[serde(default)] timbre_features: Option<SpectralTimbreFeatures>`）；
     - 统一门禁策略与裁决：`AcousticGateProfile`（`clean_mix` / `saturated_sound_design` / `custom`）、`BandAssertion`、`BandAssertions`、`AcousticPolicyError`、`AcousticGatePolicy`（合并全部阈值与 `max_nan_inf: Option<u64>`、`max_step_delta: Option<f64>`、`band_assertions: Option<BandAssertions>`，强制 `#[serde(deny_unknown_fields)]`，提供 `clean_mix()`、`saturated_sound_design()`、`validate()` 与唯一权威求值函数 `evaluate(&DetailedAcousticReport) -> AcousticGateVerdict`）、`GateVerdictStatus`、`GateFindingSeverity`、`GateFinding`、`AcousticGateVerdict`、`BandEnergyDeltas`、`AcousticDelta` 及 `compute_acoustic_delta`。
   - **全仓统一消费**：`unbound-daw-dsp::telemetry` 仅保留纯 DSP 信号分析器（4x 过采样 True Peak、BS.1770-4 K 加权集成响度、3/6 频段分频器及 Epoch 3 频谱/包络/基频提取），直接返回 `unbound_daw_core::acoustic::DetailedAcousticReport` 并 re-export 核心类型；`unbound-daw-mcp::telemetry_gate` 删除重复策略与近似报告定义，直接消费 `DetailedAcousticReport` 与 `AcousticGatePolicy::evaluate`，彻底终结跨 crate 阈值漂移。

2. **外部独立 MCP stdio 客户端 `expected_revision` 乐观并发冲突裁决（`RevisionConflict`）**：
   - **结构化冲突契约（Wave 0 `crates/unbound-daw-core/src/bus.rs`）**：
     - 新增 `ConflictEntityRef { entity_kind: String, entity_id: String, path: Option<String> }` 与 `RevisionConflict { expected_revision: ProjectRevision, actual_revision: ProjectRevision, latest_actor: Option<Actor>, latest_label: Option<String>, affected_entities: Vec<ConflictEntityRef> }`；
     - 在 `TransactionBus` 新增 `dispatch_checked(&mut self, tx: Transaction, expected_revision: Option<ProjectRevision>, registry: &dyn NodeRegistry) -> Result<CommitOutcome, BusError>` 与纯函数 `collect_affected_entities(commands: &[Command]) -> Vec<ConflictEntityRef>`（按 `(entity_kind, entity_id, path)` 确定性去重排序），并在 `BusError` 中增补 `RevisionConflict(RevisionConflict)` 变体（保留既有 `BaseRevisionConflict` 兼容）。
     - 当 `expected_revision` 与 `self.current.revision` 不一致时，拒绝执行事务，严格保证 `ProjectRevision`、`IdAllocator` 与 Undo/Redo 栈零变更，并返回完整 `RevisionConflict`（携带当前最新提交的 `latest_actor`/`latest_label` 与受影响实体清单）。
   - **MCP 协议边界与外部独立 stdio 进程增强（Wave 1 `crates/unbound-daw-mcp`）**：
     - 所有写操作工具（`daw_apply_transaction`、轨/Clip/MIDI/Patch 便捷编辑、`daw_preview_begin`、`daw_preview_apply`、`daw_preview_commit`、`daw_auto_patch_optimize`）统一经由 `dispatch_checked` / 冲突构造器校验 `expected_revision`；
     - 冲突时统一返回 JSON-RPC `-32001`（`data.code = "base_revision_conflict"`），并在 `data` 中透传 `expected_revision`、`actual_revision` 与结构化 `conflict: RevisionConflict`（含 `latest_actor`、`latest_label`、`affected_entities`），使外部独立 stdio Agent 可准确识别冲突实体并决定拉取新快照重试或放弃；
     - 独立无头二进制 `unbound-daw-mcp` 保持零 `tokio`、零网络栈的同步行分隔 `stdio` 传输，增补 `--project <path>` 启动参数以便外部 MCP 客户端直接挂载持久化工程文件执行并发安全协同。

3. **结构化 Diff 幽灵态快照导出契约（`DiffOverlaySnapshot`）**：
   - **核心共享结构（Wave 0 `crates/unbound-daw-core/src/diff.rs`）**：
     - 新增 `GhostChangeKind`（`added` / `removed` / `modified`）、`GhostNoteOverlay { track_id, clip_id, note_id, change, before: Option<MidiNote>, after: Option<MidiNote> }`、`GhostParamOverlay { scope, entity_id, node_id: Option<PatchNodeId>, path, change, before: Option<serde_json::Value>, after: Option<serde_json::Value> }` 及 `DiffOverlaySnapshot { session_id: Option<PreviewSessionId>, before_revision, after_revision, active_slot: Option<PreviewSlot>, summary: DiffSummary, note_overlays: Vec<GhostNoteOverlay>, param_overlays: Vec<GhostParamOverlay> }`；
     - 提供确定性纯函数 `build_diff_overlay_snapshot(before: &Project, after: &Project, session_id: Option<PreviewSessionId>, active_slot: Option<PreviewSlot>) -> DiffOverlaySnapshot`，基于两份不可变快照一次性生成按实体 ID 与路径字典序排列的音符/参数前后值幽灵态数据，不改变既有 `ProjectDiff` 与 `DetailedProjectDiff` 兼容性。
   - **MCP 零耦合导出入口（Wave 1 `crates/unbound-daw-mcp`）**：
     - 新增只读 Resource `daw://preview/diff_overlay`：活动 `PreviewSession` 存在时返回实时 `DiffOverlaySnapshot`，否则返回 `{ "active": false, "overlay": null }`；
     - 新增 Tool `daw_export_diff_overlay`：支持从当前活动试听会话（`source: "preview"`）或历史栈任意两修订号区间（`source: "revisions"`, `from_revision`, `to_revision`）导出 `DiffOverlaySnapshot`，供主线 `#9` 桌面端「智能协同」幽灵态渲染零耦合消费。

4. **不可违背依赖与工程卫生红线**：
   - `crates/unbound-daw-mcp` 持续保持零 `unbound-ui` / `unbound-app` / GPU / WebView / `cpal` / `tokio` 依赖与零 `unsafe`，在 CI 通过 `cargo tree -p unbound-daw-mcp` 与 `cargo hakari verify` 持续校验；
   - 全仓 `.rs` 严禁解释性源码注释；`crates/unbound-daw-mcp` 全部集成测试收敛于单一入口 `crates/unbound-daw-mcp/tests/integration/main.rs`。

## Considered Options

- **保留 `dsp` 与 `mcp` 两套 `AcousticGatePolicy` 并编写双向转换适配器**：看似可减少 Wave 0 改动，但无法消除默认阈值（`-0.05` vs `-1.0 dBTP`、`0.005` vs `0.02` DC、`saturated_creative` vs `saturated_sound_design`）持续漂移，且桌面端导出胶囊仍缺乏统一口径。
- **将 `AcousticGatePolicy` 留在 `unbound-daw-dsp` 而由 `unbound-daw-mcp` 直接引用**：可行，但 `unbound-daw-core` 无法在纯领域层承载声学报告/策略契约，且桌面端仅需消费数据结构与门禁裁决时将被迫把 `dsp` 分析细节耦合进 UI 桥接层；沉淀至 `unbound-daw-core/src/acoustic.rs` 可让 `core`/`dsp`/`mcp`/桌面壳共享零外部依赖的单一权威类型。
- **在 `unbound-daw-mcp` 引入 `tokio` + HTTP/WebSocket 服务以支持多客户端并发**：直接违背零异步运行时依赖与单仓极简依赖红线，且桌面端已有 `--ctl --ctl-http --ctl-no-auth` 控制面；通过 `TransactionBus::dispatch_checked` 的乐观并发冲突裁决，无头 `stdio` 与桌面控制面可在纯同步零重型依赖下获得完全一致的并发保护语义。
- **直接让桌面 UI 解析 `DetailedProjectDiff.field_changes` 字符串路径绘制幽灵态**：需要 UI 层脆弱地反解析 `tracks.{id}.clips.{id}.notes.{id}` 路径字符串，极易在字段扩展时失配；在 `unbound-daw-core` 导出强类型 `DiffOverlaySnapshot`（`GhostNoteOverlay` + `GhostParamOverlay`）可同时满足 MCP 导出与 UI 强类型渲染。

## Consequences

- `dsp`、`mcp` 与桌面导出胶囊在 Wave 0 后完全共享同一份 `DetailedAcousticReport` 与 `AcousticGatePolicy`，Epoch 2 Judge 指出的响度/真峰值口径分叉被结构性根除。
- 外部独立 MCP stdio 客户端在并发编辑时可获得精确的 `RevisionConflict`（含冲突修订号与受影响实体），无需盲目整工程重试。
- 主线 `#7` 与主线 `#9` 之间仅通过 `unbound-daw-core::diff::DiffOverlaySnapshot` 通信，Wave 1 期间两路目录零交集完全并行，Wave 2 Consolidator 只需薄桥接即可点亮桌面端「智能协同」幽灵态。
