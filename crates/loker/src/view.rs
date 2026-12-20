//! `loker view`: the profile's matches as one self-contained HTML page.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};

use anyhow::Context;
use loker_core::api::{GetJobsParams, MatchParams, MinVerdict, View};
use loker_core::country;
use serde::Serialize;
use serde_json::{Value, json};

use crate::App;

const TEMPLATE: &str = include_str!("view.html");

/// Writes `$LOKER_HOME/view/index.html` and returns its path, the number of
/// matched jobs on it and, given an application tracker CSV, the number of
/// applications read from it.
pub async fn write(
    app: &App,
    min_verdict: Option<MinVerdict>,
    applications: Option<&Path>,
) -> anyhow::Result<(PathBuf, usize, Option<usize>)> {
    let profile = app.profile()?;
    let result = app
        .match_all(MatchParams {
            min_verdict,
            view: View::Full,
            ..MatchParams::default()
        })
        .await?;
    let jobs = serde_json::to_value(&result.jobs)?;
    let mut names = BTreeMap::new();
    for code in std::iter::once(profile.country.as_str()).chain(
        jobs.as_array()
            .into_iter()
            .flatten()
            .flat_map(|m| {
                m["job"]["eligibility"]["countries"]
                    .as_array()
                    .into_iter()
                    .flatten()
            })
            .filter_map(Value::as_str),
    ) {
        if let Some(name) = country::name(code) {
            names.insert(code.to_string(), name);
        }
    }
    let (applications, extra) = match applications {
        Some(path) => {
            let mut rows = read_applications(&resolve(app.home(), path))?;
            let extra = link(app, &mut rows, &jobs).await?;
            (Some(rows), extra)
        }
        None => (None, Vec::new()),
    };
    let home = country::to_alpha2(&profile.country)
        .and_then(country::name)
        .unwrap_or(profile.country.as_str());
    let data = json!({
        "home": home,
        "mode": match min_verdict.unwrap_or(profile.min_verdict) {
            MinVerdict::Yes => "verdict yes",
            MinVerdict::Maybe => "verdict yes or maybe",
            MinVerdict::Unknown => "verdict yes, maybe or unknown",
        },
        "generated": chrono::Local::now().format("%a %d %b %Y, %H:%M").to_string(),
        "names": names,
        "jobs": jobs,
        "applications": applications.as_deref().unwrap_or_default(),
        "extra": extra,
    });
    // Inside <script>, "</" could end the element early.
    let page = TEMPLATE.replace("__DATA__", &data.to_string().replace("</", "<\\/"));
    let path = app.home().join("view").join("index.html");
    std::fs::create_dir_all(path.parent().expect("a file inside the view dir"))?;
    std::fs::write(&path, page)?;
    Ok((path, result.jobs.len(), applications.map(|a| a.len())))
}

/// One row of an application tracker.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct Application {
    status: String,
    date: String,
    company: String,
    role: String,
    url: String,
    notes: String,
    /// The job on the page this application is for: a match (by its id or
    /// one of its same postings) or one of the page's `extra` jobs.
    #[serde(skip_serializing_if = "Option::is_none")]
    job_id: Option<String>,
}

/// `~/` is the home directory; a relative path is under `$LOKER_HOME`.
fn resolve(home: &Path, path: &Path) -> PathBuf {
    match (path.strip_prefix("~"), std::env::var_os("HOME")) {
        (Ok(rest), Some(user)) => PathBuf::from(user).join(rest),
        _ => home.join(path),
    }
}

fn read_applications(path: &Path) -> anyhow::Result<Vec<Application>> {
    let text = std::fs::read_to_string(path)
        .with_context(|| format!("reading applications from {}", path.display()))?;
    let mut rows = csv_rows(text.trim_start_matches('\u{feff}')).into_iter();
    let header: Vec<String> = rows
        .next()
        .unwrap_or_default()
        .iter()
        .map(|h| h.trim().to_lowercase())
        .collect();
    let col = |names: &[&str]| header.iter().position(|h| names.contains(&h.as_str()));
    let status = col(&["status"]).with_context(|| {
        format!(
            "{}: no `status` column; the first row names the columns",
            path.display()
        )
    })?;
    let (company, role, url) = (
        col(&["company"]),
        col(&["role", "title"]),
        col(&["url", "source"]),
    );
    anyhow::ensure!(
        url.is_some() || (company.is_some() && role.is_some()),
        "{}: needs a `url` (or `source`) column, or `company` and `role` (or `title`) columns",
        path.display()
    );
    let (date, notes) = (col(&["date"]), col(&["notes"]));
    let field = |row: &[String], c: Option<usize>| {
        c.and_then(|i| row.get(i))
            .map(|s| s.trim().to_string())
            .unwrap_or_default()
    };
    Ok(rows
        .filter(|row| row.iter().any(|f| !f.trim().is_empty()))
        .map(|row| Application {
            status: field(&row, Some(status)),
            date: field(&row, date),
            company: field(&row, company),
            role: field(&row, role),
            url: field(&row, url),
            notes: field(&row, notes),
            job_id: None,
        })
        .collect())
}

