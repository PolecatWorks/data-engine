# Specification 17: Data-Engine Secrets Plumbing, Mount Hygiene & `hams::watcher` Readiness

- **Status**: `complete`
- **Repository**: `PolecatWorks/data-engine`
- **Derived From**: Canonical `PolecatWorks/Graphrag` `spec/architecture/secret-hot-reload-contract.md`, [backend-foundations.md](../architecture/backend-foundations.md), & `PolecatWorks/hams` (`hams::watcher`)
- **Depends On**: [Spec 01 (Scaffold & Config)](./01-scaffold-and-config-spec.md), [Spec 16 (Keycloak JWKS Auth)](./16-keycloak-jwks-auth-and-claims-spec.md), `PolecatWorks/hams` `0.4.0`

---

## 1. Overview & Operational Outcomes

Align `data-engine` (`de-be-container`, Helm chart, `garden.yml`, and `fluxcd-dev/data-engine.yaml`) with the ecosystem's zero-`subPath` secret mounting and `hams::watcher` hot-reload contract so that upcoming PostgreSQL (`db0-data-engine-user`), connector, LLM, and M2M credentials rotate automatically from day one.

### Operational Outcomes
1. **Remove `subPath` Override in `garden.yml`**: Remove the `subPath: config.yaml` override in `garden.yml` so Garden inherits the clean directory-level `/etc/de-be` mount already defined in `charts/data-engine/values.yaml`.
2. **Directory-Mounted Projected Secrets**: Mount `db0-data-engine-user` (already provisioned and pushed by `home-k8s`) as a read-only projected volume at `/etc/de-be/secrets` in `fluxcd-dev/data-engine.yaml` (and the ephemeral `de-be` Secret in `garden.yml`).
3. **CLI & File-Backed Secret Resolution**: Add `-s / --secrets-dir <DIR>` to `de-be-container/src/cli.rs` and wire `figment_file_provider_adapter::FileAdapter` into `AppConfig::load(...)` with mandatory whitespace trimming.
4. **HaMS & `hams::watcher` Wiring**: Integrate `hams` (`0.4.0`) into `de-be-container` (fulfilling the `:8079` HaMS sidecar architecture in `backend-foundations.md`) and register `hams::watcher::SecretWatcher` on `--secrets-dir` so future `PgPool`, connector, LLM, and M2M clients plug directly into the reload subscriber channel (`watch::Receiver<SecretSnapshot>`).

---

## 2. Architecture & Boot Flow

```mermaid
flowchart TD
    CLI["CLI (src/cli.rs)\n-c /etc/de-be/config.yaml\n-s /etc/de-be/secrets"] --> Loader["AppConfig::load\n(Figment + FileAdapter + DE_BE__)"]
    Loader --> Validate["AppConfig::validate() (Fail-Fast)"]
    Validate --> Watcher["hams::watcher::SecretWatcher::new(secrets_dir)"]
    Watcher --> Hams["Hams::new(:8079)\n+ register_secret_watcher(watcher)"]
    Hams --> Ready["/hams/alive, /hams/ready, /hams/metrics"]
    Watcher -->|"watch::Receiver<SecretSnapshot>"| ReloadLoop["App Secret Reload Task\n(re-load & validate config;\nupdate PgPool / M2M / connectors)"]
```

---

## 3. Code, Chart & Manifest Changes

### 3.1 Charts, Garden & FluxCD
- **`garden.yml`**:
  - Remove `subPath: config.yaml` from `data-engine` `volumeMounts` (use directory mount `/etc/de-be` with `readOnly: true`).
  - Mount the existing `de-be` Secret (lines 76–83) as a projected volume at `/etc/de-be/secrets` mapping `database_username` → `persistence/db/connection/username` and `database_password` → `persistence/db/connection/password`.
- **`charts/data-engine/templates/be-deployment.yaml` & `charts/data-engine/values.yaml`**:
  - Pass `-s /etc/de-be/secrets` to both `preflight` and `be` container commands when secrets volume is configured.
  - Switch liveness/readiness probes to HaMS (`:8079` `/hams/alive` & `/hams/ready`) once HaMS is wired in.
