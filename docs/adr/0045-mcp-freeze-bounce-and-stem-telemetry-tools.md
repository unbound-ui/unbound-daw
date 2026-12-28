# 0045：轨道冻结、原地并轨与分轨声学遥测 MCP 工具契约及写保护闭环

**Status**: accepted

我们决定在 Epoch 8 Track B（Milestone `#23`：`E8-track-b-mcp-stem-governance`，Spec Issue `#159`，基线 `main` @ `d57fdd8c`）中，基于 Wave 0 冻结的 `unbound-daw-core` 冻结/并轨共享模型与事务命令，在 `crates/unbound-daw-mcp` 新增 4 个标准化 JSON-RPC MCP 工具（`daw_freeze_track`、`daw_unfreeze_track`、`daw_bounce_in_place`、`daw_analyze_track_stems`），建立 Agent 驱动的“分轨分析 → 冻结/原地并轨 → 统一声学门禁验收 → 解冻/撤销回滚”闭环。具体确立五项架构决策：

1. **4 个 MCP 工具严格采用 `daw_*` 命名与 `additionalProperties: false` 强校验 Schema**：全部请求结构体派生 `#[serde(deny_unknown_fields)]`，写操作统一通过 `McpSessionHost::execute_commands` 走 `TransactionBus` 事务总线，强制支持 `expected_revision` 乐观并发校验与 `mode: "commit" | "preview"` 隔离试听。
2. **冻结态写保护结构化错误码映射**：在 `crates/unbound-daw-mcp/src/error.rs` 中新增独立 JSON-RPC 错误码 `ERR_TRACK_FROZEN_WRITE_PROTECTED = -32006`（`data.code = "track_frozen_write_protected"`），将 Wave 0 冻结的 `TrackFrozenWriteProtected { track_id }` 确定性映射为可机读的结构化错误（携带 `track_id` 与修复提示），同时放行混音器后级参数（音量、声像、静音、独奏、发送）。
3. **统一 `AcousticGatePolicy` 声学门禁复用**：`daw_freeze_track` 与 `daw_bounce_in_place` 渲染生成的立体声 PCM 资产一律经由 `crates/unbound-daw-mcp/src/telemetry_gate.rs` 的 `analyze_stereo_detailed_report`、`evaluate_acoustic_gate` 与 `ExportAcousticSummary::from_detailed_report` 执行声学验收；当调用方开启 `enforce_acoustic_gate: true` 且门禁未通过时，事务在提交前中止并返回结构化 `ERR_TELEMETRY_RENDER_INVALID (-32005)`，绝不污染工程修订号。
4. **高负载轨道冻结推荐确定性排序契约**：`daw_analyze_track_stems` 支持单轨子集或全工程批量评估，返回每轨 `StemTelemetryReport` 及确定性排序的 `freeze_recommendations` 清单（按 `freeze_recommended` 优先、预估 CPU 释放比降序、活跃 DSP 节点数降序、`track_id` 升序稳定排序，自动排除已冻结轨道）。
5. **Wave 1B / Wave 2 文件围栏严格隔离**：Wave 1B 仅新增 `tools/freeze.rs`、`service/freeze_service.rs` 与 `tests/integration/e8_freeze_mcp.rs`（全部 `< 600` LOC、0 `unsafe`、0 注释）；`lib.rs`、`tools/mod.rs`、`service/mod.rs`、`protocol/schema/mod.rs`、`error.rs` 与 `tests/integration/main.rs` 留待 Wave 2 统一总装接线。

## Context

截至 Epoch 7（`ADR-0039` / `ADR-0040`），`crates/unbound-daw-mcp` 已具备 49 个标准化 `daw_*` 工具（涵盖工程查询、事务编辑、A/B 试听、声学遥测、白盒音色匹配、AI 自动混音、变速/多拍号与参考编曲母带），并统一复用 `McpSessionHost::execute_commands`、`TransactionBus::dispatch_checked` 与 `telemetry_gate.rs` 的 `AcousticGatePolicy` / `ExportAcousticSummary`。

在 Epoch 8 引入白盒物理建模合成器与多段效果链轨道冻结（Track Freeze）及原地并轨（Bounce-in-Place，Spec `#158`）后，MCP 层面临四项核心需求：

