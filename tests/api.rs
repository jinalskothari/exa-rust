//! Offline tests against a mock server.

use std::time::Duration;

use exa::schemars::{self, JsonSchema};
use exa::{
    Category, Confidence, Contents, Entity, Error, Exa, Freshness, Highlights, Search, Summary,
    Text,
};
use serde::Deserialize;
use serde_json::{Value, json};
use wiremock::matchers::{body_json, header, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

async fn serve(route: &str, response: ResponseTemplate) -> (MockServer, Exa) {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path(route))
        .and(header("authorization", "Bearer secret-key"))
        .respond_with(response)
        .mount(&server)
        .await;
    let exa = client(&server, 0);
    (server, exa)
}

fn client(server: &MockServer, retries: u32) -> Exa {
    Exa::builder("secret-key")
        .base_url(server.uri())
        .max_retries(retries)
        .build()
        .unwrap()
}

fn ok(body: Value) -> ResponseTemplate {
    ResponseTemplate::new(200).set_body_json(body)
}

async fn sent(server: &MockServer) -> Value {
    server.received_requests().await.unwrap()[0]
        .body_json()
        .unwrap()
}

#[tokio::test]
async fn search_sends_only_what_was_set() {
    let (server, exa) = serve("/search", ok(json!({ "results": [] }))).await;
    let _ = exa.search(&Search::lite("tokio")).await.unwrap();
    assert_eq!(
        sent(&server).await,
        json!({ "query": "tokio", "type": "lite", "contents": {} })
    );
}

#[tokio::test]
async fn search_encodes_every_option() {
    let (server, exa) = serve(
        "/search",
        ok(json!({ "results": [], "output": { "content": "x" } })),
    )
    .await;
    let search = Search::deep("q")
        .num_results(3)
        .objective("o")
        .include_domains(["a.com"])
        .exclude_domains(["b.com"])
        .published_after("2026-01-01T00:00:00Z".parse().unwrap())
        .published_before("2026-02-01T00:00:00Z".parse().unwrap())
        .country("US")
        .moderation(true)
        .text(Text::new().max_characters(10))
        .highlights(Highlights::new().query("h"))
        .summary(Summary::new().query("s"))
        .freshness(Freshness::CacheOnly)
        .fetch_timeout(Duration::from_secs(5))
        .links(2)
        .system_prompt("p")
        .additional_queries(["q2"])
        .output_text("one line");
    let _ = exa.search(&search).await.unwrap();
    assert_eq!(
        sent(&server).await,
        json!({
            "query": "q", "type": "deep", "numResults": 3, "objective": "o",
            "includeDomains": ["a.com"], "excludeDomains": ["b.com"],
            "startPublishedDate": "2026-01-01T00:00:00Z",
            "endPublishedDate": "2026-02-01T00:00:00Z",
            "userLocation": "US", "moderation": true,
            "additionalQueries": ["q2"], "systemPrompt": "p",
            "outputSchema": { "type": "text", "description": "one line" },
            "contents": {
                "text": { "maxCharacters": 10 }, "highlights": { "query": "h" },
                "summary": { "query": "s" }, "extras": { "links": 2 },
                "maxAgeHours": -1, "livecrawlTimeout": 5000
            }
        })
    );
}

#[derive(Debug, Deserialize, JsonSchema)]
struct Release {
    version: Version,
}

#[derive(Debug, Deserialize, JsonSchema)]
struct Version {
    major: u32,
}

#[tokio::test]
async fn typed_output_inlines_nested_types_and_decodes() {
    let (server, exa) = serve(
        "/search",
        ok(json!({
            "requestId": "r1",
            "results": [{ "url": "https://a.com", "title": null, "highlights": null,
                          "publishedDate": "not a date", "brandNewField": 1 }],
            "output": {
                "content": { "version": { "major": 1 } },
                "grounding": [{ "field": "version", "confidence": "certain",
                                "citations": [{ "url": "https://a.com", "title": "A" }] }]
            },
            "notices": [{ "code": "NEW", "path": "/query", "message": "m" }],
            "costDollars": { "total": 0.007 }
        })),
    )
    .await;
    let response = exa
        .search(&Search::auto("q").output::<Release>())
        .await
        .unwrap();
    assert_eq!(response.output.content.version.major, 1);
    assert_eq!(response.output.grounding[0].confidence, Confidence::Unknown);
    assert_eq!(response.results[0].published_date, None);
    assert_eq!(response.cost_dollars, Some(0.007));
    assert_eq!(response.notices[0].code, "NEW");

    let schema = &sent(&server).await["outputSchema"];
    assert_eq!(schema["type"], "object");
    assert_eq!(
        schema["properties"]["version"]["properties"]["major"]["type"],
        "integer"
    );
    assert!(!schema.to_string().contains("$ref"));
}

