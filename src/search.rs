use std::{fmt, marker::PhantomData};

use jiff::Timestamp;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::{Value, json};

use crate::{
    Page, Result,
    options::{PageOptions, cached_page_setters, full_page_setters},
    page::null_as_default,
    schema,
};

mod sealed {
    pub trait Sealed {}
}
use sealed::Sealed;

/// A search mode: [`Auto`], [`Lite`], [`DeepLite`] or [`Deep`].
pub trait Mode: Sealed {}
/// Modes that accept every content option and can write output. All but [`Lite`].
pub trait FullMode: Mode {}
/// Modes that research in several steps: [`DeepLite`] and [`Deep`].
pub trait DeepMode: FullMode {}

/// Balanced quality and speed, about 1 second.
#[derive(Debug, Clone, Copy)]
pub enum Auto {}
/// Cheapest and fastest, about 200 ms. Serves cached pages only.
#[derive(Debug, Clone, Copy)]
pub enum Lite {}
/// Light research, about 4 seconds.
#[derive(Debug, Clone, Copy)]
pub enum DeepLite {}
/// Multi-step research, roughly 3 to 12 seconds.
#[derive(Debug, Clone, Copy)]
pub enum Deep {}

impl Sealed for Auto {}
impl Sealed for Lite {}
impl Sealed for DeepLite {}
impl Sealed for Deep {}
impl Mode for Auto {}
impl Mode for Lite {}
impl Mode for DeepLite {}
impl Mode for Deep {}
impl FullMode for Auto {}
impl FullMode for DeepLite {}
impl FullMode for Deep {}
impl DeepMode for DeepLite {}
impl DeepMode for Deep {}

/// A web search.
///
/// `M` is the [`Mode`]. `O` is what Exa writes from the results: nothing by
/// default, or [`Synthesized`] after calling [`output`](Search::output) or
/// [`output_text`](Search::output_text).
///
/// Results hold only metadata unless you ask for text, highlights or a summary.
#[must_use]
pub struct Search<M = Auto, O = ()> {
    body: Body,
    kind: PhantomData<fn() -> (M, O)>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Body {
    query: String,
    r#type: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    category: Option<Category>,
    #[serde(skip_serializing_if = "Option::is_none")]
    num_results: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    objective: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    include_domains: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    exclude_domains: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    start_published_date: Option<Timestamp>,
    #[serde(skip_serializing_if = "Option::is_none")]
    end_published_date: Option<Timestamp>,
    #[serde(skip_serializing_if = "Option::is_none")]
    user_location: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    moderation: Option<bool>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    additional_queries: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    system_prompt: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    output_schema: Option<Value>,
    contents: PageOptions,
}

impl Search<Auto> {
    /// A balanced search. Start here.
    pub fn auto(query: impl Into<String>) -> Self {
        Self::new("auto", query.into())
    }
}

impl Search<Lite> {
    /// The cheapest, fastest search, over cached pages only.
    pub fn lite(query: impl Into<String>) -> Self {
        Self::new("lite", query.into())
    }
}

impl Search<DeepLite> {
    /// Light multi-step research.
    pub fn deep_lite(query: impl Into<String>) -> Self {
        Self::new("deep-lite", query.into())
    }
}

impl Search<Deep> {
    /// Thorough multi-step research.
    pub fn deep(query: impl Into<String>) -> Self {
        Self::new("deep", query.into())
    }
}

impl<M> Search<M> {
    fn new(mode: &'static str, query: String) -> Self {
        Self {
            body: Body {
                query,
                r#type: mode,
                category: None,
                num_results: None,
                objective: None,
                include_domains: Vec::new(),
                exclude_domains: Vec::new(),
                start_published_date: None,
                end_published_date: None,
                user_location: None,
                moderation: None,
                additional_queries: Vec::new(),
                system_prompt: None,
                output_schema: None,
                contents: PageOptions::default(),
            },
            kind: PhantomData,
        }
    }
}

impl<M, O> Search<M, O> {
    /// Number of results, 1 to 100. Exa's default is 10; more than 10 costs extra.
    pub fn num_results(mut self, n: u32) -> Self {
        self.body.num_results = Some(n);
        self
    }

