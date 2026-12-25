use std::{
    collections::HashSet,
    fmt,
};

use poise::serenity_prelude as serenity;
use tracing::warn;

use crate::data::Error;

const DEFAULT_POLL_INTERVAL_SECS: u64 = 60;

#[derive(Clone)]
pub struct Config
{
    pub status_page_url: String,
    pub api_token: String,
    pub page_id: String,
    pub database_url: String,
    pub updates_channel: Option<serenity::ChannelId>,
    pub update_role: Option<serenity::RoleId>,
    pub poll_interval_secs: u64,
    pub command_prefix: String,
    pub owners: HashSet<serenity::UserId>,
}

impl fmt::Debug for Config
{
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result
    {
        f.debug_struct("Config")
            .field("status_page_url", &self.status_page_url)
            .field("api_token", &format_args!("[redacted]"))
            .field("page_id", &self.page_id)
            .field("database_url", &format_args!("[redacted]"))
            .field("updates_channel", &self.updates_channel)
            .field("update_role", &self.update_role)
            .field("poll_interval_secs", &self.poll_interval_secs)
            .field("command_prefix", &self.command_prefix)
            .field("owners", &self.owners)
            .finish()
    }
}

impl Config
{
    pub fn from_env() -> Result<Self, Error>
    {
        let status_page_url = normalize_url(&required("STATUS_PAGE_URL")?);

        Ok(Self {
            status_page_url,
            api_token: required("API_TOKEN")?,
            page_id: required("STATUS_PAGE_ID")?,
            database_url: optional("DATABASE_URL").unwrap_or_else(|| "sqlite:status.db".to_string()),
            updates_channel: parse_id("UPDATES_CHANNEL_ID")?.map(serenity::ChannelId::new),
            update_role: parse_id("UPDATE_ROLE_ID")?.map(serenity::RoleId::new),
            poll_interval_secs: parse_id("POLL_INTERVAL_SECS")?.unwrap_or(DEFAULT_POLL_INTERVAL_SECS),
            command_prefix: optional("COMMAND_PREFIX").unwrap_or_else(|| "~".to_string()),
            owners: parse_owners()?,
        })
    }
}

fn required(key: &str) -> Result<String, Error>
{
    optional(key).ok_or_else(|| format!("`{key}` is not set. Copy `.env.example` to `.env` and fill it in.").into())
}

fn optional(key: &str) -> Option<String>
{
    std::env::var(key)
        .ok()
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
}

fn parse_id(key: &str) -> Result<Option<u64>, Error>
{
    match optional(key)
    {
        Some(value) => value
            .parse::<u64>()
            .map(Some)
            .map_err(|_| format!("`{key}` must be a number, got `{value}`.").into()),
        None => Ok(None),
    }
}

fn parse_owners() -> Result<HashSet<serenity::UserId>, Error>
{
    let Some(value) = optional("BOT_OWNERS")
    else
    {
        warn!("`BOT_OWNERS` is not set, so only the Discord application owner can run owner commands.");
        return Ok(HashSet::new());
    };

    let mut owners = HashSet::new();

    for id in value.split(',').map(str::trim).filter(|v| !v.is_empty())
    {
        let id = id
            .parse::<u64>()
            .map_err(|_| format!("`BOT_OWNERS` must be a comma separated list of user IDs, got `{id}`."))?;

        owners.insert(serenity::UserId::new(id));
    }

    Ok(owners)
}

fn normalize_url(url: &str) -> String
{
    match url.ends_with('/')
    {
        true => url.to_string(),
        false => format!("{url}/"),
    }
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn debug_output_shows_placeholders()
    {
        let config = Config {
            status_page_url: "https://status.example.net/".to_string(),
            api_token: "sample-token-value".to_string(),
            page_id: "12345".to_string(),
            database_url: "sqlite:sample-database.db".to_string(),
            updates_channel: None,
            update_role: None,
            poll_interval_secs: 60,
            command_prefix: "~".to_string(),
            owners: HashSet::new(),
        };

        for output in [format!("{config:?}"), format!("{config:#?}")]
        {
            assert!(!output.contains("sample-token-value"));
            assert!(!output.contains("sample-database"));
            assert!(output.contains("api_token: [redacted]"));
            assert!(output.contains("database_url: [redacted]"));
            assert!(output.contains("https://status.example.net/"));
            assert!(output.contains("12345"));
        }
    }
}
