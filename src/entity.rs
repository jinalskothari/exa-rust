use serde::{Deserialize, Deserializer, de::DeserializeOwned};
use serde_json::Value;

use crate::page::null_as_default;

/// Structured data about what a page describes.
#[derive(Debug, Clone)]
#[non_exhaustive]
pub enum Entity {
    /// A person's professional profile.
    Person(Person),
    /// A company or other organization.
    Company(Company),
    /// Any other kind, or a shape this version does not know, as raw JSON.
    Other(Value),
}

impl<'de> Deserialize<'de> for Entity {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        /// The wire form nests the fields under `properties`, next to the ID.
        fn read<T: DeserializeOwned>(value: &Value) -> Option<T> {
            let mut fields = value.get("properties")?.clone();
            fields
                .as_object_mut()?
                .insert("id".into(), value.get("id")?.clone());
            serde_json::from_value(fields).ok()
        }
        let value = Value::deserialize(d)?;
        let known = match value["type"].as_str() {
            Some("person") => read(&value).map(Self::Person),
            Some("company") => read(&value).map(Self::Company),
            _ => None,
        };
        Ok(known.unwrap_or(Self::Other(value)))
    }
}

/// A person's professional profile.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct Person {
    /// Exa's stable identifier.
    pub id: String,
    /// Full name.
    pub name: Option<String>,
    /// First name.
    pub first_name: Option<String>,
    /// Last name.
    pub last_name: Option<String>,
    /// Where they are based.
    pub location: Option<String>,
    /// Professional roles, past and present.
    #[serde(default, deserialize_with = "null_as_default")]
    pub work_history: Vec<Role>,
    /// Degrees and other education.
    #[serde(default, deserialize_with = "null_as_default")]
    pub education_history: Vec<Education>,
    /// Publication record, as raw JSON.
    pub research: Option<Value>,
}

impl Person {
    /// Roles with a start date and no end date.
    pub fn current_roles(&self) -> impl Iterator<Item = &Role> {
        self.work_history
            .iter()
            .filter(|r| r.dates.from.is_some() && r.dates.to.is_none())
    }
}

/// A role someone has held.
#[derive(Debug, Clone, Deserialize)]
#[non_exhaustive]
pub struct Role {
    /// Job title.
    pub title: Option<String>,
    /// Where the role is based.
    pub location: Option<String>,
    /// When they held it.
    #[serde(default, deserialize_with = "null_as_default")]
    pub dates: DateRange,
    /// Employer.
    pub company: Option<OrganizationRef>,
}

/// A course of education.
#[derive(Debug, Clone, Deserialize)]
#[non_exhaustive]
pub struct Education {
    /// Degree or credential.
    pub degree: Option<String>,
    /// When they attended.
    #[serde(default, deserialize_with = "null_as_default")]
    pub dates: DateRange,
    /// School or university.
    pub institution: Option<OrganizationRef>,
}

/// Start and end dates as Exa writes them, usually `YYYY-MM-DD`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[non_exhaustive]
pub struct DateRange {
    /// Start, if known.
    pub from: Option<String>,
    /// End. Missing if ongoing or unknown.
    pub to: Option<String>,
}

/// A reference to an organization. `id` matches [`Company::id`].
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[non_exhaustive]
pub struct OrganizationRef {
    /// Exa's identifier, if it knows the organization.
    pub id: Option<String>,
    /// Name.
    pub name: Option<String>,
}

/// A company or other organization. Figures are Exa's estimates.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct Company {
    /// Exa's stable identifier.
    pub id: String,
    /// Name.
    pub name: Option<String>,
    /// Year founded.
    pub founded_year: Option<i32>,
    /// Short description.
    pub description: Option<String>,
    /// Size of the workforce.
    #[serde(default, deserialize_with = "null_as_default")]
    pub workforce: Workforce,
    /// Main office.
    #[serde(default, deserialize_with = "null_as_default")]
    pub headquarters: Headquarters,
    /// Revenue and funding.
    #[serde(default, deserialize_with = "null_as_default")]
    pub financials: Financials,
    /// Website visits.
    #[serde(default, deserialize_with = "null_as_default")]
    pub web_traffic: WebTraffic,
    /// Publication record, as raw JSON.
    pub research: Option<Value>,
}

/// Size of a workforce.
#[derive(Debug, Clone, Default, Deserialize)]
#[non_exhaustive]
pub struct Workforce {
    /// Number of employees.
    pub total: Option<f64>,
}

/// Location of a main office.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
#[allow(missing_docs)]
pub struct Headquarters {
    pub address: Option<String>,
    pub city: Option<String>,
    pub postal_code: Option<String>,
    pub country: Option<String>,
}

/// Revenue and funding, in US dollars.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct Financials {
    /// Annual revenue.
    pub revenue_annual: Option<f64>,
    /// Total funding raised.
    pub funding_total: Option<f64>,
    /// Most recent funding round.
    pub funding_latest_round: Option<FundingRound>,
}

/// A funding round.
#[derive(Debug, Clone, Deserialize)]
#[non_exhaustive]
pub struct FundingRound {
    /// Name, such as `SEED`.
    pub name: Option<String>,
    /// Date as Exa writes it, usually `YYYY-MM-DD`.
    pub date: Option<String>,
    /// Amount in US dollars.
    pub amount: Option<f64>,
}

/// Website visits.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct WebTraffic {
    /// Visits per month.
    pub visits_monthly: Option<f64>,
    /// Rank within the company's main country.
    pub country_rank: Option<u64>,
    /// Average visit length in seconds.
    pub avg_duration_seconds: Option<f64>,
    /// Visits per month over time.
    #[serde(default, deserialize_with = "null_as_default")]
    pub history: Vec<Visits>,
}

/// Monthly visits during a period.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct Visits {
    /// Visits per month.
    pub value: f64,
    /// First month, `YYYY-MM`.
    pub date_from: String,
    /// Last month, `YYYY-MM`.
    pub date_to: String,
}
