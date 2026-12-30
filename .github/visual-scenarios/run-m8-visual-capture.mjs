#!/usr/bin/env node
import { spawn, spawnSync } from "node:child_process";
import crypto from "node:crypto";
import fs from "node:fs";
import http from "node:http";
import path from "node:path";

const REPO_ROOT = process.cwd();
const DEFAULT_MANIFEST = path.join(REPO_ROOT, ".github", "visual-manifest.toml");
const DEFAULT_SCENARIO = path.join(REPO_ROOT, ".github", "visual-scenarios", "m8-commercial-matrix.json");
const DEFAULT_TRANSITION_MS = 260;
const DEFAULT_MILESTONE_MS = 650;

function detectPlatform() {
  if (process.platform === "win32") return "windows";
  if (process.platform === "darwin") return "macos";
  return "linux";
}

function parseArgs(argv) {
  const opts = {
    outputDir: path.join(REPO_ROOT, ".visual-artifacts", detectPlatform()),
    platform: detectPlatform(),
    scenarioPath: DEFAULT_SCENARIO,
    manifestPath: DEFAULT_MANIFEST,
    only: "",
    binPath: process.env.VISUAL_APP_BIN || "",
    ffmpegBin: process.env.VISUAL_FFMPEG_BIN || "ffmpeg",
  };
  for (let i = 0; i < argv.length; i += 1) {
    const a = argv[i];
    if (a === "--output-dir") opts.outputDir = path.resolve(argv[++i]);
    else if (a === "--platform") opts.platform = String(argv[++i] || opts.platform).toLowerCase();
    else if (a === "--scenario") opts.scenarioPath = path.resolve(argv[++i]);
    else if (a === "--manifest") opts.manifestPath = path.resolve(argv[++i]);
    else if (a === "--only") opts.only = String(argv[++i] || "");
    else if (a === "--bin") opts.binPath = path.resolve(argv[++i]);
    else if (a === "--ffmpeg-bin") opts.ffmpegBin = argv[++i];
  }
  return opts;
}

function sleep(ms) {
  return new Promise((resolve) => setTimeout(resolve, Math.max(0, ms)));
}

let httpQueue = Promise.resolve();
function enqueueHttp(fn) {
  const next = httpQueue.then(fn, fn);
  httpQueue = next.catch(() => {});
  return next;
}

function isTransientHttpError(err) {
  const msg = String(err?.message || err || "");
  return (
    msg.includes("10035") ||
    msg.includes("ECONNRESET") ||
    msg.includes("EPIPE") ||
    msg.includes("socket hang up") ||
    msg.includes("WouldBlock")
  );
}

function httpRequestJsonOnce(baseUrl, method, reqPath, payload = null, timeoutMs = 25000) {
  return enqueueHttp(
    () =>
      new Promise((resolve, reject) => {
        const url = new URL(reqPath, baseUrl);
        const bodyStr = payload !== null ? JSON.stringify(payload) : "";
        const headers = {
          Connection: "close",
          Accept: "application/json",
        };
        if (payload !== null) {
          headers["Content-Type"] = "application/json";
          headers["Content-Length"] = Buffer.byteLength(bodyStr);
        }
        const req = http.request(
          {
            hostname: url.hostname,
            port: Number(url.port),
            path: url.pathname + url.search,
            method,
            headers,
            agent: false,
            timeout: timeoutMs,
          },
          (res) => {
            const chunks = [];
            res.on("data", (c) => chunks.push(c));
            res.on("end", () => {
              const raw = Buffer.concat(chunks).toString("utf8");
              let parsed = null;
              try {
                parsed = raw ? JSON.parse(raw) : {};
              } catch {
                parsed = { raw };
              }
              if (res.statusCode && res.statusCode >= 200 && res.statusCode < 300) {
                resolve(parsed);
              } else {
                reject(new Error(`HTTP ${res.statusCode} ${method} ${reqPath}: ${raw.slice(0, 400)}`));
              }
            });
          },
        );
        req.on("timeout", () => {
          req.destroy(new Error(`HTTP timeout ${method} ${reqPath}`));
        });
        req.on("error", reject);
        if (payload !== null) req.write(bodyStr);
        req.end();
      }),
  );
}

