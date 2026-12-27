# 0026：音频轨（AudioClip）核心模型、DSP 波形峰值金字塔与 16-tap Blackman-Sinc 渲染及 `smf.rs` 模块化拆分

**Status**: accepted

我们决定在保持 Schema v1 100% 向后兼容、零新增第三方音频解码/重采样依赖的前提下，在 `unbound-daw-core` 中引入强类型 `AudioAssetRef` / `AudioClip` 与多级 `WaveformPeaks` 核心模型，在 `unbound-daw-dsp` 中复用既有 `hound` 与 16-tap Blackman-windowed Sinc 重采样核实现离线与实时双路径 `max_abs_diff == 0.0`、零堆分配的音频片段混合播放与 4 级波形峰值金字塔提取，并将已超 900 LOC 阈值的 `crates/unbound-daw-core/src/smf.rs`（`1,061` LOC）按职责无损拆分为高内聚目录模块 `crates/unbound-daw-core/src/smf/`。具体确立四项架构决策：

1. **Schema v1 兼容的音频资产与 `AudioClip` 核心模型（`crates/unbound-daw-core/src/audio_clip.rs` + `id.rs` / `model.rs` / `bus.rs` / `persistence.rs`）**：
   - **强类型标识符扩展（`id.rs`）**：
     - 通过既有 `define_id!` 宏新增 `AudioAssetId` 与 `AudioClipId`，在 `IdAllocator` 中补充 `allocate_audio_asset` 与 `allocate_audio_clip`，并将二者纳入 `Project::validate` 的 `max_id` 同步校验。
   - **领域模型与纯数据波形摘要（`audio_clip.rs`）**：
     - `AudioFadeCurve`：`#[serde(rename_all = "snake_case")]` 枚举 `Linear`（默认）| `EqualPower` | `Exponential`；
     - `AudioAssetRef`：`{ id: AudioAssetId, name: NonEmptyString, relative_path: String, sample_rate_hz: u32, channels: u16, frame_count: u64, content_fnv1a_64: u64, extra_fields: BTreeMap<String, serde_json::Value> }`；其中 `name` 仅保存安全显示名、`relative_path` 拒绝将裸宿主机系统路径暴露至面向用户 UI 文案，`content_fnv1a_64` 复用 `autosave::fnv1a_64` 校验音频文件内容一致性；
     - `AudioClip`：`{ id: AudioClipId, asset_id: AudioAssetId, name: NonEmptyString, start: Tick, duration: TickDuration, source_offset_frames: u64, gain_db: GainDb, fade_in_ticks: u64, fade_out_ticks: u64, fade_curve: AudioFadeCurve, muted: bool, extra_fields: BTreeMap<String, serde_json::Value> }`；
     - `WaveformPeakBucket { min_l: f32, max_l: f32, min_r: f32, max_r: f32 }`、`WaveformPeakLevel { frames_per_bucket: u32, buckets: Vec<WaveformPeakBucket> }` 与 `WaveformPeaks { source_sample_rate_hz: u32, source_frame_count: u64, channels: u16, levels: Vec<WaveformPeakLevel> }`：纯内存渲染摘要，不序列化入 `.udaw` 主工程 JSON 以防工程文件膨胀，供 `dsp` 生成与桌面 `views/timeline/waveform.rs` 零耦合消费。
   - **Schema v1 零破坏挂接、模型校验与跨平台原子持久化**：
     - 在 `Project` 新增 `#[serde(default)] pub audio_assets: BTreeMap<AudioAssetId, AudioAssetRef>`，在 `Track` 新增 `#[serde(default)] pub audio_clips: BTreeMap<AudioClipId, AudioClip>`；旧版 `.udaw` 工程文件零迁移直接加载。
     - `Project::validate` / `Track::validate` 强制校验：
       1. `audio_assets` 与 `audio_clips` 键值 ID 一致；
       2. `AudioAssetRef::sample_rate_hz ∈ 8_000..=192_000`、`channels ∈ 1..=8`、`frame_count > 0`；
       3. 每个 `AudioClip::asset_id` 必须命中 `project.audio_assets`（否则返回 `ModelError::DanglingAudioAsset`），且 `source_offset_frames < asset.frame_count`；
       4. 同轨 `audio_clips` 之间 `TickRange` 严格不重叠（否则返回 `ModelError::OverlappingAudioClips`）；
       5. 淡入/淡出时长不变量：`fade_in_ticks.saturating_add(fade_out_ticks) <= duration.get()`（否则返回 `ModelError::InvalidAudioClipFades`）。
     - `persistence::decode_json` 同步采集 `audio_assets` 与 `audio_clips` 的 `extra_fields` 发出 `LoadWarning::UnknownField` 并保留未知字段往返；所有音频工程或缓存文件原子写盘沿用 `persistence::write_bytes_atomic` 规范（`OpenOptions::new().write(true)` 后 `sync_all()`，父目录 `sync_all()` 仅限 `#[cfg(unix)]`，彻底规避 Windows `FlushFileBuffers` `os error 5`）。
   - **事务命令扩展（`bus.rs`）**：
     - `Command::RegisterAudioAsset { asset: AudioAssetRef }`
     - `Command::RemoveAudioAsset { asset_id: AudioAssetId }`（若仍被任意轨道的 `AudioClip` 引用则返回 `BusError::AudioAssetInUse(asset_id)`）
     - `Command::AddAudioClip { track_id: TrackId, clip: AudioClip }`
     - `Command::UpdateAudioClip { track_id: TrackId, clip: AudioClip }`
     - `Command::RemoveAudioClip { track_id: TrackId, clip_id: AudioClipId }`

