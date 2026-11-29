# Agent Workspace Guidance & Specification Rules

> [!IMPORTANT]
> **Core Workflow Rule**:
> - **Product & Feature Changes**: **Update PRDs First** (`spec/prds/`) $\rightarrow$ **Derive Spec** (`spec/specs/`) $\rightarrow$ **Build Out** (Strict TDD Implementation).
> - **Architecture, Platform, IAM, CI/CD, & Pure Refactors**: **Update Architecture / Contract** (`spec/architecture/`) $\rightarrow$ **Derive Spec** (`spec/specs/`) $\rightarrow$ **Build Out**. Do **not** force non-product ops or chassis changes into `spec/prds/`.
> Never jump directly into source code implementation without completing and validating the PRD/Architecture and Spec phases first.

## Communication & Diagramming Standards
- **Relative Markdown Links**: Use relative Markdown links for file cross-references (e.g. `[PRD Index](./spec/prds/README.md)` or `[PRD Template](./spec/prds/PRD_TEMPLATE.md)`). Do NOT use `file:///` URLs inside Markdown files as IDE previewers cannot click them.
- **Mermaid Diagrams**: When describing domain concepts, system architectures, data flows, sequence flows, or process lifecycles, **always use Mermaid diagrams** (`mermaid` code blocks).

## Document Taxonomy & Ownership

| Document Type | Location | Owns | Lifespan |
| :--- | :--- | :--- | :--- |
| **PRD** | `spec/prds/` | **Why & What (Product)**: Problem statement, personas, user journeys, behavioral invariants, UX edge/error states, measurable success metrics, explicit non-goals, and risks. **Zero** Rust structs, SQL DDL, TypeScript interfaces, Angular/Tailwind classes, CLI flags, CI/CD YAML, or unit-test checklists. | Living (`draft` → `active` → `deprecated`); updated only when product behavior changes |
| **Architecture / Contract / ADR** | `spec/architecture/` | **Cross-cutting technical & ops decisions**: CI/CD pipelines, backend chassis (`backend-foundations`), Keycloak IAM contracts, and shared protocols. Cross-repo contracts must have **one canonical owner repo**; other repos link to it rather than copy-pasting. | Living / versioned |
| **Build Spec** | `spec/specs/` | **How (Engineering & TDD)**: Schemas, structs, endpoints, module paths, payload contracts, and unit/integration test strategies. | Ephemeral (`draft` → `complete` → `deprecated`); frozen once `complete` |
| **Research** | `spec/research/` | Exploratory technical evaluations, benchmarks, and trade-off analyses that inform PRDs and ADRs. | Reference |

## Input Routing & Classification Rules
- **Process & Workflow Inputs**: When the user provides feedback or instructions regarding *how we work*, development workflows, file locations, or process rules, immediately capture and document them in **[AGENTS.md](./AGENTS.md)**.
- **Research Inputs**: When the user requests exploratory research, technology evaluations, or background analysis, document the findings in **[spec/research/](./spec/research/)**. Use these research documents to inform and synthesize content into PRDs or Architecture docs.
- **Architecture, Platform, & Ops Inputs**: When the user provides feedback or instructions regarding CI/CD pipelines, backend foundations/chassis, Keycloak IAM contracts, or pure engineering refactors, capture them in **`spec/architecture/`** (not `spec/prds/`).
- **Product, Concept, & Feature Inputs**: When the user provides feedback or instructions regarding *what the system does for users*, new domain concepts, or product capabilities, guide and capture those inputs into **[spec/prds/](./spec/prds/)** using **[PRD_TEMPLATE.md](./spec/prds/PRD_TEMPLATE.md)**.

---

## Product & Task Workflow Rules

```mermaid
flowchart TD
    A[User Input / Request] --> B{Input Classification?}
    B -->|Process / Workflow Rule| C[Update AGENTS.md]
    B -->|Exploratory Research| D[Build Research Notes in spec/research/]
    B -->|Architecture / Platform / Ops| P[Update Architecture / ADR in spec/architecture/]
    B -->|Product / Feature / Concept| E[Review & Update PRDs in spec/prds/]
    D -->|Synthesize & Formalize| E
    D -->|Technical Trade-offs| P
    E --> F{PRD Too Long or Multi-Concept?}
    F -->|Yes| G[Refactor into Separate Focused PRDs]
    F -->|No| H[PRD Quality Gate & Consistency Check]
    G --> H
    H --> I[Update spec/prds/README.md]
    I --> J[Prompt User for Confirmation to Build Specs]
    P --> J
    J -->|User Approves| K[Create TDD Specs in spec/specs/]
    K --> L[Define Integration & Unit Test Strategies]
    L --> M[Update spec/specs/README.md]
    M --> N[Determine Execution Order & Run TDD Cycle]
```