- **`fluxcd-dev/data-engine.yaml`**:
  - Add projected `secrets` volume mounting `db0-data-engine-user` at `/etc/de-be/secrets` (`readOnly: true`).

### 3.2 Rust Backend (`de-be-container/`)
- **`Cargo.toml`**:
  - Add `figment_file_provider_adapter = "~0.1"`, `hams = { git = "https://github.com/PolecatWorks/hams.git", branch = "main" }`, `tokio-util = "0.7"`, and `arc-swap = "1.7"`.
- **`src/cli.rs`**:
  - Add `#[arg(short = 's', long = "secrets-dir")] pub secrets_dir: Option<PathBuf>` to `Cli`.
- **`src/hams_tools.rs`**:
  - Define explicit `HamsSettings` (`name`, `version`, `address`), `HamsConfigError`, `HamsError`, and `HamsHarness` wrapping HaMS `0.4` (`ProbeManual` via `Arc`, `register_secret_watcher`, `register_shutdown_closure`).
- **`src/reload.rs`**:
  - Define explicit `SecretsWatcherSettings` (`name`, `debounce_ms`, `poll_interval_seconds`, `max_walk_depth`, `transient_retry_delay_ms`, `retry_initial_backoff_seconds`, `retry_max_backoff_seconds`), `SecretsWatcherConfigError`, typed `ReloadError`, `reload_once`, and `run_reload_loop` swapping `Arc<ArcSwap<AppConfig>>` and recording typed `Result<(), &ReloadError>` metrics on `SecretWatcherHandle`.
- **`src/config.rs`**:
  - Update `AppConfig::load(config_path: &Path, secrets_dir: Option<&Path>)` to wrap `Yaml::file(config_path)` with `FileAdapter::wrap(...).relative_to_dir(s_dir)` when `secrets_dir` is provided, failing fast if `secrets_dir` does not exist or is not a directory.
  - Add explicit `hams: HamsSettings`, `secrets_watcher: SecretsWatcherSettings`, and optional `database: Option<DatabaseConfig>` (with trimmed `username`/`password` and optional `role` for dual-role CNPG `SET ROLE db0_data_engine` readiness) to `AppConfig` and config YAML files — zero hardcoded operational defaults.
- **`src/main.rs`**:
  - Use a synchronous `fn main()` entrypoint with an explicit Tokio multi-thread runtime so HaMS (`Hams::start()`) initializes safely outside the Tokio runtime context.
  - In `Commands::Preflight`: verify config + secrets directory load and validate cleanly.
  - In `Commands::Start`: initialize `SecretWatcher` fail-fast (when `--secrets-dir` is set), bind the HTTP listener, start HaMS sidecar on `:8079`, enable readiness only after boot checks succeed, and spawn the `SecretSnapshot` reload listener tied to `CancellationToken` and `axum::serve(...).with_graceful_shutdown(...)`.

---

## 4. Test Strategy (Strict TDD)

### Unit Tests (`make test`)
1. **CLI Parsing (`src/cli.rs`)**: Verify `-s` and `--secrets-dir` parse cleanly for `start` and `preflight`.
2. **File-Backed Config Resolution (`src/config.rs`)**: Verify `FileAdapter` resolves secret files relative to `secrets_dir`, trims whitespace/newlines, validates `database.role`, and fails fast if `secrets_dir` is missing or a regular file.
3. **Secret Watcher Reload Loop (`src/reload.rs`)**: Simulate Kubernetes `..data` symlink swap in a temp `secrets_dir`, assert `AppConfig` reloads via `ArcSwap` and `SecretWatcherHandle::metrics()` records `reloads_succeeded_total == 1`; simulate invalid reload and assert `reloads_failed_total == 1` while previous valid config stays active.

### Integration & Chart Validation
1. `helm lint charts/data-engine` and `helm template charts/data-engine` confirm zero `subPath` usage.
2. `rg "subPath" garden.yml charts/ fluxcd-dev/` returns zero matches.
3. Run `make test` cleanly before marking `complete`.
