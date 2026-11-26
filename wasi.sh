#!/bin/sh

set -u

export RUSTFLAGS='-C target_feature=+simd128'

cargo \
	build \
	--target wasm32-wasip1 \
	--profile release-wasi \
	--all-targets