/// Splits CSV text into rows: quoted fields may hold commas, line breaks and
/// quotes written as `""`.
fn csv_rows(text: &str) -> Vec<Vec<String>> {
    let (mut rows, mut row, mut field) = (Vec::new(), Vec::new(), String::new());
    let mut quoted = false;
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match (quoted, c) {
            (true, '"') if chars.peek() == Some(&'"') => {
                field.push('"');
                chars.next();
            }
            (true, '"') => quoted = false,
            (true, _) => field.push(c),
            (false, '"') => quoted = true,
            (false, ',') => row.push(std::mem::take(&mut field)),
            (false, '\n') => {
                row.push(std::mem::take(&mut field));
                rows.push(std::mem::take(&mut row));
            }
            (false, '\r') => {}
            (false, _) => field.push(c),
        }
    }
    if !field.is_empty() || !row.is_empty() {
        row.push(field);
        rows.push(row);
    }
    rows
}

/// Sets each application's `job_id`: the job its posting URL finds in the
/// store, else the match with the same company and title. Returns the jobs
/// found by URL that aren't among the matches, shaped like a match hit so the
/// page can show them too.
async fn link(app: &App, rows: &mut [Application], matches: &Value) -> anyhow::Result<Vec<Value>> {
    let mut on_page = HashMap::new();
    let mut by_name = HashMap::new();
    for m in matches.as_array().into_iter().flatten() {
        let job = &m["job"];
        let Some(id) = job["id"].as_str() else {
            continue;
        };
        on_page.insert(id.to_string(), id.to_string());
        for same in m["samePosting"].as_array().into_iter().flatten() {
            if let Some(other) = same["id"].as_str() {
                on_page.insert(other.to_string(), id.to_string());
            }
        }
        by_name
            .entry(name_key(
                job["company"].as_str().unwrap_or(""),
                job["title"].as_str().unwrap_or(""),
            ))
            .or_insert_with(|| id.to_string());
    }
    let (mut extra, mut extra_ids) = (Vec::new(), HashSet::new());
    for row in rows.iter_mut() {
        let urls = url_variants(&row.url);
        if !urls.is_empty() {
            let found = app
                .get_jobs(GetJobsParams {
                    ids: urls,
                    ..GetJobsParams::default()
                })
                .await?;
            if let Some(hit) = found.jobs.into_iter().next() {
                let id = hit.job.id.clone();
                row.job_id = Some(match on_page.get(&id) {
                    Some(page_id) => page_id.clone(),
                    None => {
                        if extra_ids.insert(id.clone()) {
                            extra.push(
                                json!({"job": hit, "score": null, "matched": [], "extra": true}),
                            );
                        }
                        id
                    }
                });
                continue;
            }
        }
        row.job_id = by_name.get(&name_key(&row.company, &row.role)).cloned();
    }
    Ok(extra)
}

fn name_key(company: &str, title: &str) -> String {
    let norm = |s: &str| -> String {
        s.chars()
            .filter(|c| c.is_alphanumeric())
            .flat_map(char::to_lowercase)
            .collect()
    };
    format!("{}|{}", norm(company), norm(title))
}

/// The URLs one posting may be stored under, given the one a tracker kept:
/// as given, without a trailing `/application` or `/apply` (an application
/// form's URL), with and without a trailing slash, and Workable's
/// `/<account>/j/<code>` as `/j/<code>`.
fn url_variants(url: &str) -> Vec<String> {
    let given = url.trim();
    if !(given.starts_with("https://") || given.starts_with("http://")) {
        return Vec::new();
    }
    let url = given.trim_end_matches('/');
    let posting = url
        .strip_suffix("/application")
        .or_else(|| url.strip_suffix("/apply"))
        .unwrap_or(url);
    let mut urls = vec![
        given.to_string(),
        url.to_string(),
        posting.to_string(),
        format!("{posting}/"),
    ];
    if let Some((_, code)) = posting
        .strip_prefix("https://apply.workable.com/")
        .and_then(|rest| rest.split_once("/j/"))
    {
        urls.push(format!("https://apply.workable.com/j/{code}"));
    }
    urls.dedup();
    urls
}

/// Opens `path` in the default browser.
pub fn open(path: &std::path::Path) -> anyhow::Result<()> {
    let mut cmd = if cfg!(target_os = "macos") {
        std::process::Command::new("open")
    } else if cfg!(windows) {
        let mut c = std::process::Command::new("cmd");
        c.args(["/C", "start", ""]);
        c
    } else {
        std::process::Command::new("xdg-open")
    };
    let status = cmd.arg(path).status()?;
    anyhow::ensure!(status.success(), "could not open {}", path.display());
    Ok(())
}
