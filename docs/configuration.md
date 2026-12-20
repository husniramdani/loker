# Configuration

## config.toml

List your sources once in `$LOKER_HOME/config.toml` (`loker config init` writes
a starting one; `loker config check` validates it):

```toml
version = 1

[[sources]]
id = "himalayas"
country = "ID"         # only jobs open to Indonesia
pages = 5

[[sources]]
id = "ashby:clera"
company = "Clera"      # display name; Ashby and Lever only give the slug

[[sources]]
id = "greenhouse:binance"
remote = true          # remote-first: listed countries are where you can work from

[[sources]]
id = "ycombinator"
pages = 50             # one request per company page; 50 covers the whole board

[[sources]]
id = "remoteok"
enabled = false        # listed but skipped

[[sources]]
id = "lokerid"         # Loker.id, Indonesian on-site, hybrid and remote jobs
pages = 3              # 21 jobs per page; at most 20 pages without a login

[[sources]]
id = "dealls"          # Dealls, Indonesian on-site, hybrid and remote jobs
pages = 3              # 55 jobs per page; each job adds one detail request

[[sources]]
id = "glints"          # Glints, Indonesian jobs: sitemap files plus recent search; reuses unchanged details
pages = 1              # 100 jobs per sitemap file; first run also checks ~750 recent jobs

[[sources]]
id = "japandev"        # Japan Dev: jobs at companies in Japan with remote policy, Japanese level and visa support
```

config.toml holds intent (which sources, with what parameters); what
happened lives in the database. The file is versioned, and an unknown key is
an error, so a typo never silently disables a source.

`loker view` can show where your application for each job stands, read from
an application tracker CSV you keep elsewhere (loker never writes it):

```toml
[view]
applications = "~/job-search/applications.csv"   # ~/ is your home; a relative path is under $LOKER_HOME
```

Its first row names the columns: `status`, and `url` (or `source`) or
`company` and `role` (or `title`); `date` and `notes` are shown when present.
A row's URL finds its job the way `loker get <url>` does, also when it is the
application form's URL (a trailing `/application` or `/apply`); without a
match by URL, the same company and title among the matches does. A tracked
job outside your matches still shows, marked "not matched", and an
application whose job isn't stored shows from the row alone. `--applications
<csv>` overrides the setting for one run.

## Running it unattended

`loker ingest --all` fetches every enabled source, several at once: at most
4 fetches in flight to one API host (all Greenhouse boards share one), started
at least 250 ms apart, so hundreds of company boards take minutes, not hours.
A host that answers 429 or 503 is paused for its `Retry-After` (at most two
minutes) before anything else is sent to it.
The report lists sources in config order. One failing source doesn't stop the
others, and the exit status is non-zero if any failed.
`loker verify` checks the same sources with the same parameters, the same way.

To run it on a schedule, use cron (or a launchd agent on macOS) running
`loker ingest --all` every few hours, for example in `crontab -e`:

```
17 */6 * * * $HOME/.cargo/bin/loker ingest --all >> $HOME/.loker/ingest.log 2>&1
```

## profile.toml

`loker match` and the MCP tool `match_jobs` read `$LOKER_HOME/profile.toml`
(default `~/.loker/profile.toml`). `loker profile init` writes it from a
built-in template made from Husni's CV and refuses to overwrite an existing
one; `loker profile show` prints a summary and fails if the file is missing or
invalid.

| Key | Meaning |
|---|---|
| `country` | ISO country code of the viewer; required |
| `tz` | the viewer's UTC offset in hours |
| `accept_onsite_in` | cities where on-site/hybrid jobs are accepted (same rule as `--accept-onsite`) |
| `accept_onsite_countries` | countries (ISO codes or names) where any on-site/hybrid job is accepted, whatever the city: reason "Tokyo, JP accepted onsite". Off (empty) by default |
| `relocate_with_sponsorship` | `true`: an on-site/hybrid job in any other country is `yes` when the posting sponsors a visa ("Berlin, relocation with sponsorship offered"), `maybe` when only in some cases, `unknown` when it doesn't say (so only `--min-verdict unknown` shows it) and `no` when it won't. A job whose country isn't known stays `no`. Default `false` |
| `years` | years of experience; jobs asking for more are dropped |
| `roles` | role ids from `loker roles`; only these roles are kept |
| `avoid_seniority` | levels to drop: `intern`, `junior`, `mid`, `senior`, `lead`, `executive` |
| `avoid_companies` | company names `match` leaves out (and doesn't count in `total`); the whole name must match, case and spacing aside, so `"Acme"` keeps `"Acme Japan"`. Default: none |
| `min_verdict` | `yes`, `maybe` or `unknown` (default `maybe`) |
| `posted_within_days` | only jobs posted in the last N days |
| `min_score` | lowest skill score kept (default 3) |
| `[languages]` | languages spoken, ISO 639-1 code to `basic`, `conversational`, `business` (or `professional`), `fluent` or `native`; a language not listed is not spoken. `match` drops a job that requires a language not spoken and flags (`languageGaps`) one that asks a higher level than declared. Without the table, languages filter nothing |
| `[skills]` | `core` (weight 3), `strong` (weight 2), `familiar` (weight 1) lists of skill names |
| `[aliases]` | a skill name mapped to other spellings |

```toml
country = "JP"
tz = 9
accept_onsite_in = ["Osaka", "大阪", "大阪府", "大阪市"]
years = 7
roles = ["frontend", "fullstack", "software", "product_engineer", "mobile", "ai_engineering", "design_engineer"]
avoid_seniority = ["intern", "junior", "executive"]
min_verdict = "maybe"
posted_within_days = 45
min_score = 3

[skills]
core = ["React", "TypeScript", "Next.js"]
strong = ["Spring Boot", "Node.js"]
familiar = ["Python"]

[aliases]
"Next.js" = ["nextjs"]
```

(The skill lists above are shortened; the template carries the full CV.)

Scoring: a skill whose name or an alias appears in the job title adds twice
its weight; one found only in the description or tech tags adds its weight
once; each skill counts once. Matching is case-insensitive and whole-word
(`Java` does not match `JavaScript`) and allows a plural `s`. Jobs scoring
below `min_score` are dropped; ties go to the better verdict, then the newest
job. `loker match` flags (`--min-score`, `--min-verdict`, `--posted-within`)
override the profile for one run.

Languages: each job carries `languages`, what the posting requires (or says
is not needed), from the source's own fields (Japan Dev's Japanese and
English levels) or read from the description. "A plus", "preferred", "nice to
have", 歓迎 and 尚可 are not requirements; "No Japanese required" and 日本語不問
are kept as `not_required`; a posting written in Japanese requires Japanese
(`business`, evidence "posting is written in Japanese") unless it says
otherwise. JLPT N1 reads as `fluent`, N2 `business`, N3 `conversational`,
N4/N5 `basic`.

## Secrets and providers

None is required: without them loker runs fully offline.
Optional providers read their key from the environment, never from
config.toml:

```toml
[providers.local] # in config.toml: a role classifier built into loker; no key, offline
[providers.decisions]   # in config.toml: an OpenRouter Decisions model classifies job roles; needs OPENROUTER_API_KEY
model = "typesafe/jev-1.14-20261014"   # or "cloudflare/clef", "cloudflare/clef-flash", "google/gemini-decision-1"
escalate_below = 0.70   # with [providers.local]: ask the remote model only below this local confidence
# [providers.jev] is the old name of [providers.decisions] and still works (not both at once)
```

Board discovery by web search reads `EXA_API_KEY` or `PARALLEL_API_KEY`; see
[Finding company boards](discovery.md).
