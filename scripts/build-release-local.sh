#!/usr/bin/env bash
# ============================================================================
# Build the Windows and Linux release archives on this machine.
# ----------------------------------------------------------------------------
# GitHub Actions is only a convenience: every asset in a Release can be built
# locally, on a plain Linux box, with no CI minutes and no additional runtime
# for the end user. The result is the same pair of archives the workflow
# produces:
#
#   dist/techmart-<version>-linux-x86_64.tar.gz     (+ .sha256)
#   dist/techmart-<version>-windows-x86_64.zip      (+ .sha256)
#
# Requirements: rustup, deno, a C compiler for the host, mingw-w64 for the
# Windows target (`x86_64-w64-mingw32-gcc`). The musl cross toolchain used by
# the Linux build is downloaded into `.toolchains/` on first use (git-ignored),
# so no root access and no system package installation is needed.
#
# Usage:
#   scripts/build-release-local.sh v1.0.0
#   scripts/build-release-local.sh v1.0.0 --publish
#   scripts/build-release-local.sh v1.0.0 --no-verify
#
# Verification (fmt, clippy, backend tests, frontend checks) runs before the
# binaries are built; `--publish` then creates the GitHub Release for that tag
# and uploads dist/*.
# ============================================================================
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$root"

version=""
publish=false
verify=true
for arg in "$@"; do
  case "$arg" in
    --publish) publish=true ;;
    --no-verify) verify=false ;;
    -h | --help)
      sed -n '2,26p' "${BASH_SOURCE[0]}" | sed 's/^# \{0,1\}//'
      exit 0
      ;;
    -*)
      echo "unknown option: $arg" >&2
      exit 2
      ;;
    *)
      version="$arg"
      ;;
  esac
done

if [[ -z "$version" ]]; then
  echo "usage: $0 <version> [--publish] [--no-verify]" >&2
  echo "example: $0 v1.0.0 --publish" >&2
  exit 2
fi

linux_target="x86_64-unknown-linux-musl"
windows_target="x86_64-pc-windows-gnu"

# ---- 0. verification -------------------------------------------------------
# CI is not always available (exhausted Actions minutes), so the release gate
# runs here: nothing is packaged unless the same checks the workflow runs pass.
if [[ "$verify" == true ]]; then
  echo "→ verifying: fmt, clippy, backend tests, frontend checks"
  (
    cd backend
    cargo fmt --all -- --check
    cargo clippy --workspace --all-targets --all-features -- -D warnings
    cargo test --workspace
  )
  (
    cd frontend
    deno install --frozen
    deno task check
    deno task lint
    deno task test:unit
  )
else
  echo "→ skipping verification (--no-verify)"
fi

# ---- 1. toolchains ---------------------------------------------------------
musl_prefix="$root/.toolchains/x86_64-linux-musl-cross"
if [[ ! -x "$musl_prefix/bin/x86_64-linux-musl-gcc" ]]; then
  echo "→ downloading the musl cross toolchain (one time, ~110 MB)"
  mkdir -p "$root/.toolchains"
  curl -fsSL https://musl.cc/x86_64-linux-musl-cross.tgz \
    -o "$root/.toolchains/musl-cross.tgz"
  tar xzf "$root/.toolchains/musl-cross.tgz" -C "$root/.toolchains"
  rm -f "$root/.toolchains/musl-cross.tgz"
fi
export PATH="$musl_prefix/bin:$PATH"

if ! command -v x86_64-w64-mingw32-gcc >/dev/null 2>&1; then
  echo "error: mingw-w64 is missing (needed for $windows_target)" >&2
  exit 1
fi

rustup target add "$linux_target" "$windows_target" >/dev/null

# ---- 2. binaries -----------------------------------------------------------
# `build-standalone.ts` builds the static SvelteKit UI once per invocation and
# embeds it into the executable, so the archives need nothing but the binary.
echo "→ building $linux_target"
CC_x86_64_unknown_linux_musl="x86_64-linux-musl-gcc" \
CARGO_TARGET_X86_64_UNKNOWN_LINUX_MUSL_LINKER="x86_64-linux-musl-gcc" \
  deno run -A scripts/build-standalone.ts --target "$linux_target"

echo "→ building $windows_target"
deno run -A scripts/build-standalone.ts --target "$windows_target"

# ---- 3. archives -----------------------------------------------------------
rm -rf dist
deno run -A scripts/package-release.ts \
  --target "$linux_target" --version "$version" --out dist
deno run -A scripts/package-release.ts \
  --target "$windows_target" --version "$version" --out dist

ls -lh dist

# ---- 4. optional publish ---------------------------------------------------
if [[ "$publish" == true ]]; then
  if gh release view "$version" >/dev/null 2>&1; then
    echo "error: release $version already exists" >&2
    exit 1
  fi
  # Only this version's files: dist/ may hold earlier builds.
  assets=(
    "dist/techmart-$version-linux-x86_64.tar.gz"
    "dist/techmart-$version-linux-x86_64.tar.gz.sha256"
    "dist/techmart-$version-windows-x86_64.zip"
    "dist/techmart-$version-windows-x86_64.zip.sha256"
  )
  for asset in "${assets[@]}"; do
    [[ -f "$asset" ]] || { echo "error: missing $asset" >&2; exit 1; }
  done
  echo "→ publishing GitHub Release $version"
  gh release create "$version" "${assets[@]}" \
    --title "$version" \
    --generate-notes
  gh release view "$version" --json url,assets \
    --jq '"✔ " + .url, (.assets[] | "  " + .name + "  " + (.size|tostring) + " bytes")'
fi
