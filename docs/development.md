# Development

[ARCHITECTURE.md](../ARCHITECTURE.md) has the pipeline, the rules every change
follows, and when the design should change. Coding agents start at
[AGENTS.md](../AGENTS.md).

## Set up

Stable Rust 1.88 or newer from rustup, and a C compiler (SQLite is built in).

```sh
git clone https://github.com/husniramdani/loker && cd loker
export LOKER_HOME="$PWD/.loker-dev"   # what .envrc sets; keeps development away from ~/.loker
cargo run -- config init --country JP
cargo run -- profile init
cargo run -- ingest --all
cargo run -- match
```

With direnv, `direnv allow` loads `.envrc`, which only sets `LOKER_HOME`.

## Check a change

```sh
cargo test --workspace                     # all tests, offline, a few seconds
cargo clippy --all-targets -- -D warnings
cargo fmt --all                            # CI fails on unformatted code
```

- **Contract changes:** after changing a type in `loker_core::api`, run
  `cargo run -- schema --out schema/v1` and commit the diff. A test fails
  until the committed schemas match the code.
- **Migrations:** add a new numbered file in `crates/loker-core/migrations/`.
  Never edit one that has been applied; sqlx checks their checksums.

## Layout

| Crate | Role |
|---|---|
| `loker-core` | Domain model, eligibility verdicts, `normalize`, `dedup`, the SQLite store, `profile` (profile.toml and skill scoring) and `api`: the typed v1 contract plus the store-only operations. No network. |
| `loker-sources` | Adapters (`fetch` + `transform` each), `Source` dispatch and `ingest`, discovery |
| `loker` | `App`, the CLI (`main.rs`) and the MCP adapter (`mcp.rs`) |

Params and results are plain serde + schemars types, so `loker search --json`
prints exactly what the MCP tool returns.

## Tests

- `crates/loker-core/tests/`: dedup, lifecycle, search (every SQL filter
  against the rule it stands for) and storage.
- `crates/loker/tests/e2e.rs`: the real binary against a local stub serving
  one hand-written payload per adapter. `LOKER_FETCH_BASE` points every
  adapter at the stub (or at a caching proxy), so no test touches a live
  source.

## CI

`.github/workflows/ci.yml` runs on stable Rust:

```sh
cargo fmt --all --check
cargo clippy --all-targets --locked -- -D warnings
cargo test --workspace --locked
```

## Install

```sh
cargo install --locked --path crates/loker
```