1. **Agent 无法感知高负载轨道并自主减负**：现有 `daw_render_telemetry` 仅对全工程混音总线（Master）执行离线渲染评估，缺少按单轨维度的分轨声学遥测（RMS、集成 LUFS、真峰值 dBTP、尾音时长）与活跃 DSP 负载估算，Agent 无法判断哪些轨道最值得冻结。
2. **冻结与并轨缺乏事务化乐观并发与可复现校验**：冻结与原地并轨会生成新的立体声无损 PCM 资产并改写轨道状态或音频片段；若不经 `expected_revision` 校验与 `TransactionBus` 事务提交，将破坏多代理/桌面端并发一致性与一键 Undo/Redo 语义。
3. **冻结态写保护缺少专用 JSON-RPC 错误码**：现有 `crates/unbound-daw-mcp/src/error.rs` 仅定义了 `-32001..-32005` 五类业务错误码；若将冻结写保护混入泛化的 `ERR_MODEL_OR_PATCH_INVARIANT (-32003)`，Agent 无法精准区分“非法参数值”与“轨道处于冻结只读态需先解冻”。
4. **并轨/冻结产物需要统一声学门禁守护**：冻结或原地并轨可能因尾音截断过短、增益归一化不当或效果链削波导致隐性失真，必须接入既有 `AcousticGatePolicy` 与 `ExportAcousticSummary` 契约，避免不合格资产落盘。

## Decision

### 1. Wave 0 共享契约对齐要求（`crates/unbound-daw-core`）

本轨依赖 Wave 0 在 `crates/unbound-daw-core` 中冻结以下共享类型、命令、事件与错误变体（与 Track A Spec `#158` 共用同一份定义）：

1. **核心 DTO（`crates/unbound-daw-core/src/freeze.rs`，经 `core/src/lib.rs` 重导出）**：
   - `TrackFreezeState`：`Unfrozen` / `Frozen(FreezeAssetMeta)`，在 `Track` 中使用 `#[serde(default)]` 保持 Schema v1 向后兼容；
   - `FreezeAssetMeta`：`asset_id: AudioAssetId`、`sha256_hex: String`、`sample_rate: u32`、`channels: u16`、`frame_count: u64`、`tail_frames: u64`、`source_revision: u64`；
   - `BounceTargetMode`：`ReplaceClipsInPlace` / `NewAudioTrackMuteSource`（`#[serde(rename_all = "snake_case")]`）；
   - `BounceInPlaceOptions`：`track_id: TrackId`、`range_ticks: Option<(u64, u64)>`、`tail_seconds: f32`、`target_mode: BounceTargetMode`、`normalize_peak_dbfs: Option<f32>`；
   - `StemTelemetryReport`：`track_id: TrackId`、`rms_dbfs: f32`、`lufs_integrated: f32`、`true_peak_dbtp: f32`、`tail_duration_secs: f32`、`active_dsp_nodes: u32`、`estimated_cpu_saving_ratio: f32`、`freeze_recommended: bool`；
   - 上述所有 DTO 统一派生 `Serialize + Deserialize + Debug + Clone + PartialEq`。
2. **事务命令与事件（`crates/unbound-daw-core/src/bus/{command,event}.rs`）**：
   - Commands：`Command::FreezeTrack { track_id, asset_meta }`、`Command::UnfreezeTrack { track_id }`、`Command::BounceTrackInPlace { options, rendered_clip, created_track }`；
   - Events：`TrackFrozen { track_id, asset_id, sha256_hex }`、`TrackUnfrozen { track_id }`、`TrackBouncedInPlace { source_track_id, target_track_id, clip_id, sha256_hex }`。
3. **写保护错误变体对齐（关键 Wave 0 确认点）**：
   - 经核查 `crates/unbound-daw-core/src/bus/mod.rs` 与 `crates/unbound-daw-mcp/src/error.rs`，当前事务总线通过 `BusError` 返回领域错误，尚无顶层 `CoreError` 枚举；
   - 向 Wave 0 提议：`BusError` 必须包含 `BusError::TrackFrozenWriteProtected { track_id: TrackId }`（以及建议同步提供 `BusError::TrackAlreadyFrozen(TrackId)`、`BusError::TrackNotFrozen(TrackId)`）；若 Wave 0 同时引入顶层 `CoreError::TrackFrozenWriteProtected { track_id: TrackId }` 聚合枚举或别名，须确保 `TransactionBus::dispatch_checked` 返回的 `BusError` 与其保持 1:1 转换映射，使 `unbound-daw-mcp/src/error.rs` 可零歧义匹配。
