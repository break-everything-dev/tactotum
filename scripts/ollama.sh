# To be read by scripts that ask real models. `start_ollama MODEL ADDRESS` fetches Ollama and the model and has it listen
# at that address; `stop_ollama` ends it.
# Ollama and the models come from their makers and are checked against the values below. They are kept in
# target/ollama, or where TACTOTUM_OLLAMA says. An Ollama that is installed on this computer is left alone.
# shellcheck shell=bash

readonly VERSION=0.40.26
readonly SHA256=af4d3fd9162092b20626fcf1c28903d45fffe4b32a58a10343121467122a802d
# A name such as qwen3:4b may stand for another model tomorrow. These are the ones that docs/pilot.md speaks of.
declare -rA MODELS=(
    [qwen3:1.7b]=8f68893c685c3ddff2aa3fffce2aa60a30bb2da65ca488b61fff134a4d1730e7
    [qwen3:4b]=359d7dd4bcdab3d86b87d73ac27966f4dbb9f5efdfcc75d34a8764a09474fae7
    [qwen3.5:4b]=d8b0f5e9760cd1682034f292d7ef72ec46f432149be0df7574bf2d6e92e38c04
    [qwen3.5:9b]=56671c2ab9385f9cfcb404638e32cd62d88e3501d44822208363c010179a3c90
    [qwen3-vl:4b-instruct]=84f7ed8042fa7cdbd902f7dcb7d0370e032095047cc3244179f263b77b5bc318
    [qwen3-vl:8b-instruct]=70e58e37beb15464e19aa903dedb2cba828b89c0fb186f75ff2738c7347b96eb
    [gemma4:e4b]=dc35e8d9c6061baa6f0fa870975ab6932e2542b579b13ea0f199fa4bb7300c9c
)

start_ollama() {
    local -r model=$1 address=$2 home=${TACTOTUM_OLLAMA:-$PWD/target/ollama}
    local -r digest=${MODELS[${model:-none}]:-}
    [[ -n $digest ]] || { echo "Name one of these models: ${!MODELS[*]}" >&2; exit 1; }
    mkdir -p "$home/models"
    if [[ ! -x $home/$VERSION/bin/ollama ]]; then
        local -r archive=$home/ollama.tar.zst
        curl --fail --location --silent --show-error --output "$archive" \
            "https://github.com/ollama/ollama/releases/download/v$VERSION/ollama-linux-amd64.tar.zst"
        echo "$SHA256  $archive" | sha256sum --check --quiet || { rm "$archive"; exit 1; }
        # What is left of an earlier try would be in the way.
        rm -rf "$home/unpacking" "${home:?}/$VERSION"
        mkdir "$home/unpacking"
        # What graphics cards need is large, and is not needed here.
        tar --extract --zstd --file "$archive" --directory "$home/unpacking" --exclude='*cuda*' --exclude='*vulkan*'
        rm "$archive"
        mv "$home/unpacking" "$home/$VERSION"
    fi

    local -r ollama=(env "HOME=$home" "OLLAMA_HOST=$address" "OLLAMA_MODELS=$home/models" OLLAMA_NUM_PARALLEL=1
        OLLAMA_MAX_LOADED_MODELS=1 "$home/$VERSION/bin/ollama")
    "${ollama[@]}" serve >"$home/serve.log" 2>&1 &
    ollama_server=$!
    for _ in {1..100}; do
        if curl --silent --fail --output /dev/null "http://$address/api/version"; then break; fi
        kill -0 "$ollama_server" 2>/dev/null || { tail -20 "$home/serve.log" >&2; exit 1; }
        sleep 0.2
    done

    "${ollama[@]}" pull "$model" >"$home/pull.log" 2>&1 || { tail -5 "$home/pull.log" >&2; exit 1; }
    # Ollama checks each part against the list of parts, and notes which list that was.
    grep --quiet "sha256:$digest" "$home/models/manifests/registry.ollama.ai/library/${model/://}" || {
        echo "$model is not the model that it was when this was written." >&2
        exit 1
    }
}

stop_ollama() {
    [[ -n ${ollama_server:-} ]] || return 0
    kill "$ollama_server" 2>/dev/null || true
    wait "$ollama_server" 2>/dev/null || true
}
