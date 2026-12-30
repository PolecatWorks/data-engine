use std::fs;
use std::path::{Path, PathBuf};

fn repo_root() -> Option<PathBuf> {
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let parent = manifest_dir.parent()?;
    if parent.join(".github/workflows").exists() {
        Some(parent.to_path_buf())
    } else {
        None
    }
}

#[test]
fn test_standardized_workflow_files_exist_and_legacy_absent() {
    let Some(root) = repo_root() else {
        println!(
            "Skipping ci_workflows_test: not running in repository workspace (likely container build)"
        );
        return;
    };
    let workflows_dir = root.join(".github/workflows");

    let expected = [
        "pr-push.yaml",
        "merge_group.yaml",
        "merge_branch.yaml",
        "release.yaml",
        "prune.yaml",
    ];
    for file in expected {
        assert!(
            workflows_dir.join(file).is_file(),
            "Expected workflow file {} to exist",
            file
        );
    }

    let legacy = [
        "ci.yml",
        "de-be-docker-publish.yml",
        "de-fe-docker-publish.yml",
        "helm-ci-pr.yaml",
        "helm-ci-main.yaml",
        "integration-test.yaml",
        "skip-merge-queue.yml",
        "de-be-release.yml",
        "de-fe-release.yml",
        "helm-release.yml",
        "prune-gh-pages.yml",
        "cleanup-dev-packages.yml",
    ];
    for file in legacy {
        assert!(
            !workflows_dir.join(file).exists(),
            "Legacy workflow file {} should be removed",
            file
        );
    }
}

#[test]
fn test_pr_push_and_merge_group_workflows_contract() {
    let Some(root) = repo_root() else {
        return;
    };
    let workflows_dir = root.join(".github/workflows");

    let pr_push =
        fs::read_to_string(workflows_dir.join("pr-push.yaml")).expect("read pr-push.yaml");
    assert!(pr_push.contains("rust-pr-push.yml@main"));
    assert!(pr_push.contains("node-pr-push.yml@main"));
    assert!(pr_push.contains("helm-pr-push.yml@main"));

    let merge_group =
        fs::read_to_string(workflows_dir.join("merge_group.yaml")).expect("read merge_group.yaml");
    assert!(merge_group.contains("docker-merge_group.yaml@main"));
    assert!(merge_group.contains("helm-merge_group.yaml@main"));
    assert!(merge_group.contains("integration-test-merge_group.yaml@main"));
    assert!(merge_group.contains("ghcr.io/polecatworks/data-engine-be"));
    assert!(merge_group.contains("ghcr.io/polecatworks/data-engine-fe"));
}

#[test]
fn test_merge_branch_release_and_prune_workflows_contract() {
    let Some(root) = repo_root() else {
        return;
    };
    let workflows_dir = root.join(".github/workflows");

    let merge_branch = fs::read_to_string(workflows_dir.join("merge_branch.yaml"))
        .expect("read merge_branch.yaml");
    assert!(merge_branch.contains("docker-merge_branch.yaml@main"));
    assert!(merge_branch.contains("fluxcd-merge_branch.yaml@main"));

    let release =
        fs::read_to_string(workflows_dir.join("release.yaml")).expect("read release.yaml");
    assert!(release.contains("docker-release.yml@main"));
    assert!(release.contains("helm-release.yml@main"));

    let prune = fs::read_to_string(workflows_dir.join("prune.yaml")).expect("read prune.yaml");
    assert!(prune.contains("prune-gh-pages.yml@main"));
}

#[test]
fn test_dockerfile_helm_chart_and_garden_configs() {
    let Some(root) = repo_root() else {
        println!("Skipping test_dockerfile_helm_chart_and_garden_configs: outside repository root");
        return;
    };

    let dockerfile = fs::read_to_string(root.join("de-be-container/Dockerfile"))
        .expect("read de-be-container/Dockerfile");
    assert!(dockerfile.contains("FROM lukemathwalker/cargo-chef:latest-rust-1-bookworm AS chef"));
    assert!(dockerfile.contains("FROM buildcacherelease AS build"));
    assert!(dockerfile.contains("RUN cargo test -- --test-threads=1"));
    assert!(dockerfile.contains("RUN cargo build --release"));
    assert!(dockerfile.contains("RUN /usr/local/bin/de-be --help"));

    let chart_yaml = fs::read_to_string(root.join("charts/data-engine/Chart.yaml"))
        .expect("read charts/data-engine/Chart.yaml");
    assert!(chart_yaml.contains("name: data-engine"));

    let values_yaml = fs::read_to_string(root.join("charts/data-engine/values.yaml"))
        .expect("read charts/data-engine/values.yaml");
    assert!(values_yaml.contains("virtualService:"));
    assert!(values_yaml.contains("apiPrefix: /api/data-engine/v1"));

    let vs_template =
        fs::read_to_string(root.join("charts/data-engine/templates/virtualservice.yaml"))
            .expect("read charts/data-engine/templates/virtualservice.yaml");
    assert!(vs_template.contains("kind: VirtualService"));
    assert!(vs_template.contains(".Values.virtualService.enabled"));
    assert!(vs_template.contains(".Values.virtualService.apiPrefix"));

    let garden_yml = fs::read_to_string(root.join("garden.yml")).expect("read garden.yml");
    assert!(garden_yml.contains("name: data-engine"));
    assert!(garden_yml.contains("defaultNamespace: data-engine-pr-${var.pr-number}"));
    assert!(garden_yml.contains("name: get-be-sha"));
    assert!(garden_yml.contains("name: get-fe-sha"));

    assert!(root.join(".gardenignore").is_file());
    assert!(root.join("integration-tests/garden.yml").is_file());

    let makefile = fs::read_to_string(root.join("Makefile")).expect("read Makefile");
    assert!(makefile.contains("de-be-docker"));
    assert!(makefile.contains("squash-gh-pages"));
}
