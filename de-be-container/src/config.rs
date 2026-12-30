use std::net::IpAddr;
use std::path::{Path, PathBuf};

use figment::Figment;
use figment::providers::{Env, Format, Yaml};
use figment_file_provider_adapter::FileAdapter;
use serde::{Deserialize, Deserializer, Serialize};
use thiserror::Error;
use tracing_subscriber::EnvFilter;
use url::Url;

use crate::hams_tools::{HamsConfigError, HamsSettings};
use crate::reload::{SecretsWatcherConfigError, SecretsWatcherSettings};

fn deserialize_trimmed_opt<'de, D>(deserializer: D) -> Result<Option<String>, D::Error>
where
    D: Deserializer<'de>,
{
    let opt = Option::<String>::deserialize(deserializer)?;
    Ok(opt.map(|s| s.trim().to_string()))
}

#[derive(Debug, Error, PartialEq)]
pub enum ServiceConfigError {
    #[error("service.name must not be empty")]
    EmptyName,
    #[error("service.version must not be empty")]
    EmptyVersion,
    #[error("service.port must be greater than 0")]
    InvalidPort,
    #[error("service.log_level must not be empty")]
    EmptyLogLevel,
    #[error("service.log_level is not a valid tracing EnvFilter: {0}")]
    InvalidLogLevel(String),
    #[error("service.api_prefix must start with '/', have length > 1, and not end with '/'")]
    InvalidApiPrefix,
}

#[derive(Debug, Error, PartialEq)]
pub enum DatabaseConfigError {
    #[error("database.url must use postgres:// or postgresql:// scheme")]
    InvalidScheme,
    #[error("database.username must not be empty when provided")]
    EmptyUsername,
    #[error("database.password must not be empty when provided")]
    EmptyPassword,
    #[error("database.role must be a non-empty ASCII alphanumeric/'_' identifier when provided")]
    InvalidRole,
}

#[derive(Debug, Error, PartialEq)]
pub enum ProfilerConfigError {
    #[error("profiler.max_sample_rows must be greater than 0")]
    ZeroMaxSampleRows,
    #[error("profiler.top_k_values must be greater than 0")]
    ZeroTopKValues,
    #[error("profiler.minhash_num_hashes must be greater than 0")]
    ZeroMinHashCount,
    #[error("profiler.drift_relative_mean_threshold must be greater than 1.0")]
    InvalidDriftThreshold,
}

#[derive(Debug, Error, PartialEq)]
pub enum ComputeConfigError {
    #[error("compute.query_timeout_secs must be greater than 0")]
    ZeroQueryTimeout,
    #[error("compute.max_preview_rows must be greater than 0")]
    ZeroMaxPreviewRows,
    #[error("compute.join_inclusion_threshold must be in (0.0, 1.0]")]
    InvalidJoinInclusionThreshold,
}

#[derive(Debug, Error, PartialEq)]
pub enum SeederConfigError {
    #[error("seeder.default_row_count must be at least 10")]
    RowCountTooSmall,
}

#[derive(Debug, Error, PartialEq)]
pub enum SandboxConfigError {
    #[error("sandbox.backend 'namespace' is not yet implemented; use 'process'")]
    UnsupportedBackendNamespace,
    #[error("sandbox.python_binary must not be empty")]
    EmptyPythonBinary,
    #[error("sandbox.timeout_ms must be greater than 0")]
    ZeroTimeout,
    #[error("sandbox.max_code_bytes must be greater than 0")]
    ZeroMaxCodeBytes,
    #[error("sandbox.max_sandbox_rows must be greater than 0")]
    ZeroMaxSandboxRows,
    #[error("sandbox.max_plot_points must be greater than 0")]
    ZeroMaxPlotPoints,
    #[error("sandbox.shm_dir must not be empty")]
    EmptyShmDir,
}

