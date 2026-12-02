#!/bin/bash
# Build the universal macOS DMG. Requires macOS, Xcode Command Line Tools,
# Node 22+, and rustup.
set -euo pipefail
cd "$(dirname "$0")/.."

if ! xcode-select -p >/dev/null 2>&1; then
  echo "Install Xcode Command Line Tools first: xcode-select --install" >&2
  exit 1
fi
if ! command -v rustup >/dev/null 2>&1; then
  echo "Install Rust from https://rustup.rs first." >&2
  exit 1
fi
node -e 'if (Number(process.versions.node.split(".")[0]) < 22) { console.error("Node 22 or newer is required."); process.exit(1) }'

# The build needs the pinned toolchain plus a slice for each architecture.
rustup toolchain install 1.99.1 --profile minimal --component rustfmt
rustup target add aarch64-apple-darwin x86_64-apple-darwin --toolchain 1.99.1

npm ci
npm run build:macos

echo
echo "DMG: $(pwd)/target/universal-apple-darwin/release/bundle/dmg/Clashfork_$(node -p 'require("./package.json").version')_universal.dmg"
