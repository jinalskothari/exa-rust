use serde::{Deserialize, Serialize};

use crate::{
    Page, Result,
    options::{PageOptions, cached_page_setters, full_page_setters},
    page::null_as_default,
    search::Cost,
};

/// A request for the contents of known URLs.
///
/// Ask for at least one of text, highlights or a summary.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
#[must_use]
pub struct Contents {
    urls: Vec<String>,
    #[serde(flatten)]
    page: PageOptions,
    #[serde(skip_serializing_if = "Option::is_none")]
    subpages: Option<u32>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    subpage_target: Vec<String>,
}

impl Contents {
    /// Fetches these URLs, at most 100.
    pub fn new<S: Into<String>>(urls: impl IntoIterator<Item = S>) -> Self {
        Self {
            urls: urls.into_iter().map(Into::into).collect(),
            page: PageOptions::default(),
            subpages: None,
            subpage_target: Vec::new(),
        }
    }

    cached_page_setters!(page);
    full_page_setters!(page);

    /// Also crawls up to `n` pages linked from each URL, into [`Page::subpages`].
    pub fn subpages(mut self, n: u32) -> Self {
        self.subpages = Some(n);
        self
    }

    /// Prefers subpages matching these terms, such as `"pricing"`.
    pub fn subpage_targets<S: Into<String>>(mut self, terms: impl IntoIterator<Item = S>) -> Self {
        self.subpage_target = terms.into_iter().map(Into::into).collect();
        self
    }

    pub(crate) fn body(&self) -> Result<&Self> {
        self.page.check()?;
        Ok(self)
    }
}

/// Fetched pages, and the URLs that could not be fetched.
#[derive(Debug, Clone)]
#[must_use]
#[non_exhaustive]
pub struct ContentsResponse {
    /// Pages that were fetched.
    pub results: Vec<Page>,
    /// URLs that were not. Exa reports these inside a successful response.
    pub failures: Vec<FetchFailure>,
    /// Estimated cost in US dollars.
    pub cost_dollars: Option<f64>,
    /// Identifies the request to Exa support.
    pub request_id: Option<String>,
}

/// A URL that could not be fetched.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct FetchFailure {
    /// The URL as requested.
    pub url: String,
    /// Exa's reason, such as `CRAWL_NOT_FOUND`. The set is open-ended.
    pub tag: Option<String>,
    /// Status the target site answered with, if it did.
    pub http_status: Option<u16>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct RawContents {
    results: Vec<Page>,
    #[serde(default, deserialize_with = "null_as_default")]
    statuses: Vec<Status>,
    cost_dollars: Option<Cost>,
    request_id: Option<String>,
}

#[derive(Deserialize)]
struct Status {
    id: String,
    status: String,
    error: Option<StatusError>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct StatusError {
    tag: Option<String>,
    http_status_code: Option<u16>,
}

impl From<RawContents> for ContentsResponse {
    fn from(raw: RawContents) -> Self {
        let failures = raw
            .statuses
            .into_iter()
            .filter(|s| s.status != "success")
            .map(|s| {
                let error = s.error.unwrap_or_default();
                FetchFailure {
                    url: s.id,
                    tag: error.tag,
                    http_status: error.http_status_code,
                }
            })
            .collect();
        Self {
            results: raw.results,
            failures,
            cost_dollars: raw.cost_dollars.and_then(|c| c.total),
            request_id: raw.request_id,
        }
    }
}
