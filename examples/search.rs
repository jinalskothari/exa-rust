//! `cargo run --example search -- "your query"`

use exa::{Exa, Highlights, Search};

#[tokio::main]
async fn main() -> Result<(), exa::Error> {
    let query = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "rust async runtimes".into());
    let search = Search::auto(query)
        .num_results(5)
        .highlights(Highlights::new().max_characters(300));
    let response = Exa::from_env()?.search(&search).await?;
    for page in &response.results {
        println!(
            "{}\n  {}",
            page.title.as_deref().unwrap_or("(untitled)"),
            page.url
        );
        for highlight in &page.highlights {
            println!("  {}", highlight.replace('\n', " "));
        }
    }
    println!("cost: ${}", response.cost_dollars.unwrap_or_default());
    Ok(())
}
