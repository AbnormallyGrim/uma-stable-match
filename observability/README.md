# Local metrics dashboards

A Prometheus config and four Grafana dashboards for watching a server you run yourself: what went wrong and when, with each error's message and line, how people use the site, response times and dependencies, and scans and the club pool. Everything runs on your computer and listens on `127.0.0.1` only.

```text
server (/metrics on 127.0.0.1:9464)  ←  Prometheus (127.0.0.1:9090)  ←  Grafana (127.0.0.1:3000)
```

| File | What it is |
|---|---|
| `prometheus.yml` | Scrapes the server's metrics from `127.0.0.1:9464` every 5 seconds |
| `dashboard-overview.json` | What went wrong and when: problems per 5 minutes, warnings and errors by message, and a table of every warning and error with its message, error, file and line. It asks which Prometheus data source to use |
| `dashboard-usage.json` | How people use the site: visits, searches, club pages, routes, human checks, search depth and Discord features |
| `dashboard-performance.json` | Response times and error responses per route, uma.moe calls, the data service and where club details come from |
| `dashboard-scans.json` | Scan checks, loads and failures, and the club pool. Redis panels sit in a collapsed row, for servers that use it |

For traces, see [Traces](#traces). The metrics themselves are described in the [server README](../backend/server/README.md#metrics). On Fly.io, the `[metrics]` section of `fly.toml` sends them to Fly's managed Prometheus instead, and the same dashboards can be imported into Fly's Grafana at [fly-metrics.net](https://fly-metrics.net).

## 1. Install Prometheus and Grafana

| Platform | Prometheus | Grafana |
|---|---|---|
| macOS | `brew install prometheus` | `brew install grafana` |
| Windows | Download the `windows-amd64` zip from [prometheus.io/download](https://prometheus.io/download/) and extract it so `prometheus.exe` is at, for example, `C:\prometheus\prometheus.exe` | Download and run the installer from [grafana.com](https://grafana.com/grafana/download?platform=windows). It runs Grafana as a Windows service |
| Linux | Download the `linux-amd64` archive from [prometheus.io/download](https://prometheus.io/download/) and extract it, for example with `tar xzf prometheus-*.linux-amd64.tar.gz -C ~` | Add Grafana's package repository and install it, following Grafana's guide for [Debian and Ubuntu](https://grafana.com/docs/grafana/latest/setup-grafana/installation/debian/) or [Red Hat and Fedora](https://grafana.com/docs/grafana/latest/setup-grafana/installation/redhat-rhel-fedora/) |

`brew` commands need [Homebrew](https://brew.sh). On Linux, a distribution's own Prometheus package also works, but it starts its own service on port 9090; stop that service, or use another port in step 5.

## 2. Keep Grafana on this computer

Grafana listens on every network interface by default. Restrict it to your computer before starting it.

macOS:

```bash
sed -i '' 's/^;http_addr =.*/http_addr = 127.0.0.1/' "$(brew --prefix)/etc/grafana/grafana.ini"
grep -n '^http_addr' "$(brew --prefix)/etc/grafana/grafana.ini"
```

Linux:

```bash
sudo sed -i 's/^;http_addr =.*/http_addr = 127.0.0.1/' /etc/grafana/grafana.ini
grep -n '^http_addr' /etc/grafana/grafana.ini
```

Both should print `http_addr = 127.0.0.1`.

Windows, in PowerShell run as administrator:

```powershell
Set-Content "C:\Program Files\GrafanaLabs\grafana\conf\custom.ini" "[server]`nhttp_addr = 127.0.0.1"
```

If Grafana is installed somewhere else, put `custom.ini` in the `conf` folder of that installation.

## 3. Start Grafana

| Platform | Start | Stop |
|---|---|---|
| macOS | `brew services start grafana` | `brew services stop grafana` |
| Windows (PowerShell as administrator) | `Restart-Service Grafana` | `Stop-Service Grafana` |
| Linux | `sudo systemctl restart grafana-server` | `sudo systemctl stop grafana-server` |

On Windows and Linux, the restart also picks up the setting from step 2.

Open <http://localhost:3000>, sign in as `admin` with the password `admin`, and choose a new password when asked.

## 4. Turn on the server's metrics

Metrics are off by default. Turn them on in `.env`, then restart the server.

With Docker Compose, set the port to publish on your computer:

```
METRICS_PORT=9464
```

```bash
docker compose up -d
```

Running the server with `cargo run` instead, set the address it listens on:

```
METRICS_ADDR=127.0.0.1:9464
```

Check that metrics are coming out:

```bash
curl -s http://127.0.0.1:9464/metrics | grep scan_phase
```

In PowerShell on Windows:

```powershell
curl.exe -s http://127.0.0.1:9464/metrics | Select-String scan_phase
```

If you pick a port other than 9464, change the target in `prometheus.yml` to match.

## 5. Start Prometheus

From the repository root, in its own terminal.

macOS:

```bash
prometheus --config.file=observability/prometheus.yml --storage.tsdb.path=observability/data --web.listen-address=127.0.0.1:9090
```

Linux, using the folder you extracted Prometheus into:

```bash
~/prometheus-*/prometheus --config.file=observability/prometheus.yml --storage.tsdb.path=observability/data --web.listen-address=127.0.0.1:9090
```

Windows, in PowerShell, using the folder you extracted Prometheus into:

```powershell
C:\prometheus\prometheus.exe --config.file=observability/prometheus.yml --storage.tsdb.path=observability/data --web.listen-address=127.0.0.1:9090
```

Prometheus keeps its data in `observability/data/`, which git ignores. At <http://localhost:9090/targets>, the `uma-stable-match` target should be `UP`.

## 6. Add Prometheus to Grafana

In Grafana, go to **Connections → Data sources → Add data source → Prometheus**. Set the URL to `http://localhost:9090`, then click **Save & test**.

## 7. Import the dashboards

For each `observability/dashboard-*.json` file, go to **Dashboards → New → Import**, upload the file, choose the Prometheus data source from step 6, and click **Import**. Importing a file again later replaces that dashboard rather than adding a copy. The Overview replaces the one from earlier versions; the earlier Search quality, Data pipeline and Redis dashboards are gone, so delete them in Grafana.

Every dashboard links to the other three at the top, keeping the time range and the App picker. The links find the dashboards by their `uma-stable-match` tag.

## What the dashboards show

The site gets little traffic, so every count is shown per 5 minutes, as bars: a spike lines up with the five minutes it happened in. Zoomed out past a day or so, Grafana widens the buckets to fit the graph. Stats at the top of a dashboard count the whole time range. The dashboards open on the last 6 hours.

| Dashboard | Row | Panels |
|---|---|---|
| Overview | At a glance | Site visits, searches, 5xx responses, errors and warnings logged, failed uma.moe calls, time since the last scan, and whether the data service answers |
| | What went wrong, when | Every kind of problem per 5 minutes on one graph (5xx responses, errors, warnings, failed uma.moe and data service calls, failed scans, the human check being unavailable, 429s), and warnings and errors per 5 minutes by message |
| | Warnings and errors | Every distinct warning and error in the time range: when it was last and first seen, its level, message and error, the file and line that logged it, and how many times. Each file links to [Sentry Logs](#links-to-sentry) |
| | Traffic | Requests per 5 minutes by status, and the median, 95th and 99th percentile response time |
| Usage | At a glance | Visits, successful searches, searches since launch, club pages, Discord sign-ins and applications sent |
| | Visits | Visits, searches and club pages per 5 minutes, searches by result, requests by route, and a table of routes with their requests, 4xx, 5xx and 95th percentile response time |
| | Searches | Human checks and rate limits per 5 minutes, how deep into the rankings searches go, the share that reached the pool's slowest club, and where trainer paces came from |
| | Discord and accounts | Sign-ins, account deletions, trainer links, applications and answers, club ads and invites, club settings and calls to Discord, per 5 minutes |
| Speed and dependencies | The server's responses | 95th percentile response time per route, and 4xx and 5xx responses per route |
| | uma.moe | Calls by status and failed calls by endpoint per 5 minutes, response times, waiting for a turn, and the allowed rate |
| | Data service and club details | Whether the data service answers, its calls and failures per 5 minutes, where club details and trainer paces came from, and the detail cache |
| Scans and club pool | Scans | Phase, time since the last scan, scans loaded and failed, clubs listed, the slowest load, scan checks and scans per 5 minutes, and scan progress |
| | Club pool | Clubs in the pool and with an exact median, and the calibration factor and samples |
| | Redis | Collapsed. Up or down, failures, operation times and memory, for a server that uses Redis |

A *visit* is one opening of the site: the page asks for `/api/v1/features` once when it loads. Fly's health checks are most requests, so the traffic graphs leave `/api/v1/health` out; the routes table keeps it.

Red markers on every graph are logged errors, one per 5 minutes in which an error was logged: hover one to read its message and error. **Warnings logged** at the top adds orange markers for warnings.

The **App** picker at the top limits every panel to the chosen Fly apps, all of them by default. On a Fly Machine with several containers, a hidden **Container** picker keeps the panels to the containers that answer web requests. A local Prometheus has neither label, so both stay empty and the panels show everything.

The counts use `increase()`. Fly's managed Prometheus counts a new series' first events in it; a stock Prometheus misses them, so a local dashboard can show one event fewer than happened, most noticeably for an error the server logged only once. Some panels stay empty until something happens: error panels need errors, and Discord panels need Discord features switched on.

### Links to Sentry

With the server sending logs to Sentry (`SENTRY_DSN`), the Overview links straight to them. Each file in the Overview's warnings and errors table opens Sentry Logs filtered to that row's app, file and line. **Warnings and errors in Sentry** at the top opens every warning and error from the apps chosen in the picker. Both cover the dashboard's time range.

The links find an app's logs by their `fly.app` attribute, which the server adds on Fly.io, so every app needs a build that adds it and its own `SENTRY_DSN`. Logs sent before that, and logs from a local server, have no `fly.app`, so the links don't find them. The links point at the `uma-stable-match` organization and the `uma-stable-match-server` project; edit them in the dashboard if yours differ.

## Traces

Grafana's `otel-lgtm` image runs Grafana with Tempo in one container, ready to receive traces. It needs [Docker](https://docs.docker.com/get-docker/), and uses port 3001 so it doesn't clash with the Grafana above:

```bash
docker run --rm --name otel-lgtm -p 127.0.0.1:3001:3000 -p 127.0.0.1:4318:4318 grafana/otel-lgtm
```

Add `OTEL_EXPORTER_OTLP_ENDPOINT=http://127.0.0.1:4318` to `.env` and restart the server. With Docker Compose, use `http://host.docker.internal:4318` instead.

Open <http://localhost:3001> and go to **Drilldown → Traces**. It ranks span names by duration, and opening a trace shows its spans as a waterfall. Run a few searches first: spans are sent every few seconds. Stop it with Ctrl+C; it keeps no data.

The spans themselves are described in the [server README](../backend/server/README.md#traces).

## Stopping

1. Press Ctrl+C in the Prometheus terminal.
2. Stop Grafana with the command for your platform from [step 3](#3-start-grafana).
3. Remove `METRICS_PORT` or `METRICS_ADDR` from `.env` and restart the server.

To start again with no history, delete `observability/data/`.

## Troubleshooting

| Problem | Fix |
|---|---|
| The target is `DOWN` | The server isn't running, or metrics are off. Check the `curl` command from step 4 |
| `address already in use` | Another program uses that port. Pick another `METRICS_PORT`, or another `--web.listen-address`, and update `prometheus.yml` or the Grafana data source to match |
| A dashboard shows "No data" everywhere | The Grafana data source points somewhere else, or Prometheus isn't running. Use **Save & test** on the data source |

## Changing a dashboard

Edit it in Grafana, then export it with **Export → Export as JSON**, turning on the option to export for sharing externally. That keeps the data source as a choice made on import, rather than your own data source's ID. Check the file holds nothing from your own instance, such as user IDs, before replacing its `dashboard-*.json` file.
