use std::net::SocketAddr;
use std::sync::Arc;

use hams::error::HamsError as InnerHamsError;
use hams::hams::Hams;
use hams::hams::config::HamsConfig;
use hams::probe::manual::Manual as ProbeManual;
use hams::watcher::{SecretWatcher, SecretWatcherHandle};
use serde::{Deserialize, Serialize};
use thiserror::Error;
use tokio_util::sync::CancellationToken;
use tracing::info;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum HamsConfigError {
    #[error("hams.name must not be empty")]
    EmptyName,
    #[error("hams.version must not be empty")]
    EmptyVersion,
    #[error("hams.address port must be greater than 0")]
    InvalidPort,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct HamsSettings {
    pub name: String,
    pub version: String,
    pub address: SocketAddr,
}

impl HamsSettings {
    pub fn validate(&self) -> Result<(), HamsConfigError> {
        if self.name.trim().is_empty() {
            return Err(HamsConfigError::EmptyName);
        }
        if self.version.trim().is_empty() {
            return Err(HamsConfigError::EmptyVersion);
        }
        if self.address.port() == 0 {
            return Err(HamsConfigError::InvalidPort);
        }
        Ok(())
    }

    pub fn to_hams_config(&self) -> HamsConfig {
        HamsConfig {
            name: self.name.clone(),
            version: self.version.clone(),
            address: self.address,
            ..Default::default()
        }
    }
}

#[derive(Debug, Error)]
pub enum HamsError {
    #[error("failed to register HaMS secret watcher: {0}")]
    RegisterSecretWatcher(#[source] InnerHamsError),
    #[error("failed to register HaMS shutdown closure: {0}")]
    RegisterShutdownClosure(#[source] InnerHamsError),
    #[error("failed to start HaMS service: {0}")]
    StartFailed(#[source] InnerHamsError),
    #[error("failed to stop HaMS service: {0}")]
    StopFailed(#[source] InnerHamsError),
}

pub struct HamsHarness {
    hams: Hams,
    ready_probe: ProbeManual,
    secret_watcher_handle: Option<SecretWatcherHandle>,
}

impl HamsHarness {
    /// Initializes and starts HaMS outside any Tokio runtime context (HaMS uses
    /// an internal runtime), registering liveness, readiness (initially false),
    /// startup probes, optional `SecretWatcher`, and graceful shutdown callback.
    pub fn start(
        settings: &HamsSettings,
        secret_watcher: Option<SecretWatcher>,
        ct: CancellationToken,
    ) -> Result<Self, HamsError> {
        let mut hams = Hams::new(settings.to_hams_config());

        let alive_probe = ProbeManual::new("de-be-alive", true);
        hams.alive_insert(Arc::new(alive_probe));

        let ready_probe = ProbeManual::new("de-be-ready", false);
        hams.ready_insert(Arc::new(ready_probe.clone()));

        let startup_probe = ProbeManual::new("de-be-startup", true);
        hams.startup_insert(Arc::new(startup_probe));

        let secret_watcher_handle = match secret_watcher {
            Some(watcher) => Some(
                hams.register_secret_watcher(watcher)
                    .map_err(HamsError::RegisterSecretWatcher)?,
            ),
            None => None,
        };

        hams.register_shutdown_closure(move || {
            info!("HaMS shutdown callback triggered, cancelling data-engine token");
            ct.cancel();
        })
        .map_err(HamsError::RegisterShutdownClosure)?;

        hams.start().map_err(HamsError::StartFailed)?;

        Ok(Self {
            hams,
            ready_probe,
            secret_watcher_handle,
        })
    }

    pub fn mark_ready(&self) {
        self.ready_probe.enable();
    }

    pub fn mark_not_ready(&self) {
        self.ready_probe.disable();
    }

    pub fn secret_watcher_handle(&self) -> Option<SecretWatcherHandle> {
        self.secret_watcher_handle.clone()
    }

    pub fn stop(&mut self) -> Result<(), HamsError> {
        self.hams.stop().map_err(HamsError::StopFailed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hams_settings_validation_rejects_empty_fields_and_zero_port() {
        let valid = HamsSettings {
            name: "data-engine-be".to_string(),
            version: "0.1.0".to_string(),
            address: "0.0.0.0:8079".parse().unwrap(),
        };
        assert!(valid.validate().is_ok());

        let mut bad = valid.clone();
        bad.name = "  ".to_string();
        assert_eq!(bad.validate(), Err(HamsConfigError::EmptyName));

        let mut bad = valid.clone();
        bad.version = "".to_string();
        assert_eq!(bad.validate(), Err(HamsConfigError::EmptyVersion));

        let mut bad = valid;
        bad.address = "0.0.0.0:0".parse().unwrap();
        assert_eq!(bad.validate(), Err(HamsConfigError::InvalidPort));
    }
}
