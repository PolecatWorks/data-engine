pub mod analytics;
pub mod benchmark;
pub mod cli;
pub mod config;
pub mod error;
pub mod hams_tools;
pub mod join_probe;
pub mod mcp;
pub mod profiler;
pub mod provenance;
pub mod query_engine;
pub mod reload;
pub mod sandbox;
pub mod seeder;
pub mod topology;
pub mod visuals;
pub mod web;

use std::fs;
use std::sync::Arc;

use arc_swap::ArcSwap;
use clap::Parser;
use hams::watcher::SecretWatcher;
use tokio::net::TcpListener;
use tokio_util::sync::CancellationToken;
use tracing::{info, warn};
use tracing_subscriber::EnvFilter;

use crate::analytics::{BuiltinAlgorithmRegistry, FieldStatisticalCatalog};
use crate::benchmark::run_ablation_benchmark;
use crate::cli::{Cli, Commands};
use crate::config::{AppConfig, ConfigError, ServiceConfigError};
use crate::error::AppError;
use crate::hams_tools::HamsHarness;
use crate::join_probe::probe_join;
use crate::mcp::server::DataEngineMcpServer;
use crate::profiler::{DatasetProfile, profile_parquet_dataset};
use crate::provenance::ProvenanceStore;
use crate::seeder::seed_validation_suite_with_options;
use crate::topology::TopologyCatalog;
use crate::visuals::SavedVisualStore;
use crate::web::{AppState, build_router};