    /// Searches Exa's index of people or companies instead of the whole web.
    ///
    /// Results usually carry a profile: see [`Page::person`] and
    /// [`Page::company`]. Deep modes often leave it out.
    pub fn category(mut self, category: Category) -> Self {
        self.body.category = Some(category);
        self
    }

    /// The wider goal behind the query: which pages should rank first, which to
    /// leave out, and which facts to pull from them.
    pub fn objective(mut self, objective: impl Into<String>) -> Self {
        self.body.objective = Some(objective.into());
        self
    }

    /// Searches only these domains. Accepts paths (`example.com/docs`) and
    /// wildcards (`*.example.com`).
    pub fn include_domains<S: Into<String>>(
        mut self,
        domains: impl IntoIterator<Item = S>,
    ) -> Self {
        self.body.include_domains = domains.into_iter().map(Into::into).collect();
        self
    }

    /// Leaves out these domains. Accepts the same forms as
    /// [`include_domains`](Self::include_domains).
    pub fn exclude_domains<S: Into<String>>(
        mut self,
        domains: impl IntoIterator<Item = S>,
    ) -> Self {
        self.body.exclude_domains = domains.into_iter().map(Into::into).collect();
        self
    }

    /// Only pages published after this instant.
    pub fn published_after(mut self, at: Timestamp) -> Self {
        self.body.start_published_date = Some(at);
        self
    }

    /// Only pages published before this instant.
    pub fn published_before(mut self, at: Timestamp) -> Self {
        self.body.end_published_date = Some(at);
        self
    }

    /// Localizes results to a two-letter ISO country code, such as `"US"`.
    pub fn country(mut self, code: impl Into<String>) -> Self {
        self.body.user_location = Some(code.into());
        self
    }

    /// Filters unsafe content.
    pub fn moderation(mut self, on: bool) -> Self {
        self.body.moderation = Some(on);
        self
    }

    cached_page_setters!(body.contents);

    pub(crate) fn body(&self) -> Result<&Body> {
        self.body.contents.check()?;
        if let Some(s) = &self.body.output_schema {
            schema::check(s)?;
        }
        Ok(&self.body)
    }
}

impl<M: FullMode, O> Search<M, O> {
    full_page_setters!(body.contents);

    /// Guides the written output, for example which sources to prefer.
    pub fn system_prompt(mut self, prompt: impl Into<String>) -> Self {
        self.body.system_prompt = Some(prompt.into());
        self
    }

    /// Has Exa fill in a `T` from the results, with sources. Adds about 2 seconds.
    ///
    /// `T` must be a struct. Exa allows at most 10 properties in total and 2
    /// levels of nesting. Field doc comments are sent as descriptions.
    pub fn output<T: JsonSchema + DeserializeOwned>(self) -> Search<M, Synthesized<T>> {
        self.with_output(schema::of::<T>())
    }

    /// Like [`output`](Self::output), with a JSON Schema known only at runtime.
    pub fn output_schema(self, schema: Value) -> Search<M, Synthesized<Value>> {
        self.with_output(schema)
    }

    /// Has Exa write a cited answer. `description` says what form it should take.
    pub fn output_text(self, description: impl Into<String>) -> Search<M, Synthesized<String>> {
        self.with_output(json!({ "type": "text", "description": description.into() }))
    }

    fn with_output<P>(mut self, schema: Value) -> Search<M, P> {
        self.body.output_schema = Some(schema);
        Search {
            body: self.body,
            kind: PhantomData,
        }
    }
}

impl<M: DeepMode, O> Search<M, O> {
    /// Up to 10 variations to search alongside the main query.
    pub fn additional_queries<S: Into<String>>(
        mut self,
        queries: impl IntoIterator<Item = S>,
    ) -> Self {
        self.body.additional_queries = queries.into_iter().map(Into::into).collect();
        self
    }
}

// Written out because derives would demand the same of `M` and `O`.
impl<M, O> Clone for Search<M, O> {
    fn clone(&self) -> Self {
        Self {
            body: self.body.clone(),
            kind: PhantomData,
        }
    }
}

impl<M, O> fmt::Debug for Search<M, O> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("Search").field(&self.body).finish()
    }
}

