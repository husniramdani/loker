# loker (Husni's job hunter)

My personal job hunter: a fork of [0xrsydn/loker](https://github.com/0xrsydn/loker),
a self-hosted job aggregator in Rust by 0xrsydn and the loker contributors. It
pulls listings from job sites and company career boards into one SQLite file,
merges the same job seen on several sources, records where each job is open
(worldwide, countries, regions, time zones), and answers searches from my
point of view: a fullstack/frontend engineer in Osaka, Japan (UTC+9) looking
for remote-from-Japan jobs and on-site or hybrid jobs in Osaka. On top of
upstream, `loker match` ranks jobs by how well they fit my CV.

## Features

- **A verdict on every job.** With a country and UTC offset each job says
  `yes`, `maybe` or `unknown`, with the reason. Jobs I can't take are dropped.
- **CV match.** `loker match` reads `profile.toml` and ranks every job that
  fits by how many of my skills it asks for.
- **One job, not five listings.** The same role on an aggregator and on the
  company's own board becomes one job that keeps every source's link.
- **Many sources.** Himalayas, Jobicy, Remote OK, We Work Remotely, Japan Dev,
  Loker.id, Dealls, Glints and Y Combinator's board, plus any company's Ashby,
  Greenhouse, Lever, Recruitee, SmartRecruiters or Workable board.
- **It finds the boards too.** `loker discover` reads Common Crawl (and
  optionally web search) for company boards and checks which are live.
- **Roles.** A built-in local classifier, optionally backed by an OpenRouter
  Decisions model, tags each job's role.
- **Stale jobs close**, and reopen if they come back.
- **Built for agents.** An MCP server and a skill file.
- **Offline.** One SQLite file in `~/.loker`. No account, no API key needed.

## Quick start

From source (Rust 1.88+ and a C compiler):

```sh
cargo install --locked --path crates/loker
loker config init --country JP     # ~/.loker/config.toml with starter sources
loker profile init                 # ~/.loker/profile.toml from my CV
loker ingest --all                 # fetch into ~/.loker/loker.db
loker match                        # jobs that fit the profile, best first
```

`loker doctor` checks the setup when something looks wrong.

## Usage

```sh
loker match                                  # every fitting job, ranked by skill score
loker match react typescript --limit 50      # only candidates matching these words
loker match --min-verdict yes --compact      # only jobs settled as open to me
loker match --min-score 6 --posted-within 14 # stronger fits, recent only
loker match --titles --offset 20             # next page, one line each
loker match --json                           # the contract JSON, same as MCP
loker view                                   # every match as a web page with filters, in the browser

loker search frontend --country JP --tz 9 --accept-onsite Osaka
loker search react next.js --country JP --tz 9 --accept-onsite Osaka --min-verdict yes --compact
loker search --role frontend,fullstack --country JP --tz 9 --accept-onsite Osaka --titles --limit 100
loker get j_06078af562 --country JP          # full details for an id
loker ingest ashby:clera                     # one company's board
```

`--accept-onsite Osaka` also accepts on-site and hybrid jobs whose location is
`Osaka` or has `Osaka` as one comma-separated part (`Osaka, Japan`),
case-insensitive.

| Verdict | Meaning |
|---|---|
| `yes` | The posting says I can do it from where I am |
| `maybe` | Probably possible, not settled: it may be on-site, or my hours are outside the preferred ones |
| `unknown` | The posting doesn't say. Check it yourself |

## Profile

`loker profile init` writes `$LOKER_HOME/profile.toml` (default
`~/.loker/profile.toml`) from a template built from my CV; it refuses to
overwrite an existing file. `loker profile show` prints a summary of it.

The profile supplies the viewer (`country = "JP"`, `tz = 9`,
`accept_onsite_in` Osaka), `years` (jobs asking for more are dropped),
`roles`, `avoid_seniority`, `min_verdict`, `posted_within_days`, `min_score`,
`[languages]` (English professional, no Japanese: a job that requires
Japanese is dropped, one asking more English than that is flagged),
and skills in three tiers: `core` (weight 3), `strong` (2), `familiar` (1),
plus `[aliases]` for other spellings. A skill found in the job title counts
twice its weight; found only in the description or tech tags it counts once.
Each skill counts once; matching is case-insensitive and whole-word (`Java`
does not match `JavaScript`), allowing a plural `s`. Ties go to the better
verdict, then the newest job. `loker match` flags override the profile per
run. See [Configuration](docs/configuration.md#profiletoml).

## MCP

```sh
claude mcp add --scope user loker -- loker mcp
```

| Tool | What it does |
|---|---|
| `match_jobs` | Jobs that fit the profile, ranked by skill score, with the matched skills |
| `search_jobs` | Search, with a verdict and a reason per job when `country` is given |
| `get_jobs` | Full details for ids from a search |
| `list_roles` | The values `role` accepts |
| `stats` | How many jobs are stored |
| `sources_eval` | Coverage and overlap per source |
| `verify_sources` | A live check of the sources, storing nothing |

For agents:

- Prefer `match_jobs`: the profile already carries country, tz, on-site
  cities, years and roles. Use `"view": "compact"`, then `get_jobs` on picks.
- Use `search_jobs` for ad-hoc queries; then pass `country: "JP"`, `tz: 9`
  and `acceptOnsiteIn: ["Osaka"]`.
- Offer `maybe` jobs and say what is unsettled. Don't present `unknown` as a
  match. Run `loker ingest --all` once, not in a loop.

[MCP server](docs/mcp.md) covers the arguments and results. `loker skill show`
prints a SKILL.md for the CLI.

## Docs

| Page | What is in it |
|---|---|
| [Command tour](docs/cli.md) | Every command, with examples |
| [Configuration](docs/configuration.md) | config.toml, profile.toml, scheduling, providers |
| [How loker decides](docs/concepts.md) | Merging listings, who can apply, when jobs close |
| [Finding company boards](docs/discovery.md) | `loker discover` |
| [MCP server](docs/mcp.md) | Clients, tools, the cheap flow for agents |
| [Development](docs/development.md) | Building, tests, CI |
| [ARCHITECTURE.md](ARCHITECTURE.md) | The pipeline and the rules every change follows |

## License

Licensed under either of [Apache License, Version 2.0](LICENSE-APACHE) or
[MIT license](LICENSE-MIT) at your option.

Upstream copyright 2026 0xrsydn and the loker contributors
(<https://github.com/0xrsydn/loker>). Copies and derived works keep the
copyright notice (MIT) or the [NOTICE](NOTICE) file (Apache-2.0).
