//! The codegen for the FIXTURE schema — and for the schema's own node tree.
//!
//! The FIXTURE schema (`fixtures/fixture.capnp`) is deliberately OUTSIDE the
//! canonical contract tree: it is a schema no client has compiled. The
//! fixture host compiles it for itself (the way a real service compiles its
//! own contract) and publishes its node tree, so a client can address a
//! method of a schema it has never seen.
//!
//! Two artifacts come out of here:
//!
//!   * `OUT_DIR/fixture_capnp.rs` — the generated bindings, the fixture
//!     host's own copy;
//!   * `OUT_DIR/fixture_schema.bin` — the schema's node tree (the bytes
//!     `capnp compile -o-` produces): the contract's own
//!     `CodeGeneratorRequest`, published in the registry metadata so a client
//!     can walk it.
//!
//! PORTED from `smart-cli-ng/build.rs` (`compile_fixture`), which does the
//! same for the CLI's own test fixture.

use std::path::{Path, PathBuf};
use std::process::Command;

fn main() {
    let manifest_dir = PathBuf::from(
        std::env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR is always set for a build"),
    );
    let out_dir = PathBuf::from(std::env::var("OUT_DIR").expect("OUT_DIR is always set for a build"));
    let binary = std::env::var("CAPNP").unwrap_or_else(|_| "capnp".to_string());

    println!("cargo::rerun-if-changed=build.rs");
    println!("cargo::rerun-if-env-changed=CAPNP");
    compile_fixture(&binary, &manifest_dir, &out_dir);
}

/// Compile the fixture schema and write its node tree.
fn compile_fixture(binary: &str, manifest_dir: &Path, out_dir: &Path) {
    let fixture_dir = manifest_dir.join("fixtures");
    let fixture = fixture_dir.join("fixture.capnp");
    if !fixture.is_file() {
        panic!(
            "build.rs: the fixture schema is missing at {}",
            fixture.display()
        );
    }
    println!("cargo::rerun-if-changed={}", fixture.display());

    // The generated bindings: the fixture host's own copy of the schema.
    let mut command = capnpc::CompilerCommand::new();
    command
        .capnp_executable(binary)
        .src_prefix(&fixture_dir)
        .import_path(&fixture_dir)
        .default_parent_module(vec!["fixture".to_string()])
        .output_path(out_dir);
    command.file(&fixture);
    command.run().unwrap_or_else(|e| {
        panic!("build.rs: capnp compile of the fixture schema failed:\n{e:?}")
    });
    let generated = out_dir.join("fixture_capnp.rs");
    if !generated.is_file() {
        panic!("build.rs: the fixture schema produced no bindings");
    }

    // The node tree: the bytes `capnp compile -o-` produces — the contract's
    // own `CodeGeneratorRequest`, which a client walks to learn the
    // interface's type id, the method's ordinal and the struct shapes.
    let output = Command::new(binary)
        .arg("compile")
        .arg("-o-")
        .arg("--src-prefix")
        .arg(&fixture_dir)
        .arg(&fixture)
        .output()
        .unwrap_or_else(|e| panic!("build.rs: cannot run `{binary} compile -o-`: {e}"));
    if !output.status.success() {
        panic!(
            "build.rs: `{binary} compile -o-` failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
    std::fs::write(out_dir.join("fixture_schema.bin"), &output.stdout)
        .unwrap_or_else(|e| panic!("build.rs: cannot write the fixture node tree: {e}"));
}
