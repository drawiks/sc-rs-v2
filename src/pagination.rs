use std::marker::PhantomData;

use serde::Deserialize;
use serde::de::DeserializeOwned;

use crate::client::Client;
use crate::error::Result;

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Page<T> {
    pub collection: Vec<T>,
    #[serde(default)]
    pub next_href: Option<String>,
    #[serde(default)]
    pub total_results: Option<u64>,
}

#[derive(Debug)]
pub struct Paginator<'a, T> {
    client: &'a Client,
    next: Option<url::Url>,
    marker: PhantomData<fn() -> T>,
}

impl<'a, T> Paginator<'a, T>
where
    T: DeserializeOwned,
{
    pub(crate) fn new(client: &'a Client, url: url::Url) -> Self {
        Self {
            client,
            next: Some(url),
            marker: PhantomData,
        }
    }

    pub async fn next_page(&mut self) -> Result<Option<Page<T>>> {
        let Some(url) = self.next.clone() else {
            return Ok(None);
        };
        let page: Page<T> = self.client.get_json(url, "page").await?;
        self.next = match page.next_href.as_deref() {
            Some(href) => Some(self.client.resolve_next_href(href)?),
            None => None,
        };
        Ok(Some(page))
    }

    pub fn has_more(&self) -> bool {
        self.next.is_some()
    }
}
