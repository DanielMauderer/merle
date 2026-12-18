#!/usr/bin/env bash
# Download the CC0 sample RAWs listed in testdata/raw-samples.txt.
#
# Source: raw.pixls.us — every listed file is released under CC0 1.0 (public
# domain). Checksums are the sha256 values published in the site's index
# (https://raw.pixls.us/data/filelist.sha256).
#
# Usage: scripts/fetch-samples.sh [--full] [OUT_DIR]   (default: testdata/raw)
#   default: the `quick` set (a few Canon files)
#   --full:  every sample, one per supported extension (~0.9 GB)
set -euo pipefail

BASE_URL="https://raw.pixls.us/data"
MANIFEST="$(dirname "$0")/../testdata/raw-samples.txt"

FULL=0
if [[ "${1:-}" == "--full" ]]; then
    FULL=1
    shift
fi
OUT_DIR="${1:-${MERLE_SAMPLES_DIR:-testdata/raw}}"

url_for() {
    # Spaces in camera directory names must be percent-encoded.
    printf '%s/%s' "$BASE_URL" "${1// /%20}"
}

verify() {
    printf '%s  %s\n' "$2" "$1" | sha256sum --check --status
}

# Fills ENTRIES with the manifest lines of the selected set.
ENTRIES=()
while IFS='|' read -r name set remote sha; do
    [[ -z "$name" || "$name" == \#* ]] && continue
    if [[ "$set" == quick || "$FULL" == 1 ]]; then
        ENTRIES+=("$name|$remote|$sha")
    fi
done <"$MANIFEST"

mkdir -p "$OUT_DIR"

for entry in "${ENTRIES[@]}"; do
    IFS='|' read -r name remote sha <<<"$entry"
    dest="$OUT_DIR/$name"

    if [[ -f "$dest" ]] && verify "$dest" "$sha"; then
        echo "ok       $name"
        continue
    fi

    echo "fetching $name  <-  $remote"
    # --globoff: paths may contain brackets, which curl would expand.
    curl --fail --location --retry 3 --silent --show-error --globoff \
        --output "$dest.part" "$(url_for "$remote")"

    if ! verify "$dest.part" "$sha"; then
        rm -f "$dest.part"
        echo "error: checksum mismatch for $name" >&2
        exit 1
    fi
    mv "$dest.part" "$dest"
done

{
    echo "# Sample RAW files"
    echo
    echo "Downloaded by \`scripts/fetch-samples.sh\` from <https://raw.pixls.us>."
    echo "All files are released under CC0 1.0 (public domain):"
    echo "<https://creativecommons.org/publicdomain/zero/1.0/>"
    echo
    echo "| File | Origin |"
    echo "| ---- | ------ |"
    for entry in "${ENTRIES[@]}"; do
        IFS='|' read -r name remote _ <<<"$entry"
        echo "| \`$name\` | <$(url_for "$remote")> |"
    done
} >"$OUT_DIR/LICENSE.md"

echo "done: $OUT_DIR"
