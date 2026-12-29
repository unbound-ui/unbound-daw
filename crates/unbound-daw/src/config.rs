use std::path::PathBuf;
use thiserror::Error;
use unbound_ui::theme::ThemeKind;

pub const ENV_UNBOUND_THEME: &str = "UNBOUND_THEME";
pub const ENV_UNBOUND_AUDIO_BACKEND: &str = "UNBOUND_AUDIO_BACKEND";
pub const DEFAULT_EXPORT_FILE_NAME: &str = "unbound-daw-mixdown.wav";
pub const DEFAULT_WINDOW_WIDTH: u32 = 1280;
pub const DEFAULT_WINDOW_HEIGHT: u32 = 800;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AudioOutputMode {
    Auto,
    Hardware,
    NullManual,
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ConfigError {
    #[error("无效的主题设置 '{0}'，仅支持 dark、light 或 high-contrast")]
    InvalidTheme(String),
    #[error("无效的音频后端设置 '{0}'，仅支持 auto、hardware 或 null")]
    InvalidAudioBackend(String),
    #[error("缺少参数值：{0}")]
    MissingArgValue(String),
    #[error("无效的窗口尺寸参数：{0}")]
    InvalidWindowDimension(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LaunchConfig {
    pub theme: ThemeKind,
    pub audio_output: AudioOutputMode,
    pub export_dir: PathBuf,
    pub headless_check: bool,
    pub mcp_stdio: bool,
    pub window_width: u32,
    pub window_height: u32,
}

impl Default for LaunchConfig {
    fn default() -> Self {
        Self {
            theme: ThemeKind::Dark,
            audio_output: AudioOutputMode::NullManual,
            export_dir: std::env::temp_dir().join("unbound-daw-exports"),
            headless_check: false,
            mcp_stdio: false,
            window_width: DEFAULT_WINDOW_WIDTH,
            window_height: DEFAULT_WINDOW_HEIGHT,
        }
    }
}

pub fn parse_theme_value(raw: &str) -> Result<ThemeKind, ConfigError> {
    match raw.trim() {
        "dark" => Ok(ThemeKind::Dark),
        "light" => Ok(ThemeKind::Light),
        "high-contrast" | "high_contrast" | "highcontrast" => Ok(ThemeKind::HighContrast),
        other => Err(ConfigError::InvalidTheme(other.to_string())),
    }
}

pub fn parse_audio_backend_value(raw: &str) -> Result<AudioOutputMode, ConfigError> {
    match raw.trim() {
        "auto" => Ok(AudioOutputMode::Auto),
        "hardware" => Ok(AudioOutputMode::Hardware),
        "null" => Ok(AudioOutputMode::NullManual),
        other => Err(ConfigError::InvalidAudioBackend(other.to_string())),
    }
}

pub fn resolve_theme(env_value: Option<&str>) -> Result<ThemeKind, ConfigError> {
    match env_value {
        None => Ok(ThemeKind::Dark),
        Some(raw) if raw.trim().is_empty() => Ok(ThemeKind::Dark),
        Some(raw) => parse_theme_value(raw),
    }
}

pub fn resolve_audio_backend(
    env_value: Option<&str>,
) -> Result<Option<AudioOutputMode>, ConfigError> {
    match env_value {
        None => Ok(None),
        Some(raw) if raw.trim().is_empty() => Ok(None),
        Some(raw) => parse_audio_backend_value(raw).map(Some),
    }
}

pub fn parse_launch_config<I, S>(
    args: I,
    env_theme: Option<&str>,
) -> Result<LaunchConfig, ConfigError>
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    parse_launch_config_with_env(args, env_theme, None)
}

pub fn parse_launch_config_with_env<I, S>(
    args: I,
    env_theme: Option<&str>,
    env_audio_backend: Option<&str>,
) -> Result<LaunchConfig, ConfigError>
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let mut explicit_audio_output = resolve_audio_backend(env_audio_backend)?;
    let mut config = LaunchConfig {
        theme: resolve_theme(env_theme)?,
        audio_output: AudioOutputMode::Auto,
        ..LaunchConfig::default()
    };

    let mut iter = args.into_iter();
    let _ = iter.next();
    while let Some(arg) = iter.next() {
        let token = arg.as_ref();
        if token == "--headless-check" {
            config.headless_check = true;
        } else if token == concat!("--", "m", "cp-stdio") {
            config.mcp_stdio = true;
        } else if token == "--audio-backend" {
            let value = iter
                .next()
                .ok_or_else(|| ConfigError::MissingArgValue("--audio-backend".to_string()))?;
            explicit_audio_output = Some(parse_audio_backend_value(value.as_ref())?);
        } else if let Some(rest) = token.strip_prefix("--audio-backend=") {
            explicit_audio_output = Some(parse_audio_backend_value(rest)?);
        } else if token == "--export-dir" {
            let value = iter
                .next()
                .ok_or_else(|| ConfigError::MissingArgValue("--export-dir".to_string()))?;
            config.export_dir = PathBuf::from(value.as_ref());
        } else if let Some(rest) = token.strip_prefix("--export-dir=") {
            config.export_dir = PathBuf::from(rest);
        } else if token == "--theme" {
            let value = iter
                .next()
                .ok_or_else(|| ConfigError::MissingArgValue("--theme".to_string()))?;
            config.theme = parse_theme_value(value.as_ref())?;
        } else if let Some(rest) = token.strip_prefix("--theme=") {
            config.theme = parse_theme_value(rest)?;
        } else if token == "--width" {
            let value = iter
                .next()
                .ok_or_else(|| ConfigError::MissingArgValue("--width".to_string()))?;
            config.window_width = parse_window_dim(value.as_ref())?;
        } else if let Some(rest) = token.strip_prefix("--width=") {
            config.window_width = parse_window_dim(rest)?;
        } else if token == "--height" {
            let value = iter
                .next()
                .ok_or_else(|| ConfigError::MissingArgValue("--height".to_string()))?;
            config.window_height = parse_window_dim(value.as_ref())?;
        } else if let Some(rest) = token.strip_prefix("--height=") {
            config.window_height = parse_window_dim(rest)?;
        }
    }

    config.audio_output = match explicit_audio_output {
        Some(mode) => mode,
        None if config.headless_check => AudioOutputMode::NullManual,
        None => AudioOutputMode::Auto,
    };

    Ok(config)
}

fn parse_window_dim(raw: &str) -> Result<u32, ConfigError> {
    let parsed: u32 = raw
        .trim()
        .parse()
        .map_err(|_| ConfigError::InvalidWindowDimension(raw.to_string()))?;
    if !(640..=7680).contains(&parsed) {
        return Err(ConfigError::InvalidWindowDimension(raw.to_string()));
    }
    Ok(parsed)
}

pub fn parse_launch_config_from_env() -> Result<LaunchConfig, ConfigError> {
    let env_theme = std::env::var(ENV_UNBOUND_THEME).ok();
    let env_audio = std::env::var(ENV_UNBOUND_AUDIO_BACKEND).ok();
    parse_launch_config_with_env(std::env::args(), env_theme.as_deref(), env_audio.as_deref())
}
