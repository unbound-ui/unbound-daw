use std::path::PathBuf;
use thiserror::Error;
use unbound_ui::theme::ThemeKind;

pub const ENV_UNBOUND_THEME: &str = "UNBOUND_THEME";
pub const DEFAULT_EXPORT_FILE_NAME: &str = "unbound-daw-mixdown.wav";

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ConfigError {
    #[error("无效的主题设置 '{0}'，仅支持 dark 或 light")]
    InvalidTheme(String),
    #[error("缺少参数值：{0}")]
    MissingArgValue(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LaunchConfig {
    pub theme: ThemeKind,
    pub export_dir: PathBuf,
    pub headless_check: bool,
    pub mcp_stdio: bool,
}

impl Default for LaunchConfig {
    fn default() -> Self {
        Self {
            theme: ThemeKind::Dark,
            export_dir: std::env::temp_dir().join("unbound-daw-exports"),
            headless_check: false,
            mcp_stdio: false,
        }
    }
}

pub fn parse_theme_value(raw: &str) -> Result<ThemeKind, ConfigError> {
    match raw.trim() {
        "dark" => Ok(ThemeKind::Dark),
        "light" => Ok(ThemeKind::Light),
        other => Err(ConfigError::InvalidTheme(other.to_string())),
    }
}

pub fn resolve_theme(env_value: Option<&str>) -> Result<ThemeKind, ConfigError> {
    match env_value {
        None => Ok(ThemeKind::Dark),
        Some(raw) if raw.trim().is_empty() => Ok(ThemeKind::Dark),
        Some(raw) => parse_theme_value(raw),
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
    let mut config = LaunchConfig {
        theme: resolve_theme(env_theme)?,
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
        }
    }

    Ok(config)
}

pub fn parse_launch_config_from_env() -> Result<LaunchConfig, ConfigError> {
    let env_theme = std::env::var(ENV_UNBOUND_THEME).ok();
    parse_launch_config(std::env::args(), env_theme.as_deref())
}