2. **DSP 立体声 WAV 资产加载、16-tap Blackman-Sinc 重采样与双路径零分配渲染（`crates/unbound-daw-dsp/src/audio_clip.rs`）**：
   - **零新增外部依赖的立体声安全加载（复用 `hound` 与 `wav_import` 核）**：
     - 严禁引入新音频解码或重采样第三方 crate；在 `crates/unbound-daw-dsp/src/audio_clip.rs` 复用 `hound` 与 `wav_import` 的 16-tap Blackman-windowed Sinc 重采样算法（`SINC_HALF_TAPS = 8`，下采样截止 $f_c = 0.45 \cdot \min(f_{\text{in}}, f_{\text{out}})$，零浮点随机性），支持 PCM 8/16/24/32-bit 与 IEEE Float 32-bit 立体声/单声道/多声道安全解码：
       - 单声道输入对称复制到 L/R；立体声输入直通 L/R；3–8 声道输入按偶数/奇数声道等权归并至 L/R；
       - 防 OOM 与坏数据守卫：文件硬上限 `MAX_AUDIO_CLIP_WAV_BYTES = 128 MiB`、时长硬上限 `MAX_AUDIO_CLIP_DURATION_SECS = 600.0s`、采样率 `8_000..=192_000 Hz`、逐样本拦截 `NaN` / `±Inf`，解码同时计算 `content_fnv1a_64` 与 `WaveformPeaks`，封装为不可变 `DecodedAudioAsset { asset_id, sample_rate_hz, left: Arc<[f32]>, right: Arc<[f32]>, content_fnv1a_64, peaks }`；
       - 定义不可变资产库 `AudioAssetStore`（内部 `BTreeMap<AudioAssetId, Arc<DecodedAudioAsset>>`）。
   - **编译期预重采样与零分配渲染不变量**：
     - 在 `CompiledRenderPlan` 新增 `compile_with_assets(project, sample_rate, seed, registry, assets: &AudioAssetStore)`（保留既有 `compile(...)` 以空 `AudioAssetStore` 委托，100% 向后兼容现有调用点与测试）。
     - 在**非实时编译期**完成全部耗算与内存分配：
       1. 若 `DecodedAudioAsset::sample_rate_hz != target_sample_rate.get()`，分别对 `left`/`right` 执行确定性 16-tap Blackman-Sinc 重采样并缓存为 `Arc<[f32]>`；若采样率一致则零拷贝共享 `Arc<[f32]>`；
       2. 使用 `Timebase` 精确有理数换算每个未静音 `AudioClip` 的 `start_frame: u64`、`end_frame: u64`、`source_offset_frames: u64`（按采样率比精确缩放）、线性增益 $g = 10^{\text{gain\_db}/20}$、以及 `fade_in_frames` / `fade_out_frames`，产出按 `start_frame` 升序排列的 `CompiledAudioClip` 列表挂入 `CompiledTrack::audio_clips`。
     - **实时与离线统一热路径（`max_abs_diff == 0.0`）**：
       - `RenderKernel::process_block` 在每个 `BLOCK_FRAMES = 128` 块内，针对当前轨道 `compiled_track.audio_clips` 中与 `[block_start, block_end)` 有交集的片段，逐样本读取预重采样 `left`/`right` 切片，乘以 `linear_gain * fade_gain(rel_frame, clip_frames, fade_in, fade_out, curve)` 并累加至轨道音频缓冲（`Linear`: $t$；`EqualPower`: $\sin(\frac{\pi}{2} t)$ 淡入 / $\cos(\frac{\pi}{2} t)$ 淡出；`Exponential`: $t^2$ 淡入 / $(1-t)^2$ 淡出），随后统一进入音轨 `PatchGraph` FX 链、Send 与 Bus 路由。
       - 音频片段渲染热路径严格 **0 堆分配 / 0 锁 / 0 文件 I/O / 0 `unsafe`**，纳入 `assert_no_alloc` 1024-block 硬门禁；`OfflineRenderer`（同步提供 `render_buffer_with_assets` / `render_to_wav_with_assets`）与实时播放共用同一 `CompiledAudioClip` 与 `RenderKernel::process_block`，在同目标同优化档位下保证 `max_abs_diff == 0.0`、零 `NaN`/`Inf`、双平台导出 WAV 逐字节一致。