### Research Phase (`spec/research/`)
1. **Build Research Base**: When research is requested, store technical evaluations, trade-offs, and exploratory findings in `spec/research/`.
2. **Indexing**: Update [spec/research/README.md](./spec/research/README.md) using relative links whenever a research document is created or updated.
3. **Synthesis**: Review research findings with the user and use them to construct or refine persistent PRDs in `spec/prds/` or Architecture docs in `spec/architecture/`.

### Phase 1: Feature Evaluation & PRD Management (`spec/prds/`)
1. **Review Existing PRDs**: When a new product capability is requested, first review existing PRDs in `spec/prds/` to determine if it fits within an existing PRD or warrants a new one.
2. **Use the Canonical Template**: All new or substantially updated PRDs MUST follow **[spec/prds/PRD_TEMPLATE.md](./spec/prds/PRD_TEMPLATE.md)** — including metadata (`Status`, `Owner`, `Last Updated`, `Related Specs`), Problem Statement, Personas & Access, Core Capabilities & User Journeys, Product Invariants & UX Edge/Error States, Measurable Success Metrics, Explicit Non-Goals, Risks/Trade-offs/Open Questions, and Cross-Repo Boundaries.
3. **PRD Status Lifecycle (`draft` -> `active` -> `deprecated`)**:
   - **`draft`**: Actively being authored or refined prior to implementation.
   - **`active`**: Represents current product truth. Updated only when product behavior, journeys, or invariants change.
   - **`deprecated`**: Superseded or retired capability; preserved with a pointer to its replacement.
4. **Strict PRD Boundary (No Implementation Leakage)**: PRDs MUST NOT contain Rust structs, SQL DDL, TypeScript interfaces, Angular/Tailwind classes, CLI flags, CI/CD YAML, or unit-test checklists. Keep implementation mechanics in `spec/specs/` and platform/ops standards in `spec/architecture/`.
5. **Modular PRD Structure**: Target ~100–200 lines per focused PRD. If a PRD becomes too long or begins covering multiple distinct domain concepts, split it into focused PRDs.
6. **Product Behavior Sync**: Whenever implementation updates alter user-facing behavior, domain invariants, or end-to-end journeys, sync the corresponding PRD in `spec/prds/`. (Pure internal refactors or schema tweaks stay in `spec/specs/` / `spec/architecture/`.)
7. **User Confirmation**: Once PRDs are updated/created and validated against the PRD Quality Gate, **explicitly ask the user** if they wish to proceed to creating build spec files (`spec/specs/`).

### Phase 2: Specification & TDD Test Planning (`spec/specs/`)
1. **Drive TDD Execution**: Spec files in `spec/specs/` are derived from PRDs or Architecture docs to serve as definitions for a Test-Driven Development (TDD) build process.
2. **Spec Status Lifecycle (`draft` -> `complete` -> `deprecated`)**:
   - **`draft`**: Spec is actively being authored or refined prior to implementation. Modifications are allowed **only** while in `draft` status.
   - **`complete`**: Marked once the spec features and tests are fully implemented. **A complete spec cannot be modified** except to transition its status to `deprecated`.
   - **`deprecated`**: Marked when a historical spec is superseded by a newer spec. Preserved for auditability.
3. **Clear Test Strategy**: Every spec file must clearly define:
   - Expected operational outcomes, schemas/structs, and payload contracts.
   - Comprehensive test strategy (prioritizing integration tests alongside unit tests).
4. **Preservation**: Spec files are preserved in `spec/specs/` to maintain historical auditability of what was built and why design choices evolved.
5. **Indexing & Linking**: Always update `spec/prds/README.md` and `spec/specs/README.md` using relative Markdown links whenever PRDs or specs are added or modified.

