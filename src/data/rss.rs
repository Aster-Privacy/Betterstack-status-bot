use std::io::Cursor;

use rss::Channel;
use sqlx::SqlitePool;
use tracing::error;

use crate::data::{
    Error,
    status_page::StatusPageSettings,
};

#[derive(Debug, Clone)]
pub struct Entry
{
    pub _title: String,
    pub link: String,
    pub pub_date: Option<chrono::DateTime<chrono::Utc>>,
    pub guid: String,
    pub description: String,
}

fn entry_key(item: &rss::Item, page_link: &str) -> String
{
    let id = item.guid().map(|g| g.value()).or(item.link()).unwrap_or(page_link);
    let version = item.pub_date().or(item.title()).unwrap_or_default();

    format!("{id}-{version}")
}

pub async fn release_entry(pool: &SqlitePool, guid: &str) -> Result<(), sqlx::Error>
{
    sqlx::query("DELETE FROM guids WHERE id = ?")
        .bind(guid)
        .execute(pool)
        .await?;

    Ok(())
}

impl StatusPageSettings
{
    pub async fn get_rss_feed(&self, client: &reqwest::Client, pool: &SqlitePool) -> Result<Vec<Entry>, Error>
    {
        let response = client
            .get(format!("{}feed.rss", self.link))
            .send()
            .await?
            .error_for_status()?;
        let bytes = response.bytes().await?;
        let channel = Channel::read_from(Cursor::new(bytes))?;

        let mut new_entries = Vec::new();

        for item in channel.items()
        {
            let current_date = chrono::Utc::now().to_rfc2822();

            let guid = entry_key(item, &self.link);

            let date = match item.pub_date()
            {
                Some(d) => d,
                None => &current_date,
            };

            let result = sqlx::query("INSERT OR IGNORE INTO guids (id, date) VALUES (?, ?)")
                .bind(&guid)
                .bind(date)
                .execute(pool)
                .await;

            match result
            {
                Ok(query_result) =>
                {
                    if query_result.rows_affected() > 0
                    {
                        let date = item.pub_date().unwrap_or("");
                        let pub_date = chrono::DateTime::parse_from_rfc2822(date)
                            .ok()
                            .map(|dt| dt.with_timezone(&chrono::Utc));

                        new_entries.push(Entry {
                            _title: item.title().unwrap_or("No Title").to_string(),
                            link: item.link().unwrap_or("").to_string(),
                            pub_date,
                            guid,
                            description: item.description().unwrap_or("").to_string(),
                        });
                    }
                },
                Err(e) =>
                {
                    error!("Database error while checking RSS feed: {:?}", e);
                },
            }
        }

        Ok(new_entries)
    }
}

#[cfg(test)]
mod tests
{
    use super::*;
    use crate::data::Data;

    fn item(guid: Option<&str>, pub_date: Option<&str>) -> rss::Item
    {
        let mut item = rss::Item::default();
        item.set_title("Mail delays".to_string());
        item.set_link("https://status.example.test/1".to_string());
        item.set_guid(guid.map(|value| {
            let mut guid = rss::Guid::default();
            guid.set_value(value);
            guid
        }));
        item.set_pub_date(pub_date.map(str::to_string));
        item
    }

    #[test]
    fn dated_entries_keep_their_key()
    {
        let date = "Wed, 23 Dec 2026 10:00:00 +0000";
        assert_eq!(entry_key(&item(Some("abc"), Some(date)), "page"), format!("abc-{date}"));
    }

    #[test]
    fn undated_entries_have_a_stable_key()
    {
        assert_eq!(entry_key(&item(Some("abc"), None), "page"), "abc-Mail delays");
        assert_eq!(
            entry_key(&item(None, None), "page"),
            "https://status.example.test/1-Mail delays"
        );
    }

    #[tokio::test]
    async fn a_released_entry_can_be_claimed_again()
    {
        let pool = sqlx::sqlite::SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await
            .unwrap();
        Data::check_db(&pool).await.unwrap();

        let claim = "INSERT OR IGNORE INTO guids (id, date) VALUES ('a', '')";
        assert_eq!(sqlx::query(claim).execute(&pool).await.unwrap().rows_affected(), 1);
        assert_eq!(sqlx::query(claim).execute(&pool).await.unwrap().rows_affected(), 0);

        release_entry(&pool, "a").await.unwrap();
        assert_eq!(sqlx::query(claim).execute(&pool).await.unwrap().rows_affected(), 1);
    }
}
