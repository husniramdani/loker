use std::collections::HashMap;
use std::sync::Arc;

use chrono::DateTime;
use loker_core::model::{
    Eligibility, Elsewhere, LanguageLevel, LanguageNeed, Method, NewJob, Period, Sponsorship, Visa,
    Workplace,
};
use loker_core::normalize::{employment_type, money, pay_from};
use serde::Deserialize;
use serde_json::Value;
use tokio::sync::Semaphore;
use tokio::task::JoinSet;

use crate::{HttpClient, get_json, get_json_unless_missing, html_to_md};

pub const SOURCE_ID: &str = "japandev";
pub const HOST: &str = "api.japan-dev.com";
const API: &str = "https://api.japan-dev.com";
const LIMIT: usize = 1000;
const DETAILS_IN_FLIGHT: usize = 4;
pub const DETAILS_WITHOUT_STORE: usize = 10;

pub async fn fetch(
    client: &HttpClient,
    stored: Option<HashMap<String, Value>>,
) -> anyhow::Result<Vec<Value>> {
    let url = crate::url(API, &format!("/api/v1/jobs?limit={LIMIT}"));
    let body = get_json(client, &url).await?;
    let listed: Vec<Value> = body
        .get("data")
        .and_then(Value::as_array)
        .ok_or_else(|| anyhow::anyhow!("expected a `data` array of jobs"))?
        .iter()
        .filter_map(|d| d.get("attributes").cloned())
        .collect();
    if listed.len() >= LIMIT {
        anyhow::bail!("{LIMIT} or more jobs; refusing a list that may be partial");
    }
    details(client, listed, stored).await
}

async fn details(
    client: &HttpClient,
    listed: Vec<Value>,
    stored: Option<HashMap<String, Value>>,
) -> anyhow::Result<Vec<Value>> {
    let ask_limit = if stored.is_some() {
        usize::MAX
    } else {
        DETAILS_WITHOUT_STORE
    };
    let stored = stored.unwrap_or_default();
    let mut out: Vec<Option<Value>> = vec![None; listed.len()];
    let slots = Arc::new(Semaphore::new(DETAILS_IN_FLIGHT));
    let mut tasks = JoinSet::new();
    let mut asked = 0;
    for (i, job) in listed.into_iter().enumerate() {
        let Some(id) = job.get("id").and_then(crate::as_string) else {
            continue;
        };
        if let Some(kept) = stored.get(&id).filter(|s| unchanged(&job, s)) {
            out[i] = Some(kept.clone());
            continue;
        }
        let Some(slug) = job.get("slug").and_then(Value::as_str).map(String::from) else {
            continue;
        };
        if asked >= ask_limit {
            out[i] = Some(job);
            continue;
        }
        asked += 1;
        let client = client.clone();
        let slots = slots.clone();
        let url = crate::url(API, &format!("/api/v1/jobs/{}", crate::segment(&slug)));
        tasks.spawn(async move {
            let _slot = slots.acquire_owned().await;
            (i, get_json_unless_missing(&client, &url).await)
        });
    }
    while let Some(done) = tasks.join_next().await {
        let (i, detail) = done?;
        out[i] = detail?
            .and_then(|d| d.pointer("/data/attributes").cloned())
            .filter(|a| {
                a.get("is_deleted").and_then(Value::as_bool) != Some(true)
                    && a.get("published").and_then(Value::as_bool) != Some(false)
            });
    }
    Ok(out.into_iter().flatten().collect())
}

fn unchanged(listed: &Value, stored: &Value) -> bool {
    stored.get("raw_content").is_some()
        && ["id", "slug", "updated_at", "published_at"]
            .iter()
            .all(|k| listed.get(k) == stored.get(k))
}

#[derive(Deserialize)]
struct Item {
    id: Value,
    title: String,
    slug: String,
    location: Option<String>,
    application_url: Option<String>,
    salary_min: Option<f64>,
    salary_max: Option<f64>,
    #[serde(default)]
    skills: Vec<Skill>,
    published_at: Option<String>,
    remote_level: Option<String>,
    candidate_location: Option<String>,
    is_internship: Option<bool>,
    seniority_level: Option<String>,
    employment_type: Option<String>,
    sponsors_visas: Option<String>,
    japanese_level_enum: Option<String>,
    english_level_enum: Option<String>,
    is_japanese_only: Option<bool>,
    raw_content: Option<String>,
    company: Option<Company>,
}

#[derive(Deserialize)]
struct Skill {
    name: Option<String>,
}

#[derive(Deserialize)]
struct Company {
    name: Option<String>,
    slug: Option<String>,
}