### Phase 3: Ordered Build & Implementation
1. **Dependency Sequencing**: Determine the appropriate build order across all spec files (`01` through `NN`).
2. **Feature Branch & PR Workflow**: **Do NOT push directly to the `main` branch**. Always create a dedicated feature branch (e.g. `feat/foundation-scaffold`), commit changes to the feature branch, push the feature branch to `origin`, and open a Pull Request (PR) using `gh pr create`.
3. **Strict TDD Execution**: Build out code using a strict TDD approach (Write failing integration/unit test -> Implement code -> Verify test passes -> Refactor).
4. **Per-Spec Verification Gate**: After completing implementation of a spec file, run **all backend unit tests** (`make test`), **frontend unit tests** (`make test-fe`), and **Robot Framework integration tests** (`./integration-tests/run-tests-local.sh` / `make robot-test`). Confirm clean pass before transitioning spec status to `complete` and progressing to the next spec file.
5. **Docker Image Builds & Pull Request Validation Checks (`sward-warden` Pattern)**:
   - If backend code (`de-be-container/`) is modified, verify the backend container build (`make de-be-docker`), which executes `cargo test -- --test-threads=1` and `cargo build --release` inside the multi-stage `cargo-chef` Dockerfile.
   - If frontend code (`de-fe-container/`) is modified, verify the frontend container build (`make de-fe-docker`).
   - CI follows the `PolecatWorks/sward-warden` pattern: per-component multi-arch Docker workflows (`de-be-docker-publish.yml` and `de-fe-docker-publish.yml`) build and push `:sha-<CONTENT_SHA>` images on PRs (skipping rebuilds in `merge_group` and `main` when the content SHA image already exists in GHCR), `helm-ci-pr.yaml` lints `charts/data-engine`, and `integration-test.yaml` runs ephemeral Kubernetes Robot Framework suites via Garden on `merge_group` (gated by `DE-BE CI Success`, `DE-FE CI Success`, `Helm CI Success`, and `integration`).
   - **Garden / Kubernetes Deployment Note**: For `make garden-test` running against Kubernetes, Garden resolves container images from GHCR (`ghcr.io/polecatworks/data-engine-be:sha-<SHA>`). Code changes to backend or frontend containers must be committed and pushed so CI builds and publishes the corresponding `:sha-<SHA>` images to GHCR before running Kubernetes integration tests.

---

## Dev Server Behaviour

Both dev servers have **watch/hot-reload enabled** — do **NOT** manually kill or restart them after making code changes.

| Server | Make Target | Watch Mechanism |
|---|---|---|
| Backend (Rust `de-be-container`) | `make de-be-watch` | `cargo watch` — recompiles & restarts on file save |
| Frontend (Angular MFE `de-fe-container`) | `make de-fe-dev` | `ng serve` with Native Federation HMR — hot-reloads on file save |

> **Rule**: After editing source files, simply save and let the watch process handle recompilation. Never run `kill`, `lsof`, or restart commands against the dev servers unless explicitly instructed by the user.

## Database Migrations & Watch Loops

- **Manual Intervention Danger**: Never manually alter database schemas (e.g. `ALTER TABLE` via `psql`) if there is an active `sqlx` migration (`.up.sql`) pending. This permanently desyncs the `_sqlx_migrations` table and causes the `make de-be-watch` process to enter an unrecoverable crash loop. Always let the backend startup automatically execute `.up.sql` migrations sequentially.
- **Reversible Migrations**: Every schema migration in `de-be-container/migrations/` MUST provide paired `<version>_<name>.up.sql` and `<version>_<name>.down.sql` scripts.
- **Strict Entity Dependencies**: Be extremely cautious when enforcing strict non-null database properties. Always backfill existing rows before enforcing strict non-null constraints on tables.

## Configuration Management & Loading Standards

