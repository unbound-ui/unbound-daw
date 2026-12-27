# 0016：白盒物理建模合成器深化、Send/母带空间 FX 增强、统一声学门禁与扩展声学特征

**Status**: accepted

我们决定在 `unbound-daw-dsp` 与 `unbound-daw-core` 中深化纯 Rust 白盒物理建模合成器、增强 Send 路由平滑与空间/母带效果器、将 `dsp`/`mcp`/桌面导出全面收敛至 Wave 0 统一 `AcousticGatePolicy`，并扩展 `OfflineRenderer` / `DetailedAcousticReport` 输出频谱质心、频谱滚降、包络轮廓与 YIN 基频估计特征，直接支撑主线 1（`E3-audio-to-patch-mcp`）的白盒音色自动寻优闭环：

1. **纯 Rust 白盒物理建模合成器深化（严禁外部采样库、黑盒神经网络、C++ FFI 或 VST3）**：
   - **拨弦物理建模深化（`synth.pluck`，向后兼容增强）**：
     - 保留 Epoch 2 全部 5 个既有参数（`damping`、`brightness`、`decay_factor`、`pick_position`、`gain`）及其默认值与合法范围，确保 Schema v1 旧工程声学兼容；
     - 新增 4 个纯物理可解释参数（全部带默认值、通过 `set_float_param_by_hash` 支持实时平滑与自动化/调制目标绑定）：
       - `body_resonance`（`[0.0, 1.0]`，默认 `0.0` 保持旧工程零变化）：并联二阶双峰琴箱共鸣滤波（低频空气腔共振 ~115 Hz + 高频面板共振 ~260 Hz）模拟木吉他/拨弦箱体共鸣；
       - `inharmonicity`（`[0.0, 1.0]`，默认 `0.0`）：环内串联一阶全通色散滤波器（allpass dispersion），模拟钢弦/钢琴弦刚度引起的高频泛音微拉伸；
       - `mute_amount`（`[0.0, 1.0]`，默认 `0.0`）：制音/手掌闷音阻尼系数，在高频吸收与环路衰减间联动，实现清脆拨弦到闷音节奏吉他的连续过渡；
       - `stereo_spread`（`[0.0, 1.0]`，默认 `0.5`）：控制按音高分布的立体声像展宽幅度。
     - 全部 16 voice 的定长延迟线与新增双峰/色散滤波器状态均在 `CompiledRenderPlan::compile` 阶段一次性预分配，音频热路径严格零堆分配。
   - **新增数字波导吹管物理建模合成器（`synth.wind`，新增节点）**：
     - 8-voice 确定性抢占（空闲 → 最早 Release → 最老 Trigger）纯 Rust 数字波导吹管引擎，模拟长笛/竖笛/单簧管类管乐物理声道：
       - **编译期预分配管腔延迟线**：按 `sample_rate` 一次性预分配覆盖最低 MIDI 音高 `36` 的定长管腔延迟线 + 一阶 Thiran 全通分数延迟插值确保精确音准；
       - **非线性气息/簧片激发反射**：由显式 `RenderSeed` 派生的 `DeterministicRng` 产生可控气息湍流噪声，经气压包络与软饱和非线性反射函数（`tanh` 截断型簧片/气哨特性）注入管腔，严防过吹数值发散；
       - **白盒物理参数集**：`breath_pressure`（`[0.1, 1.0]`，气息压力）、`reed_stiffness`（`[0.0, 1.0]`，簧片/唇口刚度）、`blow_noise`（`[0.0, 0.5]`，气息噪比）、`bore_damping`（`[0.0, 0.95]`，管口辐射高频阻尼）、`attack_ms`（`[5.0, 1000.0]`）、`release_ms`（`[10.0, 2000.0]`）、`vibrato_rate_hz`（`[0.5, 12.0]`）、`vibrato_depth_cents`（`[0.0, 80.0]`）与 `gain`（`[0.0, 2.0]`）。
     - 内建每声部直流消除滤波器与 `flush_denormal` 保护，所有连续参数均接入 `ParamSmoother` 与 `set_float_param_by_hash`。
   - **`DspNodeRegistry` 自描述元数据统一暴露**：
     - 为 `synth.wind`、增强版 `synth.pluck` 及新增空间 FX 注册完整 `DspNodeDescriptor` / `DspParamMeta`（自然中文 `display_name`、分组 `group`、范围、默认值、步进、单位、`ParamCurve`），自动派生 `core::NodeSpec`，使主线 1 Audio-to-Patch 优化器与主线 3 白盒参数抽屉无需硬编码即可发现并遍历新参数空间。

