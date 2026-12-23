use schemars::JsonSchema;
use serde::{Serialize, Serializer};
use serde_json::Value;

use crate::{Result, schema};

/// Page text options.
#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
#[must_use]
pub struct Text {
    #[serde(skip_serializing_if = "Option::is_none")]
    max_characters: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    include_html_tags: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    link_style: Option<LinkStyle>,
    #[serde(skip_serializing_if = "Option::is_none")]
    verbosity: Option<Verbosity>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    include_sections: Vec<Section>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    exclude_sections: Vec<Section>,
}

impl Text {
    /// The main content as markdown-style text, without links.
    pub fn new() -> Self {
        Self::default()
    }

    /// Limits the length of each page.
    pub fn max_characters(mut self, n: u32) -> Self {
        self.max_characters = Some(n);
        self
    }

    /// Keeps lightweight HTML tags.
    pub fn html_tags(mut self) -> Self {
        self.include_html_tags = Some(true);
        self
    }

    /// Keeps links, which are otherwise removed.
    pub fn links(mut self, style: LinkStyle) -> Self {
        self.link_style = Some(style);
        self
    }

    /// How much of the page around the main content to include.
    pub fn verbosity(mut self, verbosity: Verbosity) -> Self {
        self.verbosity = Some(verbosity);
        self
    }

    /// Returns only these sections, as far as Exa can classify them.
    pub fn include_sections(mut self, sections: impl IntoIterator<Item = Section>) -> Self {
        self.include_sections = sections.into_iter().collect();
        self
    }

    /// Leaves out these sections, as far as Exa can classify them.
    pub fn exclude_sections(mut self, sections: impl IntoIterator<Item = Section>) -> Self {
        self.exclude_sections = sections.into_iter().collect();
        self
    }
}

/// How links appear in page text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
#[non_exhaustive]
pub enum LinkStyle {
    /// `[anchor](url)`
    Full,
    /// `[anchor][n]`, with the URLs listed at the end.
    Citation,
}

/// How much page text to return.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
#[non_exhaustive]
pub enum Verbosity {
    /// Main content only. Exa's default.
    Compact,
    /// More of the surrounding page.
    Standard,
    /// The most complete text.
    Full,
}

/// A semantic section of a page.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
#[non_exhaustive]
#[allow(missing_docs)]
pub enum Section {
    Header,
    Navigation,
    Banner,
    Body,
    Sidebar,
    Footer,
    Metadata,
}

/// Options for query-relevant excerpts.
#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
#[must_use]
pub struct Highlights {
    #[serde(skip_serializing_if = "Option::is_none")]
    query: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    max_characters: Option<u32>,
}

impl Highlights {
    /// Excerpts with Exa's default length.
    pub fn new() -> Self {
        Self::default()
    }

    /// Picks excerpts for this query instead of the search query.
    pub fn query(mut self, query: impl Into<String>) -> Self {
        self.query = Some(query.into());
        self
    }

    /// Limits the total excerpt length per page.
    pub fn max_characters(mut self, n: u32) -> Self {
        self.max_characters = Some(n);
        self
    }
}

/// Options for an LLM-written summary of each page. Billed per page.
#[derive(Debug, Clone, Default, Serialize)]
#[must_use]
pub struct Summary {
    #[serde(skip_serializing_if = "Option::is_none")]
    query: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    schema: Option<Value>,
}

impl Summary {
    /// A general prose summary.
    pub fn new() -> Self {
        Self::default()
    }

    /// Steers what the summary covers.
    pub fn query(mut self, query: impl Into<String>) -> Self {
        self.query = Some(query.into());
        self
    }

    /// Extracts `T` from each page. Read it with [`Page::summary_as`](crate::Page::summary_as).
    ///
    /// Avoid maps: Exa returns an empty summary for them.
    pub fn schema<T: JsonSchema>(mut self) -> Self {
        self.schema = Some(schema::of::<T>());
        self
    }
}

/// How recent page contents must be.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Freshness {
    /// Never fetch; use the cached copy whatever its age.
    CacheOnly,
    /// Fetch the page now.
    Live,
    /// Fetch pages whose cached copy is older than this many hours, up to 720.
    ///
    /// If the fetch fails, the cached copy is returned anyway.
    MaxAgeHours(u16),
}

impl Serialize for Freshness {
    fn serialize<S: Serializer>(&self, s: S) -> std::result::Result<S::Ok, S::Error> {
        s.serialize_i32(match *self {
            Self::CacheOnly => -1,
            Self::Live => 0,
            Self::MaxAgeHours(h) => h.into(),
        })
    }
}

/// Wire form of the content options, shared by `/search` and `/contents`.
#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct PageOptions {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<Text>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub highlights: Option<Highlights>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub summary: Option<Summary>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub extras: Option<ExtrasOptions>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_age_hours: Option<Freshness>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub livecrawl_timeout: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub snapshot_as_of: Option<jiff::Timestamp>,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ExtrasOptions {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub links: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub image_links: Option<u32>,
}

impl PageOptions {
    pub fn check(&self) -> Result<()> {
        match self.summary.as_ref().and_then(|s| s.schema.as_ref()) {
            Some(s) => schema::check(s),
            None => Ok(()),
        }
    }
}

/// Setters every request supports. `$($at).+` is the path to its `PageOptions`.
macro_rules! cached_page_setters {
    ($($at:ident).+) => {
        /// Returns page text.
        pub fn text(mut self, text: crate::Text) -> Self {
            self.$($at).+.text = Some(text);
            self
        }

        /// Returns excerpts relevant to the query.
        pub fn highlights(mut self, highlights: crate::Highlights) -> Self {
            self.$($at).+.highlights = Some(highlights);
            self
        }

        /// Returns the newest version of each page Exa stored before this instant.
        /// Not available on Exa's free plan.
        pub fn snapshot_as_of(mut self, at: jiff::Timestamp) -> Self {
            self.$($at).+.snapshot_as_of = Some(at);
            self
        }
    };
}

/// Setters that need live fetching or an LLM, which lite search lacks.
macro_rules! full_page_setters {
    ($($at:ident).+) => {
        /// Returns an LLM-written summary of each page. Billed per page.
        pub fn summary(mut self, summary: crate::Summary) -> Self {
            self.$($at).+.summary = Some(summary);
            self
        }

        /// Controls when pages are fetched live instead of read from cache.
        pub fn freshness(mut self, freshness: crate::Freshness) -> Self {
            self.$($at).+.max_age_hours = Some(freshness);
            self
        }

        /// Limits how long a live fetch may take. Exa's default is 10 seconds, its maximum 90.
        pub fn fetch_timeout(mut self, timeout: std::time::Duration) -> Self {
            let millis = u64::try_from(timeout.as_millis()).unwrap_or(u64::MAX);
            self.$($at).+.livecrawl_timeout = Some(millis);
            self
        }

        /// Returns up to `n` links from each page in [`Page::extras`](crate::Page::extras).
        pub fn links(mut self, n: u32) -> Self {
            self.$($at).+.extras.get_or_insert_default().links = Some(n);
            self
        }

        /// Returns up to `n` image URLs from each page in [`Page::extras`](crate::Page::extras).
        pub fn image_links(mut self, n: u32) -> Self {
            self.$($at).+.extras.get_or_insert_default().image_links = Some(n);
            self
        }
    };
}

pub(crate) use {cached_page_setters, full_page_setters};
