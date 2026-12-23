use jiff::Timestamp;
use serde::{Deserialize, Deserializer, de::DeserializeOwned};

use crate::{Company, Entity, Person};

/// A web page returned by search or contents.
///
/// `text`, `highlights`, `summary` and `extras` are filled only when requested.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct Page {
    /// Address of the page.
    pub url: String,
    /// Title, if any.
    #[serde(default)]
    pub title: Option<String>,
    /// Exa's estimate of when the page was published.
    #[serde(default, deserialize_with = "lenient_timestamp")]
    pub published_date: Option<Timestamp>,
    /// Author, if known.
    #[serde(default)]
    pub author: Option<String>,
    /// URL of a representative image.
    #[serde(default)]
    pub image: Option<String>,
    /// URL of the site's icon.
    #[serde(default)]
    pub favicon: Option<String>,
    /// Page text.
    #[serde(default)]
    pub text: Option<String>,
    /// Excerpts relevant to the query.
    #[serde(default, deserialize_with = "null_as_default")]
    pub highlights: Vec<String>,
    /// Summary. This is JSON text when a schema was requested; see [`Page::summary_as`].
    #[serde(default)]
    pub summary: Option<String>,
    /// Pages crawled from this one.
    #[serde(default, deserialize_with = "null_as_default")]
    pub subpages: Vec<Page>,
    /// Links and images found on the page.
    #[serde(default, deserialize_with = "null_as_default")]
    pub extras: Extras,
    /// Structured data about what the page describes. See [`Page::person`]
    /// and [`Page::company`].
    #[serde(default, deserialize_with = "null_as_default")]
    pub entities: Vec<Entity>,
}

impl Page {
    /// Parses a summary requested with [`Summary::schema`](crate::Summary::schema).
    ///
    /// `None` if the page has no summary.
    pub fn summary_as<T: DeserializeOwned>(&self) -> Option<serde_json::Result<T>> {
        self.summary.as_deref().map(serde_json::from_str)
    }

    /// The person this page is about, if Exa has a profile.
    pub fn person(&self) -> Option<&Person> {
        self.entities.iter().find_map(|e| match e {
            Entity::Person(person) => Some(person),
            _ => None,
        })
    }

    /// The company this page is about, if Exa has a profile.
    pub fn company(&self) -> Option<&Company> {
        self.entities.iter().find_map(|e| match e {
            Entity::Company(company) => Some(company),
            _ => None,
        })
    }
}

/// Links and images found on a page.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct Extras {
    /// Link URLs.
    #[serde(default, deserialize_with = "null_as_default")]
    pub links: Vec<String>,
    /// Image URLs.
    #[serde(default, deserialize_with = "null_as_default")]
    pub image_links: Vec<String>,
}

pub(crate) fn null_as_default<'de, D, T>(d: D) -> Result<T, D::Error>
where
    D: Deserializer<'de>,
    T: Default + Deserialize<'de>,
{
    Ok(Option::deserialize(d)?.unwrap_or_default())
}

/// The date is only an estimate, so an odd one should not fail the response.
fn lenient_timestamp<'de, D: Deserializer<'de>>(d: D) -> Result<Option<Timestamp>, D::Error> {
    let text = Option::<String>::deserialize(d)?;
    Ok(text.and_then(|s| s.parse().ok()))
}