2. **Send/Return 路由深化与母带/空间 FX 增强**：
   - **Send 路由样本级平滑**：为 `CompiledSend` 补充 `gain_smoother: ParamSmoother`（初始化调用 `reset` 锁定初值），支持 `SetTrackSendGain` 实时微调与自动化/调制矩阵驱动，消除发送电平突变导致的拉链噪声。
   - **立体声合唱/空间调制效果器（`fx.stereo_chorus`，新增）**：
     - 纯 Rust 双声道 2-tap 正交相位（$0^\circ / 90^\circ$）LFO 调制短延迟线，编译期按 `sample_rate` 一次性预分配最大 `40 ms` 循环缓冲（热路径零分配），采用线性/三次分数延迟插值与 `flush_denormal` 保护；
     - 白盒参数：`rate_hz`（`[0.05, 8.0]`）、`depth_ms`（`[0.0, 15.0]`）、`delay_ms`（`[2.0, 25.0]`）、`feedback`（`[0.0, 0.7]` 硬钳制防自激）、`stereo_width`（`[0.0, 2.0]`）与 `mix`（`[0.0, 1.0]`）。
   - **母带立体声声场成像器（`fx.stereo_imager`，新增）与混响低切增强（`fx.reverb`）**：
     - `fx.stereo_imager`：纯 Rust 零延迟 M/S 声场塑形器，通过二阶 Linkwitz-Riley / Butterworth 分频将低于 `mono_bass_hz`（`[20.0, 300.0]`，默认 `120.0 Hz`）的低频收束为单声道（消除低频相位抵消），对中高频段施加 `width`（`[0.0, 2.0]`，默认 `1.0`）M/S 展宽与 `balance`（`[-1.0, 1.0]`）声场平衡，输出端带 `output_gain_db` 与样本级平滑。
     - `fx.reverb` 增量补充可选参数 `low_cut_hz`（`[20.0, 500.0]`，默认 `80.0 Hz`），对混响湿声施加一阶/二阶高通清理低频浑浊，保持旧工程完全兼容。

3. **全面迁移至 Wave 0 统一 `AcousticGatePolicy`（彻底消除 `dsp`/`mcp` 双定义漂移）**：
   - 由 Wave 0 在 `crates/unbound-daw-core/src/acoustic.rs` 冻结单一权威声学契约（零 DSP / 音频 / UI 依赖）：
     - 数据模型：`SILENCE_DBFS = -144.0`、`BandEnergies`、`SpectralBandProfile`、`EnvelopeProfile`、`PitchEstimate`、`ExtendedAcousticFeatures`、`AcousticReport`、`DetailedAcousticReport`；
     - 门禁策略与判定：`AcousticGateProfile::{CleanMix, SaturatedSoundDesign, Custom}`、`BandAssertion`、`BandAssertions`、`AcousticGatePolicy`、`GateVerdictStatus::{Pass, Warning, Fail}`、`GateFindingSeverity::{Warning, Fail}`、`GateFinding`、`AcousticGateVerdict` 及权威判定函数 `AcousticGatePolicy::evaluate(&self, report: &DetailedAcousticReport) -> AcousticGateVerdict`。
   - **冻结权威档位默认阈值**：
     - `CleanMix`：`min_rms_dbfs = -60.0`、`max_true_peak_dbtp = -1.0`、`max_dc_offset = 0.01`、`max_clip_sample_count = 0`、`min_integrated_lufs = -24.0`、`max_integrated_lufs = -6.0`、`max_nan_inf = 0`；
     - `SaturatedSoundDesign`：`min_rms_dbfs = -60.0`、`max_true_peak_dbtp = -0.1`、`max_dc_offset = 0.02`、`max_clip_ratio = 0.005`、`min_integrated_lufs = -24.0`、`max_integrated_lufs = -3.0`、`max_nan_inf = 0`。
   - `crates/unbound-daw-dsp/src/telemetry.rs` 移除旧独立 `AcousticGatePolicy` / `AcousticGateResult` 重复定义，直接 `pub use unbound_daw_core::acoustic::*;` 重导出，保证 `dsp` 离线门禁、`mcp` 自验与桌面导出胶囊三端口径 100% 统一。

