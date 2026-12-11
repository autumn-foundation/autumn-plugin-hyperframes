//! The tasks of this repository. Each CI step runs one of them.

use crate::{SELF_CHECK, Step, Task};

use std::path::Path;

use smop::prelude::*;
use smop::serde_json::Value;

/// The vendored files: npm package, tarball name, file in the package, file
/// in `assets/`. The version is the one in `assets/manifest.json`.
const VENDORED: &[(&str, &str, &str, &str)] = &[
    (
        "@hyperframes/player",
        "player",
        "dist/hyperframes-player.global.js",
        "hyperframes-player.global.js",
    ),
    (
        "@hyperframes/core",
        "core",
        "dist/hyperframe.runtime.iife.js",
        "hyperframe.runtime.iife.js",
    ),
];

/// Checks that each vendored file is byte for byte the file of the npm
/// tarball of the pinned version.
fn upstream(root: &Path) -> Result<()> {
    let manifest: Value = fs::read_json(root.join("assets/manifest.json"))?;
    let version = manifest["version"]
        .as_str()
        .context("assets/manifest.json has no version")?;
    let work = fs::temp_dir()?;
    for (package, name, file, asset) in VENDORED {
        let tarball = work.path().join(format!("{name}.tgz"));
        http::download(
            &format!("https://registry.npmjs.org/{package}/-/{name}-{version}.tgz"),
            &tarball,
        )?;
        let dir = work.path().join(name);
        archive::extract_tar_gz(&tarball, &dir)?;
        let want = fs::read_bytes(dir.join("package").join(file))?;
        let got = fs::read_bytes(root.join("assets").join(asset))?;
        ensure!(
            want == got,
            "assets/{asset} is not {file} of {package} {version}"
        );
        println!("assets/{asset} matches {package} {version}");
    }
    Ok(())
}

/// Checks that the plugin does not turn on the `embed-assets` feature of
/// autumn-web for the host app.
fn no_embed_assets(root: &Path) -> Result<()> {
    let tree = sh::cargo()
        .args([
            "tree",
            "--locked",
            "-e",
            "normal,features",
            "-i",
            "autumn-web",
        ])
        .dir(root)
        .echo()
        .output()?;
    ensure!(
        !tree.contains("embed-assets"),
        "autumn-web embed-assets is on in normal dependencies"
    );
    Ok(())
}

/// The tasks, in the order of `cargo xtask list`.
pub const TASKS: &[Task] = &[
    Task {
        name: "fmt",
        about: "Check the format of each crate.",
        steps: &[Step::Cargo(&["fmt", "--all", "--check"])],
    },
    Task {
        name: "clippy",
        about: "Lint each target with warnings denied.",
        steps: &[Step::Cargo(&[
            "clippy",
            "--locked",
            "--all-targets",
            "--",
            "-D",
            "warnings",
        ])],
    },
    Task {
        name: "self-check",
        about: "Lint and test the xtask crate: the task table and the CI guards.",
        steps: SELF_CHECK,
    },
    Task {
        name: "test",
        about: "Run each test: unit, integration and doc tests.",
        steps: &[Step::Cargo(&["test", "--locked"])],
    },
    Task {
        name: "doc",
        about: "Build the API docs with warnings denied.",
        steps: &[Step::CmdEnv(
            "warnings",
            &[("RUSTDOCFLAGS", "-D")],
            &["cargo", "doc", "--locked", "--no-deps"],
        )],
    },
    Task {
        name: "package",
        about: "Check that the crate packages with all embedded assets.",
        steps: &[Step::Cargo(&["package", "--locked"])],
    },
    Task {
        name: "no-embed-assets",
        about: "Check that the plugin does not turn on autumn-web embed-assets for the host app.",
        steps: &[Step::Run("no-embed-assets", no_embed_assets)],
    },
    Task {
        name: "msrv",
        about: "Check each target on the MSRV toolchain (1.97).",
        steps: &[Step::Toolchain(
            "1.97",
            &["check", "--locked", "--all-targets"],
        )],
    },
    Task {
        name: "js",
        about: "Run the init.js unit tests.",
        steps: &[Step::Cmd("node", &["--test", "tests/js/*.test.mjs"])],
    },
    Task {
        name: "upstream",
        about: "Check that the vendored HyperFrames files match the npm tarball of the pinned version.",
        steps: &[Step::Run("upstream", upstream)],
    },
    Task {
        name: "coverage",
        about: "Run the tests with coverage. Fail under 85% of the lines.",
        steps: &[Step::Cargo(&[
            "llvm-cov",
            "--locked",
            "--fail-under-lines",
            "85",
            "--summary-only",
        ])],
    },
    Task {
        name: "e2e-setup",
        about: "Install the e2e npm packages and Playwright Chromium (with system packages).",
        steps: &[
            Step::Cmd("npm", &["--prefix", "tests/e2e", "ci"]),
            Step::CmdIn(
                "tests/e2e",
                "npx",
                &["playwright", "install", "--with-deps", "chromium"],
            ),
        ],
    },
    Task {
        name: "e2e",
        about: "Build the demo and run the browser tests (init.js coverage >= 85%). Run e2e-setup first.",
        steps: &[
            Step::Cargo(&["build", "--locked", "--example", "hyperframes_demo"]),
            Step::Cmd("npm", &["--prefix", "tests/e2e", "test"]),
        ],
    },
];

/// The tasks of `cargo xtask ci`, in the order of the CI jobs.
pub const CI: &[&str] = &[
    "fmt",
    "clippy",
    "self-check",
    "test",
    "doc",
    "package",
    "no-embed-assets",
    "msrv",
    "js",
    "upstream",
    "coverage",
    "e2e-setup",
    "e2e",
];

/// The tasks that only run locally. CI does not run them.
pub const LOCAL: &[&str] = &[];
