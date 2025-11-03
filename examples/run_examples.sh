#!/bin/bash

js_dir="js"
ts_dir="ts"

if [ -d "$js_dir" ]; then
  for dir in "$js_dir"/*; do
    if [ -f "$dir/main.js" ]; then
      echo "Running: $dir/main.js"
      cargo run run "$dir/main.js"
    fi
  done
fi

if [ -d "$ts_dir" ]; then
  for dir in "$ts_dir"/*; do
    if [ -f "$dir/main.ts" ]; then
      echo "Running: $dir/main.ts"
      cargo run run "$dir/main.ts"
    fi
  done
fi