4. **扩展离线声学特征（直接支撑主线 1 Audio-to-Patch 寻优）**：
   - 在 `DetailedAcousticReport` 中新增 `#[serde(default)] pub acoustic_features: Option<ExtendedAcousticFeatures>`（`analyze_stereo_slices_detailed` 与 `OfflineRenderer::render_buffer_detailed` / `render_to_wav_detailed` 始终产出 `Some(...)`，旧 `render_buffer` / `render_to_wav` 保持签名向后兼容）：
     - **频谱质心与频谱滚降（纯 Rust Radix-2 Cooley-Tukey FFT，零 `rustfft` 外部依赖、零 `unsafe`）**：
       - 对单声道混音信号 $m[n] = \frac{1}{2}(L[n] + R[n])$ 加 `N = 2048` 点 Hann 窗、`hop = 1024`（不足 2048 帧时零填充单帧）计算确定性幅度谱 $|X_t[k]|$；
       - `spectral_centroid_hz: f64`：跨有能量帧的幅度加权平均频谱质心（Hz）；
       - `spectral_rolloff_85_hz: f64` 与 `spectral_rolloff_95_hz: f64`：累计幅度能量分别达到总能量 `85%` 与 `95%` 的截止频率（Hz）；
       - `spectral_flatness: f64`：谱平坦度（几何均值与算术均值之比，区分乐音与噪声/打击乐）。
     - **包络轮廓特征（`EnvelopeProfile`）**：
       - 以 `10 ms` 窗长计算短时 RMS 包络序列，提取 `attack_time_ms: f64`（从峰值 `-40 dB` 门限上升至 `90%` 峰值的时间）、`decay_time_ms: f64`（从峰值回落至峰值 `-12 dB` 的时间）、`crest_factor_db: f64`（`peak_dbfs - rms_dbfs`）以及 `envelope_rms_curve: [f64; 16]`（将全段等分为 16 槽的归一化 `[0.0, 1.0]` RMS 轮廓，直接供 Audio-to-Patch 计算目标与候选的包络 L2 误差）。
     - **基频估计（`PitchEstimate`，纯 Rust YIN / CMNDF 算法）**：
       - 在 `N = 2048`、`hop = 1024` 帧上对滞后区间 $\tau \in [\lfloor f_s / 2000 \rfloor, \lceil f_s / 40 \rceil]$ 计算差分函数与累积均值归一化差分函数（CMNDF），以绝对门限 `0.15` 结合抛物线插值估计每帧基频；
       - 汇总输出 `fundamental_hz: Option<f64>`（有声帧能量加权中位基频，静音或无调性噪声返回 `None`）、`confidence: f64`（`1.0 - min_cmndf ∈ [0.0, 1.0]`）与 `voiced_ratio: f64`（有声帧占比）。
   - 所有新增特征均为纯离线分析（非音频回调热路径），纯 `f64` 确定性运算，同输入两次运行结果比特级一致。

## Considered Options

- **引入 `rustfft` / `aubio` / `pitch-detection` 等外部依赖或 C FFI 计算频谱质心与基频**：增加依赖树体积、潜在 `unsafe` 代码面或跨平台编译风险；离线声学分析的 `N = 2048` Radix-2 FFT 与 YIN CMNDF 仅需约 150 行纯 Rust 确定性 `f64` 代码，零外部依赖、零 `unsafe` 且跨平台行为完全可控。
- **使用外部采样包（SoundFont / SFZ / WAV）或神经网络声码器实现吹管与琴箱共鸣**：违背纯 Rust 白盒合成红线，且参数不可解释、无法被 Audio-to-Patch 精准微调；纯算法数字波导吹管与二阶双峰琴箱共鸣具备全白盒参数、确定性渲染与毫秒级编译优势。
- **继续保留 `dsp` 与 `mcp` 两套独立的 `AcousticGatePolicy` 仅通过文档约定数值对齐**：Epoch 2 审计已证实双定义必然导致 `CleanMix` True Peak（`-0.05` vs `-1.0 dBTP`）与 DC 偏移（`0.005` vs `0.02`）漂移；下沉至 `unbound-daw-core::acoustic` 作为单一权威类型彻底杜绝口径分叉。
- **在 `AcousticReport`（核心轻量结构体）中直接塞入大型频谱数组**：会增加所有轻量调用方与日志序列化的冗余负担；将扩展特征封装在 `DetailedAcousticReport.acoustic_features: Option<ExtendedAcousticFeatures>` 并标注 `#[serde(default)]`，兼顾向后兼容与 Audio-to-Patch 丰富特征需求。

## Consequences

- `unbound-daw-dsp` 维持零 UI / GPU / WebView / `cpal` / `tokio` / 外部 FFT 依赖，全仓维持零 `unsafe` 与零解释性源码注释。
- 主线 1（`E3-audio-to-patch-mcp`）在 Wave 1 可直接消费 `unbound-daw-core::acoustic` 的统一 `AcousticGatePolicy` 与 `DetailedAcousticReport`（含频谱质心/滚降/包络轮廓/YIN 基频），并通过 `DspNodeRegistry` 自动发现 `synth.wind`、增强版 `synth.pluck` 与新增空间 FX 参数，零耦合完成 Audio-to-Patch 寻优闭环。
- 桌面导出胶囊在 Wave 2 Consolidator 接入 `OfflineRenderer::render_to_wav_detailed` 后，将与 MCP 和无头门禁呈现 100% 一致的 `integrated_lufs` / `true_peak_dbtp` 权威读数。
