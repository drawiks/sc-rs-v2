use serde::Deserialize;

use super::Track;

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct ChartPage {
    #[serde(default)]
    pub collection: Vec<ChartEntry>,
    pub genre: Option<String>,
    pub kind: Option<String>,
    pub last_updated: Option<String>,
    pub query_urn: Option<String>,
    pub next_href: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct ChartEntry {
    pub track: Track,
    #[serde(default)]
    pub score: f64,
}