pub fn transform(raw: Value) -> anyhow::Result<NewJob> {
    let item: Item = serde_json::from_value(raw.clone())?;
    let id = crate::as_string(&item.id)
        .filter(|id| !id.trim().is_empty())
        .ok_or_else(|| anyhow::anyhow!("japandev: missing id"))?;
    let company_slug = item
        .company
        .as_ref()
        .and_then(|c| c.slug.clone())
        .ok_or_else(|| anyhow::anyhow!("japandev: job {id} has no company"))?;
    let page = format!(
        "https://japan-dev.com/jobs/{}/{}",
        crate::segment(&company_slug),
        crate::segment(&item.slug)
    );
    let pay = money(
        item.salary_min,
        item.salary_max,
        Some("JPY"),
        Some(Period::Year),
    )
    .and_then(|m| pay_from(vec![m], vec![], None));
    Ok(NewJob {
        source_id: SOURCE_ID.into(),
        source_job_id: id,
        source_url: page.clone(),
        canonical_url: page,
        apply_url: item.application_url.filter(|u| u.starts_with("http")),
        title: item.title,
        company: item
            .company
            .and_then(|c| c.name)
            .filter(|n| !n.trim().is_empty())
            .unwrap_or(company_slug),
        seniority: if item.is_internship == Some(true) {
            Some("intern".into())
        } else {
            item.seniority_level
                .as_deref()
                .map(|s| enum_words(s, "seniority_level_"))
        },
        employment_type: item
            .employment_type
            .as_deref()
            .map(|s| employment_type(&enum_words(s, "employment_type_"))),
        category: None,
        eligibility: eligibility(
            item.remote_level.as_deref(),
            item.candidate_location.as_deref(),
            item.location.as_deref(),
        ),
        pay,
        tech_tags: item.skills.into_iter().filter_map(|s| s.name).collect(),
        description_md: html_to_md(item.raw_content.as_deref())?,
        posted_at: item
            .published_at
            .as_deref()
            .and_then(|s| DateTime::parse_from_rfc3339(s).ok())
            .map(|t| t.to_utc()),
        expires_at: None,
        visa: visa(item.sponsors_visas.as_deref()),
        experience: None,
        languages: [
            ("en", item.english_level_enum.as_deref(), "english_level_"),
            ("ja", item.japanese_level_enum.as_deref(), "japanese_level_"),
        ]
        .into_iter()
        .filter_map(|(code, stated, prefix)| language(code, stated?, prefix))
        .chain(
            (item.is_japanese_only == Some(true) && item.japanese_level_enum.is_none()).then(
                || LanguageNeed {
                    language: "ja".into(),
                    level: LanguageLevel::Business,
                    evidence: "Japan Dev: Japanese-only posting".into(),
                },
            ),
        )
        .collect(),
        raw,
    })
}

fn enum_words(value: &str, prefix: &str) -> String {
    value.trim_start_matches(prefix).replace('_', " ")
}

fn language(code: &str, stated: &str, prefix: &str) -> Option<LanguageNeed> {
    let level = match stated.trim_start_matches(prefix) {
        "not_required" => LanguageLevel::NotRequired,
        "basic" => LanguageLevel::Basic,
        "conversational" => LanguageLevel::Conversational,
        "business_level" => LanguageLevel::Business,
        "fluent" => LanguageLevel::Fluent,
        "native" => LanguageLevel::Native,
        _ => return None,
    };
    Some(LanguageNeed {
        language: code.into(),
        level,
        evidence: format!("Japan Dev: {}", enum_words(stated, "")),
    })
}

fn visa(stated: Option<&str>) -> Option<Visa> {
    let sponsorship = match stated? {
        "sponsors_visas_yes" => Sponsorship::Offered,
        "sponsors_visas_no" => Sponsorship::NotOffered,
        _ => return None,
    };
    Some(Visa {
        sponsorship,
        evidence: format!("Japan Dev: {}", enum_words(stated?, "")),
    })
}

fn eligibility(
    remote: Option<&str>,
    candidates: Option<&str>,
    location: Option<&str>,
) -> Eligibility {
    let city = location
        .map(str::trim)
        .filter(|l| !l.is_empty() && !matches!(l.to_lowercase().as_str(), "remote" | "other"))
        .map(|l| format!("{l}, Japan"));
    let japan = vec!["JP".to_string()];
    let (workplace, elsewhere, countries, onsite_city) = match remote {
        Some("remote_level_full_worldwide")
            if candidates != Some("candidate_location_japan_only") =>
        {
            (Workplace::Remote, Elsewhere::Open, Vec::new(), None)
        }
        Some("remote_level_full_worldwide" | "remote_level_full_japan") => {
            (Workplace::Remote, Elsewhere::Excluded, japan, None)
        }
        Some("remote_level_partial" | "remote_level_around_office") => {
            (Workplace::Hybrid, Elsewhere::Excluded, japan, city)
        }
        Some("remote_level_none") => (Workplace::Onsite, Elsewhere::Excluded, japan, city),
        _ => {
            return Eligibility {
                countries: if candidates == Some("candidate_location_japan_only") {
                    japan
                } else {
                    Vec::new()
                },
                raw: location.map(String::from),
                ..Eligibility::unknown(Method::Source)
            };
        }
    };
    Eligibility {
        workplace,
        elsewhere,
        regions: Vec::new(),
        countries,
        onsite_city,
        tz: None,
        confidence: 0.9,
        method: Method::Source,
        evidence: Some(format!(
            "Japan Dev: {}, {}",
            remote.unwrap_or("").trim_start_matches("remote_level_"),
            candidates
                .unwrap_or("")
                .trim_start_matches("candidate_location_")
        )),
        raw: location.map(String::from),
    }
}
