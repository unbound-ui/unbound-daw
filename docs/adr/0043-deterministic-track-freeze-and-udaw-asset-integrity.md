# 0043：无损轨道冻结状态机、写保护守卫与 .udaw 资产完整性架构决策

**Status**: accepted

我们决定在 Epoch 8 Track A（Milestone `#22` `E8-track-a-freeze-bounce-core`，Spec Issue `#158`，基线 `main` @ `d57fdd8c06eb64400a5ae4fe97dfb62a04d107a0`）中，为 Unbound DAW 冻结无损轨道冻结/解冻（Track Freeze / Unfreeze）领域状态机、冻结写保护守卫、Undo/Redo 事务对称性，以及 `.udaw` 工程包冻结资产 SHA-256 持久化与 Schema v1 向后兼容契约。本文档作为 Wave 0 共享契约冻结与 Wave 1A 并行实现的唯一架构基准。

## 1. 上下文与现有仓库符号对齐

截至基线 `d57fdd8c06eb64400a5ae4fe97dfb62a04d107a0`，`crates/unbound-daw-core` 的关键既有符号如下：

- `Track`（`crates/unbound-daw-core/src/model/types.rs`）：派生 `Debug, Clone, PartialEq, Eq, Serialize, Deserialize`，包含 `id: TrackId`、`name: NonEmptyString`、`mute: bool`、`solo: bool`、`gain_db: GainDb`、`pan: Pan`、`color_index: u8`、`output_target: BusTarget`、`sends: BTreeMap<SendId, BusSend>`、`record_arm: TrackRecordArm`、`patch: PatchGraph`、`clips: BTreeMap<ClipId, MidiClip>`、`audio_clips: BTreeMap<AudioClipId, AudioClip>` 与 `extra_fields`。
- `Command` 与 `CommitOutcome`（`crates/unbound-daw-core/src/bus/command.rs`）：`Command` 派生 `Debug, Clone, PartialEq, Eq, Serialize, Deserialize` 且带 `#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]`；当前 `crates/unbound-daw-core/src/bus/` 尚无 `event.rs`。
- 错误体系：现有 `crates/unbound-daw-core/src/bus/error.rs` 定义 `BusError`，`crates/unbound-daw-core/src/model/error.rs` 定义 `ModelError`，尚无顶层 `CoreError` 别名。
- 工程包持久化（`crates/unbound-daw-core/src/bundle.rs`）：已内置纯 Rust `sha256_hex(bytes: &[u8]) -> String`、`BUNDLE_FORMAT_VERSION_V1 = 1`、`assets/<sha256>.wav` 去重存储、`save_project_bundle`、`load_project_bundle`、`load_project_bundle_lenient` 及 `BundleError`。

为保证 Wave 0 契约与既有代码 100% 兼容且零破坏性变更，以下所有新增符号均严格按现有 derive 约束与 serde 规范设计。

## 2. 无损轨道冻结状态机与 Schema v1 兼容策略

### 2.1 Wave 0 冻结契约（`crates/unbound-daw-core/src/freeze.rs`）

```rust
use serde::{Deserialize, Serialize};

use crate::id::AudioAssetId;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FreezeAssetMeta {
    pub asset_id: AudioAssetId,
    pub sha256_hex: String,
    pub sample_rate: u32,
    pub channels: u16,
    pub frame_count: u64,
    pub tail_frames: u64,
    pub source_revision: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TrackFreezeState {
    #[default]
    Unfrozen,
    Frozen(FreezeAssetMeta),
}
```

### 2.2 字段不变量与校验规则

`FreezeAssetMeta` 在 `Project::validate` 及 `freeze_ops.rs` 中强制校验：

