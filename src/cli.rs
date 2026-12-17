use clap::{Parser, ValueEnum};
use std::path::PathBuf;

#[derive(ValueEnum, Debug, Clone, Copy, PartialEq, Eq)]
pub enum BackupFormat {
    Json,
    Csv,
}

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

    /// Run a headless paginated backup to the given destination file and exit
    #[arg(long, value_name = "PATH")]
    pub backup: Option<PathBuf>,

    /// Number of documents fetched per page during CLI backup (1..=5000)
    #[arg(long, default_value_t = 500, value_parser = clap::value_parser!(u32).range(1..))]
    pub batch_size: u32,

    /// Delay in milliseconds between pages during CLI backup
    #[arg(long, default_value_t = 50)]
    pub delay_ms: u64,

    /// Output format for CLI backup (inferred from .csv extension if omitted)
    #[arg(long, value_enum)]
    pub format: Option<BackupFormat>,

    /// Solr query (`q`) for CLI backup
    #[arg(long, default_value = "*:*")]
    pub query: String,

    /// Filter query (`fq`) for CLI backup (repeatable)
    #[arg(long)]
    pub fq: Vec<String>,

    /// Field list (`fl`) for CLI backup
    #[arg(long, default_value = "")]
    pub fl: String,

    /// Sort order (`sort`) for CLI backup
    #[arg(long, default_value = "")]
    pub sort: String,
}

impl Default for Cli {
    fn default() -> Self {
        Self {
            profile: None,
            url: None,
            core: None,
            config: None,
            read_only: false,
            insecure: false,
            theme: None,
            lang: None,
            backup: None,
            batch_size: 500,
            delay_ms: 50,
            format: None,
            query: "*:*".to_string(),
            fq: Vec::new(),
            fl: String::new(),
            sort: String::new(),
        }
    }
}
