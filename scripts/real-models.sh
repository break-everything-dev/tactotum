#!/usr/bin/env bash
# Lets a real model do small tasks on the made-up phone, and counts how many it gets right. No phone is needed.
# Usage: scripts/real-models.sh qwen3:4b            each task three times, in other words and on another phone each time
#        scripts/real-models.sh qwen3:4b 5 lamp     five times, only tasks with "lamp" in their name
# The models that it knows are in scripts/ollama.sh.
set -euo pipefail
cd "$(dirname "$0")/.."
. scripts/ollama.sh

model=${1:-}
times=${2:-3}
only=${3:-}
[[ $times =~ ^[1-9][0-9]?$ ]] || { echo "How often? A number from 1 to 99." >&2; exit 1; }

# Not the usual port, so that nobody else's Ollama is asked by mistake.
address=127.0.0.1:11567
trap stop_ollama EXIT
start_ollama "$model" "$address"
cargo run --locked --quiet -p tactotum-pilot --example real -- \
    ollama "$model" --address "http://$address" --times "$times" --only "$only" --show
