# exa-rust

Unofficial typed async Rust client for the essentials of the [Exa](https://exa.ai) API: web
search and page contents. Built on `reqwest` and `tokio`; the library is named `exa`.
Not affiliated with or endorsed by Exa.

```rust
use exa::{Contents, Exa, Highlights, Search, Text};

let exa = Exa::from_env()?; // EXA_API_KEY

let found = exa
    .search(&Search::auto("rust async runtimes").num_results(5).highlights(Highlights::new()))
    .await?;

let fetched = exa
    .contents(&Contents::new(["https://tokio.rs"]).text(Text::new()))
    .await?;
// Unreachable URLs do not fail the call: check fetched.failures.
```

Modes are `Search::auto`, `lite`, `deep_lite` and `deep`. Options a mode rejects do not compile.

`Search::auto(..).output::<T>()` returns a typed `T` with sources. `T` derives
`Deserialize` and `JsonSchema` (re-exported as `exa::schemars`).

`.category(Category::People)` or `Category::Company` searches people or organizations;
read the profiles with `page.person()` and `page.company()`.

Retries are off by default: `Exa::builder(key).max_retries(3).build()`.

## Tests

```sh
cargo test                                             # offline
set -a; . ./.env; set +a
cargo test --test live -- --ignored                    # real API, costs a few cents
```

Not covered: streaming, Answer, Agent, Monitors, Batches, Websets, and Exa's deprecated options.

## License

Licensed under either of the [Apache License, Version 2.0](LICENSE-APACHE) or the
[MIT license](LICENSE-MIT), at your option.

Unless you explicitly state otherwise, any contribution intentionally submitted for
inclusion in this crate by you, as defined in the Apache-2.0 license, shall be dual
licensed as above, without any additional terms or conditions.
