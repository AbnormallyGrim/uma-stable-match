# Architecture

Uma Stable Match is one Rust server and one web page. The server serves the club lists and club details it finds in Redis, keeps club data in memory, and scores clubs for each visitor's pace with a standalone scoring crate. This page shows how the parts fit together; each part's README has the details.

```mermaid
flowchart TB
    visitor([Visitor's browser])

    subgraph frontend [frontend · Svelte]
        ui[Search form and results]
    end

    subgraph server [backend/server]
        router[Router, rate limits and security headers]
        subgraph requests [Per request]
            recs[Recommendations]
            paces[PaceLookup<br/>trainer pace cache]
            scoring[[backend/scoring crate<br/>pace, fit and balance]]
        end
        subgraph shared [Background]
            follower[follow_scans<br/>loads published scans]
            pool[ClubPool<br/>estimates, calibration and shortlist]
            details[ClubDetails<br/>detail cache]
        end
    end

    subgraph client [backend/umamoe-client]
        api[Client<br/>priority lanes, spacing and retries]
    end

    umamoe[(uma.moe API v4)]
    redis[(Redis)]

    visitor --> ui
    ui -- "/api/v1/*" --> router
    router --> recs
    recs --> paces
    recs -- "shortlist" --> pool
    recs -- "load clubs" --> details
    recs -- "score" --> scoring
    follower -- "new pool each scan" --> pool
    details -- "exact medians" --> pool
    paces -- "interactive" --> api
    details -- "a visitor's own club" --> api
    api --> umamoe
    follower -. "published scan" .-> redis
    paces -. "shared paces" .-> redis
    details -. "stored club details" .-> redis
```

The server builds its pool from each scan published in Redis, and reads the club details stored there. A visitor's search reads both and scores everything stored; it never fetches clubs from uma.moe. The server also serves the built web page, so one process runs the whole tool.

