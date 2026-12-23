use std::{
    fmt,
    hash::{BuildHasher, RandomState},
    time::Duration,
};

use reqwest::header::{AUTHORIZATION, HeaderValue, RETRY_AFTER};
use serde::{Serialize, de::DeserializeOwned};

use crate::{
    ApiError, Contents, ContentsResponse, DecodeError, Error, Output, Result, Search,
    SearchResponse, contents::RawContents, search::RawSearch,
};

const BASE_URL: &str = "https://api.exa.ai";
const TIMEOUT: Duration = Duration::from_secs(90);
/// Longest wait between attempts. A longer `Retry-After` is returned to the caller.
const MAX_WAIT: Duration = Duration::from_secs(30);

/// Client for the Exa API. Cheap to clone; clones share a connection pool.
#[derive(Clone)]
pub struct Exa {
    http: reqwest::Client,
    base_url: String,
    auth: HeaderValue,
    max_retries: u32,
}

impl Exa {
    /// Client with default settings.
    pub fn new(api_key: impl AsRef<str>) -> Result<Self> {
        Self::builder(api_key).build()
    }

    /// Client using the `EXA_API_KEY` environment variable.
    pub fn from_env() -> Result<Self> {
        Self::new(std::env::var("EXA_API_KEY").map_err(|_| Error::MissingApiKey)?)
    }

    /// Starts configuring a client.
    pub fn builder(api_key: impl AsRef<str>) -> ExaBuilder {
        ExaBuilder {
            api_key: api_key.as_ref().trim().to_owned(),
            base_url: BASE_URL.to_owned(),
            http: None,
            max_retries: 0,
        }
    }

    /// Searches the web.
    pub async fn search<M, O: Output>(&self, search: &Search<M, O>) -> Result<SearchResponse<O>> {
        let body = search.body()?;
        let text = self.post("/search", body).await?;
        decode::<RawSearch, _>(text, SearchResponse::from_raw)
    }

    /// Fetches the contents of known URLs.
    ///
    /// A URL that could not be fetched does not fail the call. It is listed in
    /// [`ContentsResponse::failures`].
    pub async fn contents(&self, contents: &Contents) -> Result<ContentsResponse> {
        let body = contents.body()?;
        let text = self.post("/contents", body).await?;
        decode::<RawContents, _>(text, |raw| Ok(raw.into()))
    }

    async fn post(&self, path: &str, body: &impl Serialize) -> Result<String> {
        let mut attempt = 0;
        loop {
            let error = match self.post_once(path, body).await {
                Ok(text) => return Ok(text),
                Err(e) => e,
            };
            let wait = error.retry_after().unwrap_or_else(|| backoff(attempt));
            if attempt >= self.max_retries || !error.is_retryable() || wait > MAX_WAIT {
                return Err(error);
            }
            attempt += 1;
            tokio::time::sleep(wait).await;
        }
    }

    async fn post_once(&self, path: &str, body: &impl Serialize) -> Result<String> {
        let response = self
            .http
            .post(format!("{}{path}", self.base_url))
            .header(AUTHORIZATION, self.auth.clone())
            .json(body)
            .send()
            .await?;
        let status = response.status();
        let retry_after = response
            .headers()
            .get(RETRY_AFTER)
            .and_then(|v| v.to_str().ok()?.trim().parse().ok())
            .map(Duration::from_secs);
        let text = response.text().await?;
        if status.is_success() {
            Ok(text)
        } else {
            Err(ApiError::new(status, retry_after, &text).into())
        }
    }
}

impl fmt::Debug for Exa {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Exa")
            .field("base_url", &self.base_url)
            .field("max_retries", &self.max_retries)
            .finish_non_exhaustive()
    }
}

/// Configures an [`Exa`] client.
#[must_use]
pub struct ExaBuilder {
    api_key: String,
    base_url: String,
    http: Option<reqwest::Client>,
    max_retries: u32,
}

impl ExaBuilder {
    /// Uses another host, such as `https://api.eu.exa.ai`.
    pub fn base_url(mut self, url: impl AsRef<str>) -> Self {
        self.base_url = url.as_ref().trim_end_matches('/').to_owned();
        self
    }

    /// Uses your own HTTP client, including its timeout and proxy settings.
    ///
    /// Without this, requests time out after 90 seconds.
    pub fn http_client(mut self, client: reqwest::Client) -> Self {
        self.http = Some(client);
        self
    }

    /// Retries up to `n` times when [`Error::is_retryable`], honouring
    /// `Retry-After` and otherwise backing off exponentially. Off by default.
    ///
    /// If Exa asks for a wait of more than 30 seconds the error is returned instead.
    pub fn max_retries(mut self, n: u32) -> Self {
        self.max_retries = n;
        self
    }

    /// Builds the client.
    pub fn build(self) -> Result<Exa> {
        if self.api_key.is_empty() {
            return Err(Error::MissingApiKey);
        }
        let mut auth = HeaderValue::from_str(&format!("Bearer {}", self.api_key))
            .map_err(|_| Error::InvalidApiKey)?;
        auth.set_sensitive(true);
        let http = match self.http {
            Some(client) => client,
            None => reqwest::Client::builder().timeout(TIMEOUT).build()?,
        };
        Ok(Exa {
            http,
            base_url: self.base_url,
            auth,
            max_retries: self.max_retries,
        })
    }
}

impl fmt::Debug for ExaBuilder {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ExaBuilder")
            .field("base_url", &self.base_url)
            .field("max_retries", &self.max_retries)
            .finish_non_exhaustive()
    }
}

fn decode<R: DeserializeOwned, T>(
    body: String,
    convert: impl FnOnce(R) -> serde_json::Result<T>,
) -> Result<T> {
    serde_json::from_str(&body)
        .and_then(convert)
        .map_err(|source| DecodeError { source, body }.into())
}

/// 0.5s, 1s, 2s, ... up to 16s, scaled by a random factor in 0.5..1.0 so that
/// concurrent callers do not retry in lockstep.
fn backoff(attempt: u32) -> Duration {
    let base = Duration::from_millis(500 << attempt.min(5));
    let random = RandomState::new().hash_one(attempt) as f64 / u64::MAX as f64;
    base.mul_f64(0.5 + random / 2.0)
}
