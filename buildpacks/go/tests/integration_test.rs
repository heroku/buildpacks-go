// Required due to: https://github.com/rust-lang/rust/issues/95513
#![allow(unused_crate_dependencies)]

use libcnb_test::{BuildConfig, ContainerConfig, TestRunner, assert_contains, assert_not_contains};
use std::{env::consts, time::Duration};

const DEFAULT_BUILDER: &str = "heroku/builder:26";

struct IntegrationTestConfig {
    target: String,
    builder: String,
    fixture: String,
}

impl IntegrationTestConfig {
    fn new<S: Into<String>>(fixture: S) -> Self {
        let builder =
            std::env::var("INTEGRATION_TEST_BUILDER").unwrap_or(DEFAULT_BUILDER.to_string());
        let target = match (builder.as_str(), consts::ARCH) {
            // Compile the buildpack for arm64 if the builder supports multi-arch and the host is ARM64.
            // This happens in CI and on developer machines with Apple silicon.
            ("heroku/builder:24" | "heroku/builder:26", "aarch64") => {
                "aarch64-unknown-linux-musl".to_string()
            }
            // Compile the buildpack for arm64 if an arm64-specific builder is chosen.
            // Used to run cross-arch integration tests from machines with Intel silicon.
            (b, _) if b.ends_with("arm64") => "aarch64-unknown-linux-musl".to_string(),
            (_, _) => "x86_64-unknown-linux-musl".to_string(),
        };
        let fixture = format!("tests/fixtures/{}", fixture.into());
        Self {
            target,
            builder,
            fixture,
        }
    }
}

impl From<IntegrationTestConfig> for BuildConfig {
    fn from(integration_test_config: IntegrationTestConfig) -> BuildConfig {
        let mut build_config = BuildConfig::new(
            integration_test_config.builder,
            integration_test_config.fixture,
        );
        build_config.target_triple(integration_test_config.target);
        build_config
    }
}

fn test_go_fixture(fixture: &str, expect_loglines: &[&str], refute_loglines: &[&str]) {
    let build_config: BuildConfig = IntegrationTestConfig::new(fixture).into();
    TestRunner::default().build(build_config, |ctx| {
        let logs = format!("{}\n{}", ctx.pack_stdout, ctx.pack_stderr);
        for expect_line in expect_loglines {
            assert_contains!(logs, expect_line);
        }
        for refute_line in refute_loglines {
            assert_not_contains!(logs, refute_line);
        }

        let port = 8080;
        ctx.start_container(ContainerConfig::new().expose_port(port), |container| {
            std::thread::sleep(Duration::from_secs(5));
            let addr = container.address_for_port(port);
            let resp = ureq::get(&format!("http://{addr}"))
                .call()
                .expect("request to container failed")
                .body_mut()
                .read_to_string()
                .expect("response read error");

            assert_contains!(resp, fixture);
        });
    });
}

#[test]
#[ignore = "integration test"]
fn test_basic_http_116() {
    test_go_fixture(
        "basic_http_116",
        &[
            "Detected Go version requirement: ~1.16.2",
            "Resolved Go version: go1.16.",
            "Installing go1.16.",
        ],
        &[],
    );
}

#[test]
#[ignore = "integration test"]
fn test_vendor_gorilla_117() {
    test_go_fixture(
        "vendor_gorilla_117",
        &[
            "Detected Go version requirement: =1.17.8",
            "Installing go1.17.8",
            "Using vendored Go modules",
        ],
        &["downloading github.com/gorilla/mux v1.8.0"],
    );
}

#[test]
#[ignore = "integration test"]
fn test_modules_gin_121() {
    test_go_fixture(
        "modules_gin_121",
        &[
            "Detected Go version requirement: =1.21",
            "Installing go1.21",
            "downloading github.com/gin-gonic/gin v1.8.1",
        ],
        &[],
    );
}

#[test]
#[ignore = "integration test"]
fn test_worker_http_118() {
    test_go_fixture(
        "worker_http_118",
        &[
            "Detected Go version requirement: ~1.18.1",
            "Installing go1.18.",
            "Registering launch processes:",
            "Running `go install -tags heroku example.com/worker_http_118/cmd/web example.com/worker_http_118/cmd/worker`",
        ],
        &[],
    );
}

#[test]
#[ignore = "integration test"]
fn test_basic_http_119() {
    test_go_fixture(
        "basic_http_119",
        &[
            "Detected Go version requirement: ~1.19.4",
            "Installing go1.19.",
        ],
        &[],
    );
}

