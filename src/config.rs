use std::{env, path::PathBuf, str::FromStr, time::Duration};

use anyhow::anyhow;

pub struct Config {
    pub model: String,
    pub port: u16,
    pub max_steps: usize,
    pub context_tokens: u32,
    pub think: bool,
    pub timeout: Duration,
    pub data_dir: PathBuf,
}

impl Config {
    pub fn from_env() -> anyhow::Result<Self> {
        Ok(Self {
            model: read("MODEL", "qwen3.5:9b")?,
            port: read("PORT", "3000")?,
            max_steps: read("MAX_STEPS", "8")?,
            context_tokens: read("CONTEXT_TOKENS", "16384")?,
            think: read("THINK", "false")?,
            timeout: Duration::from_secs(read("TIMEOUT_SECS", "300")?),
            data_dir: read("DATA_DIR", "data")?,
        })
    }
}

fn read<T: FromStr>(name: &str, default: &str) -> anyhow::Result<T> {
    let value = env::var(name).unwrap_or_else(|_| default.to_owned());
    value
        .trim()
        .parse()
        .map_err(|_| anyhow!("{name} has an invalid value: {value:?}"))
}