#[derive(Debug, Error)]
pub enum ConfigError {
    #[error("failed to load configuration: {0}")]
    Load(#[from] Box<figment::Error>),

    #[error("secrets directory does not exist or is not a directory: {path}")]
    InvalidSecretsDir { path: PathBuf },

    #[error(transparent)]
    Service(#[from] ServiceConfigError),

    #[error(transparent)]
    Hams(#[from] HamsConfigError),

    #[error(transparent)]
    SecretsWatcher(#[from] SecretsWatcherConfigError),

    #[error(transparent)]
    Database(#[from] DatabaseConfigError),

    #[error(transparent)]
    Profiler(#[from] ProfilerConfigError),

    #[error(transparent)]
    Compute(#[from] ComputeConfigError),

    #[error(transparent)]
    Seeder(#[from] SeederConfigError),

    #[error(transparent)]
    Sandbox(#[from] SandboxConfigError),

    #[error(transparent)]
    Visuals(#[from] crate::visuals::config::VisualsConfigError),

    #[error(transparent)]
    Mcp(#[from] crate::mcp::McpError),
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ServiceConfig {
    pub name: String,
    pub version: String,
    pub host: IpAddr,
    pub port: u16,
    pub log_level: String,
    pub api_prefix: String,
}

impl ServiceConfig {
    pub fn validate(&self) -> Result<(), ServiceConfigError> {
        if self.name.trim().is_empty() {
            return Err(ServiceConfigError::EmptyName);
        }
        if self.version.trim().is_empty() {
            return Err(ServiceConfigError::EmptyVersion);
        }
        if self.port == 0 {
            return Err(ServiceConfigError::InvalidPort);
        }
        if self.log_level.trim().is_empty() {
            return Err(ServiceConfigError::EmptyLogLevel);
        }
        EnvFilter::try_new(&self.log_level)
            .map_err(|err| ServiceConfigError::InvalidLogLevel(err.to_string()))?;
        let prefix = self.api_prefix.trim();
        if !prefix.starts_with('/') || prefix.len() <= 1 || prefix.ends_with('/') {
            return Err(ServiceConfigError::InvalidApiPrefix);
        }
        Ok(())
    }
}

/// Optional PostgreSQL connection settings resolved via `FileAdapter` (`username_file`,
/// `password_file`) with whitespace trimming and optional `role` (`SET ROLE db0_data_engine`)
/// for dual-slot CNPG credential rotation readiness.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DatabaseConfig {
    pub url: Url,
    #[serde(default, deserialize_with = "deserialize_trimmed_opt")]
    pub username: Option<String>,
    #[serde(default, deserialize_with = "deserialize_trimmed_opt")]
    pub password: Option<String>,
    #[serde(default, deserialize_with = "deserialize_trimmed_opt")]
    pub role: Option<String>,
}

impl DatabaseConfig {
    pub fn validate(&self) -> Result<(), DatabaseConfigError> {
        if !matches!(self.url.scheme(), "postgres" | "postgresql") {
            return Err(DatabaseConfigError::InvalidScheme);
        }
        if let Some(ref user) = self.username
            && user.trim().is_empty()
        {
            return Err(DatabaseConfigError::EmptyUsername);
        }
        if let Some(ref pass) = self.password
            && pass.trim().is_empty()
        {
            return Err(DatabaseConfigError::EmptyPassword);
        }
        if let Some(ref role) = self.role
            && (role.is_empty() || !role.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'))
        {
            return Err(DatabaseConfigError::InvalidRole);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ProfilerConfig {
    pub max_sample_rows: usize,
    pub top_k_values: usize,
    pub minhash_num_hashes: usize,
    pub drift_relative_mean_threshold: f64,
}

impl ProfilerConfig {
    pub fn validate(&self) -> Result<(), ProfilerConfigError> {
        if self.max_sample_rows == 0 {
            return Err(ProfilerConfigError::ZeroMaxSampleRows);
        }
        if self.top_k_values == 0 {
            return Err(ProfilerConfigError::ZeroTopKValues);
        }
        if self.minhash_num_hashes == 0 {
            return Err(ProfilerConfigError::ZeroMinHashCount);
        }
        if self.drift_relative_mean_threshold <= 1.0 {
            return Err(ProfilerConfigError::InvalidDriftThreshold);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ComputeConfig {
    pub query_timeout_secs: u64,
    pub max_preview_rows: usize,
    pub join_inclusion_threshold: f64,
}

impl ComputeConfig {
    pub fn validate(&self) -> Result<(), ComputeConfigError> {
        if self.query_timeout_secs == 0 {
            return Err(ComputeConfigError::ZeroQueryTimeout);
        }
        if self.max_preview_rows == 0 {
            return Err(ComputeConfigError::ZeroMaxPreviewRows);
        }
        if self.join_inclusion_threshold <= 0.0 || self.join_inclusion_threshold > 1.0 {
            return Err(ComputeConfigError::InvalidJoinInclusionThreshold);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SeederConfig {
    pub default_seed: u64,
    pub default_row_count: usize,
}

impl SeederConfig {
    pub fn validate(&self) -> Result<(), SeederConfigError> {
        if self.default_row_count < 10 {
            return Err(SeederConfigError::RowCountTooSmall);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum SandboxBackend {
    Process,
    Namespace,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SandboxConfig {
    pub backend: SandboxBackend,
    pub python_binary: PathBuf,
    pub timeout_ms: u64,
    pub max_code_bytes: usize,
    pub max_sandbox_rows: usize,
    pub max_plot_points: usize,
    pub shm_dir: PathBuf,
    pub allowed_modules: Vec<String>,
}

impl SandboxConfig {
    pub fn validate(&self) -> Result<(), SandboxConfigError> {
        if self.backend == SandboxBackend::Namespace {
            return Err(SandboxConfigError::UnsupportedBackendNamespace);
        }
        if self
            .python_binary
            .as_os_str()
            .to_string_lossy()
            .trim()
            .is_empty()
        {
            return Err(SandboxConfigError::EmptyPythonBinary);
        }
        if self.timeout_ms == 0 {
            return Err(SandboxConfigError::ZeroTimeout);
        }
        if self.max_code_bytes == 0 {
            return Err(SandboxConfigError::ZeroMaxCodeBytes);
        }
        if self.max_sandbox_rows == 0 {
            return Err(SandboxConfigError::ZeroMaxSandboxRows);
        }
        if self.max_plot_points == 0 {
            return Err(SandboxConfigError::ZeroMaxPlotPoints);
        }
        if self.shm_dir.as_os_str().to_string_lossy().trim().is_empty() {
            return Err(SandboxConfigError::EmptyShmDir);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct AppConfig {
    pub service: ServiceConfig,
    pub hams: HamsSettings,
    pub secrets_watcher: SecretsWatcherSettings,
    #[serde(default)]
    pub database: Option<DatabaseConfig>,
    pub profiler: ProfilerConfig,
    pub compute: ComputeConfig,
    pub seeder: SeederConfig,
    pub sandbox: SandboxConfig,
    pub visuals: crate::visuals::config::VisualsConfig,
    pub mcp: crate::mcp::McpConfig,
}

impl AppConfig {
    pub fn load(config_path: &Path, secrets_dir: Option<&Path>) -> Result<Self, ConfigError> {
        let mut figment = Figment::new();
        if let Some(s_dir) = secrets_dir {
            if !s_dir.exists() || !s_dir.is_dir() {
                return Err(ConfigError::InvalidSecretsDir {
                    path: s_dir.to_path_buf(),
                });
            }
            let adapter = FileAdapter::wrap(Yaml::file(config_path)).relative_to_dir(s_dir);
            figment = figment.merge(adapter);
        } else {
            figment = figment.merge(Yaml::file(config_path));
        }

        let cfg: Self = figment
            .merge(Env::prefixed("DE_BE__").split("__"))
            .extract()
            .map_err(Box::new)?;
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn validate(&self) -> Result<(), ConfigError> {
        self.service.validate()?;
        self.hams.validate()?;
        self.secrets_watcher.validate()?;
        if let Some(ref db) = self.database {
            db.validate()?;
        }
        self.profiler.validate()?;
        self.compute.validate()?;
        self.seeder.validate()?;
        self.sandbox.validate()?;
        self.visuals.validate()?;
        self.mcp.validate()?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::io::Write;
    use tempfile::{NamedTempFile, tempdir};

    fn sample_yaml() -> &'static str {
        r#"
service:
  name: "data-engine-be"
  version: "0.1.0"
  host: "127.0.0.1"
  port: 8080
  log_level: "info"
  api_prefix: "/api/data-engine/v1"
hams:
  name: "data-engine-be"
  version: "0.1.0"
  address: "0.0.0.0:8079"
secrets_watcher:
  name: "secrets"
  debounce_ms: 250
  poll_interval_seconds: 30
  max_walk_depth: 16
  transient_retry_delay_ms: 50
  retry_initial_backoff_seconds: 2
  retry_max_backoff_seconds: 60
profiler:
  max_sample_rows: 50000
  top_k_values: 10
  minhash_num_hashes: 64
  drift_relative_mean_threshold: 5.0
compute:
  query_timeout_secs: 30
  max_preview_rows: 100
  join_inclusion_threshold: 0.80
seeder:
  default_seed: 42
  default_row_count: 200
sandbox:
  backend: "process"
  python_binary: "python3"
  timeout_ms: 15000
  max_code_bytes: 65536
  max_sandbox_rows: 100000
  max_plot_points: 1000
  shm_dir: "/dev/shm"
  allowed_modules:
    - "math"
    - "statistics"
    - "json"
    - "numpy"
    - "scipy"
    - "statsmodels"
    - "pyarrow"
visuals:
  max_chart_points: 5000
  max_topology_nodes: 250
  max_topology_edges: 500
  default_ego_hops: 2
  graphrag_base_url: null
mcp:
  enabled: true
  server_name: "data-engine-mcp"
  instructions: "PolecatWorks Data-Engine Model Context Protocol Server for deterministic statistical analytics, data visualization recommendation and rendering, and semantic topology exploration."
"#
    }

    #[test]
    fn test_load_valid_config_from_yaml() {
        let mut tmp = NamedTempFile::new().expect("create temp yaml");
        tmp.write_all(sample_yaml().as_bytes()).expect("write yaml");

        let cfg = AppConfig::load(tmp.path(), None).expect("valid config should load");
        assert_eq!(cfg.service.name, "data-engine-be");
        assert_eq!(cfg.service.host, "127.0.0.1".parse::<IpAddr>().unwrap());
        assert_eq!(cfg.service.port, 8080);
        assert_eq!(cfg.service.api_prefix, "/api/data-engine/v1");
        assert_eq!(cfg.hams.address.port(), 8079);
        assert_eq!(cfg.secrets_watcher.name, "secrets");
        assert_eq!(cfg.profiler.minhash_num_hashes, 64);
        assert_eq!(cfg.compute.join_inclusion_threshold, 0.80);
        assert_eq!(cfg.seeder.default_seed, 42);
        assert!(!cfg.sandbox.python_binary.as_os_str().is_empty());
        assert_eq!(cfg.sandbox.backend, SandboxBackend::Process);
        assert_eq!(cfg.sandbox.max_sandbox_rows, 100_000);
        assert_eq!(cfg.sandbox.max_plot_points, 1000);
        assert_eq!(cfg.sandbox.shm_dir, PathBuf::from("/dev/shm"));
        assert!(cfg.visuals.graphrag_base_url.is_none());
    }

    #[test]
    fn test_file_adapter_resolves_trimmed_secrets_and_fails_fast_on_invalid_secrets_dir() {
        let tmp = tempdir().expect("create tempdir");
        let cfg_path = tmp.path().join("config.yaml");
        let secrets_dir = tmp.path().join("secrets");
        fs::create_dir_all(secrets_dir.join("persistence/db/connection")).unwrap();
        fs::write(
            secrets_dir.join("persistence/db/connection/username"),
            "db0_data_engine_a\n",
        )
        .unwrap();
        fs::write(
            secrets_dir.join("persistence/db/connection/password"),
            "  s3cr3t@pass! \n",
        )
        .unwrap();

        let yaml = format!(
            "{}\ndatabase:\n  url: \"postgresql://cnpg-db0-cluster-rw.dbs:5432/data_engine\"\n  username_file: \"persistence/db/connection/username\"\n  password_file: \"persistence/db/connection/password\"\n  role: \"db0_data_engine\"\n",
            sample_yaml()
        );
        fs::write(&cfg_path, yaml).unwrap();

        let cfg = AppConfig::load(&cfg_path, Some(&secrets_dir))
            .expect("config with file-backed secrets should load");
        let db = cfg.database.expect("database section present");
        assert_eq!(db.username.as_deref(), Some("db0_data_engine_a"));
        assert_eq!(db.password.as_deref(), Some("s3cr3t@pass!"));
        assert_eq!(db.role.as_deref(), Some("db0_data_engine"));

        // Missing directory must fail fast
        let missing = tmp.path().join("does-not-exist");
        assert!(matches!(
            AppConfig::load(&cfg_path, Some(&missing)),
            Err(ConfigError::InvalidSecretsDir { .. })
        ));

        // Regular file passed as secrets_dir must fail fast
        assert!(matches!(
            AppConfig::load(&cfg_path, Some(&cfg_path)),
            Err(ConfigError::InvalidSecretsDir { .. })
        ));
    }

    #[test]
    fn test_repo_and_chart_default_configs_load_and_validate() {
        let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));

        let default_cfg_path = manifest_dir.join("config/default.yaml");
        let default_cfg = AppConfig::load(&default_cfg_path, None)
            .unwrap_or_else(|e| panic!("failed to load config/default.yaml: {e}"));
        assert_eq!(default_cfg.hams.address.port(), 8079);
        assert_eq!(default_cfg.secrets_watcher.name, "secrets");

        // In Docker builds (context = de-be-container/), ../charts is outside the build context.
        let chart_cfg_path = manifest_dir.join("../charts/data-engine/configs/config.yaml");
        if chart_cfg_path.is_file() {
            let chart_cfg = AppConfig::load(&chart_cfg_path, None).unwrap_or_else(|e| {
                panic!("failed to load ../charts/data-engine/configs/config.yaml: {e}")
            });
            assert_eq!(chart_cfg.hams.address.port(), 8079);
            assert_eq!(chart_cfg.secrets_watcher.name, "secrets");
        }
    }

    #[test]
    fn test_missing_required_sections_fail_fast_without_serde_defaults() {
        let incomplete_yaml = r#"
service:
  name: "data-engine-be"
  version: "0.1.0"
  host: "127.0.0.1"
  port: 8080
  log_level: "info"
"#;
        let mut tmp = NamedTempFile::new().expect("create temp yaml");
        tmp.write_all(incomplete_yaml.as_bytes())
            .expect("write yaml");
        assert!(matches!(
            AppConfig::load(tmp.path(), None),
            Err(ConfigError::Load(_))
        ));
    }

    #[test]
    fn test_service_config_api_prefix_validation() {
        let mut tmp = NamedTempFile::new().expect("create temp yaml");
        tmp.write_all(sample_yaml().as_bytes()).expect("write yaml");
        let mut cfg = AppConfig::load(tmp.path(), None).expect("load base");

        cfg.service.api_prefix = "/api/v1".to_string();
        assert!(cfg.validate().is_ok());

        cfg.service.api_prefix = "/api/custom/v1".to_string();
        assert!(cfg.validate().is_ok());

        cfg.service.api_prefix = "api/v1".to_string();
        assert!(matches!(
            cfg.validate(),
            Err(ConfigError::Service(ServiceConfigError::InvalidApiPrefix))
        ));

        cfg.service.api_prefix = "/".to_string();
        assert!(matches!(
            cfg.validate(),
            Err(ConfigError::Service(ServiceConfigError::InvalidApiPrefix))
        ));

        cfg.service.api_prefix = "/api/data-engine/v1/".to_string();
        assert!(matches!(
            cfg.validate(),
            Err(ConfigError::Service(ServiceConfigError::InvalidApiPrefix))
        ));

        cfg.service.api_prefix = "".to_string();
        assert!(matches!(
            cfg.validate(),
            Err(ConfigError::Service(ServiceConfigError::InvalidApiPrefix))
        ));
    }

    #[test]
    fn test_config_validation_fails_on_invalid_fields() {
        let mut tmp = NamedTempFile::new().expect("create temp yaml");
        tmp.write_all(sample_yaml().as_bytes()).expect("write yaml");
        let mut cfg = AppConfig::load(tmp.path(), None).expect("load base");

        cfg.service.name = "  ".to_string();
        assert!(matches!(
            cfg.validate(),
            Err(ConfigError::Service(ServiceConfigError::EmptyName))
        ));

        cfg.service.name = "data-engine-be".to_string();
        cfg.service.port = 0;
        assert!(matches!(
            cfg.validate(),
            Err(ConfigError::Service(ServiceConfigError::InvalidPort))
        ));

        cfg.service.port = 8080;
        cfg.profiler.max_sample_rows = 0;
        assert!(matches!(
            cfg.validate(),
            Err(ConfigError::Profiler(
                ProfilerConfigError::ZeroMaxSampleRows
            ))
        ));

        cfg.profiler.max_sample_rows = 1000;
        cfg.compute.join_inclusion_threshold = 1.5;
        assert!(matches!(
            cfg.validate(),
            Err(ConfigError::Compute(
                ComputeConfigError::InvalidJoinInclusionThreshold
            ))
        ));

        cfg.compute.join_inclusion_threshold = 0.80;
        cfg.seeder.default_row_count = 3;
        assert!(matches!(
            cfg.validate(),
            Err(ConfigError::Seeder(SeederConfigError::RowCountTooSmall))
        ));

        cfg.seeder.default_row_count = 100;
        cfg.sandbox.timeout_ms = 0;
        assert!(matches!(
            cfg.validate(),
            Err(ConfigError::Sandbox(SandboxConfigError::ZeroTimeout))
        ));
    }

    #[test]
    fn test_sandbox_config_validation_rejects_zero_row_limit_or_empty_shm_dir() {
        let mut tmp = NamedTempFile::new().expect("create temp yaml");
        tmp.write_all(sample_yaml().as_bytes()).expect("write yaml");
        let mut cfg = AppConfig::load(tmp.path(), None).expect("load base");

        cfg.sandbox.max_sandbox_rows = 0;
        assert!(matches!(
            cfg.validate(),
            Err(ConfigError::Sandbox(SandboxConfigError::ZeroMaxSandboxRows))
        ));

        cfg.sandbox.max_sandbox_rows = 10_000;
        cfg.sandbox.max_plot_points = 0;
        assert!(matches!(
            cfg.validate(),
            Err(ConfigError::Sandbox(SandboxConfigError::ZeroMaxPlotPoints))
        ));

        cfg.sandbox.max_plot_points = 500;
        cfg.sandbox.shm_dir = PathBuf::from("   ");
        assert!(matches!(
            cfg.validate(),
            Err(ConfigError::Sandbox(SandboxConfigError::EmptyShmDir))
        ));
    }

    #[test]
    fn test_mcp_config_validation_delegation() {
        let mut tmp = NamedTempFile::new().expect("create temp yaml");
        tmp.write_all(sample_yaml().as_bytes()).expect("write yaml");
        let mut cfg = AppConfig::load(tmp.path(), None).expect("load base");

        assert!(cfg.mcp.enabled);
        assert_eq!(cfg.mcp.server_name, "data-engine-mcp");

        cfg.mcp.server_name = "   ".to_string();
        assert!(matches!(
            cfg.validate(),
            Err(ConfigError::Mcp(crate::mcp::McpError::EmptyServerName))
        ));

        cfg.mcp.server_name = "data-engine-mcp".to_string();
        cfg.mcp.instructions = "".to_string();
        assert!(matches!(
            cfg.validate(),
            Err(ConfigError::Mcp(crate::mcp::McpError::EmptyInstructions))
        ));

        cfg.mcp.enabled = false;
        assert!(cfg.validate().is_ok());
    }

    #[test]
    fn test_sandbox_config_rejects_namespace_backend() {
        let mut tmp = NamedTempFile::new().expect("create temp yaml");
        tmp.write_all(sample_yaml().as_bytes()).expect("write yaml");
        let mut cfg = AppConfig::load(tmp.path(), None).expect("load base");

        cfg.sandbox.backend = SandboxBackend::Namespace;
        assert!(matches!(
            cfg.validate(),
            Err(ConfigError::Sandbox(
                SandboxConfigError::UnsupportedBackendNamespace
            ))
        ));
    }

    #[test]
    fn test_service_config_rejects_invalid_log_level() {
        let mut tmp = NamedTempFile::new().expect("create temp yaml");
        tmp.write_all(sample_yaml().as_bytes()).expect("write yaml");
        let mut cfg = AppConfig::load(tmp.path(), None).expect("load base");

        cfg.service.log_level = "de_be=debug,tower_http=info".to_string();
        assert!(cfg.validate().is_ok());

        cfg.service.log_level = "   ".to_string();
        assert!(matches!(
            cfg.validate(),
            Err(ConfigError::Service(ServiceConfigError::EmptyLogLevel))
        ));

        cfg.service.log_level = "de_be[unclosed".to_string();
        assert!(matches!(
            cfg.validate(),
            Err(ConfigError::Service(ServiceConfigError::InvalidLogLevel(_)))
        ));
    }

    #[test]
    fn test_service_config_rejects_invalid_host_at_parse_boundary() {
        let bad_host_yaml =
            sample_yaml().replace(r#"host: "127.0.0.1""#, r#"host: "not-a-valid-ip""#);
        let mut tmp = NamedTempFile::new().expect("create temp yaml");
        tmp.write_all(bad_host_yaml.as_bytes()).expect("write yaml");
        assert!(matches!(
            AppConfig::load(tmp.path(), None),
            Err(ConfigError::Load(_))
        ));

        let ipv6_yaml = sample_yaml().replace(r#"host: "127.0.0.1""#, r#"host: "::1""#);
        let mut tmp6 = NamedTempFile::new().expect("create temp yaml");
        tmp6.write_all(ipv6_yaml.as_bytes()).expect("write yaml");
        let cfg6 = AppConfig::load(tmp6.path(), None).expect("valid ipv6 host should load");
        assert_eq!(cfg6.service.host, "::1".parse::<IpAddr>().unwrap());
    }
}
