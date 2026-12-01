# uma-stable-match-server

The API server for Uma Stable Match. It scans uma.moe for candidate clubs on a schedule, keeps the results in memory, and recommends clubs for a trainer ID or a daily fan pace.

## Run

```bash
cp .env.example .env    # then add your uma.moe API key after UMAMOE_API_KEY=
cargo run -p uma-stable-match-server
```

Run these from the repository root; on Windows, use PowerShell. Building needs Rust and a C compiler; the main README's [Prerequisites](../../README.md#prerequisites) show how to install them on macOS, Windows and Linux. The server reads the first `.env` it finds in the directory it's started in or a parent directory. Real environment variables take precedence over `.env`.

To run it in Docker instead, see [Installation](../../README.md#installation) in the main README.

## Configuration

| Variable | Default | Meaning |
|---|---|---|
| `UMAMOE_API_KEY` | none (required) | uma.moe API key. Create one in your uma.moe settings |
| `UMAMOE_BASE_URL` | `https://uma.moe` | API base URL override, for testing against a mock |
| `HOST` | `127.0.0.1` | IP address to listen on. Use `0.0.0.0` in a container, or `::` for all IPv6 and IPv4 interfaces |
| `PORT` | `8080` | Port to listen on |
| `RUST_LOG` | `info` | Log filter, such as `debug` or `uma_stable_match_server=debug`. At `debug`, the HTTP libraries can log request URLs, which include trainer IDs |
| `RUST_LIB_BACKTRACE` | none | `1` to capture a stack trace for each failed uma.moe request. See [Logs](#logs) |
| `LOG_FORMAT` | `text` | `text` for readable lines, or `json` for one JSON object per line, for a log search service. See [Logs](#logs) |
| `SCAN_RANK_FROM` | `80` | Best monthly rank to scan |
| `SCAN_RANK_TO` | `900` | Worst monthly rank to scan |
| `SCAN_MAX_DETAILS` | `200` | Most clubs whose member data is kept loaded, best rank first. Clubs past it load when a search needs them |
| `SCAN_LOWER_RANK_TO` | none | Also list a [lower range](#lower-range) below `SCAN_RANK_TO`, down to this rank at most. Must be above `SCAN_RANK_TO`. Unset, only the rank window is listed |
| `SCAN_INTERVAL_MINUTES` | none | Minutes between scans. Unset, the server scans again 30 minutes after uma.moe's next daily update; see [Cache and schedule](#cache-and-schedule) |
| `DETAIL_CACHE_MINUTES` | none | Minutes between refreshes of a club's member data. Unset, each club refreshes after uma.moe's daily update; see [Refresher](#refresher) and [Club details](#club-details) |
| `DETAIL_CACHE_MB` | 256 | Most megabytes of club member data kept in memory. The least used clubs leave first, and are read from Redis or uma.moe again when needed. See [Club details](#club-details) |
| `SHORTLIST_SIZE` | `120` | Clubs nearest your pace considered for each request |
| `REQUEST_FETCH_BUDGET` | `10` | Most clubs fetched from uma.moe while a visitor waits. At 500 ms spacing, 10 take about 5 seconds. Clubs read from Redis don't count |
| `TRAINER_CACHE_MINUTES` | `10` | Minutes a trainer's looked-up pace is reused |
| `RATE_LIMIT_PER_MINUTE` | `30` | Recommendation requests each visitor can make per minute |
| `TRAINER_LOOKUPS_PER_MINUTE` | `10` | Trainer lookups each visitor can make per minute that need a call to uma.moe |
| `DISCORD_REQUESTS_PER_MINUTE` | `30` | Requests to the [Discord routes](#rate-limits) each visitor can make per minute |
| `DISCORD_SIGN_INS_PER_HOUR` | `10` | Trips to and from Discord each visitor can make per hour: returning from a sign-in, and starting an application or an opt-in |
| `TRUST_FORWARDED_FOR` | `false` | `true` to identify visitors by `X-Forwarded-For`. Only turn this on behind a reverse proxy that sets the header |
| `ENABLE_JAPANESE` | `false` | `true` to offer the Japanese translation and its language button in the web app. Reported on `GET /api/v1/features` |
| `WEB_ANALYTICS_TOKEN` | none | A [Cloudflare Web Analytics](https://developers.cloudflare.com/web-analytics/) site token, letters and digits only. Set, the web app loads Cloudflare's beacon and the `Content-Security-Policy` allows it. Reported on `GET /api/v1/features`. Unset, analytics are off |
| `FRONTEND_DIR` | none | Built frontend to serve, such as `frontend/dist`. Unset, the server serves only the API |
| `SITE_HOST` | none | Host name to serve a static website on, such as `example.com`. Set it with `SITE_DIR`. See [Serving the website](#serving-the-website) |
| `SITE_DIR` | none | Required with `SITE_HOST`: the website's files, with an `index.html` |
| `REDIS_URL` | none | A `redis://` or `rediss://` URL to share club details, trainer paces and scans with other instances. Unset, everything stays in this instance's memory. See [Shared cache](#shared-cache) |
| `REDIS_KEY_SECRET` | none | Required with `REDIS_URL`: at least 32 characters, the same on every instance. Keys the hash that replaces trainer IDs in Redis |
| `SERVE_ONLY` | `false` | `true` leaves scans and refreshes to another instance: this one never takes the scan lock or the refresher lease, and builds its pool from the scans published in Redis. Needs `REDIS_URL`. See [Serve-only instances](#serve-only-instances) |
| `TURNSTILE_SITE_KEY` | none | Cloudflare Turnstile's public site key, which the web app uses to show the challenge. Set it with the next two to turn on the [human check](#human-check). Unset, the check is off |
| `TURNSTILE_SECRET_KEY` | none | Required with `TURNSTILE_SITE_KEY`: Turnstile's secret key |
| `TOKEN_SIGNING_KEY` | none | Required with `TURNSTILE_SITE_KEY` and with `DISCORD_APP_ID`: at least 32 characters, the same on every instance. Signs the tokens the human check issues and Discord's sign-in cookies |
| `DISCORD_APP_ID` | none | The Discord application's ID. Set it with the next three to turn on [Discord applications](#discord-applications). Needs `REDIS_URL`. Unset, they're off |
| `DISCORD_PUBLIC_KEY` | none | Required with `DISCORD_APP_ID`: the application's public key, 64 hex characters, which checks that interactions come from Discord |
| `DISCORD_BOT_TOKEN` | none | Required with `DISCORD_APP_ID`: the bot's token |
| `DISCORD_CLIENT_SECRET` | none | Required with `DISCORD_APP_ID`: the application's OAuth2 client secret |
| `DISCORD_DEV_GUILD` | none | For trying applications on your own machine: a Discord server ID that takes every club's applications, so every ticket goes there. Needs Discord set up and a `PUBLIC_URL` on `http://localhost` or `http://127.0.0.1`; anything else is refused at startup |
| `PUBLIC_URL` | none | Required with `DISCORD_APP_ID`: the site's address, such as `https://example.com`, with no path. Discord's sign-in redirects back to it, and cookies are `Secure` when it's `https` |
| `METRICS_ADDR` | none | IP address and port to serve Prometheus metrics and the full [status](#status) on, such as `127.0.0.1:9464`. Unset, no metrics are recorded. See [Metrics](#metrics) |
| `METRICS_EXCLUDED_TRAINER_IDS` | none | Comma-separated trainer IDs whose searches are left out of search metrics and the search total. See [Excluded trainers](#excluded-trainers) |
| `OTEL_EXPORTER_OTLP_ENDPOINT` | none | OTLP/HTTP base URL to send traces to, such as `http://127.0.0.1:4318`. Unset, no traces are recorded. See [Traces](#traces) |
| `OTEL_EXPORTER_OTLP_HEADERS` | none | Headers for each export, such as `Authorization=Basic%20<token>`, with spaces written as `%20` |
| `OTEL_SERVICE_NAME` | `uma-stable-match` | The service name traces are filed under |

Blank values count as unset. These stop the server at startup, with an error message and exit code 1:

- a missing key, or a `HOST` that isn't an IP address (hostnames such as `localhost` aren't accepted)
- a `PORT` outside 1 to 65535, a `TRUST_FORWARDED_FOR`, `ENABLE_JAPANESE` or `SERVE_ONLY` other than `true` or `false`, or a `LOG_FORMAT` other than `text` or `json`
- a scan, cache or rate limit setting that isn't a positive whole number, or `SCAN_RANK_FROM` above `SCAN_RANK_TO`
- a `FRONTEND_DIR` without an `index.html`
- only one of `SITE_HOST` and `SITE_DIR`, a `SITE_HOST` that isn't a host name (no scheme, port or path), or a `SITE_DIR` without an `index.html`
- a `WEB_ANALYTICS_TOKEN` with anything other than letters and digits
- a `REDIS_URL` without a `redis://` or `rediss://` scheme, a missing or short `REDIS_KEY_SECRET`, or a Redis that can't be reached within 5 seconds
- `SERVE_ONLY` without `REDIS_URL`
- only some of `TURNSTILE_SITE_KEY`, `TURNSTILE_SECRET_KEY` and `TOKEN_SIGNING_KEY`, or a `TOKEN_SIGNING_KEY` under 32 characters
- only some of `DISCORD_APP_ID`, `DISCORD_PUBLIC_KEY`, `DISCORD_BOT_TOKEN` and `DISCORD_CLIENT_SECRET`, a `DISCORD_APP_ID` that isn't a positive whole number, a `DISCORD_PUBLIC_KEY` that isn't a valid key, or Discord without `REDIS_URL`, `TOKEN_SIGNING_KEY` (at least 32 characters) or a valid `PUBLIC_URL`
- a `DISCORD_DEV_GUILD` that isn't a positive whole number, or one set without Discord or with a `PUBLIC_URL` that isn't local
- a `METRICS_ADDR` that isn't an IP address and port, or that can't be listened on
- a `METRICS_EXCLUDED_TRAINER_IDS` that isn't a comma-separated list of trainer IDs
- an `OTEL_EXPORTER_OTLP_ENDPOINT` that isn't a valid URL

The trainer IDs in `METRICS_EXCLUDED_TRAINER_IDS` are never logged or shown in errors either; `Debug` output and the startup log give only how many there are. The API key, `REDIS_URL` (which can hold a password), `REDIS_KEY_SECRET`, `TURNSTILE_SECRET_KEY`, `TOKEN_SIGNING_KEY`, `DISCORD_BOT_TOKEN`, `DISCORD_CLIENT_SECRET` and `OTEL_EXPORTER_OTLP_HEADERS` are never logged, never included in errors and are redacted in `Debug` output. `.env` is git-ignored; never commit it.

## Data source

The scanner, club details and trainer lookups read their data through a `ClubSource`, shared as a `Source`. `UmaMoeSource`, built from the uma.moe `Client`, is the one the server uses. Besides clubs and rankings it reads a trainer's profile (`ClubSource::profile`), which Discord's trainer linking uses for the profile comment. A `Client` converts into a `Source` directly, so `scan`, `ClubDetails::new`, `PaceLookup::new` and `run_scheduler` accept either.

`run(config, source)` starts everything with a given source: metrics, Redis, the scheduler, the refresher, the background loader, the API and the frontend. It serves until Ctrl-C or SIGTERM and returns a `RunError` if something fails to start. `Config` holds the settings that don't depend on the source; the uma.moe ones, `UMAMOE_API_KEY` and `UMAMOE_BASE_URL`, are read separately into `UmaMoeConfig`. The binary in `main.rs` only sets up logging and traces, builds the uma.moe `Client` from `UmaMoeConfig`, and calls `run`, so another binary can run the same server with its own source.

A source answers four calls, with uma.moe's request and response types:

| Call | Used by |
|---|---|
| `club(request, priority)` | Club details, and trainer lookups by club or trainer ID |
| `list_clubs(request)` | The scanner |
| `rankings_monthly(request)` | Trainer lookups: finding a trainer's club |
| `rankings_gains(request)` | Trainer lookups: the 7-day gain fallback for a past month |

`priority` is the lane a rate-limited source waits in. `UmaMoeSource` keeps a lane per use: visitors' requests go first and give up on long `Retry-After` pauses (see [Long pauses](#club-details)), background loads wait, and scans list in the default lane. A source without rate limits can ignore it.

Calls fail with a `SourceError`: `UmaMoe` wraps the client's error, `NotFound` means the club or trainer doesn't exist (it counts as a 404), and `Unavailable` covers any other source, with a message that's shown to visitors. `origin()` and `status()` label logs and metrics, and `name()` (`"umamoe"`) is the `source` label of the detail and pace lookup metrics.

### Fixture clubs

The `fixture_server` example runs the same server with made-up clubs held in memory instead of uma.moe, for end-to-end tests. It needs no API key and reads the same settings as the server, except that it ignores `.env`:

```bash
cargo run -p uma-stable-match-server --example fixture_server
```

- **Clubs.** 24 clubs, `Fixture Club 1` to `Fixture Club 24`, ranked 101 to 124 so the default scan window lists them. Club `n` has 20 members gaining about `n / 4` million fans a day each, so a pace anywhere from 250,000 to 6 million has clubs nearby. Every fourth club takes applications; the rest are open.
- **Trainers.** Member `k` of club `n` has trainer ID `900000000000 + n * 1000 + k`, so trainer lookups for IDs 900000001000 to 900000024019 find their club and pace. Member 0 leads the club. Every member has a profile, whose comment is empty until the mock Discord's control route sets it.
- **Discord invites.** Club `n`'s description links to `discord.gg/fixture-club-n`.
- **Fixed data.** The data was taken at 15:00 UTC on 19 March 2026, 18 days into the month, and never changes.
- **Human check.** Cloudflare publishes [Turnstile test keys](https://developers.cloudflare.com/turnstile/troubleshooting/testing/) that always pass: site key `1x00000000000000000000AA` with secret key `1x0000000000000000000000000000000AA`. With these and any `TOKEN_SIGNING_KEY` of at least 32 characters, the check runs end to end without anything to solve. Verifying still calls Cloudflare.
- **Mock Discord.** When Discord is set up (`DISCORD_*`, `PUBLIC_URL`, `REDIS_URL` and `REDIS_KEY_SECRET`), the example serves a mock Discord on `127.0.0.1:FIXTURE_DISCORD_PORT` (8182 by default) and points the Discord settings at it, so sign-in, opt-in and applying run end to end without Discord:
  - `GET /oauth2/authorize` is the sign-in page. It asks for a Discord user ID, and **Authorize** returns to the server's callback with a code for that user, or **Cancel** with `error=access_denied`.
  - `/api/…` answers the REST calls the club applications make. Every user manages every server, the invite in club `n`'s description leads to server `700000000000000000 + n`, and created channels and messages get new IDs.
  - `PUT /fixture/profiles/<trainer ID>/comment` sets a trainer's profile comment to the request body, as if they'd edited it in the game, so linking a trainer works.
  - The gateway still connects to Discord, which closes it for the made-up bot token.

## Scanner

`scan` builds a new [club pool](#club-pool) and decides which clubs' details to keep loaded:

1. List clubs by monthly rank, best first, 100 per page and up to `SCAN_RANK_TO`, or `SCAN_LOWER_RANK_TO` with a [lower range](#lower-range). Stop after a page whose last club is ranked that or worse, after a short or empty page, or in the lower range after a page whose last club has no fans this month. As a safety stop, never list more than enough pages to reach the last rank, plus one (10 pages with the defaults), so any window can be listed in full.
2. Use the listed data's game month. Early in a game month the pool's estimates and trainers' fallback paces come from the previous month; see [Early in the month](#early-in-the-month).
3. Build a `ClubPool` from the clubs ranked `SCAN_RANK_FROM` to `SCAN_RANK_TO`. `ListedClub::from_circle` drops archived clubs, clubs with fewer than 8 members, and rows missing points, a member count or `last_updated`. Closed and full clubs are kept, so each request can include or exclude them.
4. Copy in the previous pool's exact medians if the listed data is from the same game month, and the exact medians of clubs that are still cached for that month, then swap the new pool in. Cached clubs leave memory as they come due, just before the daily scan, so most medians come from the previous pool. With Redis, clubs still without one then take the medians stored there for the month, so a restarted instance starts with them too.
5. Take up to `SCAN_MAX_DETAILS` joinable clubs in the rank window from the pool, best rank first. If a club's details come back without club information, the listed details are used.
   - **With a [refresher](#refresher)**, as the server always has: put them on its schedule, put up to `SCAN_MAX_DETAILS` full clubs on its [full-club schedule](#full-clubs), and finish. The refresher loads them.
   - **Without one**: prefetch their member data in the background lane, so visitors' requests go first. Full clubs are only loaded when a search includes them.

While prefetching, a club whose details fail to load is logged and skipped. A failed list request fails the whole scan and leaves the previous pool in place. `Scan` returns the number of candidates (the pool size, full clubs included), how many clubs were prefetched (with a refresher, how many were already loaded), how many failed, the game month of the listed data, and when uma.moe last updated it (`updated_at`, the latest `last_updated` listed).

With the client's default 500 ms rate limit, a default scan with a prefetch (without a refresher) takes about 80 seconds: around 9 list pages plus one lookup per candidate, about 150 at the time of writing. Clubs still cached from the previous scan aren't fetched again. Without the prefetch, a scan takes a few seconds.

### Lower range

With `SCAN_LOWER_RANK_TO` set, a scan also lists the clubs below `SCAN_RANK_TO`, for trainers slower than the rank window's clubs. Around rank 10,000 a typical member gains about 0.15M fans a day, and by rank 40,000 about 0.01M.

- **Where it stops.** The list is sorted by monthly rank, so once a page ends with a club that has no fans this month, every later club has none either, and listing stops. It stops at `SCAN_LOWER_RANK_TO` at the latest. On the 2nd and 3rd of a game month fans are too few to tell, so the whole range down to `SCAN_LOWER_RANK_TO` is listed.
- **Which clubs stay.** The same pool filters as the window, plus one more: a club in the lower range must have gained fans since uma.moe's previous daily snapshot (`monthly_point` above `yesterday_points`). Early in the month that check is skipped.
- **Refreshed every three days.** Lower-range clubs go on a [schedule of their own](#lower-range-clubs), after the joinable and full clubs. They aren't prefetched by the scan itself.
- **Shared scans.** The scan's Redis keys add the last rank, `usm:v1:scan:<from>-<to>-<max>-<lower>:…`, so instances with a different lower range don't share.

The scan's log line counts the lower-range clubs in the pool as `lower`.

## Club pool

The club pool is the first stage of two-stage matching (#87). It picks the clubs worth scoring for one trainer, using only the list endpoint's data. Each scan builds a new pool, and [recommendations](#choosing-clubs) use its shortlist to decide which clubs to load.

### Game months

uma.moe's game month starts on the **2nd at 00:00 JST** (UTC+09:00), so the 1st still belongs to the previous month. `game_month_start` and `elapsed_days` follow this. A list row's `last_updated` is the daily 00:00 JST snapshot, so `elapsed_days` at that time is a whole number of days.

### Early in the month

Early in a game month there's too little data for a reliable pace, so this month's data is blended with last month's. Club details and responses always use the current game month, so the roster is this month's from the 2nd: members who left on the 1st drop out and new members count straight away.

| Part | From 6 days of data (10 for trainers) | Early in the month |
|---|---|---|
| Pool estimate | `monthly_point ÷ elapsed days ÷ member_count` | On the 2nd and 3rd, `last_month_point ÷ days in the previous game month ÷ member_count` (`from_circle_last_month`) |
| Club medians and scoring | This month's `daily_pace` | Each member's pace blended with last month's; see [Blended club medians](#blended-club-medians) |
| Trainer pace | This month's `daily_fans`, from the club in this month's rankings | This month's blended with last month's. On the 2nd and 3rd without data this month, last month's alone; see [Blended trainer pace](#blended-trainer-pace) |
| `month` in responses | Current game month | Current game month |

The scan decides from the list's snapshot time (`is_early_month`) whether it's the 2nd or 3rd, and `ClubDetails::prior_period` then names the previous month. Details still from last month, such as a club not yet refreshed on the 2nd, don't give the new pool a median.

### Blended club medians

While a club has fewer than `CLUB_BLEND_DAYS` (6) days of data, each member gets a prior, and the club's exact median and its scoring use the scoring crate's `blended_pace` with `k` = `CLUB_PRIOR_K` (1). From 6 days on, members get no prior and scoring is as before.

- **Capturing priors.** When a club's details are replaced by a newer month's, the members' paces in the old details and the club's old median are kept for that month, in memory and, with Redis, in `usm:v1:priors:<YYYY-MM>` and `usm:v1:medians:<YYYY-MM>` for 14 days. At the month change the previous pool's exact medians are kept as club medians too. None of this calls uma.moe.
- **A member's prior** is their own pace last month, in any club, else their club's median last month, else the club's listed `last_month_point ÷ days in the previous game month ÷ member_count`.
- **Why.** A backtest on real clubs found the median error on the 3rd falls from 16% to 13% with the blend, and on the 4th from 12% to 10.5%. The [scoring crate's README](../scoring/README.md#blended-pace) has the formula.

### Estimate

`ListedClub::from_circle` estimates each club's pace from its list row:

```text
raw rate = monthly_point ÷ elapsed days ÷ member_count
```

The raw rate estimates the club's **mean** daily gain per member. Clubs are left out when they're archived, have fewer than 8 members, or are missing points, a member count or a valid `last_updated`, and before a full day of the month has passed. Closed and full clubs stay in the pool, so each request can include or exclude them.

### Calibration

Fit uses the **median** of current members, which is usually below the mean. `Calibration` corrects for this with one factor for the whole pool:

```text
c = median of (exact median ÷ raw rate)   over clubs with loaded details
estimated median = exact median if known, otherwise c × raw rate
```

`club_median` takes the exact median from the scoring crate's `score_club`, so it is exactly the median the fit formula uses. `ClubPool::set_exact_median` records one for a club, recalculates `c` from every exact median, and re-sorts the pool. `set_exact_medians` does the same for several clubs at once. With fewer than 20 valid samples, `c` is 1.0.

### Shortlist

`ClubPool::shortlist_matching(target, k, filter)` returns the `k` clubs whose estimated median is nearest `target`, which is normally `TARGET_MEDIAN_RATIO` (0.85) × your pace. Distance is measured in log space, so half and double the target are equally far:

```text
distance = |ln(estimated median ÷ target)|
```

The pool is sorted once by estimate. A query binary-searches to the target and walks outwards in both directions, skipping the clubs `filter` leaves out: closed clubs unless `include_closed`, full clubs unless `include_full`, and with `join_styles` or `playstyles` set, clubs whose join style or playstyle isn't among them, including clubs where it's unknown. With `discord_only`, only clubs whose description mentions Discord (`mentions_discord`). `join_styles` replaces `include_closed`. `ClubPool::shortlist(target, k, include_closed)` is a shorthand that always leaves full clubs out. That costs O(log n + k). Ties go to the lower club ID, and a property test checks that the result always matches sorting every club by distance. Clubs are re-sorted only when exact medians are added, not for each query.

### Shortlist size

`DEFAULT_SHORTLIST_SIZE` is 120. This was measured by comparing the top 10 from scoring every club with the top 10 from scoring only the shortlist (recall@10), across 40 paces from 0.4M to 8M fans a day:

| Pool | Shortlist | Mean recall@10, fit only / closed included / with balance | Worst pace |
|---|---|---|---|
| 500 synthetic clubs | 60 (12%) | 0.88 / 0.85 / 0.96 | 0.4 |
| 500 synthetic clubs | 120 (24%) | 0.98 / 0.97 / 0.995 | 0.8 |
| 153 real clubs (ranks 80–900) | 30 (20%) | 0.72 / 0.63 / 0.75 | 0.3 |
| 153 real clubs | 90 (59%) | 1.00 / 0.89 / 1.00 | 0.8 |
| 153 real clubs | 120 (78%) | 1.00 / 0.99 / 1.00 | 0.9 |

The synthetic pools (`tests/shortlist_recall.rs`) need a mean of at least 0.95 and at least 0.8 at every pace. On real data the estimate is much rougher: real clubs sit in a narrow pace band, and their median-to-mean ratio varies widely. So a shortlist needs a large share of the pool to keep recall high. A larger shortlist means more club details to look up for each request.

Scoring twice the shortlist, as searches do, is checked separately on three synthetic pools of 3,000 clubs with an exact median for every club: the top 10 must match scoring every club with a mean recall of at least 0.99 and at least 0.9 at every pace.

Exact medians help most when many clubs have them. With an exact median for every synthetic club, a shortlist of 60 reaches 0.995. On real data, with exact medians for the 80 prefetched clubs (about half the pool), a shortlist of 30 rises from 0.72 to 0.77, and one of 60 barely changes. Fit also depends on where you'd place among the members, so on real data being close in median isn't a strong enough signal on its own.

## Club details

`ClubDetails` is a shared cache of club details (`Club` with members), built on [`moka`](https://crates.io/crates/moka). Clones share one cache.

- **Single flight.** `get(circle_id, priority)` fetches a club only if it isn't cached. Concurrent calls for the same club share one request to uma.moe. Failed fetches aren't cached, so the next call tries again.
- **Refresh.** `refresh(circle_id, priority)` fetches a club from uma.moe even if it's cached, then replaces the cached copy in memory and in the shared cache, and the pool's exact median. If the fetch fails, the cached copy stays.
- **Update time.** Each entry keeps the club's `last_updated` from uma.moe, which `last_updated(circle_id)` returns for a cached club.
- **Expiry.** Each entry is due for its next refresh at the time the [refresher](#refresher) would use: `last_updated` + 24 hours + 30 minutes, an hour from now if uma.moe hasn't updated the club yet, or `DETAIL_CACHE_MINUTES` from now when set (`DetailConfig::refresh`). With `DetailConfig::refresher` set, entries stay in memory until they're replaced; otherwise they expire when due. Either way the cache holds at most `max_bytes` of club details (32 MB by default, `DETAIL_CACHE_MB` in the server), and drops the least used clubs first.
- **Size.** Each club counts as roughly the memory it takes (`club_weight`): mostly its members' daily fan counts, about 10 KB for a full club with a month of data.
- **Exact medians.** Each successful load writes the club's exact median into the shared `ClubPool`. After a scan builds a new pool for the same month, `carry_exact_medians` copies in the previous pool's medians, then `restore_exact_medians` those of clubs that are still cached. With a shared cache, each load also stores the median there, and `restore_shared_medians` fills in the clubs still missing one.
- **Background loading.** `queue(circle_id)` adds a club for `BackgroundLoader::run` to fetch in the background lane. Clubs that are already cached or queued are skipped, and once `queue_size` clubs are waiting (1,000 by default), `queue` returns `false`. A failed background load is logged, and the club leaves the queue.
- **Lanes.** Visitors' fetches use the interactive lane, so they go ahead of queued background loads. If a background load for a club is already running, a visitor asking for that club waits for it rather than starting a second fetch.
- **Long pauses.** When uma.moe answers 429 with a `Retry-After` over 30 seconds, visitors' club fetches and trainer lookups fail straight away rather than hold the page; the clubs are queued for a background load instead. Scans and the refresher wait out the whole pause.

`queued()`, `cached_clubs()` and `cached_bytes()` report the queue length and the approximate number of cached clubs and their size.

## Refresher

A `Refresher` keeps club details current, so a scan only lists clubs. `ClubDetails::refresher` returns it when `DetailConfig::refresher` is set, and the server runs it in the background.

uma.moe updates club data once a day, at 15:00 UTC, and each club's `last_updated` shows when. The refresher keeps a schedule of clubs, ordered by when each is due, then by rank:

| Event | Next refresh |
|---|---|
| A scan lists a club among its `SCAN_MAX_DETAILS` | Straight away. Clubs already scheduled keep their time |
| A search loads a club in the pool | After uma.moe's next update |
| A refresh brings a new `last_updated` | `last_updated` + 24 hours + `margin` (30 minutes) |
| uma.moe hasn't updated the club yet | After `recheck` (1 hour) |
| The refresh fails | After `retry` (5 minutes). The old details are served meanwhile |
| A scan no longer lists the club | Dropped from the schedule |

- **Refreshing.** `refresh` fetches the club in the background lane and replaces its details and exact median. A club whose cached details are still current isn't fetched again, only rescheduled.
- **Speed.** Clubs ranked up to `fast_ranks` (5,000) refresh as fast as the client allows. After each club ranked lower, the refresher waits as long as the fetch took, which halves the pace and leaves room for visitors. The client's [backoff](../umamoe-client/README.md#backing-off) slows both.
- **Override.** With `DETAIL_CACHE_MINUTES` set (`RefreshConfig::every`), each club is refreshed that many minutes after its last refresh, whatever uma.moe's update time.

`scheduled()` returns how many clubs are on any schedule, and `next_refresh(circle_id)` when a club is next due.

### Full clubs

Full clubs have a schedule of their own, with the same timing, so joinable clubs are always refreshed first:

- **Order.** The refresher takes a full club only when no joinable club is due. While joinable clubs are waiting, full clubs wait too, even if they became due earlier.
- **Speed.** Every full club refreshes at half pace, whatever its rank.
- **Moving.** A scan moves a club that filled up to the full-club schedule, and one with an open spot again back, using the pool's latest member counts. A club that moves is refreshed again soon after.
- **Searches.** A full club loaded for a search joins the full-club schedule.

### Lower-range clubs

Clubs in the [lower range](#lower-range), full or not, have a third schedule, after the full clubs:

- **Order.** The refresher takes a lower-range club only when no joinable or full club is due.
- **Timing.** Each refresh is due `lower_delay` (2 days) later than a club in the window would be, so `last_updated` + 3 days + `margin`. Their details stay in memory and Redis that much longer too, so searches don't fetch them again in between.
- **Speed.** Every lower-range club refreshes at half pace.
- **Searches.** A lower-range club loaded for a search joins this schedule.

### With Redis

Every instance shares one schedule, and one instance at a time refreshes:

- **Schedule.** A sorted set at `usm:v1:scan:<from>-<to>-<max>:schedule`, with no expiry, one for full clubs at `…:schedule-full` and one for lower-range clubs at `…:schedule-lower`. Each score holds the due time, rounded up to the second, then the rank, so clubs due at the same time come out best rank first. A listing on any instance updates it, and clubs loaded on any instance join it.
- **Lease.** Each instance's refresher tries to take `usm:v1:scan:<from>-<to>-<max>:refresher` every 10 seconds. The holder refreshes and renews it every 20 seconds; it lasts 60 seconds, so another instance takes over within about 70 seconds after a crash or redeploy.
- **Already refreshed.** Before fetching a due club, the refresher checks the club's due time in memory and then in Redis. A club another instance has loaded since is only rescheduled.
- **In memory.** Each instance's copies expire when due, as in [Club details](#club-details), so they're read again from Redis once the holder has refreshed them.
- **Redis down.** No instance can take the lease, so nothing is refreshed in the background. Searches still load due clubs from uma.moe when they need them.

## Shared cache

`SharedCache` is a second cache layer for running several server instances against one store. On a local miss, `ClubDetails` and `PaceLookup` check it before calling uma.moe, and store what they load in it, under keys such as `usm:v1:club:<id>:<month>`. Paces expire as they do in memory. Club values hold the club, its `last_updated` and when it's due for its next refresh, and stay in Redis a day past that, so they're there until replaced. A club found there still gives the pool its exact median. Exact medians are also kept in one hash per game month, `usm:v1:medians:<YYYY-MM>`, which every load renews for 4 days, so a restarted instance reads them all in one call instead of loading every club. Early in a month, [priors](#blended-club-medians) are kept in a hash per month as well, `usm:v1:priors:<YYYY-MM>`.

- **Due clubs.** A club past its next refresh is fetched from uma.moe again. If that fails, the copy in Redis is served and kept in memory for `RefreshConfig::retry` (5 minutes). A [serve-only instance](#serve-only-instances) serves that copy straight away instead of fetching.
- **Older values.** A value stored by an older version, without a due time, counts as due.

Without `REDIS_URL`, the shared cache stores nothing (`SharedCache::none()`) and each instance works alone. With it, the server uses Redis:

| Situation | What happens |
|---|---|
| Start-up | The server connects and sends `PING`. If Redis can't be reached within 5 seconds, it stops with exit code 1, so a wrong URL is caught straight away |
| Each read or write | Times out after 500 ms. Any error or timeout counts as a miss, and the instance carries on with its own cache and uma.moe |
| Redis goes away | One warning is logged; the connection reconnects by itself, and one message is logged when Redis is back. With [metrics](#metrics) on, `redis_up` shows the state and `redis_errors_total` counts each failure |

**Looked-up trainer IDs never reach Redis.** Pace keys use the first 32 hex characters of HMAC-SHA256(`REDIS_KEY_SECRET`, trainer ID), so every instance needs the same secret. Club keys keep the club ID, which isn't personal, and club data is stored as uma.moe publishes it. Run Redis with persistence (for example `--appendonly yes`), so club details, the published scan and the refresh schedule survive a Redis restart instead of being loaded from uma.moe again. The `redis` profile in `docker-compose.yml` runs it this way, with its data in a volume; see [Docker details](../../README.md#docker-details). On Fly.io, [`deploy/redis`](../../deploy/redis) does the same with a password.

Still per instance: rate limits and the background queue. The refresh schedule is shared; see [Refresher](#with-redis).

### Shared scans

With Redis, instances that have the same `SCAN_RANK_FROM`, `SCAN_RANK_TO` and `SCAN_MAX_DETAILS` share one scan, so uma.moe is listed once per scan however many instances run. Whenever a scan is due, one Redis script decides what the instance does:

| Situation | What the instance does |
|---|---|
| A published scan is still current | Loads it unless it already has, then waits until the next scan is due |
| No recent scan, and the scan lock is free | Takes the lock, scans, and publishes the result. If a scan in progress was saved, it resumes that scan instead of listing again |
| Another instance holds the lock | Builds its pool from that scan's saved club list once there is one, so it can answer searches, then reports `scanning: true` and checks again every second |
| Redis doesn't answer | Scans on its own |

- **Lock.** It lasts 60 seconds and is renewed every 20 seconds while scanning. Shutdown releases it; if an instance crashes, another takes over within 60 seconds.
- **Publishing.** After listing and scheduling the clubs, the leader publishes them and marks them current until the next scan is due: 30 minutes after uma.moe's next update, or for one `SCAN_INTERVAL_MINUTES` when set. It keeps them for twice that. The others build their pool from those rows and load club details from Redis, so they barely call uma.moe. An instance that starts later loads the published scan straight away.
- **Resuming.** As soon as the leader has listed the clubs, it saves the list in Redis with when it was listed. An instance that takes the lock later, after a restart, redeploy or crash, continues that scan instead of listing again, if the list is less than `SCAN_INTERVAL_MINUTES` old (180 minutes when unset) and from the current game month. The resumed scan keeps its original start time in [`/status`](#status) and the metrics. Publishing the finished scan deletes the saved list.
- **Failures.** A failed scan is published too: every instance records the same error, keeps its last results, and waits until the next scan is due.
- **Missing data.** If a scan is marked current but its rows are gone from Redis, the instance scans on its own.

### Serve-only instances

With `SERVE_ONLY=true`, an instance serves searches but leaves the scans and refreshes to another instance with the same scan window, such as one running only the background work with its own API key. The daily refresh then sends its requests from that instance, so when uma.moe throttles them, this instance's rate limit, API key and address aren't affected.

| Situation | What a serve-only instance does |
|---|---|
| A published scan is still current | Loads it, as any instance does |
| No recent scan | Waits, without taking the scan lock, and checks again every second |
| A scan is marked current but its rows are gone | Waits a minute and checks again, instead of scanning |
| Redis doesn't answer | Keeps its current pool and checks again a minute later, instead of scanning |

It doesn't run the refresher, so it never takes the refresher lease. It serves every club it finds in Redis, however long past its next refresh, and leaves refreshing it to the other instance (`DetailConfig::serve_stored`). A due copy stays in memory for `RefreshConfig::retry` (5 minutes), so the refreshed one is read soon after it's stored. Searches fetch no clubs from uma.moe and queue none for the background loader: a shortlisted club missing from Redis counts as `pending`. Trainer lookups, and a trainer's own club, still go to uma.moe. `scan_turns_total` counts its turns as `wait` and `fresh`, and as `unavailable` while Redis doesn't answer.

The keys are `usm:v1:scan:<from>-<to>-<max>:lock` (with `-<lower>` added after `<max>` when there's a [lower range](#lower-range)), `:fresh`, `:latest`, `:progress`, `:progress-id`, `:schedule`, `:schedule-full`, `:schedule-lower` and `:refresher`, so instances with different scan windows don't share.

### Redis tests

The Redis tests in `tests/redis.rs` need a Redis server. Without `REDIS_TEST_URL` they're skipped; CI runs them against a Redis service container. To run them locally, start a Redis that keeps nothing on disk:

| Platform | Install and start Redis |
|---|---|
| macOS | `brew install redis`, then `redis-server --save "" --appendonly no` in its own terminal |
| Linux | `sudo apt install redis-server` (Debian, Ubuntu) or `sudo dnf install redis` then `sudo systemctl start redis` (Fedora). The package runs Redis as a service on port 6379 |
| Windows | Redis has no Windows build. Use Docker, below, or install it in [WSL](https://learn.microsoft.com/windows/wsl/install) as on Linux |
| Any, with Docker | `docker run -d --rm --name redis-test -p 127.0.0.1:6379:6379 redis:7.4-alpine --save "" --appendonly no`, and `docker stop redis-test` afterwards |

Then run the tests with the URL set:

```bash
REDIS_TEST_URL=redis://127.0.0.1:6379 cargo test
```

In PowerShell on Windows:

```powershell
$env:REDIS_TEST_URL="redis://127.0.0.1:6379"; cargo test
```

## Cache and schedule

Scan results, the club pool and club details live in memory, and with Redis also in Redis. When the server starts it scans straight away. It scans again 30 minutes after uma.moe's next daily update: 24 hours after the scan's `updated_at`, plus the refresher's `margin`. If uma.moe hasn't updated yet, or the scan failed, it tries again an hour later. With `SCAN_INTERVAL_MINUTES` set, it scans again that long after each scan finishes instead. Until the first scan has listed the clubs there are no results; with the defaults that takes a few seconds. From then on, searches score the clubs loaded so far, fetch up to `REQUEST_FETCH_BUDGET` more, and report the rest as still loading, while the [refresher](#refresher) finishes loading details (about 80 seconds with the defaults). With Redis, a server that starts while a published scan is current loads it in a second or two instead, and follows that scan's schedule. Its memory starts empty, but searches read shortlisted clubs from Redis without using `REQUEST_FETCH_BUDGET`, so clubs already in Redis are scored from the first search. A server that starts during a scan resumes it from the saved club list. See [Shared scans](#shared-scans).

- **No overlapping scans.** A new scan won't start while one is running.
- **One scan for all instances.** With Redis, one instance scans and the others load its result; see [Shared scans](#shared-scans).
- **Failures keep the last results.** A failed scan is logged and recorded as the last error, and the previous results stay in place. The next successful scan replaces the results and clears the error.
- **Shutdown cancels a running scan.** The cache then keeps whatever it had before that scan started.

## Serving the frontend

With `FRONTEND_DIR` set, the server also serves the built web page, so one process runs the whole site:

```bash
(cd frontend && npm run build)
FRONTEND_DIR=frontend/dist cargo run -p uma-stable-match-server
```

| Request | Response |
|---|---|
| A file in the directory | The file |
| `/assets/*` | Cached for a year as `immutable`. Vite puts a content hash in these file names, so a new build gets new names |
| Any other file, including `index.html` | `Cache-Control: no-cache`, so browsers check for a new version on each visit |
| A path without a file extension, such as `/clubs` | `index.html`, so the app handles the route |
| A missing path with a file extension | `404` |
| `/api` or anything under it | Always the API. Unknown API paths return `404 {"error":"not found"}`, never the page |

### Security headers

Every response, from the API and the frontend alike, carries these headers:

| Header | Value |
|---|---|
| `Content-Security-Policy` | `CONTENT_SECURITY`: scripts, styles, fonts and requests only from the site itself, images also from `data:` URLs and `https://cdn.discordapp.com` (the signed-in person's Discord avatar), no plugins, and no framing of the page. Scripts and frames are also allowed from `https://challenges.cloudflare.com`, for the [human check](#human-check), and frames from `https://strawpoll.com` and `https://old.strawpoll.com` (where StrawPoll redirects its embeds), for the polls on the wishlist page. With `WEB_ANALYTICS_TOKEN` set, it's `CONTENT_SECURITY_WITH_ANALYTICS` instead, which also allows scripts from `https://static.cloudflareinsights.com` and requests to `https://cloudflareinsights.com` |
| `X-Content-Type-Options` | `nosniff` |
| `Referrer-Policy` | `no-referrer` |
| `X-Frame-Options` | `DENY` |
| `Strict-Transport-Security` | `max-age=31536000`: browsers use HTTPS for the next year. They ignore it on plain-HTTP responses, so local setups are unaffected |

The policy allows no inline scripts or styles, so the frontend must not add any. That's why the theme script lives in its own file.

### Preload links

HTML responses carry a `Link` header listing the page's same-origin stylesheets and scripts as `rel=preload`, and its `<link rel="preconnect">` origins, read from `index.html` at startup. Cloudflare's [Early Hints](https://developers.cloudflare.com/cache/advanced-configuration/early-hints/) remembers it and sends it as a `103` response at the edge, so the browser fetches those files while the page is still on its way from the server. A `crossorigin` attribute on the tag carries over, so the preload matches the real request. Vite's hashed file names change with each build, which is why the header is read from the built file rather than written by hand.

## Serving the website

With `SITE_HOST` and `SITE_DIR` set, the server also serves a static website, such as the project's `site/`, by the request's host name:

```bash
SITE_HOST=site.localhost SITE_DIR=site FRONTEND_DIR=frontend/dist cargo run -p uma-stable-match-server
```

Then open <http://site.localhost:8080> for the website and <http://localhost:8080> for the app. Their links to each other follow these local addresses rather than going to the live sites.

| Request | Response |
|---|---|
| For `SITE_HOST` | A file from `SITE_DIR`, or `404`. No API except `GET /api/v1/features`, and no page fallback |
| For `www.` plus `SITE_HOST` | `308` to `https://` plus `SITE_HOST`, keeping the path and query |
| For any other host, or without one | The API and frontend, as above |

On the website, files under `/images/` are cached for a day and everything else gets `Cache-Control: no-cache`. Each HTML page gets its own [preload links](#preload-links), read from that file at startup. Responses carry the same [security headers](#security-headers) as the app, with a different `Content-Security-Policy`:

- styles also from `https://fonts.googleapis.com`, and fonts only from `https://fonts.gstatic.com`
- the inline `<script>` and `<style>` elements in `index.html`, allowed by their SHA-256 hashes, which the server works out at startup, so editing them needs no other change
- scripts from `https://static.cloudflareinsights.com` and requests to `https://cloudflareinsights.com`, for the Web Analytics beacon Cloudflare adds to proxied pages, whatever `WEB_ANALYTICS_TOKEN` is
- no Turnstile or StrawPoll

The website's stylesheet and scripts are separate files (`style.css`, `theme-init.js` and `site.js`), so its other pages, such as `privacy/index.html`, need no inline elements. Inline event handlers (`onclick=`) and `style=` attributes stay blocked, and so do inline elements in other HTML files.

### Request timeout

A request still running after 30 seconds is cut off with `504 {"error":"the request took too long; try again"}`, so slow or held-open requests can't pile up. 30 seconds is the longest `Retry-After` pause a visitor's request waits out; the web page gives up after 15 seconds on its own.

## Endpoints

All endpoints are under `/api/v1`.

| Method | Path | Response |
|---|---|---|
| `GET` | `/api/v1/health` | `200 {"status":"ok"}` |
| `GET` | `/api/v1/features` | `200 {"japanese":false,"applications":false,"web_analytics":null}`: the features that are switched on, and the Web Analytics token if set |
| `GET` | `/api/v1/recommendations` | Ranked clubs for a trainer or a pace, below |
| `GET` | `/api/v1/clubs/{id}` | A loaded club's members, and where a trainer would sit among them; see [Club page](#club-page) |
| `GET` | `/api/v1/clubs/{id}/compare` | The same with up to 5 trainers, each placed on their own; see [Comparing trainers](#comparing-trainers) |

There's no public status endpoint. The page takes the data's age from each search's `updated_at`, and the full scan state is served privately at [`/status`](#status), next to the metrics.

### Recommendations

`GET /api/v1/recommendations` scores the cached clubs nearest your pace with [`uma-stable-match-scoring`](../scoring/README.md) and returns them best first.

| Parameter | Required | Default | Meaning |
|---|---|---|---|
| `trainer_id` | One of these two | | Your trainer ID. The server works out your pace from your own fan data this month |
| `pace` | One of these two | | Your daily fan gain, such as `7600000` |
| `balance` | No | `false` | `true` turns on balance scoring at weight 0.5 |
| `balance_weight` | No | | Balance strength, from 0 to 1. Setting it turns balance scoring on |
| `include_closed` | No | `false` | `true` to include clubs that aren't accepting members. Ignored with `join_style` |
| `join_style` | No | | Comma-separated join styles to include, from `open`, `approval` and `closed`. Without it, open and approval clubs are included, and clubs whose join style is unknown too |
| `playstyle` | No | | Comma-separated playstyle codes to include, from 1 to 31, such as `2,12`. Without it, every playstyle is included |
| `has_discord` | No | `false` | `true` to include only clubs whose description [mentions Discord](#discord) |
| `quick_apply` | No | `false` | `true` to include only clubs people can [apply to through Discord](#discord-applications), the ones marked `applications`. Needs Discord applications to be set up; without them no club matches |
| `include_full` | No | `false` | `true` to include clubs with no open spot |
| `limit` | No | `50` | Most clubs to return |

`balance=false` together with `balance_weight` is rejected, because the request contradicts itself.

#### Choosing clubs

1. Check the pace and balance weight. An invalid request fails before anything is fetched.
2. Shortlist the `SHORTLIST_SIZE` clubs whose estimated median is nearest `0.85 ×` your pace. Closed clubs are left out unless `include_closed=true` or `join_style` includes `closed`, and full clubs unless `include_full=true`. With `join_style` or `playstyle`, only clubs with one of those join styles or playstyles are shortlisted, so the shortlist is the nearest matching clubs rather than a filtered nearest 120.
3. Take the clubs nearest your pace, twice `SHORTLIST_SIZE` of them, the shortlist first. Read their member data from memory, then the rest from Redis in one `MGET`, keeping those not yet due for a refresh in memory. Then fetch up to `REQUEST_FETCH_BUDGET` of the shortlisted clubs still missing from uma.moe in the interactive lane, nearest first. Requests that need the same club share one fetch. The clubs past the shortlist are only scored if they're already stored.
4. Queue the other uncached shortlisted clubs, and any that failed, for background loading.

A [serve-only instance](#serve-only-instances) reads every club in Redis in step 3, due or not, and skips the fetch and step 4.
5. Score the loaded clubs. Without `include_full=true`, full clubs are dropped first, judged by the pool's latest list data rather than their cached details, which can be a day old.

Only these clubs are copied and scored, so a search costs the same however large the pool is. Clubs further from your pace rarely fit well: on three synthetic pools of 3,000 clubs with exact medians, the normal case once the refresher has loaded them, the top 10 matches scoring every club (mean recall 1.0, or 0.9975 with closed clubs). A large real pool packs many clubs near the same pace, so it needs a larger shortlist. On about 14,000 real clubs (ranks 1 to 15,000) with exact medians, across 40 paces from 0.05M to 6M a day, a shortlist of 120 gives a mean recall of 0.87 (0.84 with balance), and one of 480 gives 0.98 (0.99). The public instance sets `SHORTLIST_SIZE` to 480 in `fly.toml`. `coverage` says how complete a response is.

#### Looking up a trainer

With `trainer_id`, the server finds the trainer's club and their snapshot in it (the latest month if there's more than one), then calculates their pace with `daily_pace`, which needs at least 3 days of data and a gain above zero:

1. **Their club, from monthly rankings.** `rankings_monthly` gives the club the trainer is in for the month, matching the exact trainer ID. uma.moe's own trainer lookup returns a trainer's oldest club once they've changed clubs, so it isn't used first.
2. **Their fans, from that club.** The club comes through the detail cache (memory, then Redis, then uma.moe), so a club already loaded costs no extra call.
3. **Fallback.** With no rankings row, no club, a club that doesn't list them, or a failed rankings or club request, the server uses uma.moe's trainer lookup (`CircleRequest::by_viewer_id`) instead.

#### Blended trainer pace

With fewer than `TRAINER_BLEND_DAYS` (10) days of data this month, `PaceLookup::blended` combines this month's pace with last month's, using the scoring crate's `blended_pace` with `k` = `TRAINER_PRIOR_K` (4):

```text
Z    = gains this month ÷ (gains this month + 4)
pace = Z × this month's pace + (1 − Z) × last month's pace
```

- **Last month's pace** comes from last month's rankings and data, the same way, or the 7-day gain ÷ 7 from `rankings_gains` if that month has too little data. It's cached per month.
- **Clear changes.** With 3 or more days of data, last month's pace is left out when this month's is more than `MAX_PRIOR_RATIO` (2) times higher or lower, so a trainer who sped up isn't held back.
- **Missing months.** With no data this month, the 2nd and 3rd use last month's pace alone, and later days return "not found". With no pace last month, or a failed lookup, this month's is used alone if it has 3 days of data.
- **Why.** A backtest on real trainers found a pace from 2 or 3 daily gains has a median error of about 31%, against about 22% for the blend. The [scoring crate's README](../scoring/README.md#blended-pace) has the formula.

- **Profile fallback.** A trainer the rankings and club lookups miss (no club, or no gains yet this month) is looked up by their uma.moe profile: their current club's data if it has them, otherwise the pace of their latest finished month (`avg_daily`), with no club. A profile with no club and no month history is "no fan data", and a latest month without gains is "not enough data". Only a trainer uma.moe has no profile for is "not found", and an ID that isn't 9 to 12 digits is invalid.
- **Failed club loads.** If a club the lookup tries fails to load, the lookup carries on. If it then finds nothing, it returns the upstream error rather than "not found" or "no fan data", since the club may have held the trainer.
- **Cached for `TRAINER_CACHE_MINUTES`** (10 by default). A found pace, and a "not found", "no fan data" or "not enough data" answer, is reused for that long, so repeat requests don't call uma.moe again. Failed uma.moe requests aren't cached.
- **IDs stay out of logs.** Trainer IDs never appear in log messages or error responses, only in the response to the trainer's own request. Failed lookups log only the HTTP status.
- **No lookup without results.** Before the first scan has listed the clubs, the endpoint returns `503` without contacting uma.moe.

#### The trainer's own club

The lookup also notes the club it found the trainer in. That club is left out of `clubs` and returned as `your_club`, scored as if the trainer were joining it:

- **Without their own row.** The trainer's snapshot is removed and the club counts as one member smaller, so `your_place` and `club_size` match a newcomer at their pace. `member_count` and `open_spots` still show the real club.
- **Closed and full clubs count,** since the trainer is already in it. Its details come through the detail cache like any other club's.
- **`result_rank`** is where it would sit among the scored clubs, from 1. Above `limit`, it's below the returned clubs.

`your_club` is `null` for `pace` requests, when no club was found, when the club fails to load, or when it can't be scored, for example with fewer than 8 rankable members. A failed load is logged but never fails the search.

#### Response

Clubs with fewer than 8 rankable members aren't returned, and with balance scoring on, neither are clubs whose balance can't be measured.

```json
{
  "trainer": { "trainer_id": 123456789012, "pace_per_day": 7600000.0 },
  "options": { "balance_weight": 0.5, "include_closed": false, "include_full": false, "join_styles": null, "playstyles": null, "has_discord": false, "quick_apply": false, "limit": 50 },
  "updated_at": "2026-03-18T09:00:00Z",
  "month": "2026-03",
  "coverage": { "considered": 4980, "shortlisted": 120, "scored": 240, "pending": 0 },
  "total": 236,
  "clubs": [
    {
      "circle_id": 1,
      "name": "Example Club",
      "url": "https://uma.moe/circles/1",
      "tier": "A+",
      "join_style": "open",
      "policy": 2,
      "member_count": 25,
      "open_spots": 5,
      "monthly_rank": 120,
      "last_month_rank": 150,
      "comment": "Made-up description",
    "has_discord": false,
      "has_discord": false,
      "your_place": 9,
      "club_size": 26,
      "ranked_members": 24,
      "median_per_day": 6400000.0,
      "fit": 0.0562,
      "score": 0.1062,
      "balance": {
        "score": 90,
        "gini": 0.12,
        "passengers": 1,
        "counted": 24,
        "bottom_quarter_per_day": 3100000.0,
        "top3_share": 0.21
      }
    }
  ],
  "your_club": {
    "circle_id": 2,
    "name": "Home Club",
    "url": "https://uma.moe/circles/2",
    "tier": "S",
    "join_style": "closed",
    "policy": 2,
    "member_count": 30,
    "open_spots": 0,
    "monthly_rank": 40,
    "last_month_rank": 38,
    "comment": "Made-up description",
    "your_place": 24,
    "club_size": 30,
    "ranked_members": 29,
    "median_per_day": 11200000.0,
    "fit": 0.4321,
    "score": 0.4821,
    "balance": null,
    "result_rank": 37
  }
}
```

| Field | Meaning |
|---|---|
| `trainer.trainer_id` | The trainer ID you asked about, or `null` when you gave a `pace` |
| `trainer.pace_per_day` | The pace used: yours from uma.moe, or the `pace` you gave |
| `options` | The settings used, after defaults: `balance_weight` is `null` when balance scoring is off. `include_closed` says whether closed clubs could be included. `join_styles` and `playstyles` list the filters, or are `null` without them, `has_discord` says whether only Discord clubs were searched, and `quick_apply` whether only clubs taking applications through Discord were |
| `updated_at` | When the clubs were scanned. Before the first scan finishes, when its club list was fetched |
| `month` | Game month of the club data, `YYYY-MM` |
| `coverage.considered` | Clubs in the pool that your options allow. Each was compared with your pace by its estimate |
| `coverage.shortlisted` | Clubs on the shortlist for your pace |
| `coverage.scored` | Clubs with member data that were scored, at most twice the shortlist |
| `coverage.pending` | Shortlisted clubs still loading in the background. Above 0, searching again shortly can give more results |
| `total` | How many clubs were scored, before `limit` |
| `clubs` | Up to `limit` clubs, best first. The trainer's own club is never one of them |
| `your_club` | With `trainer_id`, the trainer's [own club](#the-trainers-own-club) with the same fields as `clubs`, plus `result_rank`. Otherwise `null` |

- `join_style` is `open`, `approval`, `closed` or `null`. It's `null` when the style is unknown, including any new style the server doesn't recognise yet.
- `tier` runs from `D` to `SS`, or is `null` when unknown.
- `policy` is uma.moe's playstyle code.
- `has_discord` says whether the club's description [mentions Discord](#discord).
- `applications` is `"discord"` when people can apply to the club through Discord, and is left out otherwise. The club must be linked to a Discord server, open to applications, joinable (not closed or full) and without a setup problem. It's on clubs in recommendations and on the club page, and only when [Discord applications](#discord-applications) are set up. If the links in Redis can't be read, no club is marked.
- `balance` is `null` unless balance scoring is on.
- Lower `fit` and `score` are better.

The [scoring README](../scoring/README.md) explains every value.

#### Discord

`mentions_discord` treats a club as having a Discord when its description contains "discord", case-insensitively, or `dsc.gg/`. That covers invite links (`discord.gg/…`, `discord.com/invite/…`, `discordapp.com/invite/…`) and plain mentions such as "join our Discord, DM the leader". It's a best guess: clubs that only share their link in game are missed, invite links may have expired, and a description saying "no Discord" still counts. Pool entries keep the result from the listed description, for `has_discord=true`, and each returned club reports it as `has_discord`.

#### Errors

Errors come back as `{"error": "..."}`. Errors about the trainer lookup also have a `code` that stays the same when the message changes, so clients can switch on it:

| Code | Status | When |
|---|---|---|
| `invalid_trainer_id` | `400` | `trainer_id` doesn't have 9 to 12 digits |
| `trainer_unknown` | `404` | uma.moe has no profile for the trainer |
| `no_fan_data` | `422` | uma.moe has the trainer's profile but no club or fan history for them yet, as for a new account |
| `not_enough_data` | `422` | The trainer has too little fan data this month to work out a pace |
| `upstream` | `502` | uma.moe couldn't be reached, or a club the lookup needed failed to load |

All errors:

| Status | When |
|---|---|
| `400` | Any of these:<br>• the query string can't be read, for example because a parameter is repeated<br>• neither or both of `trainer_id` and `pace` are given<br>• `trainer_id` isn't a trainer ID (`invalid_trainer_id` when it's a number of the wrong length)<br>• `pace` isn't a number above zero<br>• `balance_weight` isn't a number from 0 to 1<br>• `balance=false` is given with `balance_weight`<br>• `balance`, `include_closed`, `include_full`, `has_discord` or `quick_apply` isn't `true` or `false`<br>• `join_style` names something other than `open`, `approval` and `closed`<br>• `playstyle` isn't a list of codes from 1 to 31<br>• `limit` isn't a positive whole number |
| `401` | The [human check](#human-check) is on and the token, in the `Authorization: Bearer` header or the cookie, is missing, invalid or expired |
| `404` | `trainer_unknown` |
| `422` | `no_fan_data` or `not_enough_data` |
| `502` | `upstream` |
| `429` | Too many requests from this visitor. The `Retry-After` header says how many seconds to wait |
| `503` | The first scan hasn't listed the clubs yet. Try again shortly |
| `504` | The request took longer than 30 seconds. See [Request timeout](#request-timeout) |

### Club page

`GET /api/v1/clubs/{id}` returns one club's current members for the web app's club page. It only serves clubs already loaded, in memory or in Redis, and never fetches this month's details. A club that isn't loaded is `404`; it's usually loaded once a search has scored it. Early in the month it may fetch the club's previous month; see `previous` below.

| Parameter | Required | Description |
|---|---|---|
| `trainer_id` | no | A trainer to place among the members. Looked up like a [trainer search](#looking-up-a-trainer), sharing its cache and limits |

```json
{
  "club": { "circle_id": 100000001, "name": "Example Club", "url": "https://uma.moe/circles/100000001", "tier": "A+", "join_style": "approval", "policy": 2, "member_count": 29, "open_spots": 1, "monthly_rank": 111, "last_month_rank": 127, "comment": "Example description", "has_discord": false },
  "month": "2026-03",
  "updated_at": "2026-03-19T15:00:00Z",
  "median_per_day": 5650000.0,
  "members": [
    { "name": "Example Trainer", "pace_per_day": 9120000.0, "daily_fans": [100000000, 109120000, 0] }
  ],
  "trainer": { "trainer_id": 123456789012, "pace_per_day": 7600000.0, "daily_fans": [90000000, 97600000, 0], "in_club": false, "your_place": 12, "club_size": 30 },
  "previous": null
}
```

- `club` has the same fields as a recommendation's club details.
- `month` is the game month of the members' data, and `updated_at` when uma.moe last updated the club, if known.
- `members` are the [current members](../scoring/README.md#current-members), fastest first. `name` is the trainer's name from uma.moe, or `null` if it has none. `pace_per_day` uses the same [blended pace](#blended-club-medians) as searches, so it matches `median_per_day` and the search results; it's `null` for members too new to rank, who come last. `daily_fans` is each day's cumulative fan count, with `0` for days without data.
- `previous` is the club's previous month while this month has fewer than 4 days of data, the fewest the page's daily chart needs once it leaves out the day under way, so the page can chart last month instead; otherwise `null`. It holds the `month` (`YYYY-MM`), `members`, lined up with the page's `members`, with each one's daily fans last month or `null` for members who weren't in the club, and the trainer's daily fans last month as `trainer`, or `null`.
  - The previous month is fetched from uma.moe the first time a club's page asks for it, in the interactive lane, and kept in memory for 10 minutes (`PREVIOUS_MONTH_TTL`), not in Redis. Concurrent requests for one club share the fetch.
  - Only loaded clubs get it. Each fetch that isn't kept yet counts against the visitor's [trainer lookup limit](#rate-limits). Over the limit, or if the fetch fails, `previous` is `null`, and a later request tries again.
- `trainer` is `null` without `trainer_id`. As with [the trainer's own club](#the-trainers-own-club), their own row is left out of `members` and the club counts one member smaller, and `in_club` says they're a member. `daily_fans` is `null` when their pace came from the 7-day gain, and `your_place` and `club_size` are `null` when the club has fewer than 8 rankable members.

The [human check](#human-check) and [rate limits](#rate-limits) apply as for recommendations. Errors are the same as [recommendations' errors](#errors) for a trainer, plus `400` when the club ID isn't a number, and `404` with `"club not loaded yet; try again later"`.

#### Comparing trainers

`GET /api/v1/clubs/{id}/compare?trainer_ids=a,b,c` is the club page for a leader comparing applicants: the same club, `month`, `updated_at`, `median_per_day` and `members` as above, with 1 to 5 trainers placed among the members.

- `trainer_ids` is required: 1 to 5 comma-separated trainer IDs. Repeats are dropped, and the order is kept. Anything else, including more than 5, is `400`.
- `trainers` replaces `trainer`: one entry per ID, in order, each with the fields of `trainer` above. Each trainer is placed among the members on their own, as if they were the only one joining, so adding a trainer never changes another's place. A trainer already in the club has their own row left out, and so does any other asked-for trainer who is a member.
- `previous` has `trainers`, a list in the same order as `trainers`, in place of `trainer`.
- Every trainer that isn't cached counts against the visitor's [trainer lookup limit](#rate-limits), all before the first fetch, so a visitor who would go over gets `429` and nothing is fetched.
- Nothing limits the club's size: the response is the same whether or not the club has room.
- The route is as open as `/api/v1/clubs/{id}`. The web app's page for it is only for the club's leader.

### Rate limits

`/api/v1/recommendations`, `/api/v1/clubs/{id}`, `/api/v1/clubs/{id}/compare` and the [Discord routes](#discord-applications) are limited per visitor. Health and Discord's interactions and webhook events endpoints, which Discord signs, aren't limited.

- **All requests:** `RATE_LIMIT_PER_MINUTE` (30 by default).
- **Trainer lookups:** `TRAINER_LOOKUPS_PER_MINUTE` (10 by default). This only counts `trainer_id` requests that need a call to uma.moe, and club pages that fetch a club's [previous month](#club-page). Cached trainers and `pace` requests don't use it, so a public instance can't be used to flood uma.moe.
- **Discord routes:** `DISCORD_REQUESTS_PER_MINUTE` (30 by default), for the sign-in, settings, trainer-link and application routes.
- **Trips to Discord:** `DISCORD_SIGN_INS_PER_HOUR` (10 by default), shared by the sign-in callback, `GET /api/v1/discord/apply` and `GET /api/v1/discord/opt-in` instead of the per-minute limit. Signing in uses one; applying while signed out uses four, two to sign in and two to apply.

Each limit allows a burst of its full size, then frees one request every 60 ÷ limit seconds (60 ÷ limit minutes for the hourly one). With the defaults, that's one request every 2 seconds, one trainer lookup every 6 seconds and one trip to Discord every 6 minutes. Over the limit, the response is `429` with `Retry-After` and an error such as `"too many requests; try again in 2 seconds"`. A page load to the Discord routes, one that accepts `text/html`, goes to `/applications?error=rate_limited` instead.

`limit_discord(routes, limits)` puts the Discord routes behind these limits; set them with `RateLimits::with_discord`.

Visitors are identified by IP address:

- **IPv6 addresses** are grouped by their first 64 bits, the usual size of one home network.
- **IPv4-mapped IPv6 addresses** count as IPv4.
- **Behind a reverse proxy**, every request comes from the proxy's address. Set `TRUST_FORWARDED_FOR=true` and the server uses the right-most `X-Forwarded-For` address, the one your proxy added. Anything a client writes further left is ignored. Don't turn it on without a proxy, or clients can pick their own address.

IP addresses are kept in memory only while they're being limited, and they're never logged.

### Human check

With `TURNSTILE_SITE_KEY`, `TURNSTILE_SECRET_KEY` and `TOKEN_SIGNING_KEY` set, a visitor trades a [Cloudflare Turnstile](https://developers.cloudflare.com/turnstile/) response for a short-lived token. Unset, the endpoint answers `404`, so local development and self-hosting need nothing.

When it's on, `/api/v1/recommendations` and `/api/v1/clubs/{id}` need the token, in an `Authorization: Bearer <token>` header or the `usm_human` cookie, and answer `401` without a valid, unexpired one. Health, `/status` and the frontend's files stay open. A request is rate limited before its token is checked.

`GET /api/v1/challenge` returns `{"site_key": "..."}` for the web app, or `404` when the check is off, which tells the app no token is needed.

`POST /api/v1/challenge` takes `{"response": "<Turnstile response>"}` and shares the [request limit](#rate-limits).

| Status | Meaning |
|---|---|
| `200` | `{"token": "...", "expires_in": 600}`, with the same token set as a [cookie](#token-cookie). The token is the expiry time and an HMAC-SHA256 tag keyed by `TOKEN_SIGNING_KEY`, and holds nothing about the visitor |
| `400` | `response` is empty or over 2,048 bytes |
| `403` | Turnstile rejected the response |
| `404` | The human check is off |
| `502` | Cloudflare didn't answer within 5 seconds, or answered with an error |

Only the response and the secret key go to Cloudflare, not the visitor's address. The metric `human_checks_total` counts `passed`, `failed` and `unavailable` challenges, and `token_missing` for requests turned away without a valid token.

#### Token cookie

A passed challenge also answers with `Set-Cookie: usm_human=<token>; Max-Age=600; Path=/api; HttpOnly; Secure; SameSite=Strict`, so one check covers every page and tab until the token expires:

- **`Path=/api`**: the browser sends it to the API only, not with the frontend's files.
- **`HttpOnly`**: the page's scripts can't read it.
- **`SameSite=Strict`**: other sites can't send it. The API it opens only answers `GET`, so it needs no other cross-site protection.
- **`Secure`**: sent over HTTPS only. Chrome and Firefox also send it to `http://localhost`, but no browser sends it to a plain-HTTP LAN address; there, the bearer token still works.

A browser may send more than one `usm_human` cookie; any valid one is enough.

#### Turning it on at Fly.io

Create a Turnstile widget in Cloudflare's dashboard for `app.umastable.com`. Cloudflare gives you a site key, which is public, and a secret key. A free account is enough, and the domain doesn't have to use Cloudflare's DNS.

Deploy the version of the web app that runs the challenge first. Then set all three, which restarts the machine:

```bash
fly secrets set TURNSTILE_SITE_KEY=<site key> TURNSTILE_SECRET_KEY=<secret key> TOKEN_SIGNING_KEY=$(openssl rand -hex 32)
```

Setting them before that version is live makes every search fail with `401`. To turn the check off, unset them with `fly secrets unset TURNSTILE_SITE_KEY TURNSTILE_SECRET_KEY TOKEN_SIGNING_KEY`. With more than one instance, give each the same `TOKEN_SIGNING_KEY`. The content security policy already allows Turnstile's script and frame, and nothing else from Cloudflare.

## Discord applications

Club applications go through Discord: the server answers Discord's interactions endpoint, offers Sign in with Discord, lets a club opt in, lets a player link a trainer ID to their Discord ID, and lets a linked player apply to a club that opted in. With `DISCORD_APP_ID`, `DISCORD_PUBLIC_KEY`, `DISCORD_BOT_TOKEN`, `DISCORD_CLIENT_SECRET`, `TOKEN_SIGNING_KEY` and `PUBLIC_URL` set, it serves `POST /discord/interactions` and the [sign-in routes](../discord/README.md#sign-in-with-discord) from the [`uma-stable-match-discord`](../discord/README.md) crate, behind the same security headers, time limit and panic handling as the API. Unset, the path isn't served and nothing else changes.

Discord's data is kept in Redis, so these settings need `REDIS_URL`: which club is linked to which Discord server (`discord:club:{id}` and `discord:guild:{id}`), without a TTL so eviction never removes it. The server finds a club's description through its club details cache, and a trainer's profile comment through its source.

To set it up:

1. Create an application in the [Discord Developer Portal](https://discord.com/developers/applications). Copy its application ID and public key from **General Information**, and its client secret from **OAuth2**. Under **Bot**, reset and copy the token.
2. Set the variables, with `PUBLIC_URL` the site's address (`https://app.example.com`, no path) and `TOKEN_SIGNING_KEY` from `openssl rand -hex 32`. At Fly.io, set them as secrets: `fly secrets set DISCORD_APP_ID=… DISCORD_PUBLIC_KEY=… DISCORD_BOT_TOKEN=… DISCORD_CLIENT_SECRET=… TOKEN_SIGNING_KEY=… PUBLIC_URL=…`.
3. Once the server is running with them, set **Interactions Endpoint URL** in **General Information** to `https://<your host>/discord/interactions`. Discord checks it with a signed PING and a badly signed request before saving; the server must answer the first and reject the second.
4. Under **OAuth2** → **Redirects**, add `<PUBLIC_URL>/api/v1/auth/discord/callback`. Sign-in fails until it's listed exactly.
5. Under **Webhooks**, set the endpoint to `https://<your host>/discord/webhook-events`, turn on **Events** and pick **Application Deauthorized**. Someone who removes the app from their Discord account is then signed out here on every device. Without it, their sessions last until they expire.

The bot never needs privileged gateway intents; the server holds one gateway connection, with no intents, only so the bot shows as online. Sign-in is `GET /api/v1/auth/discord/login`, which sends the visitor to Discord and back to the callback; a signed 12-hour cookie then identifies the person to `GET /api/v1/auth/session`, `POST /api/v1/auth/sign-out` ends it, and `DELETE /api/v1/auth/account` deletes their trainer links and ends all their sessions. Both are kept in Redis, so a copy of the cookie stops working too. Discord's access token is dropped after one call, and nothing from Discord is logged.

**Opting a club in.** A signed-in leader opens `GET /api/v1/discord/opt-in?club=<club ID>`. The server reads the club fresh from uma.moe (`GET /api/v4/circles`, through the source) and checks that its leader is the trainer the person linked. It then resolves the invites in the club's description and sends the leader to add the bot to that server. The club is linked only if Discord says the bot went to that same server, the person manages it and still leads the club; otherwise the bot leaves, unless another club uses the server. The bot asks for View Channels, Manage Channels, Manage Roles, Send Messages, Embed Links, Read Message History and Create Instant Invite. See [Opting a club in](../discord/README.md#opting-a-club-in) for the checks and responses.

**Bot permissions.** The add-bot link asks for these, as one permissions number (`BOT_PERMISSIONS`): View Channels and Manage Channels, to create the club's channels; Manage Roles, to give them permission overrides for members and leaders; Send Messages, Embed Links and Read Message History, to post and edit the application buttons; and Create Instant Invite, which `guilds.join` needs to add applicants. Manage Roles is the one to drop if channel overrides turn out not to need it.

**Leader access.** Only a club's leader in the game reads and changes its settings (`GET` and `PATCH /api/v1/discord/clubs/<club ID>/settings`: the ticket category, auto-join, on by default, and open or paused, open by default) or unlinks it (`DELETE /api/v1/discord/clubs/<club ID>`, after which the bot leaves when no club is left on the server). Each call reads the club fresh from uma.moe and checks its leader is the person's linked trainer, so handing the club over moves access at once. `GET /api/v1/discord/my-club` gives the person's linked trainer, its club and whether it leads it. See [Leader access](../discord/README.md#leader-access) and [Club settings](../discord/README.md#club-settings).

**Linking a trainer.** A signed-in player proves they own a trainer ID by putting a key from `POST /api/v1/discord/trainers/<trainer ID>/verification` in their in-game profile comment, then checking with `POST …/link`. The server reads the comment fresh from uma.moe (`GET /api/v4/user/profile/<trainer ID>`, through the source) and links the ID to their Discord ID if the key is there. Redis keeps only a hash of the Discord ID, keyed with `REDIS_KEY_SECRET`, and the links stay until the player unlinks. A player links one trainer ID at a time. With the `fixture_server` example, the mock Discord's control route sets the comment; see [Fixture clubs](#fixture-clubs). See [Linking a trainer](../discord/README.md#linking-a-trainer) for the routes, limits and keys.

**Applying.** A club that opted in gets a Quick Apply button, which goes to `GET /api/v1/discord/apply?club=<club ID>`. The player signs in with Discord, allows it to add them to the club's server, and the server then opens a private ticket channel there for the player and the club's leader, with their trainer's profile link, pace, fans this month, and all-time fans (total, averages, rank), and Accept and Decline buttons. Pace and fans come from the same lookups as the search (through the source); the all-time numbers come from the profile's `fan_history.alltime`, which is already fetched for the applicant's name. A player has one pending application per club and can send five a day. Applications are kept in Redis until a calendar month after they're sent. `GET /api/v1/discord/applications` and `GET /api/v1/discord/clubs/<club ID>/applications` list them for the player and the club's leader. See [Applying to a club](../discord/README.md#applying-to-a-club).

**Trying it locally.** With Discord set up and `PUBLIC_URL=http://localhost:<port>`, set `DISCORD_DEV_GUILD` to the ID of a server the bot is in. Every club then shows Quick Apply, and every ticket opens in that server, in no category and with no leader added, so whoever has Manage Server there answers it. The server refuses to start with it on any other `PUBLIC_URL`.

Calls to Discord are counted in `discord_requests_total`, by status, and sign-ins in `discord_sign_ins_total`; see the crate's [rate limits](../discord/README.md#rate-limits).

## Logs

Logs go to stdout. With `LOG_FORMAT=json`, each line is a JSON object with the timestamp, level, message, module (`target`) and the source file and line that logged it (`filename`, `line_number`), plus the event's own fields, such as `circle_id` and `error`:

```json
{"timestamp":"2026-10-01T09:00:00.000000Z","level":"WARN","message":"club refresh failed; retrying later","circle_id":900000101,"origin":"network","error":"request to uma.moe timed out","target":"uma_stable_match_server::refresher","filename":"backend/server/src/refresher.rs","line_number":348}
```

### Searches

Each search logs one `search` line, so it can be found and rerun. It holds the `query` string, `status`, the `trainer_id` for a trainer search, `pace_per_day`, `month`, the `coverage` counts (`considered`, `shortlisted`, `scored`, `pending`), `total`, the top ten `top_clubs`, and `duration_ms`. It also says how deep into the rankings the search went:

| Field | Meaning |
|---|---|
| `shortlist_rank` | The worst monthly rank among the shortlisted clubs |
| `pick_rank` | The worst monthly rank among the top ten picks with an open spot |
| `pool_bottom` | Whether the shortlist included the slowest club in the pool that the search's options allow. Searches that do want slower clubs than the scan window has |

A search that fails logs `search failed` with the `query`, `status`, `error` and `duration_ms`: a warning for a server error, otherwise at info level.

### Errors and stack traces

Error lines carry an `origin`: `umamoe` for an error status, rate limit or unexpected response from uma.moe, `network` when no response came back, and `server` for a problem on our side.

- **Failed uma.moe requests.** Each call that fails, after any retries, logs one `uma.moe request failed` warning with the `endpoint`, `lane`, `origin`, HTTP `status`, uma.moe's own message (`umamoe_error`), the number of `attempts`, the `error` and its `cause`, and a `backtrace` showing which code made the call. A 404 isn't logged: it means the club or trainer doesn't exist. The backtrace is only captured with `RUST_LIB_BACKTRACE=1`, which `fly.toml` sets; without it the field reads `disabled backtrace`.
- **Panics.** A panic logs one `panicked` error with the `panic` message, its `location` and a full `backtrace`, and the request gets `500 {"error":"internal error"}`.
- **Line numbers.** Release builds keep line tables (`debug = "line-tables-only"` in the workspace `Cargo.toml`), so backtraces show files and lines.

A log search service can then filter by those fields. The server also sends its logs to Sentry itself when `SENTRY_DSN` is set (see [Sentry](#sentry)), so no log shipper is needed.

### Sentry

Set `SENTRY_DSN` to send errors (as issues), info, warning and error log lines (as Sentry Logs) and traces to [Sentry](https://sentry.io). `SENTRY_ENVIRONMENT` and `SENTRY_RELEASE` tag them, as does `FLY_APP_NAME` (as `fly.app`), which Fly.io sets, and `SENTRY_TRACES_SAMPLE_RATE` (default `0.1`) sets the share of requests traced. Unset, nothing is sent. No personal data is attached; keep `RUST_LOG` at `info` as above.

At `info`, logs hold no trainer IDs or IP addresses. Keep `RUST_LOG` at `info` when logs leave the server.

## Metrics

With `METRICS_ADDR` set, the server records metrics and serves them in the Prometheus text format at `GET /metrics`, on that address only. The app's port never serves them. Unset, nothing is recorded.

Keep the address private: `127.0.0.1:<port>` on its own. With Docker Compose, set `METRICS_PORT` in `.env` instead: the container listens on `0.0.0.0:9464` and Compose publishes it to `127.0.0.1:<METRICS_PORT>` only. On Fly.io, `fly.toml` uses `[::]:9464`, which only Fly's private network, its metrics scraper and `fly proxy` can reach. Labels never include trainer IDs or IP addresses. Routes are labelled by their pattern, such as `/api/v1/recommendations`; paths that match no route are labelled `/api (unknown)` or `frontend`.

| Metric | Type | Labels | Meaning |
|---|---|---|---|
| `http_requests_total` | counter | `route`, `method`, `status` | Requests answered, by HTTP status code |
| `http_request_duration_seconds` | histogram | `route`, `method` | Time to answer a request |
| `search_shortlist_worst_rank` | histogram | | Per search, the worst monthly rank among the shortlisted clubs. Buckets from 1,000 to 65,000 |
| `search_pick_worst_rank` | histogram | | Per search, the worst monthly rank among the top ten picks with an open spot |
| `searches_total` | counter | | Successful searches since launch. It is read from Redis on each scrape, where the total never expires, so it survives restarts and is the same for every instance. Absent without Redis; see [Search total](#search-total) |
| `search_pool_bottom_total` | counter | | Searches whose shortlist reached the slowest club in the pool. Divided by `search_shortlist_worst_rank_count`, it's the share of searches the scan window was too short for |
| `human_checks_total` | counter | `result`: `passed`, `failed`, `unavailable` or `token_missing` | [Human check](#human-check) challenges, and requests turned away without a token |
| `rate_limited_total` | counter | `limit`: `requests` or `trainer_lookups` | Requests turned away by a [rate limit](#rate-limits) |
| `scan_phase` | gauge | | `0` idle or waiting for another instance's scan, `1` listing clubs, `2` loading club details |
| `scan_listed_clubs` | gauge | | Clubs in the rank window listed so far in this scan |
| `scan_clubs_to_load`, `scan_clubs_loaded`, `scan_clubs_failed` | gauge | | Progress of a scan's prefetch. The server's scans don't prefetch, as the refresher loads details |
| `scans_total` | counter | `source`: `alone`, `lead` or `published`; `result`: `ok` or `error` | Scans finished, whether run here or loaded from another instance |
| `scan_duration_seconds` | histogram | `source` | Time from a scan's start to its end. A resumed scan counts from its original start, before the restart |
| `scan_turns_total` | counter | `turn`: `alone`, `lead`, `wait`, `fresh` or `unavailable` | What the instance did when a scan was due; see [Shared scans](#shared-scans) and [Serve-only instances](#serve-only-instances) |
| `scan_last_success_timestamp_seconds` | gauge | | Unix time of the last successful scan |
| `pool_clubs`, `pool_exact_medians` | gauge | | Clubs in the pool, and how many have an exact median |
| `pool_calibration_factor`, `pool_calibration_samples` | gauge | | The mean-to-median factor and how many clubs it's based on |
| `umamoe_requests_total` | counter | `endpoint`, `lane`, `status` | uma.moe calls by HTTP status code, or `timeout`, `connect_error` or `transport_error`. Each retry counts as another call |
| `umamoe_request_duration_seconds` | histogram | `endpoint`, `lane` | uma.moe response time |
| `umamoe_queue_wait_seconds` | histogram | `lane` | Time waiting for the client's 500 ms spacing |
| `umamoe_allowed_rate` | gauge | | uma.moe calls per second currently allowed: 2 normally, lower while backing off after 429s |
| `club_detail_lookups_total` | counter | `source`: `memory`, `redis`, `umamoe`, `error` or `stale` | Where each club's details came from; `error` means the uma.moe fetch failed, and `stale` that a due copy from Redis was served instead |
| `pace_lookups_total` | counter | `source`: `memory`, `redis`, `umamoe` or `error` | Where each trainer's pace came from |
| `detail_cache_clubs` | gauge | | Clubs in this instance's detail cache |
| `detail_cache_bytes` | gauge | | Approximate bytes of club details in this instance's detail cache, up to `DETAIL_CACHE_MB` |
| `detail_queue_clubs` | gauge | | Clubs waiting for a background load |
| `refresh_scheduled_clubs` | gauge | | Joinable clubs on the refresh schedule |
| `refresh_loaded_clubs` | gauge | | Scheduled joinable clubs whose details are stored: in Redis with Redis, otherwise in memory. Divided by `refresh_scheduled_clubs`, it's how complete the stored data is |
| `refresh_due_clubs` | gauge | | Scheduled joinable clubs due for a refresh now |
| `refresh_overdue_seconds` | gauge | | How long the longest-waiting due joinable club has waited, `0` when none are due |
| `refresh_full_scheduled_clubs`, `refresh_full_loaded_clubs`, `refresh_full_due_clubs` | gauge | | The same counts for the [full-club schedule](#full-clubs) |
| `refresh_lower_scheduled_clubs`, `refresh_lower_loaded_clubs`, `refresh_lower_due_clubs` | gauge | | The same counts for the [lower-range schedule](#lower-range-clubs) |
| `redis_up` | gauge | | `1` while Redis answers, `0` after a failure. Absent without Redis |
| `redis_errors_total` | counter | `reason` | Failed or timed-out Redis operations, by the kind of failure |
| `redis_op_duration_seconds` | histogram | `op`: `get`, `mget`, `set`, `script`, `schedule`, `hgetall`, `incr` or `info` | Time per Redis operation, failures included |
| `redis_keys`, `redis_keys_expiring` | gauge | | Every key in Redis, and how many have a TTL |
| `redis_average_ttl_seconds` | gauge | | Redis's average TTL across the keys that have one |
| `redis_memory_used_bytes`, `redis_memory_max_bytes` | gauge | | Memory Redis uses, and its `maxmemory` limit (`0` for none) |
| `redis_expired_keys_total`, `redis_evicted_keys_total` | counter | | Keys that reached their TTL, and keys removed because Redis hit its memory limit |
| `redis_club_ttl_shortest_seconds`, `redis_club_ttl_average_seconds` | gauge | | Time to live of the scheduled clubs' details in Redis: the soonest to expire and the average. Details stay a day past their next refresh, so the soonest stays above a day while the refresher keeps up |
| `log_events_total` | counter | `level`: `warn` or `error`; `file`, `line` | Warnings and errors logged, by where in the code they were logged. Other libraries' lines have an empty `file` and `line` |

`scan_last_success_timestamp_seconds` and the `pool_*`, `detail_*` and `refresh_*` values are read from the server each time `/metrics` is requested. With Redis, the `refresh_*` and `redis_club_ttl_*` values come from one script over the shared schedule, so every instance reports the same, and the other `redis_*` gauges come from one `INFO` call; the detail cache settles its pending work first, so `detail_cache_clubs` is exact. An app that runs only the scans and refreshes, without `metrics_router`, sets the same scan, `detail_*`, `refresh_*` and `redis_club_ttl_*` values by calling `record_background` before rendering. Histograms use buckets from 1 ms to 1 hour. The `umamoe_*` metrics come from the uma.moe client; its [README](../umamoe-client/README.md#metrics) describes them in full.

### Search total

With Redis, each successful search adds one to the `usm:v1:searches` key. It has no TTL, and `volatile-lru` only evicts keys that expire. It is one integer updated in place. Searches that fail or are rejected aren't counted, and neither are those by [excluded trainers](#excluded-trainers).

To start the total at a number from before it existed, add it once with `INCRBY`, which stays correct even if searches have already counted. For Fly.io, open the proxy with `fly proxy 6379:6379 -a uma-stable-match-redis`, then in another terminal:

```bash
redis-cli -a "$REDIS_PASSWORD" INCRBY usm:v1:searches 1000
```

Replace `1000` with the number to add. Prometheus can give one close to the true count since launch: `sum(increase(http_requests_total{route="/api/v1/recommendations",status="200"}[30d]))`.

To watch these on a dashboard, [observability/README.md](../../observability/README.md) sets up Prometheus and Grafana locally, with ready-made dashboards.

### Excluded trainers

`METRICS_EXCLUDED_TRAINER_IDS` keeps searches such as the owner's own test searches out of the numbers, so they reflect visitors. A search or club page request with one of those trainer IDs is answered as usual, but:

- it doesn't add to the [search total](#search-total), so `searches_total` and the visitor stats leave it out
- it records no `pace_lookups_total`, `search_shortlist_worst_rank`, `search_pick_worst_rank` or `search_pool_bottom_total`

Everything else is unchanged. `http_requests_total` still counts the request, since it's recorded per route before the trainer is known, and logs and traces still show the search. Searches by daily pace can't be told apart, so they always count.

Keep the IDs out of the repository. On Fly.io, set them as a secret, which restarts the machine:

```bash
fly secrets set METRICS_EXCLUDED_TRAINER_IDS=<trainer ID>,<another trainer ID>
```

## Traces

With `OTEL_EXPORTER_OTLP_ENDPOINT` set, the server sends spans over OTLP/HTTP to `<endpoint>/v1/traces`, for a trace store such as Grafana Tempo. Unset, or with `OTEL_SDK_DISABLED=true`, nothing is recorded. The other standard `OTEL_*` settings work too, such as `OTEL_EXPORTER_OTLP_TRACES_ENDPOINT` for the full traces URL, `OTEL_TRACES_SAMPLER` and `OTEL_BSP_SCHEDULE_DELAY`.

Each request gets a `request` span named after its method and route pattern, such as `GET /api/v1/recommendations`, with `http.request.method`, `http.route` and `http.response.status_code`. Server errors mark the span as failed. Spans are sent in batches, and the last batch is sent on [shutdown](#shutdown).

A search adds a span for each step inside its `request` span:

| Span | Fields | Covers |
|---|---|---|
| `pace lookup` | `source`: `memory`, `redis`, `umamoe` or `error` | Finding a trainer's pace, for a trainer search |
| `load clubs` | `shortlisted`, `memory`, `redis`, `fetched`, `failed`, `pending` | Loading the clubs nearest the pace: how many came from each place, and how many shortlisted clubs are still loading |
| `shortlist` | | Picking the nearest clubs from the pool |
| `club details` | `circle_id`, `source`: `memory`, `redis`, `umamoe`, `stale` or `error` | Loading one club, such as a shortlisted club fetched while the visitor waits |
| `score` | `clubs` | Scoring the loaded clubs |
| `your club` | | Scoring the trainer's own club |
| `umamoe` | `endpoint`, `lane`, `attempts`, `http.response.status_code` | One uma.moe call, named like `GET /api/v4/circles`, including retries. Its `umamoe queue` and `umamoe backoff` children are the waits for the request spacing and between retries |
| `redis` | `db.operation.name`, `db.operation.batch.size` for `mget` | One Redis call, named like `redis mget` |

`club details`, `umamoe` and `redis` spans only join a trace that's under way, so the scanner, refresher and background loader don't start traces of their own.

Spans hold their own fields only. Log lines aren't attached to them, so trainer IDs and query strings stay out of traces, and spans never include IP addresses. See [observability/README.md](../../observability/README.md#traces) to view traces locally.

## Status

With `METRICS_ADDR` set, the metrics address also serves `GET /status`: the scan, the club pool, the caches and the refresh schedule, as JSON. Like `/metrics`, it's never on the app's port. Each request counts the refresh schedule in Redis, so keep the address private. On Fly.io, reach it through the private network:

```bash
fly proxy 9464 -a uma-stable-match
```

Then open <http://localhost:9464/status>.

`GET /status` looks like this:

```json
{
  "scanning": false,
  "scan": null,
  "last_scan": {
    "finished_at": "2026-03-18T09:00:00Z",
    "clubs": 152,
    "candidates": 152,
    "failed": 0,
    "month": "2026-03"
  },
  "last_error": null,
  "pool": { "clubs": 152, "exact_medians": 152, "calibration": { "factor": 0.86, "samples": 152 } },
  "details": { "cached": 152, "queued": 0 },
  "refresh": {
    "scheduled": 152,
    "loaded": 152,
    "due": 0,
    "oldest_due_at": null,
    "full": { "scheduled": 140, "loaded": 96, "due": 44 },
    "lower": { "scheduled": 310, "loaded": 120, "due": 190 }
  }
}
```

| Field | Meaning |
|---|---|
| `scanning` | Whether a scan is running. With Redis, also while waiting for another instance's scan |
| `scan` | The running scan's progress, or `null` when no scan is running. See below |
| `last_scan.clubs` | Clubs whose member data was already loaded when the scan finished listing |
| `last_scan.candidates` | Clubs in the pool after the scan's filters, full clubs included |
| `last_scan.month` | Game month of the listed data, `YYYY-MM` |
| `pool.clubs` | Clubs in the current pool |
| `pool.exact_medians` | Pool clubs whose exact median is known from loaded details |
| `pool.calibration` | The mean-to-median factor and how many clubs it's based on |
| `details.cached` | Clubs in the detail cache (approximate) |
| `details.queued` | Clubs waiting for a background load |
| `refresh.scheduled` | Joinable clubs on the [refresh](#refresher) schedule |
| `refresh.loaded` | Scheduled joinable clubs whose details are stored: in Redis with Redis, otherwise in this instance's memory |
| `refresh.due` | Scheduled joinable clubs due for a refresh now. It jumps after uma.moe's daily update, then falls as the refresher catches up |
| `refresh.oldest_due_at` | When the longest-waiting due joinable club became due, or `null` when none are due |
| `refresh.full` | `scheduled`, `loaded` and `due` for the [full-club schedule](#full-clubs). Its `due` only falls once the joinable clubs are done |
| `refresh.lower` | The same for the [lower-range schedule](#lower-range-clubs). Its `due` only falls once the joinable and full clubs are done |

While a scan runs, `scan` looks like this:

```json
"scan": { "phase": "loading", "started_at": "2026-03-18T08:58:00Z", "listed": 152, "to_load": 152, "loaded": 40, "failed": 0 }
```

| Field | Meaning |
|---|---|
| `scan.phase` | `listing` clubs, `loading` club details, or `waiting` for another instance's scan (with Redis) |
| `scan.started_at` | When the scan started. A [resumed scan](#shared-scans) keeps its original start; a waiting instance shows the leader's once it has the saved club list, and `null` before that |
| `scan.listed` | Clubs in the rank window listed so far |
| `scan.to_load`, `scan.loaded`, `scan.failed` | Clubs whose details the scan loads, has loaded, and failed to load. A resumed scan counts again from 0, quickly passing clubs already in Redis |

`last_scan` is `null` until the first scan succeeds. `last_error` holds `{ "at", "message" }` for a failure since the last success. Times are RFC 3339 in UTC.

`message` is short. It never includes request URLs or text from uma.moe's error responses. The full error goes to the server log.

| Message | Cause |
|---|---|
| `listing clubs failed: uma.moe returned 503 Service Unavailable` | uma.moe answered with an error status (the status varies) |
| `listing clubs failed: uma.moe asked to slow down` | uma.moe asked for a pause longer than the caller waits out |
| `listing clubs failed: could not reach uma.moe` | Timeout or connection error |
| `listing clubs failed: unexpected response from uma.moe` | The response wasn't the expected JSON |
| `listing clubs failed: internal error` | A problem in the server itself |

## Shutdown

Ctrl+C or SIGTERM (as sent by `docker stop`) stops accepting new connections, including on the metrics address, and cancels any running scan. In-flight requests finish, any spans still waiting are sent, and then the server exits.