4. **声学契约只读兼容**：
   - `unbound_daw_core::acoustic::{AcousticGatePolicy, AcousticGateVerdict, DetailedAcousticReport, ExportAcousticSummary}` 保持只读向后兼容，供 `freeze_service.rs` 直接复用。

### 2. 四个 MCP 工具的 JSON-RPC 输入/输出 Schema 冻结

工具定义与参数解析落盘于 `crates/unbound-daw-mcp/src/tools/freeze.rs`（并导出 `pub fn e8_freeze_tool_descriptors() -> Vec<ToolDescriptor>`，由 Wave 2 在 `protocol/schema/mod.rs` 聚合注册），服务编排落盘于 `crates/unbound-daw-mcp/src/service/freeze_service.rs`。所有入参结构体强制标注 `#[serde(deny_unknown_fields)]`，JSON Schema 强制标注 `"additionalProperties": false`。

| 规范 MCP 工具名 | 读/写 | 底层事务命令 / DSP 入口 | 支持 `mode: preview` | 声学门禁校验 |
| :--- | :---: | :--- | :---: | :---: |
| `daw_freeze_track` | 事务写 | 离线单轨渲染 + `Command::FreezeTrack` | 是 | 是（`AcousticGatePolicy`） |
| `daw_unfreeze_track` | 事务写 | `Command::UnfreezeTrack` | 是 | 否 |
| `daw_bounce_in_place` | 事务写 | 离线单轨/选区渲染 + `Command::BounceTrackInPlace` | 是 | 是（`AcousticGatePolicy`） |
| `daw_analyze_track_stems` | 只读 | `unbound-daw-dsp` 单轨分轨声学与负载遥测 | 只读支持 `mode` 选快照 | 否（只读遥测） |

#### 2.1 `daw_freeze_track`

- **输入 Schema（`additionalProperties: false`）**：
  - `track_id`: `integer`（必填，`>= 1`，目标轨道 `TrackId`）
  - `expected_revision`: `integer`（可选，乐观并发期望修订号；提供时严格比对当前 `bus.revision()` 或预览 `base_revision()`）
  - `sample_rate_hz`: `integer`（可选，默认 `48000`，遵循 `SampleRate` 合法边界）
  - `tail_seconds`: `number`（可选，默认 `2.0`，范围 `0.0..=30.0`，有限非负）
  - `seed`: `integer`（可选，默认 `0`，确定性离线渲染种子 `RenderSeed`）
  - `mode`: `"commit" | "preview"`（可选，默认 `"commit"`）
  - `label`: `string`（可选，非空事务标签；缺省生成 `"Freeze track <id>"`）
  - `policy`: `AcousticGatePolicy`（可选，复用 `schema::gate_policy_schema()`，默认 `AcousticGatePolicy::default()`）
  - `enforce_acoustic_gate`: `boolean`（可选，默认 `false`；设为 `true` 时若 `verdict.status == Failed`，中止提交并返回 `ERR_TELEMETRY_RENDER_INVALID`）
- **输出 Schema**：
  ```json
  {
    "mode": "commit",
    "track_id": 2,
    "revision": 12,
    "outcome": { "revision": 12, "transaction_id": 9, "diff": {} },
    "detailed_diff": {},
    "freeze_state": {
      "status": "frozen",
      "asset_meta": {
        "asset_id": 101,
        "sha256_hex": "<64-char-lowercase-hex>",
        "sample_rate": 48000,
        "channels": 2,
        "frame_count": 384000,
        "tail_frames": 96000,
        "source_revision": 11
      }
    },
    "acoustic_report": {},
    "acoustic_verdict": {},
    "export_summary": {},
    "compact_loudness": "-14.2 LUFS | -1.6 dBTP"
  }
  ```
- **幂等与确定性不变量**：
  - 对已处于 `TrackFreezeState::Frozen` 的轨道再次调用 `daw_freeze_track`，遵循“显式优于隐式”原则，Fail-Fast 返回 `ERR_MODEL_OR_PATCH_INVARIANT (-32003)`（`data.code = "track_already_frozen"`），要求显式解冻后再冻结；
  - 相同工程快照、相同 `(sample_rate_hz, tail_seconds, seed)` 下，经 `daw_freeze_track` → `daw_unfreeze_track` → `daw_freeze_track` 重复冻结产出的 `asset_meta.sha256_hex` 必须 100% 逐字节一致。

#### 2.2 `daw_unfreeze_track`

