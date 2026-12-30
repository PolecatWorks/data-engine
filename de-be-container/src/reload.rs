use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use arc_swap::ArcSwap;
use hams::watcher::{SecretSnapshot, SecretWatcherConfig, SecretWatcherHandle};
use serde::{Deserialize, Serialize};
use thiserror::Error;
use tokio::sync::watch;
use tokio_util::sync::CancellationToken;
use tracing::{error, info, warn};

use crate::config::{AppConfig, ConfigError};

#[derive(Debug, Error, PartialEq, Eq)]
pub enum SecretsWatcherConfigError {
    #[error("secrets_watcher.name must not be empty")]
    EmptyName,
    #[error("secrets_watcher.debounce_ms must be greater than 0")]
    ZeroDebounceMs,
    #[error("secrets_watcher.poll_interval_seconds must be greater than 0")]
    ZeroPollIntervalSeconds,
    #[error("secrets_watcher.max_walk_depth must be greater than 0")]
    ZeroMaxWalkDepth,
    #[error("secrets_watcher.transient_retry_delay_ms must be greater than 0")]
    ZeroTransientRetryDelayMs,
    #[error("secrets_watcher.retry_initial_backoff_seconds must be greater than 0")]
    ZeroRetryInitialBackoffSeconds,
    #[error("secrets_watcher.retry_max_backoff_seconds must be >= retry_initial_backoff_seconds")]
    MaxBackoffLessThanInitial,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SecretsWatcherSettings {
    pub name: String,
    pub debounce_ms: u64,
    pub poll_interval_seconds: u64,
    pub max_walk_depth: usize,
    pub transient_retry_delay_ms: u64,
    pub retry_initial_backoff_seconds: u64,
    pub retry_max_backoff_seconds: u64,
}

impl SecretsWatcherSettings {
    pub fn validate(&self) -> Result<(), SecretsWatcherConfigError> {
        if self.name.trim().is_empty() {
            return Err(SecretsWatcherConfigError::EmptyName);
        }
        if self.debounce_ms == 0 {
            return Err(SecretsWatcherConfigError::ZeroDebounceMs);
        }
        if self.poll_interval_seconds == 0 {
            return Err(SecretsWatcherConfigError::ZeroPollIntervalSeconds);
        }
        if self.max_walk_depth == 0 {
            return Err(SecretsWatcherConfigError::ZeroMaxWalkDepth);
        }
        if self.transient_retry_delay_ms == 0 {
            return Err(SecretsWatcherConfigError::ZeroTransientRetryDelayMs);
        }
        if self.retry_initial_backoff_seconds == 0 {
            return Err(SecretsWatcherConfigError::ZeroRetryInitialBackoffSeconds);
        }
        if self.retry_max_backoff_seconds < self.retry_initial_backoff_seconds {
            return Err(SecretsWatcherConfigError::MaxBackoffLessThanInitial);
        }
        Ok(())
    }

