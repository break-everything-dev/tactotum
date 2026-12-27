#!/usr/bin/env bash
# What has to pass before a commit. CI runs the same.
# Usage: scripts/check.sh           everything except the window and the helper
#        scripts/check.sh window    the window, which needs Qt
#        scripts/check.sh helper    the helper on the phone, which needs the Android SDK
set -euo pipefail
cd "$(dirname "$0")/.."

if [[ "${1:-}" == helper ]]; then
    exec helper/build.sh --check
fi

# Without a name, cargo takes the crates in `default-members`.
crates=()
if [[ "${1:-}" == window ]]; then
    crates=(-p tactotum-window --all-features)
    # The window is tested without a screen.
    export QT_QPA_PLATFORM=offscreen
fi

cargo fmt --all --check
cargo clippy "${crates[@]}" --all-targets --locked -- -D warnings
cargo test "${crates[@]}" --locked --quiet
if [[ -z "${1:-}" ]]; then
    # The program from end to end, with a made-up phone.
    pretend=tactotum/pretend,tactotum-service/pretend
    cargo clippy -p tactotum -p tactotum-service --all-targets --features "$pretend" --locked -- -D warnings
    cargo test -p tactotum --features pretend --test pretend --locked --quiet
fi
if [[ "${1:-}" == window ]]; then scripts/check-qml.sh; fi
RUSTDOCFLAGS="-D warnings" cargo doc "${crates[@]}" --no-deps --document-private-items --locked --quiet
if command -v shellcheck >/dev/null; then git ls-files '*.sh' | xargs -r shellcheck; fi
if command -v cargo-deny >/dev/null; then cargo deny --log-level error check; fi
echo "All good."