/// A dedicated index to search.
///
/// Exa answers 400 if either is combined with
/// [`published_after`](Search::published_after) or
/// [`published_before`](Search::published_before).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
#[non_exhaustive]
pub enum Category {
    /// Professional profiles. Also rejects [`exclude_domains`](Search::exclude_domains).
    People,
    /// Companies and other organizations.
    Company,
}

/// Search results.
#[derive(Debug, Clone)]
#[must_use]
#[non_exhaustive]
pub struct SearchResponse<O = ()> {
    /// Matching pages, best first.
    pub results: Vec<Page>,
    /// What Exa wrote from the results, or `()` if nothing was asked for.
    pub output: O,
    /// Problems with the request, such as a field that had no effect. Log these.
    pub warnings: Vec<Message>,
    /// How the results were produced. Exa suggests passing these to your model.
    pub notices: Vec<Message>,
    /// Estimated cost in US dollars.
    pub cost_dollars: Option<f64>,
    /// Identifies the request to Exa support.
    pub request_id: Option<String>,
}

impl<O: Output> SearchResponse<O> {
    pub(crate) fn from_raw(raw: RawSearch) -> serde_json::Result<Self> {
        Ok(Self {
            results: raw.results,
            output: O::from_value(raw.output)?,
            warnings: raw.warnings,
            notices: raw.notices,
            cost_dollars: raw.cost_dollars.and_then(|c| c.total),
            request_id: raw.request_id,
        })
    }
}

/// What a search can return besides pages: `()` or [`Synthesized`].
pub trait Output: Sealed + Sized {
    #[doc(hidden)]
    fn from_value(value: Value) -> serde_json::Result<Self>;
}

impl Sealed for () {}
impl Output for () {
    fn from_value(_: Value) -> serde_json::Result<Self> {
        Ok(())
    }
}

/// Content Exa wrote from the results.
#[derive(Debug, Clone, Deserialize)]
#[non_exhaustive]
pub struct Synthesized<T> {
    /// The content itself.
    pub content: T,
    /// Sources for each field.
    #[serde(default = "Vec::new")]
    pub grounding: Vec<Grounding>,
}

impl<T> Sealed for Synthesized<T> {}
impl<T: DeserializeOwned> Output for Synthesized<T> {
    fn from_value(value: Value) -> serde_json::Result<Self> {
        serde_json::from_value(value)
    }
}

/// Sources for one field of the output.
#[derive(Debug, Clone, Deserialize)]
#[non_exhaustive]
pub struct Grounding {
    /// Path of the field, or `content` for text.
    pub field: String,
    /// Pages that support it.
    #[serde(default)]
    pub citations: Vec<Citation>,
    /// How sure Exa is.
    #[serde(default)]
    pub confidence: Confidence,
}

/// A cited page.
#[derive(Debug, Clone, Deserialize)]
#[non_exhaustive]
pub struct Citation {
    /// Address of the page.
    pub url: String,
    /// Title, if any.
    #[serde(default)]
    pub title: Option<String>,
}

/// Exa's confidence in a value.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
#[non_exhaustive]
#[allow(missing_docs)]
pub enum Confidence {
    Low,
    Medium,
    High,
    /// Missing, or a level this version does not know.
    #[default]
    #[serde(other)]
    Unknown,
}

/// A warning or notice about a request.
#[derive(Debug, Clone, Deserialize)]
#[non_exhaustive]
pub struct Message {
    /// Machine-readable code. The set is open-ended.
    pub code: String,
    /// Complete explanation.
    pub message: String,
    /// JSON Pointer to the request field concerned.
    #[serde(default)]
    pub path: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct RawSearch {
    results: Vec<Page>,
    #[serde(default)]
    output: Value,
    #[serde(default, deserialize_with = "null_as_default")]
    warnings: Vec<Message>,
    #[serde(default, deserialize_with = "null_as_default")]
    notices: Vec<Message>,
    cost_dollars: Option<Cost>,
    request_id: Option<String>,
}

#[derive(Deserialize)]
pub(crate) struct Cost {
    pub total: Option<f64>,
}