1. `sha256_hex`：长度必须为 `64` 且全部为小写十六进制字符（`0-9`、`a-f`）。
2. `sample_rate`：必须在 `MIN_AUDIO_ASSET_SAMPLE_RATE_HZ..=MAX_AUDIO_ASSET_SAMPLE_RATE_HZ`（`8_000..=192_000`）范围内，并与所引用 `AudioAssetRef.sample_rate_hz` 一致。
3. `channels`：必须在 `MIN_AUDIO_ASSET_CHANNELS..=MAX_AUDIO_ASSET_CHANNELS`（默认双声道 `2`，范围 `1..=8`）内，并与 `AudioAssetRef.channels` 一致。
4. `frame_count`：必须 `> 0`，且与 `AudioAssetRef.frame_count` 一致；`tail_frames <= frame_count`。
5. 引用完整性：`asset_id` 必须存在于 `Project::audio_assets` 中。

### 2.3 `Track` 扩展与 Schema v1 向后兼容

在 `crates/unbound-daw-core/src/model/types.rs` 的 `Track` 结构体中新增字段：

```rust
#[serde(default)]
pub freeze_state: TrackFreezeState,
```

- **向后兼容**：Schema v1 的 `project.json` 与既有 `.udaw` 工程包不包含 `freeze_state` 字段，反序列化时经 `#[serde(default)]` 自动还原为 `TrackFreezeState::Unfrozen`，无需提升 `PROJECT_SCHEMA_VERSION` 或 `BUNDLE_FORMAT_VERSION_V1`。
- **`Eq` 约束保持**：`FreezeAssetMeta` 全部由整数、`AudioAssetId` 与 `String` 构成，天然实现 `Eq`，不破坏 `Track` 的既有 `PartialEq, Eq` 派生。
- **无损源数据保留**：状态从 `Unfrozen -> Frozen(meta)` 迁移时，轨道的 `patch`、`clips`（MIDI 片段）与 `audio_clips` 完整保留且不做任何删改；`Frozen(meta) -> Unfrozen` 仅切换状态并解除写保护，所有原始编辑数据立即可继续修改。

## 3. 冻结写保护守卫（`CoreError::TrackFrozenWriteProtected`）

### 3.1 `CoreError` 与 `BusError` 兼容桥接

在 `crates/unbound-daw-core/src/bus/error.rs` 中为 `BusError` 新增变体，并在 `bus/mod.rs` 与 `lib.rs` 导出类型别名 `pub type CoreError = BusError;`：

```rust
// crates/unbound-daw-core/src/bus/error.rs
#[error("track {track_id} is frozen and write-protected")]
TrackFrozenWriteProtected { track_id: TrackId },

// crates/unbound-daw-core/src/bus/mod.rs & crates/unbound-daw-core/src/lib.rs
pub type CoreError = BusError;
```

由此，`CoreError::TrackFrozenWriteProtected { track_id }` 与 `BusError::TrackFrozenWriteProtected { track_id }` 在类型系统层面完全等价，下游（Wave 1A、Track B、Track C 与 CLI/GUI 桥接层）可无缝使用任一命名。

### 3.2 冻结轨道命令守卫矩阵

当目标轨道满足 `matches!(track.freeze_state, TrackFreezeState::Frozen(_))` 时，`TransactionBus` 的 `apply` 管线在变更生效前执行冻结守卫：

