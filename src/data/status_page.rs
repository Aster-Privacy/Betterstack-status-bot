use std::fmt;

use serde::Deserialize;

use crate::data::Error;

const MAX_PAGES: usize = 20;
const API_ORIGIN: &str = "https://uptime.betterstack.com/";

#[derive(Clone)]
pub struct StatusPageSettings
{
    pub link: String,
    pub token: String,
    pub page_id: String,
}

impl fmt::Debug for StatusPageSettings
{
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result
    {
        f.debug_struct("StatusPageSettings")
            .field("link", &self.link)
            .field("token", &format_args!("[redacted]"))
            .field("page_id", &self.page_id)
            .finish()
    }
}

#[derive(Debug, Clone)]
pub struct StatusPageResource
{
    pub _id: String,
    pub name: String,
    pub availability: f64,
    pub status: String,
}

#[derive(Deserialize)]
struct Response
{
    data: Vec<Resource>,
    #[serde(default)]
    pagination: Pagination,
}

#[derive(Default, Deserialize)]
struct Pagination
{
    #[serde(default)]
    next: Option<String>,
}

#[derive(Deserialize)]
struct Attributes
{
    public_name: String,
    availability: f64,
    status: String,
}

#[derive(Deserialize)]
struct Resource
{
    id: String,
    attributes: Attributes,
}

impl StatusPageSettings
{
    pub async fn get_status_page_resource(&self, client: &reqwest::Client) -> Result<Vec<StatusPageResource>, Error>
    {
        let mut url = Some(format!(
            "{API_ORIGIN}api/v2/status-pages/{}/resources?per_page=50",
            self.page_id
        ));

        let mut resources = Vec::new();

        for _ in 0..MAX_PAGES
        {
            let Some(next) = url.take()
            else
            {
                break;
            };

            let res = client
                .get(&next)
                .header("Authorization", format!("Bearer {}", self.token))
                .send()
                .await?
                .error_for_status()?;

            let response = res.json::<Response>().await?;

            resources.extend(response.data.into_iter().map(|resource| StatusPageResource {
                _id: resource.id,
                name: resource.attributes.public_name,
                availability: resource.attributes.availability,
                status: resource.attributes.status,
            }));

            url = response.pagination.next.filter(|next| is_api_url(next));
        }

        Ok(resources)
    }
}

fn is_api_url(url: &str) -> bool
{
    url.starts_with(API_ORIGIN)
}

#[cfg(test)]
mod tests
{
    use super::{
        StatusPageSettings,
        is_api_url,
    };

    #[test]
    fn follows_only_api_pages()
    {
        assert!(is_api_url(
            "https://uptime.betterstack.com/api/v2/status-pages/1/resources?page=2"
        ));
        assert!(!is_api_url("https://uptime.betterstack.com.example.net/api"));
        assert!(!is_api_url("http://uptime.betterstack.com/api"));
        assert!(!is_api_url("https://example.net/?u=https://uptime.betterstack.com/"));
    }

    #[test]
    fn debug_output_shows_placeholders()
    {
        let settings = StatusPageSettings {
            link: "https://status.example.net/".to_string(),
            token: "sample-token-value".to_string(),
            page_id: "12345".to_string(),
        };

        for output in [format!("{settings:?}"), format!("{settings:#?}")]
        {
            assert!(!output.contains("sample-token-value"));
            assert!(output.contains("token: [redacted]"));
            assert!(output.contains("https://status.example.net/"));
            assert!(output.contains("12345"));
        }
    }
}