fn main() -> Result<(), AppError> {
    let cli = Cli::parse();
    let config = AppConfig::load(&cli.config, cli.secrets_dir.as_deref())?;

    let filter = EnvFilter::try_new(&config.service.log_level).map_err(|err| {
        ConfigError::Service(ServiceConfigError::InvalidLogLevel(err.to_string()))
    })?;
    let _ = tracing_subscriber::fmt().with_env_filter(filter).try_init();

    match cli.command {
        Commands::Preflight => {
            let registry = BuiltinAlgorithmRegistry::default();
            let hydrated = registry.hydrate_builtins(&config.sandbox)?;
            info!(
                service = %config.service.name,
                version = %config.service.version,
                hydrated_builtins = hydrated.len(),
                secrets_dir = ?cli.secrets_dir,
                "Preflight configuration, secrets, and sandbox runtime readiness check passed"
            );
            Ok(())
        }
        Commands::SeedValidationSuite(args) => {
            let seed = args.seed.unwrap_or(config.seeder.default_seed);
            let row_count = args.row_count.unwrap_or(config.seeder.default_row_count);
            let manifest = seed_validation_suite_with_options(
                seed,
                row_count,
                &args.output_dir,
                args.include_stat_traps,
            )?;
            let out = serde_json::to_string_pretty(&manifest)?;
            println!("{}", out);
            Ok(())
        }
        Commands::HydrateBuiltins => {
            let registry = BuiltinAlgorithmRegistry::default();
            let hydrated = registry.hydrate_builtins(&config.sandbox)?;
            let out = serde_json::to_string_pretty(&hydrated)?;
            println!("{}", out);
            Ok(())
        }
        Commands::Profile(args) => {
            let baseline: Option<DatasetProfile> =
                if let Some(base_path) = &args.baseline_profile_json {
                    let raw = fs::read_to_string(base_path)?;
                    let parsed: DatasetProfile = serde_json::from_str(&raw)?;
                    Some(parsed)
                } else {
                    None
                };
            let profile = profile_parquet_dataset(
                &args.dataset_name,
                &args.parquet_path,
                &config.profiler,
                baseline.as_ref(),
            )?;
            let out = serde_json::to_string_pretty(&profile)?;
            println!("{}", out);
            Ok(())
        }
        Commands::JoinProbe(args) => {
            let res = probe_join(
                &args.left_dataset,
                &args.left_parquet,
                &args.left_field,
                &args.right_dataset,
                &args.right_parquet,
                &args.right_field,
                &config.compute,
            )?;
            let out = serde_json::to_string_pretty(&res)?;
            println!("{}", out);
            Ok(())
        }
        Commands::RunAblationBenchmark(args) => {
            let seed = args.seed.unwrap_or(config.seeder.default_seed);
            let row_count = args.row_count.unwrap_or(config.seeder.default_row_count);
            let provenance_store = ProvenanceStore::default();
            let scorecard = run_ablation_benchmark(
                seed,
                row_count,
                &args.output_dir,
                &config.profiler,
                &config.compute,
                &config.sandbox,
                &provenance_store,
            )?;
            let out = serde_json::to_string_pretty(&scorecard)?;
            println!("{}", out);
            Ok(())
        }
        Commands::Start => {
            // 1. Fail-fast initialize SecretWatcher before binding HTTP or starting HaMS
            let (secret_watcher, secret_rx) = match &cli.secrets_dir {
                Some(sec_dir) => {
                    let watcher_cfg = config
                        .secrets_watcher
                        .to_watcher_config(sec_dir.to_path_buf());
                    let watcher = SecretWatcher::new(watcher_cfg)?;
                    let rx = watcher.subscribe();
                    (Some(watcher), Some((sec_dir.to_path_buf(), rx)))
                }
                None => (None, None),
            };

            // 2. Hydrate builtins & build HTTP router/listener before marking HaMS ready
            let bind_addr = format!("{}:{}", config.service.host, config.service.port);
            let algorithm_registry = BuiltinAlgorithmRegistry::default();
            let hydrated = algorithm_registry.hydrate_builtins(&config.sandbox)?;
            let hams_settings = config.hams.clone();
            let watcher_settings = config.secrets_watcher.clone();
            let live_config = Arc::new(ArcSwap::from_pointee(config.clone()));

            let rt = tokio::runtime::Builder::new_multi_thread()
                .enable_all()
                .build()?;

            let (listener, router) = rt.block_on(async {
                let state = AppState {
                    config: Arc::new(config),
                    provenance_store: ProvenanceStore::default(),
                    algorithm_registry,
                    field_catalog: FieldStatisticalCatalog::default(),
                    saved_visuals: SavedVisualStore::default(),
                    topology_catalog: TopologyCatalog::default(),
                    mcp_server: Arc::new(DataEngineMcpServer::new()),
                };
                let router = build_router(state);
                let listener = TcpListener::bind(&bind_addr).await?;
                Ok::<_, AppError>((listener, router))
            })?;

            // 3. Start HaMS outside the Tokio runtime context and flip ready probe
            let ct = CancellationToken::new();
            let mut hams = HamsHarness::start(&hams_settings, secret_watcher, ct.clone())?;
            hams.mark_ready();
            info!(
                hams_addr = %hams_settings.address,
                "HaMS sidecar running (/hams/alive, /hams/ready, /hams/startup, /hams/metrics)"
            );

            // 4. Spawn secret reload task on application runtime if --secrets-dir was set
            let reload_handle = match (secret_rx, hams.secret_watcher_handle()) {
                (Some((sec_dir, rx)), Some(watcher_handle)) => Some(rt.spawn(
                    reload::run_reload_loop(
                        cli.config.clone(),
                        sec_dir,
                        watcher_settings,
                        live_config,
                        rx,
                        watcher_handle,
                        ct.clone(),
                    ),
                )),
                _ => None,
            };

            // 5. Serve HTTP traffic with graceful shutdown tied to HaMS CancellationToken
            info!(
                %bind_addr,
                hydrated_builtins = hydrated.len(),
                "Starting data-engine backend HTTP service"
            );
            let serve_result = rt.block_on(async {
                let res = axum::serve(listener, router)
                    .with_graceful_shutdown(ct.cancelled_owned())
                    .await;
                if let Some(handle) = reload_handle {
                    let _ = handle.await;
                }
                res
            });

            hams.mark_not_ready();
            if let Err(err) = hams.stop() {
                warn!("HaMS stop returned warning during shutdown: {err}");
            }

            serve_result?;
            Ok(())
        }
    }
}
