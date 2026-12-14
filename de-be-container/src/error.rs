use thiserror::Error;

use crate::analytics::AnalyticsError;
use crate::benchmark::BenchmarkError;
use crate::config::ConfigError;
use crate::join_probe::JoinProbeError;
use crate::profiler::ProfilerError;
use crate::provenance::ProvenanceError;
use crate::query_engine::QueryEngineError;
use crate::sandbox::SandboxError;
use crate::seeder::SeederError;
use crate::visuals::VisualsError;

#[derive(Debug, Error)]
pub enum AppError {
    #[error(transparent)]
    Config(#[from] ConfigError),

    #[error(transparent)]
    Seeder(#[from] SeederError),

    #[error(transparent)]
    Profiler(#[from] ProfilerError),

    #[error(transparent)]
    JoinProbe(#[from] JoinProbeError),

    #[error(transparent)]
    Provenance(#[from] ProvenanceError),

    #[error(transparent)]
    QueryEngine(#[from] QueryEngineError),

    #[error(transparent)]
    Sandbox(#[from] SandboxError),

    #[error(transparent)]
    Analytics(#[from] AnalyticsError),

    #[error(transparent)]
    Benchmark(#[from] BenchmarkError),

    #[error(transparent)]
    Visuals(#[from] VisualsError),

    #[error(transparent)]
    Hams(#[from] crate::hams_tools::HamsError),

    #[error("secret watcher error: {0}")]
    Watcher(#[from] hams::watcher::WatcherError),

    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("JSON serialization error: {0}")]
    Json(#[from] serde_json::Error),
}

