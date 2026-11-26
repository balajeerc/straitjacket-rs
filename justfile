# The gate. `just check` is what the pre-commit hook runs; `just check` plus
# the slow recipes below are the pre-push hook. There is no CI, so these are the
# whole of the gate — see `agent_rules/02-coding-guidelines.md`.

set shell := ["bash", "-c"]

default: check

# --- the fast half, every commit -------------------------------------------

typecheck:
    cargo check --all-targets

lint:
    cargo clippy --all-targets --all-features -- -D warnings

check-format:
    cargo fmt --all -- --check

format:
    cargo fmt --all

test:
    cargo test

test-coverage:
    cargo llvm-cov --all-features --ignore-filename-regex '(^tests/|^src/bin/)' --fail-under-lines 80 --fail-under-functions 80 --fail-under-regions 80

check-dependency-rules:
    cargo deny check

# Unused dependencies need cargo-udeps on nightly:
#   rustup toolchain add nightly
# Enable this in `check` once the nightly toolchain is pinned for the project.
check-unused:
    cargo +nightly udeps --all-targets

# Autofix the mechanical noise first, then read what is left.
fix: format
    cargo clippy --fix --allow-dirty --allow-staged -- -D warnings

# --- the slow half, pre-push -----------------------------------------------

build:
    cargo build --release

check-duplication:
    jscpd src --min-lines 10 --threshold 0

check-architecture:
    cargo run --quiet --bin architecture

report-architecture:
    cargo run --quiet --bin architecture -- --full

test-mutation:
    cargo mutants --exit-code

check-vulnerabilities:
    cargo deny check advisories

scan-osv:
    osv-scanner scan source --lockfile Cargo.lock .

scan-secrets:
    gitleaks git --redact --no-banner .

# --- the whole gate ---------------------------------------------------------

check: typecheck check-format lint check-dependency-rules check-duplication check-architecture test-coverage

hooks-install:
    ./scripts/install-hooks.sh