async function httpRequestJson(baseUrl, method, reqPath, payload = null, timeoutMs = 25000) {
  let lastErr = null;
  for (let attempt = 0; attempt < 4; attempt += 1) {
    try {
      return await httpRequestJsonOnce(baseUrl, method, reqPath, payload, timeoutMs);
    } catch (err) {
      lastErr = err;
      if (attempt < 3 && isTransientHttpError(err)) {
        await sleep(250 * (attempt + 1));
        continue;
      }
      throw err;
    }
  }
  throw lastErr;
}

function resolveAppBin(opts) {
  if (opts.binPath && fs.existsSync(opts.binPath)) return opts.binPath;
  const ext = process.platform === "win32" ? ".exe" : "";
  const candidates = [
    path.join(REPO_ROOT, "target", "debug", `unbound-daw${ext}`),
    path.join(REPO_ROOT, "target", "release", `unbound-daw${ext}`),
    path.resolve(REPO_ROOT, "..", "unbound-daw", "target", "debug", `unbound-daw${ext}`),
    path.resolve(REPO_ROOT, "..", "unbound-daw", "target", "release", `unbound-daw${ext}`),
  ];
  for (const c of candidates) {
    if (fs.existsSync(c)) return c;
  }
  throw new Error("unbound-daw binary not found; build it first with cargo build --bin unbound-daw");
}

function readPngDimensions(pngBuf) {
  if (!pngBuf || pngBuf.length < 24) return null;
  if (pngBuf[0] !== 0x89 || pngBuf[1] !== 0x50 || pngBuf[2] !== 0x4e || pngBuf[3] !== 0x47) {
    return null;
  }
  return {
    width: pngBuf.readUInt32BE(16),
    height: pngBuf.readUInt32BE(20),
  };
}

function buildClientAreaFilter(pngBuf, targetWidth, targetHeight) {
  const dims = readPngDimensions(pngBuf);
  if (!dims) {
    return `scale=${targetWidth}:${targetHeight}:flags=lanczos`;
  }
  if (dims.width === targetWidth && dims.height === targetHeight) {
    return "";
  }
  const dw = dims.width - targetWidth;
  const dh = dims.height - targetHeight;
  if (dw >= 0 && dh >= 0 && dw <= 48 && dh <= 96) {
    const x = Math.floor(dw / 2);
    const y = Math.max(0, dh - x);
    return `crop=${targetWidth}:${targetHeight}:${x}:${y}`;
  }
  return `scale=${targetWidth}:${targetHeight}:flags=lanczos`;
}

async function waitForControlPlane(runtimeDir, pid, timeoutMs = 30000) {
  const instancesDir = path.join(runtimeDir, "instances");
  const deadline = Date.now() + timeoutMs;
  while (Date.now() < deadline) {
    if (fs.existsSync(instancesDir)) {
      const files = fs.readdirSync(instancesDir).filter((f) => f.endsWith(".json"));
      for (const f of files) {
        try {
          const data = JSON.parse(fs.readFileSync(path.join(instancesDir, f), "utf8"));
          if (data.pid === pid && data.addr) {
            const baseUrl = data.addr.startsWith("http") ? data.addr : `http://${data.addr}`;
            const health = await httpRequestJson(baseUrl, "GET", "/health");
            if (health && health.ok) {
              const wins = await httpRequestJson(baseUrl, "GET", "/windows");
              if (Array.isArray(wins) ? wins.length > 0 : (wins.windows?.length ?? 0) > 0) {
                return baseUrl;
              }
            }
          }
        } catch {
          // retry until ready
        }
      }
    }
    await sleep(250);
  }
  throw new Error(`control plane failed to become ready within ${timeoutMs}ms`);
}

function convertPngToWebp(ffmpegBin, pngPath, webpPath, targetWidth, targetHeight) {
  const pngBuf = fs.readFileSync(pngPath);
  const vf = buildClientAreaFilter(pngBuf, targetWidth, targetHeight);
  const args = ["-y", "-loglevel", "error", "-i", pngPath];
  if (vf) {
    args.push("-vf", vf);
  }
  args.push("-c:v", "libwebp", "-quality", "84", webpPath);
  const res = spawnSync(ffmpegBin, args, { encoding: "utf8", timeout: 30000 });
  if (res.status !== 0) {
    throw new Error(`ffmpeg webp encode failed: ${res.stderr || res.status}`);
  }
}

