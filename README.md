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