#[test]
#[ignore = "integration test"]
fn test_procfile_http_123() {
    let build_config: BuildConfig = IntegrationTestConfig::new("procfile_http_123").into();
    TestRunner::default().build(build_config, |ctx| {
        assert_contains!(ctx.pack_stdout, "Detected Go version requirement: =1.23");
        assert_contains!(ctx.pack_stdout, "Installing go1.23.");
        assert_contains!(ctx.pack_stdout, "Skipping launch process registration");
        assert_not_contains!(ctx.pack_stdout, "Registering launch processes");
    });
}

#[test]
#[ignore = "integration test"]
fn test_vendor_fasthttp_120() {
    test_go_fixture(
        "vendor_fasthttp_120",
        &[
            "Detected Go version requirement: =1.20",
            "Installing go1.20.",
            "Using vendored Go modules",
        ],
        &["downloading github.com/valyala/fasthttp"],
    );
}

#[test]
#[ignore = "integration test"]
fn test_basic_http_122() {
    test_go_fixture(
        "basic_http_122",
        &[
            "Detected Go version requirement: ~1.22.0",
            "Installing go1.22.",
        ],
        &[],
    );
}

#[test]
#[ignore = "integration test"]
fn test_go_artifact_caching() {
    let build_config: BuildConfig = IntegrationTestConfig::new("basic_http_116").into();
    TestRunner::default().build(build_config, |ctx| {
        assert_contains!(ctx.pack_stdout, "Installing go1.16.",);
        let config = ctx.config.clone();
        ctx.rebuild(config, |ctx| {
            assert_contains!(ctx.pack_stdout, "Reusing go1.16.");
        });
    });
}

#[test]
#[ignore = "integration test"]
fn test_go_binary_arch() {
    let integration_config = IntegrationTestConfig::new("basic_http_122");
    let (contains, not_contain) = match integration_config.target.as_str() {
        "aarch64-unknown-linux-musl" => (["(linux-arm64)", "linux-arm64.tar.gz"], "amd64"),
        _ => (["(linux-amd64)", "linux-amd64.tar.gz"], "arm64"),
    };

    let build_config: BuildConfig = integration_config.into();
    TestRunner::default().build(build_config, |ctx| {
        for contain in contains {
            assert_contains!(ctx.pack_stdout, contain);
        }
        assert_not_contains!(ctx.pack_stdout, not_contain);
    });
}

#[test]
#[ignore = "integration test"]
fn test_environment_variables_passed_to_subprocesses() {
    let build_config: BuildConfig = IntegrationTestConfig::new("worker_http_118").into();
    TestRunner::default().build(build_config, |ctx| {
        assert_not_contains!(ctx.pack_stdout, "internal/goarch");

        // Rebuild with GOFLAGS="-v -n -a" to make Go commands verbose, print commands, and force rebuild
        // Asserts that user provided env vars are passed to subprocesses
        let mut rebuild_config = ctx.config.clone();
        rebuild_config.env("GOFLAGS", "-v -n -a");

        ctx.rebuild(rebuild_config, |ctx| {
            assert_contains!(ctx.pack_stdout, "internal/goarch");
            assert_contains!(ctx.pack_stdout, "Found `GO` prefixed environment variables");
        });
    });
}

#[test]
#[ignore = "integration test"]
fn test_cnb_exec_env_test() {
    let mut build_config: BuildConfig = IntegrationTestConfig::new("go_test_125").into();
    build_config.env("CNB_EXEC_ENV", "test");

    TestRunner::default().build(build_config, |ctx| {
        let logs = format!("{}\n{}", ctx.pack_stdout, ctx.pack_stderr);
        assert_contains!(logs, "Go toolchain available at runtime");

        let output = ctx.run_shell_command("go version").stdout;
        assert_contains!(output, "go version go1.25.");

        let gomodcache = ctx.run_shell_command("printenv GOMODCACHE").stdout;
        assert_contains!(gomodcache, "go_deps");

        let test_output = ctx.run_shell_command("go test -tags heroku ./...").stdout;
        assert_contains!(test_output, "ok");
    });
}

#[test]
#[ignore = "integration test"]
fn test_cnb_exec_env_test_reuses_production_modules_cache() {
    let build_config: BuildConfig = IntegrationTestConfig::new("go_test_125").into();

    TestRunner::default().build(build_config, |ctx| {
        let mut rebuild_config = ctx.config.clone();
        rebuild_config.env("CNB_EXEC_ENV", "test");

        ctx.rebuild(rebuild_config, |ctx| {
            assert_contains!(ctx.pack_stdout, "Reusing Go modules cache");

            let gomodcache = ctx.run_shell_command("go env GOMODCACHE").stdout;
            assert_not_contains!(gomodcache, "go_deps");

            let test_output = ctx.run_shell_command("go test -tags heroku ./...");
            assert_contains!(test_output.stdout, "ok");
            assert_contains!(test_output.stderr, "go: downloading");
        });
    });
}
