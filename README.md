# lazysolr

🌐 **English** | [Español](README.es.md) | [Português](README.pt.md)

A fast, reactive Terminal UI (TUI) for **Apache Solr** (Standalone & SolrCloud), written in **Rust** with `ratatui` + `tokio` + `reqwest`.

![lazysolr demo](assets/demo.jpg)

## Features

- **Multi-engine Solr support**: manage multiple clusters/instances (URL, protocol, host, port, base path, Basic Auth, Bearer Token, environment-variable secrets, custom TLS or `insecure_tls`, `read_only` mode, and `PROD` / `STG` / `DEV` badges).
- **Multi-language UI**: switch between **English (`eng`)**, **Portuguese (`por`)**, and **Spanish (`spa`)** on the fly with `Ctrl+L`, via `--lang`, or in `config.toml`.
- **`[1] Query` (`/select`)**: parameters `q`, multiple `fq` (separated by `;;`), `fl`, `sort`, `rows`, `defType`, `facet`, `hl`, `debugQuery`, and extra params; switchable **Table / JSON / Facets / Debug** views, pagination, persistent query history & favorites (`Ctrl+R`), copy document JSON (`y`), copy `curl` command (`c`), and export to JSON/CSV (`e`).
- **`[2] Schema`**: browse `Fields`, `Dynamic Fields`, `Field Types` (with Analyzer pipeline), and `Copy Fields`, instant filter (`/`), **Top Terms** via Luke API (`t`), and jump to Query (`s`).
- **`[3] Config / Files`**: core file browser (`/admin/file`: `solrconfig.xml`, `managed-schema`, `synonyms.txt`, etc.) with in-file search (`/`) and **Config API** (`/config`) view.
- **`[4] Overview`**: JVM Heap gauge, node & core statistics, cache hit-ratios (MBeans), filterable **Logs** viewer, and admin actions (`Ping`, `Reload`, `Commit`, `Optimize`) with confirmation and `read_only` protection.
- **`[5] Cloud`**: SolrCloud topology (`Collection → Shard → Replica`, state & leader) + **ZooKeeper** tree browser.
- **`[6] Analysis`**: `/analysis/field` simulator by `fieldname` or `fieldtype` comparing index and query stages with match highlighting.

## Build & Install

```bash
cargo build --release
# Optimized binary:
./target/release/lazysolr
```

## Docker

Build the image:

```bash
docker build -t lazysolr:local .
```

Run interactively against a Solr instance (mounting your local config if needed):

```bash
# Ad-hoc URL
docker run -it --rm lazysolr:local --url http://host.docker.internal:8983/solr

# Using your local ~/.config/lazysolr/config.toml
docker run -it --rm \
  -v "${HOME}/.config/lazysolr:/home/lazysolr/.config/lazysolr" \
  lazysolr:local
```

Or use the included [docker-compose.yml](docker-compose.yml) to spin up a sample Apache Solr container (`techproducts`) and launch `lazysolr`:

```bash
docker compose up -d solr
docker compose run --rm lazysolr
```

## Quick Start

```bash
# Launch using the default profile in ~/.config/lazysolr/config.toml
lazysolr

# Launch a specific profile
lazysolr -p prod-eu

# Ad-hoc connection by URL (supports embedded credentials)
lazysolr --url http://user:pass@localhost:8983/solr --core techproducts

# Set UI language (eng, por, spa) and read-only mode
lazysolr -p prod-eu --lang eng --read-only
```

## Configuration (`~/.config/lazysolr/config.toml`)

```toml
default_profile = "local"
theme = "dark" # dark | catppuccin | light
lang = "eng"   # eng | por | spa

[[profiles]]
name = "local"
env = "dev"
scheme = "http"
host = "localhost"
port = 8983
base_path = "/solr"
timeout_ms = 5000
read_only = false

[[profiles]]
name = "prod-eu"
env = "prod"
url = "https://solr.mycompany.com:8983/solr"
auth_type = "basic"
username = "solr_ro"
password_env = "SOLR_PROD_PASSWORD"
default_core = "products"
timeout_ms = 15000
read_only = true
```

You can also create, edit, and live-test connections directly inside the TUI by pressing **`Ctrl+P`** (or `a` / `e` in the Engines pane).

## Command-Line Options