- **输入 Schema（`additionalProperties: false`）**：
  - `track_id`: `integer`（必填，`>= 1`）
  - `expected_revision`: `integer`（可选，乐观并发期望修订号）
  - `mode`: `"commit" | "preview"`（可选，默认 `"commit"`）
  - `label`: `string`（可选，非空事务标签；缺省生成 `"Unfreeze track <id>"`）
- **输出 Schema**：
  ```json
  {
    "mode": "commit",
    "track_id": 2,
    "revision": 13,
    "outcome": { "revision": 13, "transaction_id": 10, "diff": {} },
    "detailed_diff": {},
    "previous_asset_id": 101,
    "previous_sha256_hex": "<64-char-lowercase-hex>",
    "freeze_state": { "status": "unfrozen" }
  }
  ```
- **前置约束**：对未冻结轨道调用 `daw_unfreeze_track` 返回 `ERR_MODEL_OR_PATCH_INVARIANT (-32003)`（`data.code = "track_not_frozen"`）。

#### 2.3 `daw_bounce_in_place`

- **输入 Schema（`additionalProperties: false`）**：
  - `track_id`: `integer`（必填，`>= 1`）
  - `target_mode`: `"replace_clips_in_place" | "new_audio_track_mute_source"`（必填，显式声明并轨目标模式，拒绝隐式默认值）
  - `range_ticks`: `{ "start_tick": integer, "end_tick": integer }`（可选；省略时覆盖源轨全量活跃内容区间，提供时要求 `start_tick < end_tick`）
  - `tail_seconds`: `number`（可选，默认 `2.0`，范围 `0.0..=30.0`，有限非负）
  - `normalize_peak_dbfs`: `number`（可选，范围 `-60.0..=0.0`，有限数；省略时不执行峰值归一化）
  - `sample_rate_hz`: `integer`（可选，默认 `48000`）
  - `seed`: `integer`（可选，默认 `0`）
  - `expected_revision`: `integer`（可选，乐观并发期望修订号）
  - `mode`: `"commit" | "preview"`（可选，默认 `"commit"`）
  - `label`: `string`（可选，非空事务标签）
  - `policy`: `AcousticGatePolicy`（可选，复用 `schema::gate_policy_schema()`）
  - `enforce_acoustic_gate`: `boolean`（可选，默认 `false`）
- **输出 Schema**：
  ```json
  {
    "mode": "commit",
    "source_track_id": 2,
    "target_track_id": 5,
    "created_track": true,
    "source_muted": true,
    "target_mode": "new_audio_track_mute_source",
    "clip_id": 204,
    "asset_id": 102,
    "sha256_hex": "<64-char-lowercase-hex>",
    "sample_rate_hz": 48000,
    "frame_count": 384000,
    "tail_frames": 96000,
    "revision": 14,
    "outcome": { "revision": 14, "transaction_id": 11, "diff": {} },
    "detailed_diff": {},
    "acoustic_report": {},
    "acoustic_verdict": {},
    "export_summary": {},
    "compact_loudness": "-14.0 LUFS | -1.2 dBTP"
  }
  ```
- **冻结态互斥守卫**：当 `target_mode == "replace_clips_in_place"` 且源轨处于 `Frozen` 状态时，直接返回 `ERR_TRACK_FROZEN_WRITE_PROTECTED (-32006)`；当 `target_mode == "new_audio_track_mute_source"` 时，源轨只读静音（属于后级混音器控制），允许对冻结轨直接并轨到新音频轨。

#### 2.4 `daw_analyze_track_stems`

- **输入 Schema（`additionalProperties: false`）**：
  - `track_ids`: `integer[]`（可选；省略时评估当前工程全部轨道；提供时不可为空数组且不可包含不存在的 `TrackId`，否则分别返回 `-32602` / `-32002`）
  - `mode`: `"commit" | "preview"`（可选，默认 `"commit"`，选择读取主总线或当前试听候选快照）
  - `range_ticks`: `{ "start_tick": integer, "end_tick": integer }`（可选；省略时按各轨完整事件区间或工程有效长度评估）
  - `sample_rate_hz`: `integer`（可选，默认 `48000`）
  - `seed`: `integer`（可选，默认 `0`）
  - `max_duration_secs`: `number`（可选，默认 `DEFAULT_MAX_RENDER_DURATION_SECS` 即 `60.0`）
  - `cpu_saving_threshold`: `number`（可选，范围 `0.0..=1.0`，默认 `0.15`，用于筛选 `freeze_recommended` 推荐阈值）