function encodeFramesToMp4(ffmpegBin, framesDir, fps, crf, mp4Path, targetWidth, targetHeight, audioWavPath = "") {
  const vf = `scale=${targetWidth}:${targetHeight}:flags=lanczos,pad=ceil(iw/2)*2:ceil(ih/2)*2`;
  const args = [
    "-y",
    "-loglevel",
    "error",
    "-framerate",
    String(fps),
    "-i",
    path.join(framesDir, "frame_%04d.png"),
  ];
  if (audioWavPath) {
    if (!fs.existsSync(audioWavPath) || fs.statSync(audioWavPath).size < 64) {
      throw new Error(`missing or empty audio mixdown wav for flow: ${audioWavPath}`);
    }
    args.push("-i", audioWavPath);
  }
  args.push(
    "-vf",
    vf,
    "-c:v",
    "libx264",
    "-pix_fmt",
    "yuv420p",
    "-crf",
    String(crf),
    "-r",
    String(fps),
  );
  if (audioWavPath) {
    args.push("-c:a", "aac", "-b:a", "128k", "-ar", "48000", "-ac", "2", "-shortest");
  } else {
    args.push("-an");
  }
  args.push("-movflags", "+faststart", mp4Path);
  const res = spawnSync(ffmpegBin, args, { encoding: "utf8", timeout: 90000 });
  if (res.status !== 0) {
    throw new Error(`ffmpeg mp4 encode failed: ${res.stderr || res.status}`);
  }
}

function measureMp4AudioPeakDb(ffmpegBin, mp4Path) {
  const res = spawnSync(
    ffmpegBin,
    ["-hide_banner", "-nostats", "-i", mp4Path, "-af", "volumedetect", "-f", "null", "-"],
    { encoding: "utf8", timeout: 30000 },
  );
  const stderr = `${res.stdout || ""}\n${res.stderr || ""}`;
  const m = stderr.match(/max_volume:\s*(-?[0-9]+(?:\.[0-9]+)?)\s*dB/i);
  if (!m) {
    throw new Error(`failed to measure max_volume on ${mp4Path}: ${stderr.slice(0, 400)}`);
  }
  return Number(m[1]);
}

async function capturePngBuffer(baseUrl, ffmpegBin, platform, fallbackPngPath, viewport) {
  try {
    const res = await httpRequestJson(baseUrl, "GET", "/screenshot", null, 25000);
    if (res && typeof res.base64 === "string" && res.base64.length > 64) {
      return Buffer.from(res.base64, "base64");
    }
  } catch {
    // fallback to display grab
  }
  const size = `${viewport.width}x${viewport.height}`;
  const inputArgs =
    platform === "windows"
      ? ["-f", "gdigrab", "-i", "desktop"]
      : ["-f", "x11grab", "-video_size", size, "-i", process.env.DISPLAY || ":99"];
  const res = spawnSync(
    ffmpegBin,
    ["-y", "-loglevel", "error", ...inputArgs, "-frames:v", "1", fallbackPngPath],
    { encoding: "utf8", timeout: 20000 },
  );
  if (res.status !== 0 || !fs.existsSync(fallbackPngPath)) {
    throw new Error(`screenshot capture failed on ${platform}: ${res.stderr || res.status}`);
  }
  return fs.readFileSync(fallbackPngPath);
}

function sha256Buf(buf) {
  return crypto.createHash("sha256").update(buf).digest("hex");
}

function sha256File(filePath) {
  return sha256Buf(fs.readFileSync(filePath));
}

function listFilesRecursive(dir) {
  const out = [];
  if (!fs.existsSync(dir)) return out;
  for (const entry of fs.readdirSync(dir, { withFileTypes: true })) {
    const full = path.join(dir, entry.name);
    if (entry.isDirectory()) {
      out.push(...listFilesRecursive(full));
    } else if (entry.isFile()) {
      out.push(full);
    }
  }
  return out;
}

