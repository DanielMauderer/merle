# merle — common tasks. Run `just` to list them.

# Pass recipe args through as "$@" so paths with spaces stay intact.
set positional-arguments

default:
    @just --list

# Build the whole workspace
build:
    cargo build --locked --workspace --all-targets

# Format all crates
fmt:
    cargo fmt --all

# Check formatting without writing (CI gate)
fmt-check:
    cargo fmt --all --check

# Clippy over every target, warnings are errors (CI gate)
lint:
    cargo clippy --locked --workspace --all-targets --all-features -- -D warnings

# Run the test suite
test:
    cargo nextest run --workspace --no-tests=pass

# Licenses and security advisories
deny:
    cargo deny check

# Spell check
typos:
    typos

# Everything CI runs
ci: fmt-check lint test deny typos

# Watch the workspace with bacon
watch:
    bacon clippy-all

# Run the culler
app *ARGS:
    cargo run -p merle-app -- "$@"

# Run the minimal viewer
view *ARGS:
    cargo run -p merle-view -- "$@"

# Download CC0 sample RAWs into testdata/raw (`--full`: one per extension, ~0.9 GB)
samples *ARGS:
    ./scripts/fetch-samples.sh "$@"

# Snapshot-test the quick RAW subset (downloads it first)
test-samples:
    ./scripts/fetch-samples.sh
    MERLE_SAMPLES_DIR=testdata/raw cargo nextest run -p merle-photo --test samples

# Snapshot-test every RAW sample, as CI does (downloads ~0.9 GB first)
test-samples-full:
    ./scripts/fetch-samples.sh --full
    MERLE_SAMPLES_DIR=testdata/raw MERLE_SAMPLES_SET=full cargo nextest run -p merle-photo --test samples