3. **4 级降采样波形峰值金字塔与 $O(\text{columns})$ 视口查询（`crates/unbound-daw-dsp/src/waveform.rs`）**：
   - 固定 4 级 MIP 金字塔粒度常量：`WAVEFORM_PYRAMID_BUCKET_SIZES: [u32; 4] = [64, 256, 1024, 4096]`（每级 4× 降采样）。
   - `build_waveform_peaks(left: &[f32], right: &[f32], sample_rate_hz: u32, channels: u16) -> WaveformPeaks`：
     - 第 0 级（64 帧/桶）单趟扫描源样本计算每桶 `(min_l, max_l, min_r, max_r)`（末尾不足 64 帧的尾桶按实际帧数统计，不补零误拉包络）；
     - 第 1–3 级由上一级每 4 个相邻桶直接做 `min`/`max` 归约生成，总内存开销低于原始音频的 `6.5%`；
   - `query_waveform_envelope(peaks: &WaveformPeaks, start_frame: u64, frame_span: u64, target_columns: usize) -> Vec<WaveformPeakBucket>`：
     - 根据 `frames_per_col = frame_span / target_columns.max(1)` 自动选取满足 `frames_per_bucket <= frames_per_col` 的最粗匹配金字塔层（若全部大于则回退至 64 帧层），按列范围归约输出严格长度为 `target_columns` 的包络切片；确保桌面时间轴在任意缩放比例与 60fps 滚动画布下维持常数级渲染开销。

4. **`crates/unbound-daw-core/src/smf.rs`（`1,061` LOC）按职责模块化拆分方案（A5-3 减债）**：
   - 现状：`crates/unbound-daw-core/src/smf.rs` 已达 `1,061` LOC（`35,341` B），超过单文件 900 LOC 警戒线，将公开类型/错误定义、VLQ/有理数二进制原语、SMF 解析状态机、音轨映射与 SMF 编码器耦合于单文件内。
   - 拆分方案：以目录模块 `crates/unbound-daw-core/src/smf/` 替代原单文件 `smf.rs`，每个子文件控制在 `< 350` LOC，严格保持 `unbound_daw_core::smf::*` 与 `unbound_daw_core::*` 全部公开签名、常量、错误变体及既有 `e4_smf_autosave` 集成测试 **100% 零破坏兼容**：

