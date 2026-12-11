
# Photo Dedup Engine - developer tasks
set shell := ["bash", "-uc"]

default:
    @just --list

check:
    cargo fmt --all --check
    cargo clippy --workspace --all-targets -- -D warnings

build:
    cargo build --release

test:
    cargo test --workspace

# Generates the synthetic corpus described in the Build Spec, Section 11.1
fixtures:
    python3 scripts/gen_fixtures.py --out testdata/fixtures --count 500

# Full eval: prints precision/recall/false-merge against golden labels
eval:
    cargo run --release -p pd-cli -- eval --root testdata/fixtures --labels testdata/golden/labels.json

bench:
    cargo bench --workspace