| 类别 | 命令列表 | 行为 |
| --- | --- | --- |
| 破坏性推子前编辑（拦截） | `ReplaceTrackPatch`、`SetPatchNodeParam`、`SetPatchNodeBypass`、`AddMidiClip`、`RemoveMidiClip`、`MoveMidiClip`、`RenameMidiClip`、`SplitMidiClip`、`DuplicateMidiClip`、`AddMidiNote`、`RemoveMidiNote`、`UpdateMidiNote`、`CommitRecordedMidiTake`、`SetTrackRecordArm`、`AddAudioClip`、`UpdateAudioClip`、`RemoveAudioClip`、`SetAudioClipStretchMode` | 拒绝并返回 `CoreError::TrackFrozenWriteProtected { track_id }` |
| 重复冻结与覆盖并轨（拦截） | 已冻结轨道再次执行 `FreezeTrack`；`BounceTrackInPlace` 且 `target_mode == BounceTargetMode::ReplaceClipsInPlace` | 拒绝并返回 `CoreError::TrackFrozenWriteProtected { track_id }` |
| 冻结资产删除保护（拦截） | `RemoveAudioAsset { asset_id }` 且存在任一已冻结轨道的 `FreezeAssetMeta.asset_id == asset_id` | 拒绝并返回 `CoreError::TrackFrozenWriteProtected { track_id }` |
| 推子前自动化/调制（拦截） | `UpsertAutomationLane`、`RemoveAutomationLane`、`UpsertAutomationPoint`、`RemoveAutomationPoint`、`UpsertModulationRoute` 指向已冻结轨道的 Patch 节点参数 | 拒绝并返回 `CoreError::TrackFrozenWriteProtected { track_id }` |
| 推子后混音控制（放行） | `SetTrackParams`（`name`/`mute`/`solo`/`gain_db`/`pan`）、`SetTrackColor`、`SetTrackOutput`、`UpsertTrackSend`、`RemoveTrackSend`、指向推子后参数的自动化 | 正常放行并生效，保证冻结后可继续混音 |
| 生命周期与非覆盖并轨（放行） | `UnfreezeTrack`、`RemoveTrack`、`BounceTrackInPlace`（`NewAudioTrackMuteSource` 仅读取源轨并静音源轨） | 正常放行 |

## 4. Command / BusEvent 契约与 Undo/Redo 事务对称性

### 4.1 新增 Command（`crates/unbound-daw-core/src/bus/command.rs`）

```rust
FreezeTrack {
    track_id: TrackId,
    asset_meta: FreezeAssetMeta,
},
UnfreezeTrack {
    track_id: TrackId,
},
BounceTrackInPlace {
    options: BounceInPlaceOptions,
    rendered_clip: AudioClip,
    #[serde(default)]
    created_track: Option<Track>,
},
```

### 4.2 新增领域事件模块（`crates/unbound-daw-core/src/bus/event.rs`）

```rust
use serde::{Deserialize, Serialize};

use crate::id::{AudioAssetId, AudioClipId, TrackId};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum BusEvent {
    TrackFrozen {
        track_id: TrackId,
        asset_id: AudioAssetId,
        sha256_hex: String,
    },
    TrackUnfrozen {
        track_id: TrackId,
    },
    TrackBouncedInPlace {
        source_track_id: TrackId,
        target_track_id: TrackId,
        clip_id: AudioClipId,
        sha256_hex: String,
    },
}
```

`CommitOutcome`（`crates/unbound-daw-core/src/bus/command.rs`）新增：

```rust
#[serde(default)]
pub events: Vec<BusEvent>,
```

### 4.3 Undo / Redo 事务对称性

1. **完整状态对称**：`TransactionBus` 采用原子事务与 `Project` 快照历史栈。单事务内若包含 `RegisterAudioAsset + FreezeTrack` 或 `BounceTrackInPlace`，失败时整个事务零副作用回滚；提交成功后执行 `Undo -> Redo`，`Track::freeze_state`、`Track::clips`、`Track::audio_clips`、`Track::patch`、`Track::mute` 与 `Project::audio_assets` 均 100% 精确还原。
2. **事件对称派发**：`dispatch` / `commit_preview` 依据执行的命令产出 `BusEvent`；`undo` / `redo` 比对事务前后各轨道的 `freeze_state` 变更，自动补发逆向/正向 `TrackUnfrozen` / `TrackFrozen` 事件，使实时音频桥接层无需轮询即可同步冻结缓存。
3. **典型链路**：`FreezeTrack -> 写保护拦截 -> Undo（回到 Unfrozen，写保护解除）-> Redo（回到 Frozen，写保护恢复）-> UnfreezeTrack` 必须全程可逆且 `Project` 深度相等。

## 5. `.udaw` 工程包冻结资产 SHA-256 持久化与校验

沿用 `crates/unbound-daw-core/src/bundle.rs` 的 `BUNDLE_FORMAT_VERSION_V1 = 1` 目录布局（`manifest.json`、`project.json`、`assets/<sha256>.wav`），在 Wave 1A 扩展如下完整性规则：

