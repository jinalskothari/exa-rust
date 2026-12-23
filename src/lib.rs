//! Typed async client for the essentials of the [Exa](https://exa.ai) API:
//! web search and page contents.
//!
//! ```no_run
//! use exa::{Contents, Exa, Highlights, Search, Text};
//!
//! # async fn run() -> Result<(), exa::Error> {
//! let exa = Exa::from_env()?; // reads EXA_API_KEY
//!
//! let found = exa
//!     .search(&Search::auto("rust async runtimes").num_results(5).highlights(Highlights::new()))
//!     .await?;
//! for page in &found.results {
//!     println!("{} {:?}", page.url, page.highlights);
//! }
//!
//! let fetched = exa
//!     .contents(&Contents::new(["https://tokio.rs"]).text(Text::new().max_characters(5_000)))
//!     .await?;
//! for failure in &fetched.failures {
//!     eprintln!("could not fetch {}: {:?}", failure.url, failure.tag);
//! }
//! # Ok(())
//! # }
//! ```
//!
//! # Typed answers
//!
//! Give a search an output type and Exa fills it in from the results, with sources:
//!
//! ```no_run
//! use exa::{Exa, Search};
//! use exa::schemars::{self, JsonSchema};
//!
//! #[derive(serde::Deserialize, JsonSchema)]
//! struct Release { version: String }
//!
//! # async fn run(exa: Exa) -> Result<(), exa::Error> {
//! let response = exa.search(&Search::auto("latest stable Rust").output::<Release>()).await?;
//! println!("{}", response.output.content.version);
//! # Ok(())
//! # }
//! ```
//!
//! # People and companies
//!
//! ```no_run
//! use exa::{Category, Exa, Search};
//!
//! # async fn run(exa: Exa) -> Result<(), exa::Error> {
//! let search = Search::auto("Rust compiler engineers in Europe").category(Category::People);
//! for page in exa.search(&search).await?.results {
//!     if let Some(person) = page.person() {
//!         println!("{:?}, {:?}", person.name, person.location);
//!     }
//! }
//! # Ok(())
//! # }
//! ```
//!
//! # Search modes
//!
//! The mode is part of the request's type, so an option the mode rejects does
//! not compile. [`Lite`] takes no summaries, freshness controls or output:
//!
//! ```compile_fail
//! exa::Search::lite("tokio").freshness(exa::Freshness::Live);
//! ```

mod client;
mod contents;
mod entity;
mod error;
mod options;
mod page;
mod schema;
mod search;

pub use client::{Exa, ExaBuilder};
pub use contents::{Contents, ContentsResponse, FetchFailure};
pub use entity::{
    Company, DateRange, Education, Entity, Financials, FundingRound, Headquarters, OrganizationRef,
    Person, Role, Visits, WebTraffic, Workforce,
};
pub use error::{ApiError, DecodeError, Error, Result};
pub use options::{Freshness, Highlights, LinkStyle, Section, Summary, Text, Verbosity};
pub use page::{Extras, Page};
pub use search::{
    Auto, Category, Citation, Confidence, Deep, DeepLite, DeepMode, FullMode, Grounding, Lite,
    Message, Mode, Output, Search, SearchResponse, Synthesized,
};

pub use jiff;
pub use schemars;