| Flag | Description | Example |
| :--- | :--- | :--- |
| `-p, --profile <PROFILE>` | Profile name from `config.toml` to connect on startup | `lazysolr -p prod-eu` |
| `-u, --url <URL>` | Ad-hoc Solr URL (supports embedded `user:pass` and custom port/path) | `lazysolr -u https://admin:secret@solr.remote:8983/solr` |
| `-c, --core <CORE>` | Default core or collection to select immediately on startup | `lazysolr -p prod-eu -c products` |
| `--config <PATH>` | Path to a custom `config.toml` file | `lazysolr --config ./team-solr.toml` |
| `--read-only` | Force read-only mode (blocks `Reload`, `Commit`, and `Optimize`) | `lazysolr -u http://10.0.0.5:8983/solr --read-only` |
| `--insecure` | Skip TLS certificate verification for ad-hoc HTTPS URLs | `lazysolr -u https://10.0.0.5:8983/solr --insecure` |
| `--theme <THEME>` | Initial UI theme (`dark`, `catppuccin`, `light`) | `lazysolr --theme catppuccin` |
| `--lang <LANG>` | Initial UI language (`eng`, `por`, `spa` — also accepts `en`, `pt`, `es`) | `lazysolr --lang eng` |
| `--backup <PATH>` | Run a headless paginated backup to a destination file and exit | `lazysolr -p prod-eu -c products --backup dump.json` |
| `--batch-size <N>` | Documents fetched per page during CLI backup (`1..=5000`, default `500`) | `lazysolr --backup dump.json --batch-size 1000` |
| `--delay-ms <MS>` | Delay in ms between pages during CLI backup (default `50`) | `lazysolr --backup dump.json --delay-ms 100` |
| `--format <FMT>` | Output format (`json` or `csv`; inferred from `.csv` if omitted) | `lazysolr --backup dump.csv --format csv` |
| `--query <Q>` | Solr query (`q`) for CLI backup (default `*:*`) | `lazysolr --backup dump.json --query "inStock:true"` |
| `--fq <FQ>` | Filter query (`fq`) for CLI backup (repeatable) | `lazysolr --backup dump.json --fq "cat:books"` |
| `--fl <FL>` | Field list (`fl`) for CLI backup | `lazysolr --backup dump.csv --fl "id,title"` |
| `--sort <SORT>` | Sort order (`sort`) for CLI backup | `lazysolr --backup dump.json --sort "id asc"` |
| `-h, --help` | Show CLI help | `lazysolr --help` |
| `-V, --version` | Show binary version | `lazysolr -V` |

## Fast Connection & Remote Solr Performance

`lazysolr` is designed to feel instantaneous even over high-latency VPNs or remote Solr clusters:

- **HTTP Keep-Alive & Connection Pooling**: Built on `reqwest` + `rustls`, reusing TLS/TCP connections across queries, schema inspections, and admin calls—eliminating repeated handshake latency.
- **Zero-Blocking Async Architecture**: All network I/O runs on `tokio` background tasks; the terminal UI remains 100% responsive and consumes ~0% CPU when idle.
- **Automatic Request Cancellation**: Switching cores or firing a new query immediately cancels any slow in-flight HTTP request (`CancellationToken`).
- **Lazy On-Demand Loading**: Only fetches data for the active tab (and loads Luke Top Terms only when requested with `t`).
- **Server-Friendly Paginated Export**: Exports full datasets sequentially in configurable batches (default `500` docs/request) with a configurable delay between pages (`50 ms` default) and constant-memory disk streaming.

## Keybindings

| Shortcut | Action |
| :--- | :--- |
| `1`..`6` | Switch tab (`Query`, `Schema`, `Files`, `Overview`, `Cloud`, `Analysis`) |
| `Tab` / `Shift+Tab` | Cycle focus between Engines, Cores, and Main Pane |
| `Ctrl+B` | Toggle sidebar |
| `Ctrl+P` | Open Solr connection manager / editor |
| `Ctrl+R` | Open query history & favorites |
| `Ctrl+L` | Switch language (`spa` / `eng` / `por`) |
| `Ctrl+T` | Switch theme (`dark` / `catppuccin` / `light`) |
| `?` | Open full keybindings help |
| `q` / `Ctrl+C` | Quit |