1. **保存校验（`save_project_bundle`）**：
   - 遍历 `project.tracks`，对每条 `TrackFreezeState::Frozen(meta)` 检查 `meta.asset_id` 已注册于 `project.audio_assets` 且输入字节表 `asset_bytes` 包含对应 WAV 字节。
   - 计算输入 WAV 字节的 `sha256_hex(bytes)`，强制断言等于 `meta.sha256_hex`；不一致时立即中止保存并返回 `BundleError::AssetChecksumMismatch`。
   - 资产以 `assets/<sha256>.wav` 写入并通过原子目录替换落盘，多条轨道共享同一内容哈希时自动内容寻址去重。
2. **严格加载校验（`load_project_bundle`）**：
   - 除既有 `manifest.assets` 条目哈希校验外，新增冻结资产三方交叉校验：`FreezeAssetMeta.sha256_hex == BundledAssetEntry.sha256 == sha256_hex(loaded_bytes)`。
   - 任一冻结资产缺失返回 `BundleError::MissingAsset`，任一字节篡改返回 `BundleError::AssetChecksumMismatch`。
   - 波形峰值金字塔（`WaveformPeaks`，沿用 `WAVEFORM_PYRAMID_BUCKET_SIZES = [64, 256, 1024, 4096]`）由验证后的冻结 WAV 确定性重建，保证重新加载后 UI 波形视图完好无损。
3. **宽松加载降级（`load_project_bundle_lenient`）**：
   - 若冻结资产缺失或校验失败，记录 `MissingBundledAsset` 诊断条目并将受影响轨道的 `freeze_state` 降级为 `TrackFreezeState::Unfrozen`，确保用户原始 MIDI/Patch/音频片段零丢失且工程仍可打开。

## 6. Wave 0 / Wave 1A 边界与文件围栏

- **Wave 0（共享契约冻结）**：仅提交类型、枚举、Command、BusEvent、`CoreError` 别名与 `Track::freeze_state` 字段定义（`core/src/freeze.rs`、`core/src/model/types.rs`、`core/src/bus/{command,event,error,mod}.rs`、`core/src/lib.rs`）。
- **Wave 1A（独占围栏）**：在 `core/src/freeze_ops.rs`、`core/src/bundle.rs`、`core/tests/integration/e8_track_a.rs` 中实现冻结守卫、事务应用与 `.udaw` 冻结资产校验，不修改 `core/src/lib.rs`、`core/src/bus/mod.rs` 等 Wave 2 总装文件。

## Considered Options

1. **方案 A（采纳）：`Track::freeze_state` 挂接 `FreezeAssetMeta` + 复用 `Project::audio_assets` 与 `bundle.rs` `assets/<sha256>.wav` + `pub type CoreError = BusError`**
   - 零破坏性变更，Schema v1 无缝兼容，内容寻址自动去重，Undo/Redo 快照天然对称。
2. **方案 B（否决）：升级 `.udaw` 至 Format v2 并新增独立 `freeze_assets/` 目录与独立 `CoreError` 枚举**
   - 会破坏既有 Schema v1 工具链与跨 Track 错误类型统一，增加大量重复资产管理代码。
3. **方案 C（否决）：冻结时清空 `Track::patch` / `clips` 并将原数据序列化存入外部备份字段**
   - 破坏现有只读检查与预览路径，增加序列化冗余与局部恢复不一致风险。

## Consequences

- **正向收益**：无损冻结/解冻、写保护、Undo/Redo 与 `.udaw` SHA-256 校验形成闭环；Schema v1 旧工程零迁移成本；Track B（离线音频编辑）与 Track C（UI 冻结徽章与波形渲染）可在 Wave 0 后立即并行消费冻结契约。
- **约束与成本**：Wave 1A 必须在所有轨道级命令入口保持写保护矩阵同步更新；新增轨道写命令时需在回归测试中补充冻结写保护用例。
