use schemars::JsonSchema;
use serde::Serialize;

use crate::model::{Eligibility, Elsewhere, Sponsorship, TzStrength, Workplace};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum VerdictKind {
    Yes,
    Maybe,
    Unknown,
    No,
}

#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct Verdict {
    pub kind: VerdictKind,
    pub reason: String,
}

#[derive(Debug, Clone, Default)]
pub struct Viewer {
    /// ISO 3166-1 alpha-2.
    pub country: String,
    /// UTC offset in hours.
    pub tz: Option<f64>,
    pub accept_onsite_in: Vec<String>,
    /// ISO 3166-1 alpha-2 countries where any on-site or hybrid job is
    /// accepted, whatever the city.
    pub accept_onsite_countries: Vec<String>,
    /// An on-site or hybrid job in any other country is judged by the
    /// posting's visa sponsorship.
    pub relocate_with_sponsorship: bool,
}

impl Viewer {
    /// Whether any on-site or hybrid job can come out `yes`.
    pub fn accepts_onsite(&self) -> bool {
        !self.accept_onsite_in.is_empty()
            || !self.accept_onsite_countries.is_empty()
            || self.relocate_with_sponsorship
    }

    /// Whether the verdict on `e` hangs on the posting's visa sponsorship:
    /// an on-site or hybrid job in a known country no other rule accepts.
    pub fn needs_visa(&self, e: &Eligibility) -> bool {
        self.relocate_with_sponsorship
            && matches!(e.workplace, Workplace::Onsite | Workplace::Hybrid)
            && !e.countries.is_empty()
            && accepted_onsite(e, self).is_none()
    }
}

/// The reason an on-site or hybrid job is accepted by city or by country.
fn accepted_onsite(e: &Eligibility, v: &Viewer) -> Option<String> {
    if let Some(city) = &e.onsite_city
        && v.accept_onsite_in.iter().any(|a| {
            a.eq_ignore_ascii_case(city.trim())
                || city
                    .split(',')
                    .any(|part| a.eq_ignore_ascii_case(part.trim()))
        })
    {
        return Some(format!("{city}, accepted onsite"));
    }
    let country = e
        .countries
        .iter()
        .find(|c| v.accept_onsite_countries.contains(c))?;
    Some(match town(e) {
        Some(town) => format!("{town}, {country} accepted onsite"),
        None => format!("{country} accepted onsite"),
    })
}

/// The first part of the on-site city ("Tokyo" of "Tokyo, Japan").
fn town(e: &Eligibility) -> Option<&str> {
    e.onsite_city
        .as_deref()
        .and_then(|c| c.split(',').next())
        .map(str::trim)
        .filter(|t| !t.is_empty())
}

fn within(e: &Eligibility, country: &str) -> Option<bool> {
    if e.countries.iter().any(|c| c == country) {
        return Some(true);
    }
    let mut known = true;
    for r in &e.regions {
        match crate::country::region_contains(r, country) {
            Some(true) => return Some(true),
            Some(false) => {}
            None => known = false,
        }
    }
    known.then_some(false)
}

fn places(e: &Eligibility) -> String {
    let all: Vec<&str> = e
        .regions
        .iter()
        .chain(&e.countries)
        .map(String::as_str)
        .collect();
    match all.len() {
        0..=4 => all.join(", "),
        n => format!("{} and {} more", all[..3].join(", "), n - 3),
    }
}

/// The verdict for a viewer whose verdicts never read visa sponsorship;
/// with `relocate_with_sponsorship` set, use [`eligible_with_visa`].
pub fn eligible_for(e: &Eligibility, v: &Viewer) -> Verdict {
    eligible_with_visa(e, v, None)
}

/// The verdict, with the posting's visa sponsorship (`None`: it doesn't
/// say) for a viewer who would relocate.
pub fn eligible_with_visa(e: &Eligibility, v: &Viewer, visa: Option<Sponsorship>) -> Verdict {
    use VerdictKind::*;
    let c = &v.country;
    let outside = |places: String| match e.elsewhere {
        Elsewhere::Excluded => (No, format!("{c} not in {places}")),
        Elsewhere::NotStated => (Unknown, format!("lists {places}; doesn't say if {c} is ok")),
        Elsewhere::Open => (
            Maybe,
            format!("lists {places}, and says it is open more widely"),
        ),
    };
    let (mut kind, mut reason) = match e.workplace {
        Workplace::Onsite | Workplace::Hybrid => {
            let what = if e.workplace == Workplace::Hybrid {
                "hybrid"
            } else {
                "onsite"
            };
            if let Some(reason) = accepted_onsite(e, v) {
                (Yes, reason)
            } else if v.needs_visa(e) {
                let place = town(e).map_or_else(|| places(e), str::to_string);
                match visa {
                    Some(Sponsorship::Offered) => {
                        (Yes, format!("{place}, relocation with sponsorship offered"))
                    }
                    Some(Sponsorship::Limited) => (
                        Maybe,
                        format!("{place}, relocation; sponsorship only in some cases"),
                    ),
                    Some(Sponsorship::NotOffered) => {
                        (No, format!("{what} in {place}, no visa sponsorship"))
                    }
                    None => (
                        Unknown,
                        format!("{what} in {place}; doesn't say if it sponsors a visa"),
                    ),
                }
            } else {
                match &e.onsite_city {
                    Some(city) => (No, format!("{what} in {city}")),
                    None => (No, what.to_string()),
                }
            }
        }
        Workplace::Remote if !e.names_places() => match e.elsewhere {
            Elsewhere::Open => (Yes, "worldwide".to_string()),
            _ => (Unknown, format!("remote, but doesn't say if {c} is ok")),
        },
        Workplace::Remote => match within(e, c) {
            Some(true) => (Yes, format!("{c} in {}", places(e))),
            Some(false) => outside(places(e)),
            None => (
                Unknown,
                format!("region {} not resolved", e.regions.join("/")),
            ),
        },
        Workplace::Unknown if !e.names_places() => (Unknown, format!("doesn't say if {c} is ok")),
        Workplace::Unknown => match within(e, c) {
            Some(true) => (
                Maybe,
                format!("{c} in {}, but remote or on-site isn't stated", places(e)),
            ),
            Some(false) => outside(places(e)),
            None => (Unknown, format!("doesn't say if {c} is ok")),
        },
    };
    if let (Some(w), Some(off)) = (&e.tz, v.tz) {
        let window = format!("UTC{:+}..{:+}", w.from, w.to);
        match (w.contains(off), w.strength) {
            (true, _) => reason.push_str(&format!(", inside {window}")),
            (false, TzStrength::Required) => {
                kind = No;
                reason = format!("requires {window}");
            }
            (false, TzStrength::Preferred) => {
                kind = kind.max(Maybe);
                reason.push_str(&format!(", outside preferred {window}"));
            }
        }
    }
    Verdict { kind, reason }
}