function verifyDeliveryArtifacts(sourceDir, exportDir, deliveryConfig) {
  const files = listFilesRecursive(sourceDir);
  const jsonCerts = files.filter((f) => f.endsWith("_compliance_certificate.json"));
  const mdCerts = files.filter((f) => f.endsWith("_compliance_certificate.md"));
  if (jsonCerts.length === 0) {
    throw new Error(`missing streaming delivery JSON compliance certificate in ${sourceDir}`);
  }
  if (mdCerts.length === 0) {
    throw new Error(`missing streaming delivery Markdown compliance certificate in ${sourceDir}`);
  }

  const certPath = jsonCerts[0];
  const mdPath = mdCerts[0];
  const certDir = path.dirname(certPath);
  const cert = JSON.parse(fs.readFileSync(certPath, "utf8"));
  const mdText = fs.readFileSync(mdPath, "utf8");
  if (!mdText || mdText.trim().length < 32) {
    throw new Error(`empty or truncated Markdown compliance certificate: ${mdPath}`);
  }

  const certFiles = Array.isArray(cert.files) ? cert.files : [];
  if (certFiles.length < 2) {
    throw new Error(
      `expected master + stems in compliance certificate (>= 2 files), got ${certFiles.length}`,
    );
  }

  const verifiedFiles = [];
  for (const entry of certFiles) {
    const relOrName = entry.relative_path || entry.file_name || entry.path || "";
    const candidates = [
      path.isAbsolute(relOrName) ? relOrName : path.join(certDir, relOrName),
      path.join(sourceDir, path.basename(relOrName)),
      ...files.filter((f) => path.basename(f) === path.basename(relOrName)),
    ];
    const resolved = candidates.find((c) => c && fs.existsSync(c));
    if (!resolved) {
      throw new Error(`certificate file missing on disk: ${relOrName}`);
    }
    const stat = fs.statSync(resolved);
    if (stat.size <= 0) {
      throw new Error(`certificate file is empty: ${resolved}`);
    }
    const actualSha = sha256File(resolved);
    const expectedSha = String(entry.sha256_hex || "").toLowerCase();
    if (!expectedSha || actualSha.toLowerCase() !== expectedSha) {
      throw new Error(
        `SHA-256 mismatch for ${path.basename(resolved)}: expected=${expectedSha}, actual=${actualSha}`,
      );
    }
    verifiedFiles.push({
      file_name: path.basename(resolved),
      bytes: stat.size,
      sha256_hex: actualSha,
      kind: entry.kind || entry.role || (path.basename(resolved).includes("stem") ? "stem" : "master"),
    });
  }

  const wavFiles = files.filter((f) => f.toLowerCase().endsWith(".wav"));
  const flacFiles = files.filter((f) => f.toLowerCase().endsWith(".flac"));
  const oggFiles = files.filter((f) => f.toLowerCase().endsWith(".ogg"));
  const expectedFormats = Array.isArray(deliveryConfig?.formats) ? deliveryConfig.formats : ["wav24"];
  if (expectedFormats.some((f) => f.startsWith("wav")) && wavFiles.length === 0) {
    throw new Error("delivery verification failed: no WAV export artifact generated");
  }
  if (expectedFormats.some((f) => f.startsWith("flac")) && flacFiles.length === 0) {
    throw new Error("delivery verification failed: no FLAC export artifact generated");
  }
  if (expectedFormats.some((f) => f.startsWith("ogg")) && oggFiles.length === 0) {
    throw new Error("delivery verification failed: no OGG Vorbis export artifact generated");
  }

  const targetLufs =
    cert.target_lufs ?? cert.loudness_target_lufs ?? cert.preset?.target_lufs ?? deliveryConfig?.targetLufs ?? -14.0;
  const measuredLufs =
    cert.integrated_lufs ?? cert.measured_integrated_lufs ?? cert.master_integrated_lufs ?? cert.master?.integrated_lufs ?? null;
  const truePeakDbtp =
    cert.true_peak_dbtp ?? cert.measured_true_peak_dbtp ?? cert.master_true_peak_dbtp ?? cert.master?.true_peak_dbtp ?? null;
  const ceilingDbtp =
    cert.true_peak_ceiling_dbtp ?? cert.ceiling_dbtp ?? cert.preset?.ceiling_dbtp ?? deliveryConfig?.ceilingDbtp ?? -1.0;

  fs.mkdirSync(exportDir, { recursive: true });
  fs.copyFileSync(certPath, path.join(exportDir, path.basename(certPath)));
  fs.copyFileSync(mdPath, path.join(exportDir, path.basename(mdPath)));

  const summary = {
    ok: true,
    preset: deliveryConfig?.preset || "spotify",
    target_lufs: Number(targetLufs),
    ceiling_dbtp: Number(ceilingDbtp),
    measured_integrated_lufs: typeof measuredLufs === "number" ? measuredLufs : null,
    measured_true_peak_dbtp: typeof truePeakDbtp === "number" ? truePeakDbtp : null,
    json_certificate: path.basename(certPath),
    markdown_certificate: path.basename(mdPath),
    file_count: verifiedFiles.length,
    stem_count: Math.max(1, verifiedFiles.length - 1),
    formats_verified: {
      wav: wavFiles.length,
      flac: flacFiles.length,
      ogg: oggFiles.length,
    },
    sha256_verified: true,
    files: verifiedFiles,
  };
  fs.writeFileSync(
    path.join(exportDir, "delivery-compliance-summary.json"),
    JSON.stringify(summary, null, 2),
    "utf8",
  );
  return summary;
}

