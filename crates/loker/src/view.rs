//! `loker view`: the profile's matches as one self-contained HTML page.

use std::collections::BTreeMap;
use std::path::PathBuf;

use loker_core::api::{MatchParams, MinVerdict, View};
use loker_core::country;
use serde_json::{Value, json};

use crate::App;

const TEMPLATE: &str = include_str!("view.html");

/// Writes `$LOKER_HOME/view/index.html` and returns its path and the number
/// of jobs on it.
pub async fn write(app: &App, min_verdict: Option<MinVerdict>) -> anyhow::Result<(PathBuf, usize)> {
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
    });
    // Inside <script>, "</" could end the element early.
    let page = TEMPLATE.replace("__DATA__", &data.to_string().replace("</", "<\\/"));
    let path = app.home().join("view").join("index.html");
    std::fs::create_dir_all(path.parent().expect("a file inside the view dir"))?;
    std::fs::write(&path, page)?;
    Ok((path, result.jobs.len()))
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
