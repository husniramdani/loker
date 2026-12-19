use std::sync::Arc;

use loker_core::api::{
    GetJobsParams, GetJobsResult, MatchParams, MatchResult, RolesResult, SearchParams,
    SearchResult, SourcesEval, Stats, VerifyParams, VerifyReport,
};
use rmcp::handler::server::wrapper::{Json, Parameters};
use rmcp::{ServerHandler, ServiceExt, tool, tool_handler, tool_router};

use crate::App;

#[derive(Clone)]
pub struct LokerMcp {
    app: Arc<App>,
}

#[tool_router]
impl LokerMcp {
    #[tool(
        description = "Jobs that fit the user's CV profile (profile.toml: country, tz, on-site cities, \
                       years, roles, avoided levels, skills), best fit first. Each job has a `score` (the \
                       weights of the profile skills it names: core 3, strong 2, familiar 1, doubled when in \
                       the title), the `matched` skills, and `job` as `search_jobs` returns it, with the verdict \
                       for the profile's country. Prefer this to `search_jobs` when looking for jobs for the \
                       user: the profile already carries where they can work from. `q` narrows by words; \
                       `minScore`, `minVerdict` and `postedWithinDays` override the profile for one call. \
                       Browse with `view: \"compact\"` or `\"titles\"`, then `get_jobs` for the picks.",
        annotations(read_only_hint = true)
    )]
    async fn match_jobs(
        &self,
        Parameters(p): Parameters<MatchParams>,
    ) -> Result<Json<MatchResult>, String> {
        self.app
            .match_jobs(p)
            .await
            .map(Json)
            .map_err(|e| e.to_string())
    }

    #[tool(
        description = "Full details (eligibility evidence, pay, tags, every source) for job ids from \
                       `search_jobs`, with the viewer's verdict when `country` is given; `acceptOnsiteIn` accepts \
                       on-site or hybrid jobs in those cities. `ids` also takes posting URLs (a job's `url` or any \
                       `sources[].url`), so a known posting needs no refetch. `includeDescription: true` adds the \
                       stored posting text as `descriptionMd`. Closed jobs are included with `status: closed`; \
                       unknown ids and URLs come back in `missing`.",
        annotations(read_only_hint = true)
    )]
    async fn get_jobs(
        &self,
        Parameters(p): Parameters<GetJobsParams>,
    ) -> Result<Json<GetJobsResult>, String> {
        self.app
            .get_jobs(p)
            .await
            .map(Json)
            .map_err(|e| e.to_string())
    }

    #[tool(
        description = "Search stored jobs. Give `country` (and ideally `tz`) to get a verdict per job, with \
                       a reason: `yes` (the posting says the viewer can do it from where they are), `maybe` \
                       (probably possible, not settled: it may be on-site, the viewer's hours are outside preferred \
                       ones, or it hints it is open more widely; worth offering, saying what is unsettled) or \
                       `unknown` (the posting doesn't say; not a recommendation, at most \"check the posting\"). \
                       Jobs the viewer cannot take are dropped; `acceptOnsiteIn` accepts on-site or hybrid jobs in those \
                       cities (needs `country`). `minVerdict: \"maybe\"` keeps yes and maybe: use \
                       it to find what the viewer can apply to; `\"yes\"` keeps only settled ones. If only a few \
                       jobs qualify, say so: a short list is a good answer. `experienceYears: 3` drops \
                       jobs that require more than 3 years and keeps those that state none; `seniority: [\"junior\"]` keeps \
                       only jobs at those levels; `postedWithinDays: 30` keeps only jobs posted in the last 30 days \
                       (boards keep some postings open for years); `role: [\"backend\", \"ai\"]` keeps only jobs in those roles (ids \
                       from `list_roles`, any level: `engineering` takes in every engineering role; \
                       `forward_deployed` and `founding` are modifiers). To browse cheaply, use `view: \"compact\"` (about a third of the \
                       size) or `view: \"titles\"` (about 70 characters a job), then `get_jobs` for the picks. \
                       `total` counts matches across all pages and `fullMatches` those with every query word, so \
                       `fullMatches: 0` means no job has all the words. To see everything the viewer can apply to, \
                       search with an empty `q`, `minVerdict: \"maybe\"` and `view: \"titles\"` (100 per page). \
                       Jobs with every query word come first, then jobs with only some, marked `partial: true`; \
                       if every result is partial, nothing matched all the words. Words also match other forms \
                       (engineer, engineering). Keep `q` to the role and skills (\"backend golang\"): where the viewer \
                       can work from is `country`, not a query word.",
        annotations(read_only_hint = true)
    )]
    async fn search_jobs(
        &self,
        Parameters(p): Parameters<SearchParams>,
    ) -> Result<Json<SearchResult>, String> {
        self.app
            .search_jobs(p)
            .await
            .map(Json)
            .map_err(|e| e.to_string())
    }

    #[tool(
        description = "The role vocabulary: families (engineering, ai, data, product, design, \
                       go_to_market, support, operations, ...), the roles in each with a definition, and \
                       modifiers. Use the ids in `search_jobs`'s `role` filter.",
        annotations(read_only_hint = true)
    )]
    async fn list_roles(&self) -> Json<RolesResult> {
        Json(self.app.list_roles())
    }

    #[tool(
        description = "Count active jobs, total and per eligibility scope.",
        annotations(read_only_hint = true)
    )]
    async fn stats(&self) -> Result<Json<Stats>, String> {
        self.app.stats().await.map(Json).map_err(|e| e.to_string())
    }

    #[tool(
        description = "Per-source quality and overlap: job counts, unique jobs, field coverage \
                       (eligibility scope, timezone, pay, posted date), last run, cross-source \
                       overlaps, blocked merges and eligibility conflicts between merged sources.",
        annotations(read_only_hint = true)
    )]
    async fn sources_eval(&self) -> Result<Json<SourcesEval>, String> {
        self.app
            .sources_eval()
            .await
            .map(Json)
            .map_err(|e| e.to_string())
    }

    #[tool(
        description = "Fetch sources live (nothing is stored) and check adapter invariants: \
                       non-empty, parse rate, unique ids, required fields, ids for closures, dates. \
                       Default: the enabled sources in config.toml, or every source in the store without one.",
        annotations(read_only_hint = true, open_world_hint = true)
    )]
    async fn verify_sources(
        &self,
        Parameters(p): Parameters<VerifyParams>,
    ) -> Result<Json<VerifyReport>, String> {
        self.app
            .verify(p)
            .await
            .map(Json)
            .map_err(|e| e.to_string())
    }
}

#[tool_handler(
    name = "loker",
    instructions = "Job search over loker's local store. For the user's own job hunt, start with \
                    `match_jobs`: it reads their CV profile (where they live, years, roles, skills) and \
                    ranks jobs by fit. For other searches, pass the viewer's `country` and `tz` to \
                    `search_jobs` so each job carries an eligibility verdict with a reason; \
                    `unknown` means the posting doesn't say, not that the viewer is excluded. \
                    Browse with `view: \"compact\"` or `\"titles\"` and get full details for the picks with \
                    `get_jobs`. To check whether anything fits, list every job the viewer can apply to \
                    (empty `q`, `minVerdict`, `view: \"titles\"`) rather than trying many queries. \
                    Filter by what a job is with `role` (see `list_roles`) rather than by title words."
)]
impl ServerHandler for LokerMcp {}

pub async fn serve_stdio(app: Arc<App>) -> anyhow::Result<()> {
    let service = LokerMcp { app }.serve(rmcp::transport::stdio()).await?;
    service.waiting().await?;
    Ok(())
}
