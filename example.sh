#!/bin/bash

wsm="./ints2arrow-ipc.wasm"

ints_per_bat=8192
ints_per_bat=1024
ints_per_bat=128
ints_per_bat=16

enable_lz4=true

run_wasi() {
	cat /dev/stdin |
		wasmtime \
			run \
			--env ENV_INTS_PER_BAT=$ints_per_bat \
			--env ENV_ENABLE_LZ4=$enable_lz4 \
			"${wsm}"
}

input1() {
	(
		printf '0000 0000'
		printf '0100 0000'
		printf '0200 0000'
	) |
		xxd -r -ps
}

input2() {
	dd \
		if=/dev/zero \
		bs=$((32 * 4)) \
		count=1 \
		status=none
}

input3() {
	dd \
		if=/dev/urandom \
		bs=$((32 * 4)) \
		count=1 \
		status=none
}

echo simple input
input1 | run_wasi | arrow-cat
echo

echo zeros
input2 | run_wasi | arrow-cat
echo

echo random
input3 | run_wasi | arrow-cat
echo

echo zeros size
input2 | run_wasi | wc -c
echo

echo random size
input3 | run_wasi | wc -c
echo

echo random size original
input3 | wc -c
echo
