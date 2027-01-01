#!/usr/bin/env bash
# Fails if OS/windowing code appears outside src/platform 
set -euo pipefail

pattern='winit|softbuffer|target_os|cfg\((windows|unix|target_family)|windows::|winapi|objc2|android_activity'
hits=$(grep -rnE "$pattern" src --include='*.rs' | grep -v '^src/platform/' | grep -vE '^\S+:[0-9]+:\s*//' || true)
if [ -n "$hits" ]; then
    echo "Platform isolation violated (OS/windowing code outside src/platform):" >&2
    echo "$hits" >&2
    exit 1
fi
echo "platform isolation: ok"
