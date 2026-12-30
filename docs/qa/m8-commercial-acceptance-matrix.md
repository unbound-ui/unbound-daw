# M8 商业级全场景双平台多模态终验矩阵（Issue #276）

本文档定义 `unbound-daw` M5–M8 商业级全场景终验矩阵（画廊 ID：`m8-commercial-release`），覆盖 **Windows + Linux 双平台 × 深/浅双主题 × 标准 1600×900 / HiDPI 1.5× / 窄视口 1024×720** 的视觉静态帧、真实 UI 触发带声 H.264 `+faststart` 录屏、Spotify `-14 LUFS` 母带与全分轨 Stem 导出及响度合规证书 SHA-256 校验。

## 1. 独占写边界（Exclusive Scope Lock）

本终验矩阵严格限定于以下 5 个文件：

- `.github/visual-manifest.toml`
- `.github/visual-scenarios/m8-commercial-matrix.json`
- `.github/visual-scenarios/run-m8-visual-capture.mjs`
- `.github/visual-scenarios/check-visual-coverage.mjs`
- `docs/qa/m8-commercial-acceptance-matrix.md`

## 2. 场景覆盖矩阵（M5–M8）

### 2.1 静态视觉状态（WebP，q=84，硬上限 1 MiB）

| 状态 ID | 所属里程碑 | 视口与 DPI | 主题 | 验收目标 |
| :--- | :--- | :--- | :--- | :--- |
| `m8_core_workspace_arrangement` | M5 | `1600×900 @ 1.5×` | Dark + Light | 四栏主壳工作区、专业走带与双时基 LCD、时间轴与钢琴卷帘、双遍 WAV 确定性导出 |
| `m8_session_view_clip_launcher` | M6 | `1600×900 @ 1.5×` | Dark + Light | Session View 演奏视图与 Clip/场景启动网格（`Tab` 键真实交互切入） |
| `m8_mixer_fft_lufs_hidpi` | M5/M7 | `1280×800 @ 1.5×` | Dark + Light | 全景调音台与实时 FFT 频谱 / LUFS 响度计（走带播放驱动实时电平） |
| `m8_flagship_whitebox_synth_hidpi` | M7 | `1280×800 @ 1.5×` | Dark + Light | 旗舰白盒合成器音色设计工作区与实时滤波器参数调制 |
| `m8_hardware_prefs_dialog` | M8 | `1600×900 @ 1.5×` | Dark + Light | 硬件与音频驱动偏好设置弹窗（48 kHz 采样率与缓冲帧配置） |
| `m8_archive_relocator_dialog` | M8 | `1600×900 @ 1.5×` | Dark + Light | 工程归档元数据与丢失素材重定位器弹窗 |
| `m8_streaming_delivery_wizard` | M8 | `1600×900 @ 1.5×` | Dark + Light | 商业流媒体成品交付向导（Spotify `-14 LUFS` 母带 + 全分轨 Stem + 合规证书） |
| `m8_narrow_viewport_compact_hidpi` | M5–M8 | `1024×720 @ 1.5×` | Dark + Light | 窄视口自动折叠零重叠与实时母带可视化 |

### 2.2 端到端带声交互流（H.264 `+faststart` MP4 + AAC 非静音音轨）

| 流 ID | UI 触发动作 | 视频约束 | 音频门槛 | 覆盖链路 |
| :--- | :--- | :--- | :--- | :--- |
| `m8_commercial_release_workflow` | `daw.transport.play` | `libx264` / `yuv420p` / `CRF 28` / `15fps` / `+faststart` / `2–20s` / `< 4 MiB` | `aac` 48kHz 立体声，峰值 `>= -50 dBFS` | 编曲工作区 → Session View → 旗舰白盒合成器 → 全景混音台 + 播放带声采集 → 硬件偏好 → 归档重定位 → 流媒体交付向导（Spotify `-14 LUFS`）→ 深/浅主题热切 |

## 3. 声学与流媒体交付合规硬门槛

1. **双遍确定性混音（WAV）**：`unbound-daw-mixdown.wav` 与 `unbound-daw-mixdown-pass2.wav` 逐字节 SHA-256 一致；`acoustic-report.json` 中 `clip_sample_count == 0` 且 `nan_inf_count == 0`。
2. **带声录屏非静音门禁**：通过 `ffmpeg -af volumedetect` 实测 MP4 音轨峰值 `max_volume >= -50 dBFS`，且 ISO BMFF 容器包含音频轨道（`mp4a` / `soun`）与前置 `moov`（`+faststart`）。
3. **Spotify `-14 LUFS` 母带与全分轨导出**：
   - 自动验证 24-bit WAV（母带 + 全分轨 Stem）、24-bit FLAC 与 OGG Vorbis 产出文件非空。
   - 自动验证 `*_compliance_certificate.json` 与 `*_compliance_certificate.md` 合规证书存在且非空。
   - 逐文件重新计算 SHA-256 并与合规证书内 `sha256_hex` 严格比对，不一致即硬失败。

## 4. 本地执行与 CI 对账命令

### 4.1 覆盖对账与自测

```bash
node .github/visual-scenarios/check-visual-coverage.mjs --self-test
node .github/visual-scenarios/verify-visual-upload.mjs --self-test
```

### 4.2 双平台实拍采集

```bash
# Linux（Xvfb + Mesa Lavapipe）
xvfb-run -a -s "-screen 0 1600x900x24" \
  node .github/visual-scenarios/run-m8-visual-capture.mjs \
  --platform linux --output-dir .visual-artifacts/linux

# Windows（原生桌面）
node .github/visual-scenarios/run-m8-visual-capture.mjs \
  --platform windows --output-dir .visual-artifacts/windows
```

### 4.3 产物目录硬校验与上传校验

```bash
# 校验本地采集产物包（WebP 尺寸与去重、MP4 +faststart 与音频峰值、声学报告与流媒体合规证书）
node .github/visual-scenarios/check-visual-coverage.mjs --artifacts-dir .visual-artifacts/linux
node .github/visual-scenarios/check-visual-coverage.mjs --artifacts-dir .visual-artifacts/windows

# 校验 GitHub Discussions 画廊闭环与所有 user-attachments 返回 HTTP 200
node .github/visual-scenarios/check-visual-coverage.mjs --live-github --closure-mode advisory --verify-uploads
node .github/visual-scenarios/verify-visual-upload.mjs --urls-file <urls.txt>
```
