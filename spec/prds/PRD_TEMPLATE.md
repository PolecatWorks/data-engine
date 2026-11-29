# PRD: <Feature or Capability Title>

- **Status**: `draft` <!-- draft | active | deprecated -->
- **Owner**: `<team or person>`
- **Last Updated**: `YYYY-MM-DD`
- **Related Specs**: `[NN-example-spec.md](../specs/NN-example-spec.md)`
- **Canonical Contracts**: <!-- Link to `spec/architecture/` or canonical owner repo docs; do NOT duplicate schemas here -->

> [!NOTE]
> **PRD Scope Rule**: A PRD defines **Why** and **What** (product intent, user journeys, behavioral invariants, and measurable outcomes). It must **not** contain Rust structs, SQL DDL, TypeScript interfaces, Angular/Tailwind markup, CLI flags, CI/CD YAML, or unit-test checklists — those belong in [`spec/specs/`](../specs/README.md) or `spec/architecture/`.

---

## 1. Problem Statement & Why Now

<!-- What user, operator, or business pain exists today? What fails or breaks without this capability, and why does solving it matter now? -->

---

## 2. Target Personas & Access

| Persona | Goal / Job-to-be-Done | Role / Permission Boundary |
| :--- | :--- | :--- |
| `<e.g., Data Steward>` | `<Primary job-to-be-done>` | `<e.g., DataAgentAdmins — can verify/reject>` |
| `<e.g., Analyst User>` | `<Primary job-to-be-done>` | `<e.g., DataAgentUsers — read & explore>` |

---

## 3. Core Capabilities & User Journeys

<!-- Describe the high-level capabilities and end-to-end user journeys. Use Mermaid diagrams (`sequenceDiagram`, `flowchart`, or `stateDiagram-v2`) to illustrate lifecycles and multi-actor flows. -->

```mermaid
sequenceDiagram
    actor User
    participant System
    User->>System: Perform action
    System-->>User: Observable product outcome
```

### Key Capabilities
- **Capability 1**: `<Observable user/domain outcome>`
- **Capability 2**: `<Observable user/domain outcome>`

---

## 4. Product Invariants & UX Edge / Error States

### Behavioral Invariants
<!-- Non-negotiable product rules (e.g., fail-fast sampling disclosure, active-focus lock, zero silent fallback, epistemic verification gates). -->
- **Invariant 1**: `<Rule that must always hold>`

### Edge, Failure & Degraded States
| Scenario | Expected User / Caller Experience |
| :--- | :--- |
| **Empty / First-Run State** | `<Guidance or onboarding shown when no data exists>` |
| **Loading / Long-Running Work** | `<Progress indication, timeout, or cancellation behavior>` |
| **Validation / Conflict Error** | `<Clear feedback and recovery path without data loss>` |
| **Auth / Permission Denied (`401` / `403`)** | `<Explicit access-denied experience; no silent fallback>` |
| **Upstream Dependency Degraded** | `<Explicit degraded-mode indicator or fail-fast error>` |

---

## 5. Measurable Success Metrics & Benchmarks

<!-- Define concrete, testable product outcomes: accuracy/trap pass rates, latency/scale targets, or user/workflow efficiency KPIs. -->

| Metric / Benchmark | Target | How Measured |
| :--- | :--- | :--- |
| `<e.g., Trap avoidance / accuracy>` | `<e.g., 100% pass on TRAP-01..05>` | `<Benchmark / evaluation suite>` |
| `<e.g., Interactive response SLA>` | `<e.g., p95 < 2s for <= 10k rows>` | `<Integration / load telemetry>` |

---

## 6. Explicit Non-Goals / Out of Scope

<!-- Clearly state what this PRD deliberately does NOT cover or defers to future phases to prevent scope creep. -->
- `<Explicitly excluded capability or phase>`
- `<Explicitly excluded capability or phase>`

---

## 7. Risks, Trade-offs & Open Questions

- **Risks & Mitigations**: `<e.g., PII exposure in samples, concurrent edit conflicts, eventual consistency>`
- **Key Trade-offs**: `<e.g., simplicity vs. flexibility, strict fail-fast vs. partial results>`
- **Open Questions**:
  - [ ] `<Unresolved product question to settle before moving status to active>`

---

## 8. Cross-Repo Boundaries

<!-- List upstream/downstream repositories and link to the single canonical contract doc. Do NOT copy-paste shared IAM, canvas, or API schemas across repos. -->

| Dependency / Consumer | Direction | Canonical Contract |
| :--- | :--- | :--- |
| `<e.g., Mfe-shell>` | `Upstream / Downstream` | `<Link to canonical architecture/contract doc>` |

---

## PRD Quality Gate (Pre-Review Checklist)

- [ ] Metadata header (`Status`, `Owner`, `Last Updated`, `Related Specs`) is complete.
- [ ] Problem statement, personas, measurable metrics, explicit non-goals, and risks are filled in.
- [ ] Contains **zero** source code, structs/interfaces, SQL DDL, CSS/Tailwind classes, CI/CD YAML, or file paths.
- [ ] Indexed in [`spec/prds/README.md`](./README.md) with relative Markdown links.
