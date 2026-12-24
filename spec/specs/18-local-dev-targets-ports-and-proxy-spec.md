# Spec 18: Local Dev Targets (`de-be-watch`, `de-fe-dev`), Port Registry & Angular Proxy

**Status:** `complete`  
**Derived From:** Canonical `PolecatWorks/Mfe-shell` `spec/architecture/local-dev-port-registry.md`  
**Last Updated:** 2026-12-24  

## Objective

Bring `data-engine` to full local watch/HMR parity with the rest of the PolecatWorks ecosystem on collision-free ports (`de-be` `:8083` HTTP / `:8093` HaMS reserved, `de-fe` `:3003`), while keeping container-internal defaults (`8080`/`8079`) intact for Kubernetes/Docker.

## Changes

1. **`Makefile`**:
   - Add overridable local dev port variables: `DE_BE_PORT ?= 8083`, `DE_BE_HEALTH_PORT ?= 8093`, `DE_FE_PORT ?= 3003`, and `GRAPHRAG_BASE_URL ?= http://localhost:8081/api/graphrag/v1`.
   - Add `dev`, `de-be-dev`, `de-be-watch` (`cargo watch -w src -w config -x 'run -- -c config/default.yaml start'` with `DE_BE__SERVICE__PORT=$(DE_BE_PORT)` and `DE_BE__VISUALS__GRAPHRAG_BASE_URL=$(GRAPHRAG_BASE_URL)`), and `de-fe-dev` (`npx ng serve --port $(DE_FE_PORT)`).
   - Scope `lsof` port cleanup strictly to `DE_BE_PORT`/`DE_BE_HEALTH_PORT` and `DE_FE_PORT`.
2. **Angular Dev Proxy (`de-fe-container`)**:
   - Add `de-fe-container/proxy.conf.json` forwarding `/api` → `http://localhost:8083`.
   - Wire `"proxyConfig": "proxy.conf.json"` into `de-fe-container/angular.json` under `serve-original.options` (port `3003`).
3. **Local Integration Test Runner (`integration-tests/run-tests-local.sh`)**:
   - Update default `LOCAL_BE_URL` to `http://localhost:8083` and update startup guidance to `make de-be-dev` / `make de-be-watch`.

## Test & Verification Strategy

- Run `make test` (`test-be`) and `make test-fe` to confirm all Rust and Angular unit tests pass.
- Validate `proxy.conf.json` and `angular.json` JSON syntax.
