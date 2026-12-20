# Command tour

Every command, by what you want to do. `loker help` lists them and
`loker help <command>` shows a command's options. In a clone, `cargo run --`
stands in for `loker`.

## Set up and fill the store

```sh
loker config init --country ID         # starter sources, with Himalayas, Workable, Loker.id, Dealls and Glints for Indonesia
loker config init --country JP         # starter sources, with Himalayas, Workable and Japan Dev for Japan
loker profile init                     # writes $LOKER_HOME/profile.toml from the built-in CV template; never overwrites
loker profile show                     # summary: country, tz, on-site cities, years, roles, skills per tier; errors if missing or invalid
loker ingest --all                     # fetch them all (without a config: the starter sources)
loker ingest --all --no-discovered     # only the sources config.toml lists, not the discovered boards
loker doctor                           # setup, database, each source's last fetch; --live fetches too
loker stats                            # what is stored
```

One source at a time:

```sh
loker ingest ashby:clera               # one company's board: ashby:<slug>, greenhouse:<slug>, lever:<site>,
                                       #   recruitee:<slug>, smartrecruiters:<company>, workable:<account>
loker ingest remoteok                  # also: jobicy, weworkremotely
loker ingest lokerid --pages 3         # Loker.id, the Indonesian job board: on-site, hybrid and remote
loker ingest dealls --pages 3          # Dealls, Indonesian jobs: 55 listings per page, one detail request each
loker ingest glints --pages 1          # Glints, Indonesian jobs: newest sitemap files (100 each) plus recent search; reuses unchanged details
loker ingest japandev                  # Japan Dev, jobs at companies in Japan: one list request, one detail request per new or changed job
loker ingest workable --country PH     # Workable's search, remote jobs; opt-in (not a published API)
loker ingest ycombinator --pages 50    # YC's whole board: a sitemap, then one request per company (~2 h)
```

Running `ingest` twice is safe: unchanged jobs are only marked as seen again.
[Configuration](configuration.md) covers listing sources once and running the
ingest on a timer.

## Match against the profile

```sh
loker match                                     # every active job that fits profile.toml, best skill score first
loker match react typescript                    # words narrow the candidates by full-text search
loker match --limit 50 --offset 50              # paging
loker match --min-score 6                       # override the profile's min_score
loker match --min-verdict yes                   # yes|maybe|unknown; overrides min_verdict
loker match --min-verdict unknown               # also jobs whose posting doesn't say if you can apply from where you are
loker match --posted-within 14                  # days; overrides posted_within_days
loker match --compact                           # or --titles: shorter lines; --json: the contract JSON (= MCP match_jobs)
loker view                                      # every match as a web page with filters, opened in the browser
loker view --min-verdict unknown --no-open      # also unknown verdicts; write $LOKER_HOME/view/index.html only
loker view --applications ~/apps.csv            # each job's application status from a tracker CSV (or [view] applications)
```

The profile supplies the viewer (country, tz, accept-onsite cities), drops
jobs asking for more than its `years`, keeps only its `roles`, drops its
`avoid_seniority` levels, and applies `min_verdict`, `posted_within_days` and
`min_score`; the flags override those for one run. Each job prints the usual
search line plus `fit <score>: <matched skills>`. Scoring is described in
[Configuration](configuration.md#profiletoml).

## Search

```sh
loker search engineer --country ID --tz 7
loker search backend --country ID --tz 7 --min-verdict yes --compact   # only jobs you can take, short
loker search golang rust kotlin                 # every word first, then partial matches
loker search developer --seniority junior,intern   # levels from the title or source
loker search backend --years 3                  # drops jobs asking for more than 3 years; keeps jobs that state none
loker search engineer --posted-within 30        # only jobs posted in the last 30 days; boards keep some open for years
loker search engineer --sort newest             # newest first instead of best match; jobs with every word still lead
loker search --role ai,data --country ID --compact   # by role, any level; `loker roles` lists them
loker search --country JP --tz 9 --accept-onsite Osaka   # also accept on-site/hybrid jobs whose location is Osaka or has it as a comma-separated part ("Osaka, Japan"); case-insensitive
loker search --country ID --tz 7 --min-verdict yes --titles --limit 100   # everything you can apply to, one line each
loker search --country ID --offset 20           # next page (each page reports its next offset)
loker get j_6b78581675                          # full details for ids from a search
loker get j_6b78581675 --country JP --accept-onsite Osaka   # with the same viewer verdict
loker get j_6b78581675 --description            # plus the stored posting text (descriptionMd in --json)
loker get 'https://jobs.ashbyhq.com/acme/123'   # a posting URL instead of an id: the job's url or any source's url
```

`loker get` takes ids and posting URLs mixed, up to 100. A URL is compared
after the same cleaning ingest applies (host lower-cased, fragment and
`utm_*`, `ref` and `source` query keys dropped) against each job's `url` and
every `sources[].url`, including closed listings. Unknown ids and URLs are
listed as missing. Without `--description` the output is unchanged.

A result names the job, the verdict for you with its reason, and the link:

```
j_06078af562  Backend Developer — Bjak · mid [backend]
    yes: ID in ID, inside UTC+7..+9 · pay n/a
    https://himalayas.app/companies/bjak/jobs/backend-developer
```

`--compact` and `--titles` shorten each job, and `--json` prints the contract
JSON, the same as the MCP tools return. [How loker decides](concepts.md) says
what the verdicts mean.

## Roles

```sh
loker roles                                     # the role vocabulary for --role
loker roles enrich                              # optional: the local model ([providers.local]) and a Decisions model
                                                #   ([providers.decisions], OPENROUTER_API_KEY) classify roles
loker roles enrich --all-remote                 # with both: ask the remote model about every job, not only those
                                                #   the local model is unsure of (--all-jev still works)
loker roles enrich --model cloudflare/clef --limit 50   # try another OpenRouter Decisions model for one run, no config needed
```

## Check and inspect

```sh
loker sources eval                     # coverage, overlap, blocked merges, conflicts, closed jobs
loker verify                           # live check of every configured source; non-zero exit on failure
loker discover                         # find company boards; see discovery.md
loker schema                           # the v1 contract's JSON Schemas
loker skill show                       # a SKILL.md for agents: what loker is and how its commands fit together
loker mcp                              # serve the tools over stdio; see mcp.md
```

## Refreshing on a schedule (macOS)

`scripts/launchd/install.sh` installs two user launchd agents (no sudo):
`local.loker.ingest-daily` runs `loker ingest --all` at 04:00, and
`local.loker.ingest-fast` runs `loker ingest --all --no-discovered` at 01:15
and every 3 hours from 07:15 to 22:15. A run missed while the Mac slept starts
when it wakes. One ingest runs at a time (`lockf` on
`~/.loker/ingest.lock`): the fast job is skipped while another ingest runs,
and the daily one waits up to an hour for it. Logs go to `~/.loker/logs`,
rotated at 5 MB. `~/.loker/bin/loker-refresh.sh stop` unloads and removes
both. Discovery isn't scheduled; run `loker discover` by hand.

## Where the data lives

Data lives in `~/.loker/loker.db` (override with `LOKER_HOME`; inside the repo,
`.envrc` points it at `./.loker-dev` so development never touches your real data).

Storing a job costs a few milliseconds and doesn't grow with the database:
replaying 19k jobs from 360 boards offline took 84 s the first time and 22 s
again (measured upstream); the rest of an `ingest --all` is waiting on the
boards' APIs.