async function captureConvergedOpeningFrame(baseUrl, opts, tmpDir, viewport, initialTheme) {
  await httpRequestJson(baseUrl, "POST", "/ext", {
    method: "app.daw.theme.set",
    params: { theme: initialTheme },
    settle: true,
  });
  const settleMs = opts.platform === "windows" ? 700 : 450;
  await sleep(settleMs);

  let prevHash = "";
  let prevBuf = null;
  let warmupFramesDiscarded = 0;
  for (let attempt = 0; attempt < 6; attempt += 1) {
    const buf = await capturePngBuffer(
      baseUrl,
      opts.ffmpegBin,
      opts.platform,
      path.join(tmpDir, `flow_warmup_${attempt}.png`),
      viewport,
    );
    const hash = sha256Buf(buf);
    if (prevBuf && hash === prevHash) {
      return {
        frameBuf: buf,
        meta: {
          initialTheme,
          settleMs,
          converged: true,
          warmupFramesDiscarded,
          convergedSha256: hash.slice(0, 16),
        },
      };
    }
    if (prevBuf) {
      warmupFramesDiscarded += 1;
    }
    prevBuf = buf;
    prevHash = hash;
    await sleep(160);
  }
  return {
    frameBuf: prevBuf,
    meta: {
      initialTheme,
      settleMs,
      converged: false,
      warmupFramesDiscarded,
      convergedSha256: prevHash.slice(0, 16),
    },
  };
}

async function executeStep(baseUrl, step) {
  if (step.action === "wait_ready") {
    await httpRequestJson(baseUrl, "GET", "/inspect");
    return;
  }
  if (step.action === "wait_ms") {
    await sleep(Number(step.ms || 200));
    return;
  }
  if (step.action === "press_key") {
    const key = String(step.key || "");
    if (!key) {
      throw new Error("press_key step missing key");
    }
    await httpRequestJson(baseUrl, "POST", "/key", {
      key,
      ctrl: Boolean(step.ctrl),
      shift: Boolean(step.shift),
      alt: Boolean(step.alt),
      meta: Boolean(step.meta),
      settle: true,
    });
    return;
  }
  if (step.action === "control") {
    const method = step.name.startsWith("app.") ? step.name : `app.${step.name}`;
    try {
      await httpRequestJson(baseUrl, "POST", "/ext", {
        method,
        params: step.params ?? {},
        settle: true,
      }, 45000);
    } catch (err) {
      const msg = String(err?.message || err);
      const isLongExport =
        method === "app.daw.delivery.run" || method === "app.daw.m8.delivery.export";
      if (isLongExport && msg.includes("control plane request timed out")) {
        const deadline = Date.now() + 90000;
        let recovered = false;
        while (Date.now() < deadline) {
          await sleep(1000);
          try {
            const health = await httpRequestJson(baseUrl, "GET", "/health", null, 5000);
            if (health && health.ok) {
              recovered = true;
              break;
            }
          } catch {
            // UI thread still finishing synchronous export
          }
        }
        if (recovered) {
          await sleep(400);
          return;
        }
      }
      throw new Error(`step ${method} failed: ${msg}`);
    }
    return;
  }
  throw new Error(`unsupported step action: ${step.action}`);
}