    pub fn to_watcher_config(&self, watch_dir: PathBuf) -> SecretWatcherConfig {
        SecretWatcherConfig {
            name: self.name.clone(),
            watch_dir,
            debounce: Duration::from_millis(self.debounce_ms),
            poll_interval: Duration::from_secs(self.poll_interval_seconds),
            max_walk_depth: self.max_walk_depth,
            transient_retry_delay: Duration::from_millis(self.transient_retry_delay_ms),
        }
    }
}

#[derive(Debug, Error)]
pub enum ReloadError {
    #[error("failed to reload configuration and secrets: {0}")]
    Config(#[from] ConfigError),
}

pub fn reload_once(
    config_path: &Path,
    secrets_dir: &Path,
    live_config: &Arc<ArcSwap<AppConfig>>,
) -> Result<(), ReloadError> {
    let reloaded = AppConfig::load(config_path, Some(secrets_dir))?;
    live_config.store(Arc::new(reloaded));
    Ok(())
}

pub async fn run_reload_loop(
    config_path: PathBuf,
    secrets_dir: PathBuf,
    settings: SecretsWatcherSettings,
    live_config: Arc<ArcSwap<AppConfig>>,
    mut rx: watch::Receiver<SecretSnapshot>,
    handle: SecretWatcherHandle,
    ct: CancellationToken,
) {
    let initial_backoff = Duration::from_secs(settings.retry_initial_backoff_seconds);
    let max_backoff = Duration::from_secs(settings.retry_max_backoff_seconds);

    // Mark the initial snapshot seen at startup so we only reload on subsequent changes.
    let _ = rx.borrow_and_update();

    let mut pending_retry = false;
    let mut backoff = initial_backoff;

    loop {
        if pending_retry {
            tokio::select! {
                _ = ct.cancelled() => {
                    info!("Secret reload loop cancelled during retry backoff");
                    break;
                }
                changed = rx.changed() => {
                    if changed.is_err() {
                        info!("Secret watcher channel closed; stopping reload loop");
                        break;
                    }
                    backoff = initial_backoff;
                }
                _ = tokio::time::sleep(backoff) => {}
            }
        } else {
            tokio::select! {
                _ = ct.cancelled() => {
                    info!("Secret reload loop cancelled");
                    break;
                }
                changed = rx.changed() => {
                    if changed.is_err() {
                        info!("Secret watcher channel closed; stopping reload loop");
                        break;
                    }
                    backoff = initial_backoff;
                }
            }
        }

        let snapshot = rx.borrow_and_update().clone();
        info!(
            generation = snapshot.generation,
            file_count = snapshot.file_count,
            "Secret snapshot update received; reloading data-engine configuration"
        );

        let result = reload_once(&config_path, &secrets_dir, &live_config);
        match result {
            Ok(()) => {
                if let Err(err) = handle.record_reload_result(Ok::<(), &ReloadError>(())) {
                    warn!("Failed to record secret reload success metric: {err}");
                }
                info!(
                    generation = snapshot.generation,
                    "Data-engine configuration and secrets reloaded cleanly"
                );
                pending_retry = false;
                backoff = initial_backoff;
            }
            Err(ref err) => {
                error!(
                    generation = snapshot.generation,
                    retry_in_secs = backoff.as_secs(),
                    "Secret reload failed; retaining active configuration: {err}"
                );
                if let Err(metric_err) = handle.record_reload_result(Err(err)) {
                    warn!("Failed to record secret reload failure metric: {metric_err}");
                }
                pending_retry = true;
                backoff = next_backoff(backoff, max_backoff);
            }
        }
    }
}

fn next_backoff(current: Duration, max: Duration) -> Duration {
    current.saturating_mul(2).min(max)
}

#[cfg(test)]
mod tests {
    use super::*;
    use hams::watcher::SecretWatcher;
    use std::fs;
    use std::os::unix::fs::symlink;

    fn sample_settings() -> SecretsWatcherSettings {
        SecretsWatcherSettings {
            name: "secrets".to_string(),
            debounce_ms: 50,
            poll_interval_seconds: 1,
            max_walk_depth: 16,
            transient_retry_delay_ms: 10,
            retry_initial_backoff_seconds: 1,
            retry_max_backoff_seconds: 4,
        }
    }

    fn yaml_with_db_secret_files() -> &'static str {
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
  debounce_ms: 50
  poll_interval_seconds: 1
  max_walk_depth: 16
  transient_retry_delay_ms: 10
  retry_initial_backoff_seconds: 1
  retry_max_backoff_seconds: 4
database:
  url: "postgresql://cnpg-db0-cluster-rw.dbs:5432/data_engine"
  username_file: "persistence/db/connection/username"
  password_file: "persistence/db/connection/password"
  role: "db0_data_engine"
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
visuals:
  max_chart_points: 5000
  max_topology_nodes: 250
  max_topology_edges: 500
  default_ego_hops: 2
  graphrag_base_url: null
mcp:
  enabled: true
  server_name: "data-engine-mcp"
  instructions: "Test MCP instructions"
"#
    }

    #[test]
    fn settings_validation_rejects_zero_and_inverted_bounds() {
        let valid = sample_settings();
        assert!(valid.validate().is_ok());

        let mut bad = valid.clone();
        bad.name = " ".to_string();
        assert_eq!(bad.validate(), Err(SecretsWatcherConfigError::EmptyName));

        let mut bad = valid.clone();
        bad.max_walk_depth = 0;
        assert_eq!(
            bad.validate(),
            Err(SecretsWatcherConfigError::ZeroMaxWalkDepth)
        );

        let mut bad = valid;
        bad.retry_initial_backoff_seconds = 10;
        bad.retry_max_backoff_seconds = 5;
        assert_eq!(
            bad.validate(),
            Err(SecretsWatcherConfigError::MaxBackoffLessThanInitial)
        );
    }

    #[test]
    fn backoff_doubles_and_caps() {
        let max = Duration::from_secs(10);
        assert_eq!(
            next_backoff(Duration::from_secs(2), max),
            Duration::from_secs(4)
        );
        assert_eq!(
            next_backoff(Duration::from_secs(8), max),
            Duration::from_secs(10)
        );
    }