- **CLI Argument Parsing (`clap` Derive)**: All command-line argument parsing MUST use `clap` with the `derive` feature (`#[derive(clap::Parser)]`, `#[derive(clap::Subcommand)]`, `#[derive(clap::Args)]`) in `src/cli.rs`. Manual `std::env::args` inspection or imperative `clap::Command` builder chains are prohibited.
- **Zero Direct Runtime Environment Variables**: Never read environment variables directly at runtime in handler, execution, or business logic code (e.g. via `std::env::var`, `std::env::var_os`, `process.env`, or similar).
- **Centralized Configuration Loader**: ALL configuration MUST be defined in configuration structs, provided via the centralized configuration loader (`AppConfig` / YAML configuration files loaded at startup with environment variable override prefix `DE_BE__`), and validated fail-fast during startup.
- **Modular Config Ownership & Delegated Validation**: Each domain module (`db`, `connectors`, `profiler`, `compute`, `sandbox`, `provenance`, `mcp`, `llm_tools`, `hams_tools`) must define and own its domain-specific configuration struct, its `.validate()` implementation, and the comprehensive unit tests for its validation rules. `AppConfig` (`src/config.rs`) composes these domain configs, delegates validation to each module, and tests top-level config loading, overrides, and delegation.
- **No Hardcoded Defaults in Runtime Code**: Using fallback defaults in runtime code (e.g. `.unwrap_or(...)`, `.unwrap_or_else(...)`, or hardcoded URLs/ports/timeouts) is strictly prohibited. If a configuration value is required for operation, it must be declared in the configuration schema, populated in configuration files, and verified in `AppConfig::validate()`.
- **Fail-Fast Validation**: Any missing, empty, or malformed configuration must fail immediately at service startup before opening database pools, binding listeners, or starting background workers.

## Error Handling Standards (`thiserror`)

- **No Stringly-Typed Errors (`Result<_, String>`)**: Returning `Result<_, String>` from module functions, validation methods, or initialization routines is prohibited.
- **Modular Typed Error Enums**: Each domain module (`config`, `db`, `connectors`, `profiler`, `compute`, `sandbox`, `provenance`, `mcp`, `llm_tools`, `hams_tools`) must define its own typed error enum deriving `thiserror::Error` (e.g., `ConfigError`, `DatabaseError`, `ConnectorError`, `ProfilerError`, `ComputeError`, `SandboxError`, `ProvenanceError`, `McpError`, `LlmError`, `HamsError`).
- **Transparent Delegation**: Top-level error types (such as `ConfigError`) must wrap domain errors using `#[error(transparent)]` and `#[from]` so callers can both propagate errors ergonomically with `?` and inspect specific typed variants in tests and error handlers.

## Sandboxed Execution & Provenance Standards

- **Mandatory AST & Plan Validation**: Dynamic SQL queries must be parsed and validated via `sqlparser-rs` and Apache DataFusion `LogicalPlan` prior to execution. Direct execution of unvalidated SQL strings is prohibited.
- **Isolated Code Execution**: Dynamic Python algorithm execution must run inside the configured `SandboxExecutor` (Linux namespace/seccomp jail or isolated sidecar worker) with zero outbound network access, read-only input Arrow buffers, and strict CPU, memory, and wall-clock timeout quotas.
- **Airtight Provenance**: Every query execution, join hypothesis probe, and sandboxed algorithm run must persist an immutable `ProvenanceRun` record capturing input dataset snapshots, semantic rules consulted, AST/code SHA-256 digest, and output digest.

## Boot-Time Validation & Code Refinement Standards

- **Fail-Fast Boot Sequence**: Validate all CLI arguments, configuration files, secrets, database connectivity, and migrations **before** starting HaMS (`/hams/alive`, `/hams/ready`) or binding the HTTP listener: `Parse CLI -> Load & validate config -> Connect DB & run migrations -> Init domain stores/clients -> Start HaMS & mark ready -> Bind HTTP listener`.
- **No Config Defaults / No Soft-Fail**: Operational configuration fields must be explicitly defined and validated. Never use `#[serde(default)]` for required settings, and never fall back to a default value when validation or loading fails—treat it as a fatal boot error.
- **Minimize `Option<T>`**: Never use `Option<T>` for required runtime dependencies or CLI plumbing (e.g., `--config`, `--secrets`, DB pools, auth config). Use `Option<T>` only where absence is a valid domain state (e.g., optional query filters or lookup results).
- **Propagate Errors with `?` & Never Swallow Errors**: Use `thiserror` + `#[from]` and propagate via `?` instead of nested `match`/`if let` blocks. Translate errors only at system boundaries (`IntoResponse`). Never discard fallible results via `let _ = ...`, `.ok()`, or `.unwrap_or_default()` on DB/deserialization reads.
- **Parse, Don't Validate & Minimize Ambiguity**: Parse raw inputs into strong types (`Url`, `SocketAddr`, `Uuid`, domain enums) at the boundary; avoid stringly-typed flags, duplicate routes, or `200 OK` error payloads.

## Build & Test Execution

- **Always Use `Makefile` Targets**: When running builds or tests, always use the `Makefile` rather than invoking `cargo`, `npm`, or `ng` directly. Run `make help` to see all available targets.