- **高负载轨道冻结推荐确定性排序契约**：
  - `stems` 数组按 `track_id` 升序返回全部请求轨道的遥测详情（含 `is_frozen` 状态）；
  - `freeze_recommendations` 仅包含当前**未冻结**（`!is_frozen`）且满足推荐条件（`freeze_recommended == true` 或 `estimated_cpu_saving_ratio >= cpu_saving_threshold` 且 `active_dsp_nodes > 0`）的轨道，严格按以下四级键确定性排序：
    1. `freeze_recommended` 降序（`true` 优先于 `false`）
    2. `estimated_cpu_saving_ratio` 降序（使用 `b.total_cmp(&a)` 保证浮点全序）
    3. `active_dsp_nodes` 降序
    4. `track_id` 升序（确定性平手决胜）
- **输出 Schema**：
  ```json
  {
    "mode": "commit",
    "revision": 11,
    "sample_rate_hz": 48000,
    "seed": 0,
    "analyzed_track_count": 4,
    "frozen_track_count": 1,
    "recommended_freeze_count": 2,
    "stems": [
      {
        "track_id": 1,
        "track_name": "Lead Synth",
        "is_frozen": false,
        "rms_dbfs": -16.4,
        "lufs_integrated": -15.8,
        "true_peak_dbtp": -2.1,
        "tail_duration_secs": 1.35,
        "active_dsp_nodes": 6,
        "estimated_cpu_saving_ratio": 0.42,
        "freeze_recommended": true
      }
    ],
    "freeze_recommendations": [
      {
        "rank": 1,
        "track_id": 1,
        "track_name": "Lead Synth",
        "active_dsp_nodes": 6,
        "estimated_cpu_saving_ratio": 0.42,
        "reason": "high_dsp_load"
      }
    ]
  }
  ```

### 3. 乐观并发校验与结构化错误码映射（`crates/unbound-daw-mcp/src/error.rs`）

1. **乐观并发校验**：
   - 所有 3 个写入工具（`daw_freeze_track`、`daw_unfreeze_track`、`daw_bounce_in_place`）在执行耗时离线渲染**之前**，先调用 `McpSessionHost::verify_bus_revision(expected_revision, &[])`（预览模式下核验 `session.base_revision()`），实现快速失败（Fail-Fast），避免在修订号已过期时浪费离线渲染算力；
   - 渲染完成后再次经由 `McpSessionHost::execute_commands(..., expected_revision, mode)` 走 `TransactionBus::dispatch_checked` 执行原子提交，确保无 TOCTOU 窗口；冲突时稳定返回 `ERR_BASE_REVISION_CONFLICT (-32001)`、`data.code = "base_revision_conflict"` 及完整 `RevisionConflict`。
2. **新增 JSON-RPC 错误码与 `data` 载荷规范**：

   | 错误来源 | JSON-RPC 错误码 | `data.code` | 附加 `data` 字段 |
   | :--- | :---: | :--- | :--- |
   | `BusError::TrackFrozenWriteProtected { track_id }`（对齐 `CoreError::TrackFrozenWriteProtected`） | `ERR_TRACK_FROZEN_WRITE_PROTECTED (-32006)` | `"track_frozen_write_protected"` | `track_id: u64`, `remediation: "call daw_unfreeze_track before mutating track content"` |
   | `BusError::TrackAlreadyFrozen(track_id)` | `ERR_MODEL_OR_PATCH_INVARIANT (-32003)` | `"track_already_frozen"` | `track_id: u64` |
   | `BusError::TrackNotFrozen(track_id)` | `ERR_MODEL_OR_PATCH_INVARIANT (-32003)` | `"track_not_frozen"` | `track_id: u64` |
   | `expected_revision` 不匹配 | `ERR_BASE_REVISION_CONFLICT (-32001)` | `"base_revision_conflict"` | `expected_revision`, `actual_revision`, `conflict` |
   | 未知 `track_id` | `ERR_ENTITY_OR_ID (-32002)` | `"track_not_found"` | 无 |
   | `enforce_acoustic_gate == true` 且声学门禁失败 | `ERR_TELEMETRY_RENDER_INVALID (-32005)` | `"acoustic_gate_failed"` | `verdict`, `export_summary` |
   | 未知字段、空 `track_ids`、非法 `tail_seconds` / `normalize_peak_dbfs` / `range_ticks` | `JSONRPC_INVALID_PARAMS (-32602)` | `"invalid_params"` | `field` |