#[derive(Debug, Deserialize, JsonSchema)]
#[allow(dead_code)]
struct Tree {
    children: Vec<Tree>,
}

#[tokio::test]
async fn recursive_types_are_refused_before_sending() {
    let (server, exa) = serve("/search", ok(json!({ "results": [] }))).await;
    let error = exa
        .search(&Search::auto("q").output::<Tree>())
        .await
        .unwrap_err();
    assert!(matches!(error, Error::UnsupportedSchema(_)));
    let error = exa
        .contents(&Contents::new(["https://a.com"]).summary(Summary::new().schema::<Tree>()))
        .await
        .unwrap_err();
    assert!(matches!(error, Error::UnsupportedSchema(_)));
    assert!(server.received_requests().await.unwrap().is_empty());
}

#[tokio::test]
async fn undecodable_output_keeps_the_body() {
    let (_server, exa) = serve(
        "/search",
        ok(json!({ "results": [], "output": { "content": { "version": "1.0" } } })),
    )
    .await;
    let error = exa
        .search(&Search::auto("q").output::<Release>())
        .await
        .unwrap_err();
    let Error::Decode(e) = error else {
        panic!("{error:?}")
    };
    assert!(e.body.contains("1.0"));
    assert!(!format!("{e:?}").contains("version\\\""));
}

#[tokio::test]
async fn contents_separates_failures() {
    let server = MockServer::start().await;
    Mock::given(path("/contents"))
        .and(body_json(json!({
            "urls": ["https://a.com", "https://b.com"], "text": {},
            "maxAgeHours": 0, "subpages": 1, "subpageTarget": ["docs"]
        })))
        .respond_with(ok(json!({
            "results": [{ "url": "https://a.com", "summary": "{\"major\":2}",
                          "subpages": [{ "url": "https://a.com/docs" }] }],
            "statuses": [
                { "id": "https://a.com", "status": "success", "source": "cached" },
                { "id": "https://b.com", "status": "error",
                  "error": { "tag": "CRAWL_NOT_FOUND", "httpStatusCode": 404 } }
            ]
        })))
        .mount(&server)
        .await;
    let request = Contents::new(["https://a.com", "https://b.com"])
        .text(Text::new())
        .freshness(Freshness::Live)
        .subpages(1)
        .subpage_targets(["docs"]);
    let response = client(&server, 0).contents(&request).await.unwrap();
    assert_eq!(response.results.len(), 1);
    assert_eq!(response.results[0].subpages[0].url, "https://a.com/docs");
    let version: Version = response.results[0].summary_as().unwrap().unwrap();
    assert_eq!(version.major, 2);
    assert_eq!(response.failures.len(), 1);
    assert_eq!(response.failures[0].url, "https://b.com");
    assert_eq!(response.failures[0].http_status, Some(404));
}

#[tokio::test]
async fn api_errors_are_structured() {
    let (_server, exa) = serve(
        "/search",
        ResponseTemplate::new(402).set_body_json(
            json!({ "requestId": "r", "error": "no credits", "tag": "NO_MORE_CREDITS" }),
        ),
    )
    .await;
    let error = exa.search(&Search::auto("q")).await.unwrap_err();
    assert!(!error.is_retryable());
    let Error::Api(e) = error else { panic!() };
    assert_eq!(e.status, 402);
    assert_eq!(e.tag.as_deref(), Some("NO_MORE_CREDITS"));
    assert_eq!(e.request_id.as_deref(), Some("r"));

    let (_server, exa) = serve(
        "/search",
        ResponseTemplate::new(502).set_body_string("<html>bad gateway"),
    )
    .await;
    let Error::Api(e) = exa.search(&Search::auto("q")).await.unwrap_err() else {
        panic!()
    };
    assert_eq!(e.message, "<html>bad gateway");
}

