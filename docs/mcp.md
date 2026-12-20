# MCP server

`loker mcp` serves loker's tools over stdio, so any MCP client can search the
store. It reads the same database as the CLI and returns the same JSON as
`loker search --json`.

## Connect a client

The server is one command, `loker mcp`, with `loker` on the client's `PATH`.

**Claude Code**

```sh
claude mcp add --scope user loker -- loker mcp
```

**Codex**

```sh
codex mcp add loker -- loker mcp
```

which writes this to `~/.codex/config.toml`:

```toml
[mcp_servers.loker]
command = "loker"
args = ["mcp"]
```

**Any other client** takes a stdio server in its own config file, usually in
this shape:

```json
{
  "mcpServers": {
    "loker": { "command": "loker", "args": ["mcp"] }
  }
}
```

Add `"env": { "LOKER_HOME": "/path/to/home" }` to serve a store other than
`~/.loker`. config.toml is read each time it is needed, so edits apply without
restarting the server.

## Tools

| Tool | What it does |
|---|---|
| `match_jobs` | Jobs that fit `profile.toml`, ranked by how many of the CV's skills each asks for, with the matched skills |
| `search_jobs` | Search stored jobs. With `country` (and ideally `tz`) each job carries a verdict with a reason, and the result counts the matching jobs by verdict whatever `minVerdict` keeps |
| `get_jobs` | Full details for job `ids` from a search, or for posting URLs: eligibility evidence, pay, tags, every source; with `includeDescription: true`, the stored posting text as `descriptionMd` |
| `list_roles` | The role vocabulary for `search_jobs`' `role` |
| `stats` | Active jobs, total and per eligibility scope |
| `sources_eval` | Per-source quality and overlap |
| `verify_sources` | Fetch sources live, store nothing, and check each adapter's invariants |

`search_jobs` takes `q`, `anyWord`, `country`, `tz`, `limit`, `offset`,
`minVerdict` (`yes`, `maybe`, or `unknown`: everything but `no`), `seniority`,
`experienceYears`, `postedWithinDays`, `role`, `view`, `sort` and
`acceptOnsiteIn` (cities; a job's on-site location is
accepted when it equals one of them or any comma-separated part of it, so
`Osaka` accepts `Osaka, Japan`, case-insensitive). Bad input comes back as a
tool error the model can read and fix, such as "unknown country `Narnia`".

## match_jobs

Use it first when a profile exists: `profile.toml` already carries the
viewer's country, tz, on-site cities, years, roles, avoided seniority and
defaults, so the agent passes none of that. Use `search_jobs` for ad-hoc
queries outside the profile.

Params (all optional): `q` (words that narrow candidates by full-text
search), `limit` (default 20, 1-100), `offset`, `minScore`, `minVerdict`
(`yes`, `maybe` or `unknown`), `postedWithinDays`, `view` (`full`, `compact` or
`titles`). Given values override the profile's. `minVerdict: "unknown"` also
returns jobs whose posting doesn't say where it can be done, for a reader to
settle from the text (`get_jobs` with `includeDescription`).

Result:

```json
{
  "contractVersion": 1,
  "count": 20,
  "total": 134,
  "nextOffset": 20,
  "jobs": [{ "score": 11, "matched": ["React", "TypeScript"],
             "languageGaps": [{ "language": "en", "level": "fluent", "evidence": "Fluent English" }],
             "samePosting": [{ "id": "j_a44fd6815d", "url": "https://jobs.example.com/req-2" }],
             "job": { "…": "the job object search_jobs returns, with languages" } }],
  "notice": null
}
```

`score` is the skill score (see [Configuration](configuration.md#profiletoml)),
`matched` the skill names found. One posting listed under several requisition
ids (same company, title and description, and the same answer to where it can
be done: workplace, countries, regions, on-site city, hours) comes back once,
the best-ranked copy, with the others in `samePosting`; `total` counts it
once. A remote posting listed once per state of one country is one posting;
a different description, on-site city or set of countries is a different job.
The schemas are
`schema/v1/match_params.json` and `schema/v1/match_result.json`.

## get_jobs

`ids` takes job ids and posting URLs (http or https), mixed, up to 100. A URL
finds the job whose `url` or any `sources[].url` it is, after the cleaning
ingest applies (host lower-cased, fragment and `utm_*`, `ref`, `source` query
keys dropped). Ids and URLs that match nothing come back, as given, in
`missing`. Use a URL before fetching a posting from the web: if the store has
it, the text is already here.

`includeDescription` (default `false`) adds `descriptionMd`, the stored
posting text of the merged listing, to each job; the key is left out when the
store has no text. Without it the result is what it always was.

## The cheap flow

Search compact for jobs the viewer can apply to, then read the picks in full:

```json
{"q": "backend", "country": "ID", "tz": 7, "minVerdict": "yes", "view": "compact"}
```

then `get_jobs` with the chosen `ids`. A compact job is about a third of the
size of a full one. On a real question ("remote backend jobs I can take from
Indonesia"), a DeepSeek Flash agent in Pi used 10 tool calls and read 43K
characters this way, against 20 calls and 177K before these existed.

To see everything the viewer can apply to, search with an empty `q`,
`minVerdict: "maybe"` and `view: "titles"` (100 per page).

## Reading verdicts

- `yes`: the posting says the viewer can do it from where they are.
- `maybe`: probably possible, not settled. Worth offering, saying what is
  unsettled.
- `unknown`: the posting doesn't say. Not a recommendation; at most "check
  the posting".
- Jobs the viewer cannot take are dropped.

Keep `q` to the role and skills ("backend golang"). Where the viewer can work
from is `country`, not a query word.

## The agent skill

`loker skill show` prints a SKILL.md that tells an agent what loker is and how
its commands fit together. Save it where your agent reads skills to let it run
the CLI itself: first run, searching, keeping the store filled.