    #[tokio::test]
    async fn reload_loop_handles_k8s_data_symlink_swap_and_retains_config_on_invalid_reload() {
        let tmp = tempfile::tempdir().unwrap();
        let config_path = tmp.path().join("config.yaml");
        fs::write(&config_path, yaml_with_db_secret_files()).unwrap();

        // Simulate Kubernetes projected volume layout with ..data symlink
        let secrets_dir = tmp.path().join("secrets");
        let v1_dir = secrets_dir.join("..2026_12_14_01");
        let v2_dir = secrets_dir.join("..2026_12_14_02");
        let v3_invalid_dir = secrets_dir.join("..2026_12_14_03");

        fs::create_dir_all(v1_dir.join("persistence/db/connection")).unwrap();
        fs::write(
            v1_dir.join("persistence/db/connection/username"),
            "db0_data_engine_a\n",
        )
        .unwrap();
        fs::write(
            v1_dir.join("persistence/db/connection/password"),
            "pass-v1\n",
        )
        .unwrap();

        fs::create_dir_all(v2_dir.join("persistence/db/connection")).unwrap();
        fs::write(
            v2_dir.join("persistence/db/connection/username"),
            "db0_data_engine_b\n",
        )
        .unwrap();
        fs::write(
            v2_dir.join("persistence/db/connection/password"),
            "pass-v2\n",
        )
        .unwrap();

        // v3 has an empty password (fails validation)
        fs::create_dir_all(v3_invalid_dir.join("persistence/db/connection")).unwrap();
        fs::write(
            v3_invalid_dir.join("persistence/db/connection/username"),
            "db0_data_engine_b\n",
        )
        .unwrap();
        fs::write(
            v3_invalid_dir.join("persistence/db/connection/password"),
            "   \n",
        )
        .unwrap();

        symlink("..2026_12_14_01", secrets_dir.join("..data")).unwrap();
        symlink("..data/persistence", secrets_dir.join("persistence")).unwrap();

        let initial_cfg = AppConfig::load(&config_path, Some(&secrets_dir)).unwrap();
        assert_eq!(
            initial_cfg
                .database
                .as_ref()
                .and_then(|d| d.password.as_deref()),
            Some("pass-v1")
        );

        let live_config = Arc::new(ArcSwap::from_pointee(initial_cfg));
        let settings = sample_settings();
        let watcher =
            Arc::new(SecretWatcher::new(settings.to_watcher_config(secrets_dir.clone())).unwrap());
        let rx = watcher.subscribe();
        let handle = watcher.handle();
        let ct = CancellationToken::new();

        let watcher_task = tokio::spawn({
            let watcher = watcher.clone();
            let watcher_ct = ct.clone();
            async move { watcher.run(watcher_ct).await }
        });

        let task = tokio::spawn(run_reload_loop(
            config_path.clone(),
            secrets_dir.clone(),
            settings,
            live_config.clone(),
            rx,
            handle.clone(),
            ct.clone(),
        ));

        tokio::time::sleep(Duration::from_millis(120)).await;

        // Atomic Kubernetes ..data symlink swap to v2
        let tmp_link = secrets_dir.join("..data_tmp");
        symlink("..2026_12_14_02", &tmp_link).unwrap();
        fs::rename(&tmp_link, secrets_dir.join("..data")).unwrap();

        let deadline = tokio::time::Instant::now() + Duration::from_secs(5);
        while handle.metrics().reloads_succeeded_total == 0
            && tokio::time::Instant::now() < deadline
        {
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        assert_eq!(handle.metrics().reloads_succeeded_total, 1);
        assert_eq!(
            live_config
                .load()
                .database
                .as_ref()
                .and_then(|d| d.username.as_deref()),
            Some("db0_data_engine_b")
        );
        assert_eq!(
            live_config
                .load()
                .database
                .as_ref()
                .and_then(|d| d.password.as_deref()),
            Some("pass-v2")
        );

        // Atomic symlink swap to invalid v3 -> failure metric increments, v2 config retained
        symlink("..2026_12_14_03", &tmp_link).unwrap();
        fs::rename(&tmp_link, secrets_dir.join("..data")).unwrap();

        let deadline = tokio::time::Instant::now() + Duration::from_secs(5);
        while handle.metrics().reloads_failed_total == 0 && tokio::time::Instant::now() < deadline {
            tokio::time::sleep(Duration::from_millis(50)).await;
        }

        ct.cancel();
        let _ = task.await;
        let _ = watcher_task.await;

        assert!(handle.metrics().reloads_failed_total >= 1);
        assert_eq!(
            live_config
                .load()
                .database
                .as_ref()
                .and_then(|d| d.password.as_deref()),
            Some("pass-v2"),
            "previous valid configuration must stay active after failed reload"
        );
    }
}
