use clap::Parser;
use std::path::PathBuf;

#[derive(Parser, Debug, Clone)]
#[command(
    name = "lazysolr",
    version,
    about = "Fast, reactive TUI for Apache Solr (Standalone & SolrCloud)"
)]
pub struct Cli {
    /// Profile name from config.toml to connect on startup
    #[arg(short, long)]
    pub profile: Option<String>,

    /// Ad-hoc Solr URL (e.g. http://user:pass@localhost:8983/solr)
    #[arg(short, long)]
    pub url: Option<String>,

    /// Default core or collection to select on startup
    #[arg(short, long)]
    pub core: Option<String>,

    /// Path to a custom config.toml file
    #[arg(long)]
    pub config: Option<PathBuf>,

    /// Run in read-only mode (blocks admin mutating actions)
    #[arg(long)]
    pub read_only: bool,

    /// Skip TLS certificate verification for ad-hoc URL
    #[arg(long)]
    pub insecure: bool,

    /// Theme name (dark, light, catppuccin)
    #[arg(long)]
    pub theme: Option<String>,

    /// UI language (eng, por, spa)
    #[arg(long)]
    pub lang: Option<String>,
}
