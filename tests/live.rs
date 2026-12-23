//! Tests against the real API. They need `EXA_API_KEY` and cost a few cents:
//! `cargo test --test live -- --ignored`

use exa::schemars::{self, JsonSchema};
use exa::{
    Category, Contents, Entity, Error, Exa, Freshness, Highlights, LinkStyle, Search, Section,
    Summary, Text, Verbosity,
};
use serde::Deserialize;

fn exa() -> Exa {
    let key = std::env::var("EXA_API_KEY").expect("EXA_API_KEY");
    Exa::builder(key).max_retries(3).build().unwrap()
}

#[tokio::test]
#[ignore = "calls the paid API"]
async fn lite_accepts_every_option_it_offers() {
    let search = Search::lite("tokio select macro")
        .num_results(2)
        .objective("learn how select works")
        .include_domains(["tokio.rs", "docs.rs"])
        .exclude_domains(["example.com"])
        .published_before("2030-01-01T00:00:00Z".parse().unwrap())
        .country("US")
        .moderation(true)
        .text(Text::new())
        .highlights(Highlights::new());
    let response = exa().search(&search).await.unwrap();
    assert!(response.cost_dollars.unwrap() > 0.0);
    assert!(response.warnings.is_empty(), "{:?}", response.warnings);
    let page = response.results.first().expect("a result");
    assert!(page.text.is_some() && !page.highlights.is_empty());
}

#[tokio::test]
#[ignore = "calls the paid API"]
async fn auto_accepts_full_options() {
    let search = Search::auto("tokio tutorial")
        .num_results(1)
        .highlights(Highlights::new().query("spawn").max_characters(200))
        .text(
            Text::new()
                .max_characters(500)
                .html_tags()
                .links(LinkStyle::Citation)
                .verbosity(Verbosity::Standard)
                .include_sections([Section::Body])
                .exclude_sections([Section::Footer]),
        )
        .summary(Summary::new())
        .freshness(Freshness::MaxAgeHours(720))
        .fetch_timeout(std::time::Duration::from_secs(10))
        .links(3)
        .image_links(1);
    let response = exa().search(&search).await.unwrap();
    assert!(response.warnings.is_empty(), "{:?}", response.warnings);
    assert!(response.results[0].summary.is_some());
}

#[derive(Debug, Deserialize, JsonSchema)]
struct Language {
    /// Name of the programming language
    name: String,
    first_release: Release,
    typing: Typing,
    /// Name of the mascot, if there is one
    mascot: Option<String>,
    /// The organisation that stewards the language
    steward: Option<Steward>,
}

#[derive(Debug, Deserialize, JsonSchema)]
struct Release {
    /// Year of version 1.0
    year: u16,
}

#[derive(Debug, Deserialize, JsonSchema)]
struct Steward {
    name: String,
}

#[derive(Debug, PartialEq, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
enum Typing {
    /// Types are checked at compile time
    Static,
    /// Types are checked at run time
    Dynamic,
}

#[tokio::test]
#[ignore = "calls the paid API"]
async fn typed_output_with_nested_optional_and_enum_fields() {
    let search = Search::auto("Rust programming language 1.0 release, foundation and mascot")
        .num_results(5)
        .output::<Language>();
    let response = exa().search(&search).await.unwrap();
    let language = &response.output.content;
    println!("{language:?}");
    assert!(language.name.contains("Rust"));
    assert_eq!(language.first_release.year, 2015);
    assert_eq!(language.typing, Typing::Static);
    assert!(
        language.mascot.is_some()
            && language
                .steward
                .as_ref()
                .is_some_and(|s| !s.name.is_empty())
    );
    assert!(!response.output.grounding.is_empty());
}