async function launchAppInstance(appBin, opts, { runtimeDir, exportDir, logPath, viewport, scaleFactor }) {
  fs.mkdirSync(exportDir, { recursive: true });
  fs.mkdirSync(runtimeDir, { recursive: true });
  const spawnEnv = {
    ...process.env,
    UNBOUND_RUNTIME_DIR: runtimeDir,
    UNBOUND_THEME: "dark",
  };
  if (scaleFactor && Number.isFinite(scaleFactor)) {
    spawnEnv.UNBOUND_SCALE_FACTOR = String(scaleFactor);
  }
  if (opts.platform === "linux" && !spawnEnv.DISPLAY) {
    spawnEnv.DISPLAY = ":99";
  }
  const logFd = fs.openSync(logPath, "w");
  const args = [
    "--ctl",
    "--ctl-http",
    "--ctl-no-auth",
    "--export-dir",
    exportDir,
    "--width",
    String(viewport.width),
    "--height",
    String(viewport.height),
  ];
  const child = spawn(appBin, args, {
    cwd: REPO_ROOT,
    env: spawnEnv,
    stdio: ["ignore", logFd, logFd],
  });
  try {
    const baseUrl = await waitForControlPlane(runtimeDir, child.pid, 35000);
    for (let warm = 0; warm < 4; warm += 1) {
      try {
        await httpRequestJson(baseUrl, "GET", "/screenshot", null, 25000);
        break;
      } catch {
        await sleep(500);
      }
    }
    await sleep(300);
    return {
      baseUrl,
      close() {
        try {
          child.kill("SIGTERM");
        } catch {
          // ignore
        }
        try {
          fs.closeSync(logFd);
        } catch {
          // ignore
        }
      },
    };
  } catch (err) {
    try {
      child.kill("SIGTERM");
    } catch {
      // ignore
    }
    try {
      fs.closeSync(logFd);
    } catch {
      // ignore
    }
    throw err;
  }
}