Club details and trainer lookups read uma.moe through a `ClubSource`, and the server starts through `run(config, source)`, so the same server can run with another data source. See [Data source](backend/server/README.md#data-source) in the server README.

## Project layout

```
backend/
  scoring/         Club scoring (no network or storage dependencies)
  umamoe-client/   uma.moe API client
  discord/         Discord REST client, interactions endpoint, sign-in and club links, for club applications
  server/          API server, scan follower and cache
frontend/          Web interface (Svelte + TypeScript)
observability/     Prometheus config and Grafana dashboards for local metrics
site/              Project website, served by the server at umastable.com, with a Markdown copy for agents
docs/images/       README screenshots and the website's original artwork
```

| Part           | Package                                                    | Depends on                                          | Details                                                            |
| -------------- | ---------------------------------------------------------- | --------------------------------------------------- | ------------------------------------------------------------------ |
| Scoring        | `uma-stable-match-scoring` (library, published separately) | `serde`, optional                                   | [backend/scoring/README.md](backend/scoring/README.md)             |
| uma.moe client | `uma-stable-match-umamoe-client` (library)                 | scoring, `reqwest`, `tokio`                         | [backend/umamoe-client/README.md](backend/umamoe-client/README.md) |
| Discord        | `uma-stable-match-discord` (library)                       | `axum`, `reqwest`, `ed25519-dalek`, `hmac`, `redis` | [backend/discord/README.md](backend/discord/README.md)             |
| Server         | `uma-stable-match-server` (binary and library)             | scoring, client, Discord, `axum`, `moka`, `chrono`  | [backend/server/README.md](backend/server/README.md)               |
| Web page       | `frontend`                                                 | Svelte, Vite                                        | [frontend/README.md](frontend/README.md)                           |

The scoring crate has no network or storage code: club and member data go in, scores come out. That keeps it reusable, for example inside uma.moe's own backend, and it has its own version, minimum Rust version (1.71) and changelog.

## How club data is loaded

Redis holds each scan's published club list and the stored club details, in the format the [Redis contract](backend/server/README.md#redis-contract) describes. The server, with `follow_scans`:

1. Waits for a published scan for its scan window (`SCAN_RANK_FROM` to `SCAN_RANK_TO`, 80 to 900, and the lower range with `SCAN_LOWER_RANK_TO`). While a scan is still in progress, the server builds a provisional pool from its saved club list.
2. Builds a new **club pool** from the list rows alone. Archived and unscorable clubs are left out; closed and full clubs stay, so each request can include them. Each club gets a pace estimate from its monthly points.
3. Copies in the previous pool's exact medians, if it's for the same game month, and those of clubs still in the detail cache, then swaps the new pool in. Clubs still without one take the month's medians stored in Redis, so a restarted instance starts with them.
4. Waits until the published scan stops being current, then loads the next one.

Club details are read from memory, then from Redis, as searches need them. Every stored club gives the pool its **exact median**, and the pool recalibrates its estimates for the rest. A failed published scan keeps the previous pool and results. The private `/status`, on the metrics address, reports whether the server is waiting for a scan. See [Following scans](backend/server/README.md#following-scans).

## How a request is answered

`GET /api/v1/recommendations` goes through the per-visitor rate limiter and a 30-second time limit, then:

1. **Pace:** taken from the request, or worked out from the trainer's fans in their club, found through uma.moe's monthly rankings, and cached for `TRAINER_CACHE_MINUTES`.
2. **Shortlist:** the `SHORTLIST_SIZE` clubs (120) whose estimated median is nearest 0.85 × the pace.
3. **Load:** the clubs nearest the pace, twice the shortlist, are read from memory or Redis. Nothing is fetched; shortlisted clubs missing from Redis count as still loading.
4. **Score:** only those clubs are scored with the scoring crate, so a search costs the same however large the pool is. Clubs further away rarely fit well, so once they're stored, results nearly always match scoring every club. Large pools need a larger shortlist for that; see the [server README](backend/server/README.md#choosing-clubs). The trainer's own club is left out.
5. **Own club:** for a trainer lookup, their club is scored separately as if they were joining it, without their own member row.
6. **Respond:** ranked clubs, the trainer's own club, `coverage` (considered, shortlisted, scored, still loading) and the data's `month`.

`GET /api/v1/clubs/{id}` answers from clubs already in memory or Redis and never fetches one. Early in the month it fetches a loaded club's previous month, kept in memory for 10 minutes, so the page can chart last month. With `trainer_id`, it looks up the trainer like a search and places them among the members.

`GET /api/v1/clubs/{id}/compare` is the same for up to 5 trainers at once, for the leader's applicant comparison: each is placed among the members alone, and every lookup is counted against the visitor's limit before the first fetch.

## Caches

The server keeps what it reads in memory. A restarted server loads the current published scan and the stored clubs from Redis. The bundled Redis keeps its data on disk, so they also survive a Redis restart.

| What                        | Key                           | Kept for                                                   | Where        |
| --------------------------- | ----------------------------- | ---------------------------------------------------------- | ------------ |
| Last scan result and error  | –                             | Until the next scan                                        | `cache.rs`   |
| Club pool                   | Club ID                       | Until the next scan                                        | `pool.rs`    |
| Club details                | Club ID and month             | In memory until due for refresh, and in Redis a day longer | `details.rs` |
| Trainer paces               | Trainer ID and month          | `TRAINER_CACHE_MINUTES` (10)                               | `pace.rs`    |
| Last month's paces (priors) | Trainer or club ID, per month | One month in memory. With Redis, 14 days                   | `priors.rs`  |
| Rate limits                 | Visitor IP                    | Per-minute quotas                                          | `limits.rs`  |

Concurrent lookups of the same club share one fetch, and failed fetches aren't cached.

Redis is shared by every server instance: a local miss checks Redis before uma.moe. Looked-up trainer IDs are replaced by a keyed hash, so Redis never holds them. If Redis stops answering, each instance keeps its current pool and its own cache. Rate limits are per instance. See the [server README](backend/server/README.md#shared-cache).

## Talking to uma.moe

All calls go through the uma.moe client:

- **Spacing:** at least 500 ms between calls, shared by every caller.
- **Priority lanes:** visitors' requests use the interactive lane.
- **Retries:** 429, 500, 502, 503 and 504 responses, timeouts and connection failures are retried with backoff, respecting the full `Retry-After`.
- **Backing off:** a 429 pauses every call until `Retry-After` has passed and halves the sending rate; quiet periods bring it back gradually. Visitors' requests give up on pauses over 30 seconds instead of holding the page, and each 429 is logged with its `Retry-After`. See the [client README](backend/umamoe-client/README.md#backing-off).
- **Identification:** the `X-API-Key` header and a `uma-stable-match/<version>` User-Agent.

## Game months

uma.moe's game month starts on the 2nd at 00:00 JST. Club details and responses always use the current game month. Early on there's too little data for a pace, so club medians blend each member's pace with last month's until a club has 6 days of data, and trainer paces until there are 10. Last month's paces are kept as priors in `priors.rs` when a club's details roll over to the new month. The [server README](backend/server/README.md#early-in-the-month) has the details.

## Web page

The page is a single Svelte app, built by Vite into static files that the server serves. Searches call `/api/v1/recommendations`, and the club page at `/club/{id}` calls `/api/v1/clubs/{id}`.

- `SearchForm` and `SearchStatus` handle input, and loading and error states.
- `Results`, `ResultsSummary`, `ClubCard` and `ResultsTable` show the results, with the data's age and notices for clubs still loading and early-month data.
- Searches are kept in the page address, and the trainer ID and theme can be remembered in the browser.

## Build and deployment

- **Docker:** a multi-stage build. Node builds the page, Rust builds the server, and the result runs on a distroless, non-root base with only the binary and the built page. Compose runs it read-only, with no capabilities, on `127.0.0.1`, and an optional `redis` profile adds a memory-only Redis for the shared cache.
- **Fly.io:** `fly.toml` runs the Docker image on one always-on machine, with HTTPS, a health check on `/api/v1/health`, JSON logs and metrics; the server sends errors, logs and traces to [Sentry](https://sentry.io) itself, and Fly's managed Prometheus and Grafana collect and show the metrics. Redis runs as a second app from `deploy/redis`, with a password, append-only persistence on a volume and no public address. The live instance runs at [app.umastable.com](https://app.umastable.com), and the same machine serves `site/` at [umastable.com](https://umastable.com/), chosen by host name.
- **Logs:** stdout, as readable text or, with `LOG_FORMAT=json`, one JSON object per line for a log search service. See the [server README](backend/server/README.md#logs).
- **Metrics:** with `METRICS_ADDR` set, the server serves Prometheus metrics on that address, apart from the app: requests by route and status code, uma.moe calls by status code with retries and wait times, rate limits, scan progress, where club details and paces come from, Redis health, the club pool and the total of searches since launch, which Redis keeps. See the [server README](backend/server/README.md#metrics), and [observability/README.md](observability/README.md) for local Prometheus and Grafana dashboards.
- **Traces:** with `OTEL_EXPORTER_OTLP_ENDPOINT` set, the server sends a span per request over OTLP/HTTP to a trace store such as Grafana Tempo. Log lines stay out of traces. See the [server README](backend/server/README.md#traces).
- **Discord:** with the `DISCORD_*` settings, the server also answers Discord's interactions endpoint, checking each request's signature. Sign in with Discord is a signed, nonce-checked OAuth2 flow that starts a 12-hour signed session cookie, with nothing stored server-side. A signed-in player links one trainer ID to their Discord ID by putting a key in their in-game profile comment, which the server reads from uma.moe's profile endpoint; Redis keeps the link under a keyed hash of the Discord ID. That's how a club's leader is known: only the person whose linked trainer leads the club in the game, checked fresh with uma.moe on every call, can opt it in, change its settings or unlink it. Opting in adds the bot to the server its description's invite points to, which Discord only allows someone who manages that server, and the link is kept in Redis; the bot leaves a server once no club is left there. Leaders read and change a club's settings on the leaders' pages of the web app, and club responses carry `applications: "discord"` for the clubs people can apply to. Club applications through Discord are built on it; see [Discord applications](backend/server/README.md#discord-applications).
- **Configuration:** environment variables only, read once at start-up and validated; see [Configuration](README.md#configuration). The API key is never logged or baked into the image.
- **CI:** formatting, clippy and tests for the Rust workspace, with a Redis service container for the Redis tests; docs, minimum Rust version and a publish dry run for the scoring crate; type check, lint, tests and build for the page; and a Docker image build. The [end-to-end tests](frontend/README.md#end-to-end-tests) run on pull requests that change the frontend or backend, and after CI passes on `main`. A failure on `main` comments on the merged pull request and opens or updates an `e2e-failure` issue.