| 目标文件 | 预估行数 | 职责边界与归属符号 |
| :--- | ---: | :--- |
| `smf/mod.rs` | ~45 | 子模块声明与全量 `pub use` 重导出（对外零路径变化） |
| `smf/types.rs` | ~195 | `DEFAULT_SMF_MAX_*` 常量、公开选项/报告/警告/错误类型及内部 `RawNote`/`ParsedTrack`/`ParseAccumulator`/`ScaledNote`/`ExportNoteEvent` |
| `smf/binary.rs` | ~130 | 边界安全字节读取（`read_u8`/`read_slice`/`skip_bytes`）、VLQ 编解码（`read_vlq`/`write_vlq`）与 `u128` 精确有理数缩放（`scale_tick`/`div_rounded_u128`） |
| `smf/reader.rs` | ~315 | `import_smf_bytes` 入口、`MThd`/`MTrk` 块校验与 Running Status / Meta / Channel Voice 解析状态机（`parse_track`/`close_note`） |
| `smf/mapping.rs` | ~155 | 多轨分组策略（`group_parsed_tracks`）、默认白盒乐器参数填充（`default_params_for_kind`）与 `Project` 装配 |
| `smf/writer.rs` | ~200 | `export_smf_bytes` 入口、`Format0`/`Format1` 轨道编排与 Meta/音符编码原语（`write_meta_*`/`write_note_events`） |

## Considered Options

- **在实时音频回调中按块在线运行 16-tap Blackman-Sinc 重采样而非编译期预重采样**：在线重采样虽节省一份重采样内存，但在高轨数重叠 Clip 与频繁 Seek/Loop 边界处极易引入相位截断差异，难以保证离线与实时双路径 `max_abs_diff == 0.0` 且显著抬高实时 CPU 抖动；编译期按目标 `SampleRate` 一次性确定性预重采样（同采样率零拷贝共享 `Arc<[f32]>`）使热路径退化为纯只读线性查表与淡入淡出乘法，彻底锁定双路径逐样本一致与零分配安全。
- **将 `WaveformPeaks` 直接序列化写入 `.udaw` 主工程 JSON**：会令几分钟长度的音频工程 JSON 膨胀数 MB，破坏 `.udaw` 人类与 Agent 白盒可读性及 Git 友好性；仅将 `AudioAssetRef` 元数据与 `content_fnv1a_64` 写入 `.udaw`，`WaveformPeaks` 在加载解码时确定性生成并驻留内存缓存。
- **暂缓拆分 `core/src/smf.rs`（1,061 LOC）或改动其公开模块路径**：不拆分会令核心 crate 持续积累千行巨石文件，改动公开路径则会破坏现有调用方与集成测试；采用 `smf/{mod,types,binary,reader,mapping,writer}.rs` 内部模块化拆分实现零破坏降债。

## Consequences

- Wave 0 冻结 `AudioAssetId`/`AudioClipId`、`core::audio_clip` 契约、`Project::audio_assets`、`Track::audio_clips` 及 `Command::{RegisterAudioAsset, RemoveAudioAsset, AddAudioClip, UpdateAudioClip, RemoveAudioClip}` 后，Wave 1A 可在 `core/src/{audio_clip.rs, smf/**}` 与 `dsp/src/{audio_clip.rs, waveform.rs, plan.rs, kernel.rs, offline.rs}` 独立落地，Wave 1C 可并行开发时间轴波形绘制组件 `views/timeline/waveform.rs`，零文件冲突。
- `unbound-daw-dsp` 零新增外部 crate 依赖即可交付防御完备的音频轨播放、重采样与 4 级波形金字塔，同时保持 `core`/`dsp`/`mcp` 零 UI/GPU/音频驱动依赖与 `assert_no_alloc` 实时零分配门禁。
- `crates/unbound-daw-core/src/smf/` 拆分后全员单文件 `< 350` LOC，核心 crate 彻底消除千行大文件技术债。