async function runCapture(opts) {
  const scenario = JSON.parse(fs.readFileSync(opts.scenarioPath, "utf8"));
  const defaultViewport = scenario.viewport ?? { width: 1600, height: 900 };
  const exportDir = path.join(opts.outputDir, "exports");
  const runtimeDir = path.join(opts.outputDir, ".ctl-runtime");
  const tmpDir = path.join(opts.outputDir, ".tmp");
  fs.mkdirSync(exportDir, { recursive: true });
  fs.mkdirSync(runtimeDir, { recursive: true });
  fs.mkdirSync(tmpDir, { recursive: true });

  const appBin = resolveAppBin(opts);
  const health = {
    ok: true,
    platform: opts.platform,
    boardId: scenario.boardId || "m8-commercial-release",
    dwellTiers: scenario.dwellTiers ?? {
      transition: DEFAULT_TRANSITION_MS,
      milestone: DEFAULT_MILESTONE_MS,
    },
    errors: [],
    skippedActions: 0,
    capturedStates: [],
    capturedFlows: [],
    hidpiChecks: [],
    flowConvergence: {},
    audioChecks: {},
    deliveryChecks: null,
  };

  let primaryInstance = null;
  try {
    const allStates = (scenario.states ?? []).filter((s) => !opts.only || s.id === opts.only);
    const allFlows = (scenario.flows ?? []).filter((f) => !opts.only || f.id === opts.only);
    const primaryStates = allStates.filter((s) => !s.isolatedInstance);
    const isolatedStates = allStates.filter((s) => Boolean(s.isolatedInstance));

    if (primaryStates.length > 0) {
      primaryInstance = await launchAppInstance(appBin, opts, {
        runtimeDir,
        exportDir,
        logPath: path.join(opts.outputDir, "app.log"),
        viewport: defaultViewport,
      });
      for (const state of primaryStates) {
        const vp = state.viewport ?? defaultViewport;
        const themes = state.themes ?? ["dark", "light"];
        for (const step of state.steps ?? []) {
          await executeStep(primaryInstance.baseUrl, step);
        }
        for (const theme of themes) {
          await httpRequestJson(primaryInstance.baseUrl, "POST", "/ext", {
            method: "app.daw.theme.set",
            params: { theme },
            settle: true,
          });
          await sleep(Number(state.settleMs || 550));
          const pngPath = path.join(tmpDir, `${state.id}-${theme}.png`);
          const webpPath = path.join(opts.outputDir, `${state.id}-${theme}.webp`);
          const buf = await capturePngBuffer(primaryInstance.baseUrl, opts.ffmpegBin, opts.platform, pngPath, vp);
          fs.writeFileSync(pngPath, buf);
          convertPngToWebp(opts.ffmpegBin, pngPath, webpPath, vp.width, vp.height);
          health.capturedStates.push(`${state.id}-${theme}.webp`);
        }
      }
      primaryInstance.close();
      primaryInstance = null;
      await sleep(300);
    }

    for (const flow of allFlows) {
      const fps = Number(flow.fps || 15);
      const crf = Number(flow.crf || 28);
      const tiers = flow.dwellTiers ?? scenario.dwellTiers ?? {
        transition: DEFAULT_TRANSITION_MS,
        milestone: DEFAULT_MILESTONE_MS,
      };
      const initialTheme = flow.initialTheme || "dark";
      const flowRuntime = path.join(tmpDir, `runtime_flow_${flow.id}`);
      const flowExport = path.join(tmpDir, `exports_flow_${flow.id}`);
      const framesDir = path.join(tmpDir, `frames_${flow.id}`);
      fs.rmSync(framesDir, { recursive: true, force: true });
      fs.mkdirSync(framesDir, { recursive: true });
      let frameIdx = 1;

      const writeDwellFrame = (pngBuf, dwellMs) => {
        fs.mkdirSync(framesDir, { recursive: true });
        const count = Math.max(3, Math.round((dwellMs / 1000) * fps));
        for (let k = 0; k < count; k += 1) {
          const fname = `frame_${String(frameIdx).padStart(4, "0")}.png`;
          fs.writeFileSync(path.join(framesDir, fname), pngBuf);
          frameIdx += 1;
        }
      };

      const flowInstance = await launchAppInstance(appBin, opts, {
        runtimeDir: flowRuntime,
        exportDir: flowExport,
        logPath: path.join(opts.outputDir, `app_flow_${flow.id}.log`),
        viewport: defaultViewport,
      });
      try {
        const opening = await captureConvergedOpeningFrame(
          flowInstance.baseUrl,
          opts,
          tmpDir,
          defaultViewport,
          initialTheme,
        );
        health.flowConvergence[flow.id] = opening.meta;
        writeDwellFrame(opening.frameBuf, Number(tiers.milestone || DEFAULT_MILESTONE_MS));

        for (const step of flow.steps ?? []) {
          await executeStep(flowInstance.baseUrl, step);
          const stepBuf = await capturePngBuffer(
            flowInstance.baseUrl,
            opts.ffmpegBin,
            opts.platform,
            path.join(tmpDir, "flow_step.png"),
            defaultViewport,
          );
          const tierName = step.dwellTier === "milestone" ? "milestone" : "transition";
          const dwellMs = Number(
            step.dwellMs ?? tiers[tierName] ?? (tierName === "milestone" ? DEFAULT_MILESTONE_MS : DEFAULT_TRANSITION_MS),
          );
          writeDwellFrame(stepBuf, dwellMs);
        }

        const mp4Path = path.join(opts.outputDir, `${flow.id}.mp4`);
        const audioWavPath = flow.audio
          ? path.join(flowExport, flow.audioExportFile || "m8-playback-mixdown.wav")
          : "";
        encodeFramesToMp4(
          opts.ffmpegBin,
          framesDir,
          fps,
          crf,
          mp4Path,
          defaultViewport.width,
          defaultViewport.height,
          audioWavPath,
        );
        if (flow.audio) {
          const minDb = Number.isFinite(Number(flow.audioMinPeakDb)) ? Number(flow.audioMinPeakDb) : -50;
          const peakDb = measureMp4AudioPeakDb(opts.ffmpegBin, mp4Path);
          health.audioChecks[flow.id] = {
            audio: true,
            uiTrigger: flow.uiTrigger || "daw.transport.play",
            audioMinPeakDb: minDb,
            measuredPeakDb: peakDb,
            pass: peakDb >= minDb,
          };
          if (peakDb < minDb) {
            throw new Error(`flow ${flow.id} audio peak ${peakDb} dB is below threshold ${minDb} dB`);
          }
        }
        health.capturedFlows.push(`${flow.id}.mp4`);
      } finally {
        flowInstance.close();
        await sleep(300);
      }
    }

    for (const state of isolatedStates) {
      const vp = state.viewport ?? defaultViewport;
      const themes = state.themes ?? ["dark", "light"];
      const isoRuntime = path.join(tmpDir, `runtime_${state.id}`);
      const isoExport = path.join(tmpDir, `exports_${state.id}`);
      const isoInstance = await launchAppInstance(appBin, opts, {
        runtimeDir: isoRuntime,
        exportDir: isoExport,
        logPath: path.join(opts.outputDir, `app_${state.id}.log`),
        viewport: vp,
        scaleFactor: state.scaleFactor,
      });
      try {
        for (const step of state.steps ?? []) {
          await executeStep(isoInstance.baseUrl, step);
        }
        if (state.verifyDelivery) {
          health.deliveryChecks = verifyDeliveryArtifacts(
            isoExport,
            exportDir,
            scenario.deliveryVerification,
          );
        }
        for (const theme of themes) {
          await httpRequestJson(isoInstance.baseUrl, "POST", "/ext", {
            method: "app.daw.theme.set",
            params: { theme },
            settle: true,
          });
          await sleep(Number(state.settleMs || 600));
          const pngPath = path.join(tmpDir, `${state.id}-${theme}.png`);
          const webpPath = path.join(opts.outputDir, `${state.id}-${theme}.webp`);
          const buf = await capturePngBuffer(isoInstance.baseUrl, opts.ffmpegBin, opts.platform, pngPath, vp);
          fs.writeFileSync(pngPath, buf);
          convertPngToWebp(opts.ffmpegBin, pngPath, webpPath, vp.width, vp.height);
          health.capturedStates.push(`${state.id}-${theme}.webp`);
          if (state.scaleFactor && Number(state.scaleFactor) >= 1.5) {
            health.hidpiChecks.push({
              id: state.id,
              theme,
              viewport: `${vp.width}x${vp.height}`,
              scaleFactor: Number(state.scaleFactor),
            });
          }
        }
        for (const fname of ["unbound-daw-mixdown.wav", "unbound-daw-mixdown-pass2.wav", "acoustic-report.json"]) {
          const srcFile = path.join(isoExport, fname);
          const dstFile = path.join(exportDir, fname);
          if (fs.existsSync(srcFile) && !fs.existsSync(dstFile)) {
            fs.copyFileSync(srcFile, dstFile);
          }
        }
      } finally {
        isoInstance.close();
        await sleep(250);
      }
    }

    const mixdownPath = path.join(exportDir, "unbound-daw-mixdown.wav");
    const mixdownPass2Path = path.join(exportDir, "unbound-daw-mixdown-pass2.wav");
    if (fs.existsSync(mixdownPath)) {
      const sha = sha256File(mixdownPath);
      fs.writeFileSync(path.join(exportDir, "mixdown-sha256.txt"), `${sha}\n`, "utf8");
      const wavStat = fs.statSync(mixdownPath);
      let pass2Sha = null;
      let wavDeterministic = true;
      if (fs.existsSync(mixdownPass2Path)) {
        pass2Sha = sha256File(mixdownPass2Path);
        if (pass2Sha !== sha) {
          wavDeterministic = false;
          health.ok = false;
          health.errors.push(`WAV determinism mismatch: pass1=${sha} pass2=${pass2Sha}`);
        }
      }
      const reportPath = path.join(exportDir, "acoustic-report.json");
      const acousticReport = fs.existsSync(reportPath)
        ? JSON.parse(fs.readFileSync(reportPath, "utf8"))
        : null;
      fs.writeFileSync(
        path.join(opts.outputDir, "m8-capture-summary.json"),
        JSON.stringify(
          {
            platform: opts.platform,
            board_id: health.boardId,
            wav_sha256: sha,
            wav_pass2_sha256: pass2Sha,
            wav_deterministic: wavDeterministic,
            wav_bytes: wavStat.size,
            acoustic_report: acousticReport,
            delivery_compliance: health.deliveryChecks,
            capturedStates: health.capturedStates,
            capturedFlows: health.capturedFlows,
            hidpiChecks: health.hidpiChecks,
            audioChecks: health.audioChecks,
          },
          null,
          2,
        ),
        "utf8",
      );
    }
  } catch (err) {
    health.ok = false;
    health.errors.push(String(err?.message || err));
  } finally {
    if (primaryInstance) {
      primaryInstance.close();
    }
    fs.rmSync(tmpDir, { recursive: true, force: true });
    fs.rmSync(runtimeDir, { recursive: true, force: true });
    fs.writeFileSync(
      path.join(opts.outputDir, "driver-health.json"),
      JSON.stringify(health, null, 2),
      "utf8",
    );
  }

  if (!health.ok) {
    console.error(`[m8-visual-capture] failed: ${health.errors.join("; ")}`);
    process.exit(1);
  }
  console.log(
    `[m8-visual-capture] captured ${health.capturedStates.length} states (${health.hidpiChecks.length} HiDPI) and ${health.capturedFlows.length} flows on ${opts.platform}`,
  );
}

async function main() {
  const opts = parseArgs(process.argv.slice(2));
  await runCapture(opts);
}

main();
