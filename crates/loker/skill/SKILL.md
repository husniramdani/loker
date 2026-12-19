---
name: loker
description: Find jobs that fit Husni's CV with the loker CLI (match against profile.toml), search a self-hosted store of job listings, and keep it filled (ingest sources, discover company boards, check the setup). Use when asked to find jobs for the user, jobs someone can apply to from where they live, or to run or maintain a loker install.
---

# loker

loker is a self-hosted job aggregator. It fetches listings from job sites and
company boards into a local SQLite database, merges the same job seen on
several sources, works out who may apply from where, and searches the result.
Everything goes through the `loker` command; `loker mcp` serves the same
search to agents over MCP.

This copy is a personal job hunter: `profile.toml` holds the user's CV
(country, time zone, on-site cities, years, roles, skills), and
`loker match` ranks jobs by how well they fit it.

## First run

1. `loker config init --country <ISO>` writes a starting config.
2. `loker profile init` writes profile.toml from the CV; `loker profile show`
   prints what matching will use.
3. `loker ingest --all` fetches every source in it.
4. `loker doctor` checks the setup; run it whenever something looks wrong.
5. `loker match` ranks jobs for the user; `loker stats` shows what is stored.

## Matching the CV

- `loker match` needs no country or time zone: the profile has them. Each job
  gets a fit score (core skill 3, strong 2, familiar 1, doubled in the title)
  and the skills it matched.
- Narrow by words with `loker match react`, override the profile for one run
  with `loker match --min-score 6 --min-verdict yes --posted-within 14`, and
  browse with `loker match --titles` or `loker match --compact`, then
  `loker get <id>` for the picks.
- `loker get <id> --description` adds the stored posting text. `loker get`
  also takes a posting URL in place of an id; try it before fetching a
  posting from the web.

## Searching

- For anything the profile doesn't cover, use `loker search`. Pass the
  person's `--country` and `--tz` so each job carries a verdict
  (`yes`, `maybe`, `unknown`) with a reason. `unknown` means the posting
  doesn't say, not that they are excluded. If they would take on-site or
  hybrid work, add `--accept-onsite <city>` (JSON/MCP: `acceptOnsiteIn`).
- Browse short, then read the picks: `loker search --titles` or
  `loker search --compact`, then `loker get <id>`.
- To check whether anything fits, list everything they can apply to instead
  of trying many queries:
  `loker search --country ID --tz 7 --min-verdict yes --titles --limit 100`.
- Filter by what a job is with `loker search --role` (`loker roles` lists the
  values), not by title words.
- Add `--json` for the contract JSON, the same as the MCP tools return;
  `loker schema` prints its schemas.

## Keeping the store filled

- Sources are someone else's servers: ingest on a schedule, not in a loop.
  `loker verify` fetches one page per source and stores nothing.
- `loker discover` finds company boards in Common Crawl, for free.
  `loker discover --from exa --query "..."` asks a paid web search instead and
  needs a key. A query is sent once, so word it well: describe the companies
  wanted ("careers pages of robotics hardware startups"), not keywords.
- `loker roles enrich` is optional and needs a model configured.

## More

`loker help` lists every command and `loker help <command>` its options.
