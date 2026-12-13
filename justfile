# merle — common tasks. Run `just` to list them.

# Pass recipe args through as "$@" so paths with spaces stay intact.
set positional-arguments

default:
    @just --list

# Build the whole workspace
build:
    cargo build --workspace --all-targets

# Format all crates
fmt:
    cargo fmt --all

# Check formatting without writing (CI gate)
fmt-check:
    cargo fmt --all --check

# Clippy over every target, warnings are errors (CI gate)
lint:
    cargo clippy --workspace --all-targets --all-features -- -D warnings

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

# Download CC0 Canon CR2/CR3 sample RAWs into testdata/raw
samples *ARGS:
    ./scripts/fetch-samples.sh "$@"
