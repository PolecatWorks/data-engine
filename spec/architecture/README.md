# Architecture, Contracts & Platform Standards (`data-engine`)

This directory holds cross-cutting technical architecture documents, backend chassis standards, CI/CD pipelines, and service-specific IAM bindings for **data-engine**. Product capabilities belong in [`spec/prds/`](../prds/README.md); ephemeral TDD implementation plans live in [`spec/specs/`](../specs/README.md).

## Architecture & Platform Documents

| Document | Scope |
| :--- | :--- |
| [backend-foundations.md](./backend-foundations.md) | Rust workspace layout (`de-be-container`), `clap` derive CLI, fail-fast `AppConfig` (`DE_BE__`), `thiserror` error taxonomy, HaMS health/metrics (`:8079`), and PostgreSQL reversible migrations. |
| [ci-cd-container-integration.md](./ci-cd-container-integration.md) | Multi-stage Docker builds (`de-be-container`, `de-fe-container`), per-component multi-arch GHCR workflows (`sward-warden` pattern), Helm OCI pipelines, and Garden ephemeral Kubernetes Robot Framework tests. |
| [keycloak-service-auth-contract.md](./keycloak-service-auth-contract.md) | `data-engine-api` JWKS verification, domain roles (`profile:run`, `query:run`, `compute:execute`, `dataset:admin`), `data_engine` quota/catalog claims, and M2M service accounts. |

## Canonical Cross-Repo Contracts (Owned Elsewhere)
- **Keycloak OIDC & Realm Claims**: Owned by `PolecatWorks/Mfe-shell` (`spec/architecture/keycloak-oidc-and-claims-contract.md`).
- **Shared Canvas Protocol (`MfeCanvasController`)**: Owned by `PolecatWorks/Mfe-shell` (`spec/architecture/shared-canvas-protocol.md`).
- **Hot-Reloadable Kubernetes Secrets & `hams::watcher`**: Owned by `PolecatWorks/Graphrag` (`spec/architecture/secret-hot-reload-contract.md`) and implemented in `PolecatWorks/hams`.
- **Local Development Port Registry & Dev-Server Topology**: Owned by `PolecatWorks/Mfe-shell` (`spec/architecture/local-dev-port-registry.md`).