3. **只读资源同步扩展（Wave 2）**：
   - `crates/unbound-daw-mcp/src/resources/mod.rs` 中的 `TrackSummary` 可按需补充 `is_frozen: bool` 字段（不破坏既有字段兼容），便于 Agent 通过 `daw://project/tracks` 快速读取全工程冻结态。

### 4. Wave 1B / Wave 2 文件边界与工程红线

- **Wave 1B 独占新增文件（与 Track A / C 零交集）**：
  - `crates/unbound-daw-mcp/src/tools/freeze.rs`（目标 `< 380` LOC）
  - `crates/unbound-daw-mcp/src/service/freeze_service.rs`（目标 `< 420` LOC）
  - `crates/unbound-daw-mcp/tests/integration/e8_freeze_mcp.rs`（目标 `< 450` LOC，覆盖全链路闭环、冻结写保护拦截、乐观并发冲突、声学门禁阻断、高负载推荐排序与 SHA-256 确定性）
- **Wave 2 总装接线文件（Wave 1B 严禁触碰）**：
  - `crates/unbound-daw-mcp/src/lib.rs`（重导出 `ERR_TRACK_FROZEN_WRITE_PROTECTED` 等公开符号）
  - `crates/unbound-daw-mcp/src/error.rs`（接入 `-32006` 错误码与 `BusError::TrackFrozenWriteProtected` 映射）
  - `crates/unbound-daw-mcp/src/tools/mod.rs`（挂载 `pub mod freeze;` 与 4 个工具分发分支）
  - `crates/unbound-daw-mcp/src/service/mod.rs`（挂载 `mod freeze_service;`）
  - `crates/unbound-daw-mcp/src/protocol/schema/mod.rs`（注册 `e8_freeze_tool_descriptors()`）
  - `crates/unbound-daw-mcp/tests/integration/main.rs`（挂载 `mod e8_freeze_mcp;`）
- **不可妥协红线**：
  - `unbound-daw-mcp` 零 UI/GPU 依赖，零 `cpal` / `tokio` / `midir` / `rfd` 依赖；
  - 全部新增/修改 `.rs` 文件 `< 600` LOC，0 `unsafe` / 0 `extern` / 0 解释性注释；
  - 保持单一 `tests/integration/main.rs` 集成测试入口。

## Considered Options

- **将 `TrackFrozenWriteProtected` 复用现有 `ERR_MODEL_OR_PATCH_INVARIANT (-32003)` 而不新增 `-32006`**：虽然省去一个错误码常量，但 Agent 无法在 JSON-RPC 顶层 `error.code` 区分普通模型不变量错误与可自动恢复的“轨道冻结写保护”状态；独立分配 `ERR_TRACK_FROZEN_WRITE_PROTECTED = -32006` 延续了 `error.rs` 中 `-32001..-32005` 的语义分段，且便于客户端与测试稳定断言。
- **在 `daw_bounce_in_place` 中为 `target_mode` 提供隐式默认值（如默认替换源轨片段）**：替换源轨片段属于高影响结构变更，隐式默认值违背“显式优于隐式（Pit of Success）”原则，容易导致 Agent 误覆盖原始 MIDI/音频轨；强制必填 `target_mode` 可在参数校验阶段彻底消除误操作。
- **仅在 `TransactionBus` 提交阶段检查 `expected_revision` 而不在渲染前预检**：冻结/并轨离线渲染耗费数倍于纯内存事务的 CPU 时间，若修订号已过期仍执行完整渲染再丢弃结果会拖慢 Agent 迭代节奏；采用“渲染前预检 + `dispatch_checked` 原子校验”双保险，兼顾性能与并发安全。

## Consequences

- Agent 获得完整的“分轨负载诊断 → 冻结/原地并轨 → 统一 `AcousticGatePolicy` 声学验收 → 解冻/一键 Undo 回滚”自动化闭环。
- 冻结态轨道的破坏性写入在 MCP 层统一返回结构化 `-32006`（`track_frozen_write_protected`）并附带 `track_id` 与修复指引，避免静默失败或模糊报错。
- Wave 0 冻结共享契约与 `BusError::TrackFrozenWriteProtected` 后，Wave 1B 与 Wave 1A / Wave 1C 零文件冲突并行推进，Wave 2 仅需极小范围接线即可完成全栈合龙。