#[tokio::test]
#[ignore = "calls the paid API"]
async fn deep_modes_write_text() {
    let exa = exa();
    let lite = Search::deep_lite("When was Rust 1.0 released?")
        .num_results(2)
        .additional_queries(["Rust 1.0 announcement"])
        .output_text("One sentence");
    let deep = Search::deep("When was Rust 1.0 released?")
        .num_results(2)
        .system_prompt("Prefer official sources")
        .output_text("One sentence");
    let (lite, deep) = tokio::join!(exa.search(&lite), exa.search(&deep));
    assert!(lite.unwrap().output.content.contains("2015"));
    assert!(deep.unwrap().output.content.contains("2015"));
}

#[derive(Debug, PartialEq, Deserialize, JsonSchema)]
enum Kind {
    /// A library or runtime for programmers
    Software,
    /// Anything else
    Other,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[allow(dead_code)] // decoding every field is the test
struct Site {
    purpose: String,
    kind: Kind,
    /// Programming language the project is for
    language: Option<String>,
    /// The project's 1.0 release, if the page gives it
    first_release: Option<Release>,
    also_kind: Option<Kind>,
}

#[tokio::test]
#[ignore = "calls the paid API"]
async fn contents_reports_failures_and_typed_summaries() {
    let request = Contents::new(["https://tokio.rs", "https://example.com/nope-404"])
        .text(Text::new().max_characters(300))
        .summary(Summary::new().schema::<Site>())
        .links(3)
        .subpages(1);
    let response = exa().contents(&request).await.unwrap();
    assert_eq!(response.results.len(), 1);
    let site: Site = response.results[0].summary_as().unwrap().unwrap();
    println!("{site:?} subpages={}", response.results[0].subpages.len());
    assert!(!site.purpose.is_empty());
    assert_eq!(site.kind, Kind::Software);
    assert_eq!(site.language.as_deref(), Some("Rust"));
    assert_eq!(response.failures.len(), 1);
    assert_eq!(response.failures[0].http_status, Some(404));
}

#[tokio::test]
#[ignore = "calls the real API"]
async fn bad_key_is_an_api_error() {
    let error = Exa::new("invalid")
        .unwrap()
        .search(&Search::lite("x"))
        .await
        .unwrap_err();
    let Error::Api(e) = error else {
        panic!("{error:?}")
    };
    assert_eq!(e.status, 401);
    assert_eq!(e.tag.as_deref(), Some("INVALID_API_KEY"));
}

#[tokio::test]
#[ignore = "calls the paid API"]
async fn people_and_companies_have_typed_profiles() {
    let exa = exa();
    let people = Search::auto("Rust compiler engineers")
        .category(Category::People)
        .num_results(10);
    let companies = Search::lite("Rust developer tools startups")
        .category(Category::Company)
        .num_results(10);
    let people = exa.search(&people).await.unwrap().results;
    let companies = exa.search(&companies).await.unwrap().results;
    for page in people.iter().chain(&companies) {
        for entity in &page.entities {
            // A raw entity here means our types no longer match Exa's.
            assert!(!matches!(entity, Entity::Other(_)), "{entity:?}");
        }
    }
    let people: Vec<_> = people.iter().filter_map(|p| p.person()).collect();
    let companies: Vec<_> = companies.iter().filter_map(|p| p.company()).collect();
    println!("{} people, {} companies", people.len(), companies.len());
    assert!(
        people
            .iter()
            .any(|p| p.name.is_some() && p.current_roles().next().is_some())
    );
    assert!(
        companies
            .iter()
            .any(|c| c.name.is_some() && c.workforce.total.is_some())
    );
}

#[tokio::test]
#[ignore = "calls the real API"]
async fn categories_reject_the_documented_filters() {
    let exa = exa();
    let date = "2024-01-01T00:00:00Z".parse().unwrap();
    for search in [
        Search::auto("Rust")
            .category(Category::People)
            .published_after(date),
        Search::auto("Rust")
            .category(Category::Company)
            .published_before(date),
        Search::auto("Rust")
            .category(Category::People)
            .exclude_domains(["a.com"]),
    ] {
        let Error::Api(e) = exa.search(&search).await.unwrap_err() else {
            panic!()
        };
        assert_eq!(e.status, 400);
    }
}