async fn attempts(status: u16, retry_after: &str, retries: u32) -> (usize, bool) {
    let server = MockServer::start().await;
    Mock::given(path("/search"))
        .respond_with(ResponseTemplate::new(status).insert_header("retry-after", retry_after))
        .up_to_n_times(1)
        .mount(&server)
        .await;
    Mock::given(path("/search"))
        .respond_with(ok(json!({ "results": [] })))
        .with_priority(10)
        .mount(&server)
        .await;
    let result = client(&server, retries).search(&Search::auto("q")).await;
    (
        server.received_requests().await.unwrap().len(),
        result.is_ok(),
    )
}

#[tokio::test]
async fn retries_are_opt_in_and_limited_to_safe_errors() {
    assert_eq!(attempts(429, "0", 0).await, (1, false));
    assert_eq!(attempts(429, "0", 2).await, (2, true));
    assert_eq!(attempts(503, "0", 2).await, (2, true));
    assert_eq!(attempts(500, "0", 2).await, (1, false));
    // Too long to sleep through: the caller decides.
    assert_eq!(attempts(429, "3600", 2).await, (1, false));
}

#[test]
fn keys_are_checked_and_never_printed() {
    assert!(matches!(Exa::new("  "), Err(Error::MissingApiKey)));
    assert!(matches!(Exa::new("a\nb"), Err(Error::InvalidApiKey)));
    assert!(!format!("{:?}", Exa::new("secret-key").unwrap()).contains("secret"));
    assert!(!format!("{:?}", Exa::builder("secret-key")).contains("secret"));
}

#[tokio::test]
async fn people_and_companies_are_typed() {
    let (server, exa) = serve(
        "/search",
        ok(json!({ "results": [
            { "url": "https://a.com", "entities": [{
                "id": "p1", "type": "person", "version": 1, "properties": {
                    "name": "Ada", "educationHistory": null, "workHistory": [
                        { "title": "Now", "dates": { "from": "2024-01-01", "to": null },
                          "company": { "id": "c1", "name": "Acme" } },
                        { "title": "Then", "dates": { "from": "2020-01-01", "to": "2023-01-01" } },
                        { "title": "Undated", "dates": null }
                    ] } }] },
            { "url": "https://b.com", "entities": [{
                "id": "c1", "type": "company", "version": 1, "properties": {
                    "name": "Acme", "foundedYear": 2020, "workforce": { "total": 9 },
                    "headquarters": null,
                    "financials": { "fundingLatestRound": { "name": "SEED", "amount": 1e7 } } } }] },
            { "url": "https://c.com", "entities": [
                { "id": "x", "type": "publication", "properties": {} },
                { "id": "y", "type": "company", "properties": { "name": 5 } }] }
        ] })),
    )
    .await;
    let search = Search::lite("q").category(Category::People);
    let results = exa.search(&search).await.unwrap().results;
    assert_eq!(sent(&server).await["category"], "people");

    let person = results[0].person().unwrap();
    assert_eq!(
        (person.id.as_str(), person.name.as_deref()),
        ("p1", Some("Ada"))
    );
    let current: Vec<_> = person.current_roles().map(|r| r.title.as_deref()).collect();
    assert_eq!(current, [Some("Now")]);
    assert!(results[0].company().is_none());

    let company = results[1].company().unwrap();
    assert_eq!(
        company.id,
        person.work_history[0]
            .company
            .as_ref()
            .unwrap()
            .id
            .clone()
            .unwrap()
    );
    assert_eq!(company.workforce.total, Some(9.0));
    assert_eq!(company.headquarters.city, None);
    let round = company.financials.funding_latest_round.as_ref().unwrap();
    assert_eq!(round.name.as_deref(), Some("SEED"));

    // Kinds and shapes we do not know are kept raw, not errors.
    assert!(matches!(
        results[2].entities[..],
        [Entity::Other(_), Entity::Other(_)]
    ));
}
