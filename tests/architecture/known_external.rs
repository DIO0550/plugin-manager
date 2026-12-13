//! #527・#528 で解消する本番の参照。src からの相対パス、外部パス、import を含む出現数。

pub(super) const USES: &[(&str, &str, usize)] = &[
    ("component/model/kind.rs", "clap::ValueEnum", 3),
    ("sync/model/options.rs", "clap::ValueEnum", 2),
    ("target.rs", "clap::ValueEnum", 2),
    ("config.rs", "reqwest::Certificate::from_pem_bundle", 1),
    ("config.rs", "reqwest::Client", 2),
    ("config.rs", "reqwest::Client::builder", 1),
    ("config.rs", "reqwest::Client::new", 1),
    ("config.rs", "reqwest::ClientBuilder", 2),
    ("error.rs", "reqwest::Error", 1),
    ("host/github.rs", "reqwest::Client", 2),
];
