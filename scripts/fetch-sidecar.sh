#!/usr/bin/env bash
# fetch-sidecar.sh — скачивает llama-server (llama.cpp) под target triple
# Использование:
#   ./scripts/fetch-sidecar.sh                        # текущая платформа
#   ./scripts/fetch-sidecar.sh --all                  # все платформы
#   ./scripts/fetch-sidecar.sh --platform <triple>    # конкретная платформа
#   LLAMA_VERSION=b5046 ./scripts/fetch-sidecar.sh    # env override
#   ./scripts/fetch-sidecar.sh --version b5046        # arg override
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$REPO_ROOT"

VERSION="${LLAMA_VERSION:-b9566}"
TARGET_TRIPLE=""
FETCH_ALL=0

usage() {
  cat <<EOF
Usage: $0 [--all | --platform <triple>] [--version <v>]

Options:
  --all                 Скачать для всех поддерживаемых платформ
  --platform <triple>   Скачать только для указанного triple
  --version <v>         Версия llama.cpp (default: b5046, env: LLAMA_VERSION)
  -h, --help            Эта справка

Supported triples:
  aarch64-apple-darwin
  x86_64-apple-darwin
  x86_64-unknown-linux-gnu
  aarch64-unknown-linux-gnu
  x86_64-pc-windows-msvc
EOF
}

while [[ $# -gt 0 ]]; do
  case "$1" in
    --all) FETCH_ALL=1; shift ;;
    --platform) TARGET_TRIPLE="${2:-}"; shift 2 ;;
    --version) VERSION="${2:-}"; shift 2 ;;
    -h|--help) usage; exit 0 ;;
    *) echo "Unknown argument: $1" >&2; usage; exit 2 ;;
  esac
done

if [[ ! "$VERSION" =~ ^[A-Za-z0-9._-]+$ ]]; then
  echo "ERROR: invalid version '$VERSION'" >&2
  exit 2
fi

asset_for_triple() {
  case "$1" in
    aarch64-apple-darwin) echo "llama-${VERSION}-bin-macos-arm64.tar.gz" ;;
    x86_64-apple-darwin) echo "llama-${VERSION}-bin-macos-x64.tar.gz" ;;
    x86_64-unknown-linux-gnu) echo "llama-${VERSION}-bin-ubuntu-x64.tar.gz" ;;
    aarch64-unknown-linux-gnu) echo "llama-${VERSION}-bin-ubuntu-arm64.tar.gz" ;;
    x86_64-pc-windows-msvc) echo "llama-${VERSION}-bin-win-cpu-x64.zip" ;;
    *) echo "" ;;
  esac
}

SUPPORTED_TRIPLES="aarch64-apple-darwin x86_64-apple-darwin x86_64-unknown-linux-gnu aarch64-unknown-linux-gnu x86_64-pc-windows-msvc"

detect_current_triple() {
  local os arch
  os="$(uname -s)"
  arch="$(uname -m)"
  case "$os" in
    Darwin)
      case "$arch" in
        arm64) echo "aarch64-apple-darwin" ;;
        x86_64) echo "x86_64-apple-darwin" ;;
        *) echo "" ;;
      esac
      ;;
    Linux)
      case "$arch" in
        x86_64) echo "x86_64-unknown-linux-gnu" ;;
        aarch64) echo "aarch64-unknown-linux-gnu" ;;
        *) echo "" ;;
      esac
      ;;
    MINGW*|CYGWIN*|MSYS*)
      case "$arch" in
        x86_64|amd64) echo "x86_64-pc-windows-msvc" ;;
        *) echo "" ;;
      esac
      ;;
    *) echo "" ;;
  esac
}

fetch_for_triple() {
  local triple="$1"
  local asset
  asset="$(asset_for_triple "$triple")"
  if [[ -z "$asset" ]]; then
    echo "ERROR: unsupported triple '$triple'" >&2
    return 1
  fi

  local dest_dir="src-tauri/binaries/$triple"
  local dest_bin="$dest_dir/llama-server"
  local dest_bin_win="$dest_dir/llama-server.exe"
  local tmp_archive="/tmp/$asset"
  local tmp_extract="/tmp/llama-extract-$$"

  mkdir -p "$dest_dir"

  local exists_bin="$dest_bin"
  [[ "$triple" == *-pc-windows-msvc ]] && exists_bin="$dest_bin_win"

  # Идемпотентность: если бинарь уже есть, пропускаем
  if [[ -x "$exists_bin" ]]; then
    echo "[skip] $triple — $exists_bin уже существует"
    return 0
  fi

  local url="https://github.com/ggml-org/llama.cpp/releases/download/${VERSION}/${asset}"
  echo "[fetch] $triple ← $url"

  if ! command -v curl >/dev/null 2>&1; then
    echo "ERROR: curl не найден, установи curl" >&2
    return 1
  fi

  if ! curl -fsSL -o "$tmp_archive" "$url"; then
    echo "ERROR: скачивание $url провалилось (проверь LLAMA_VERSION=$VERSION)" >&2
    return 1
  fi

  rm -rf "$tmp_extract"
  mkdir -p "$tmp_extract"

  case "$asset" in
    *.zip)
      if ! command -v unzip >/dev/null 2>&1; then
        echo "ERROR: unzip не найден" >&2
        rm -rf "$tmp_extract" "$tmp_archive"
        return 1
      fi
      if ! unzip -q -o "$tmp_archive" -d "$tmp_extract"; then
        echo "ERROR: распаковка $tmp_archive провалилась" >&2
        rm -rf "$tmp_extract" "$tmp_archive"
        return 1
      fi
      ;;
    *.tar.gz|*.tgz)
      if ! command -v tar >/dev/null 2>&1; then
        echo "ERROR: tar не найден" >&2
        rm -rf "$tmp_extract" "$tmp_archive"
        return 1
      fi
      if ! tar -xzf "$tmp_archive" -C "$tmp_extract"; then
        echo "ERROR: распаковка $tmp_archive провалилась" >&2
        rm -rf "$tmp_extract" "$tmp_archive"
        return 1
      fi
      ;;
    *)
      echo "ERROR: неизвестный формат архива: $asset" >&2
      rm -rf "$tmp_extract" "$tmp_archive"
      return 1
      ;;
  esac

  # Ищем директорию с бинарями. Возможные layout'ы:
  #   - b5046: build/bin/...
  #   - b9566+: llama-${VERSION}/...  (плоская папка с бинарями)
  local src_dir=""
  if [[ -d "$tmp_extract/build/bin" ]]; then
    src_dir="$tmp_extract/build/bin"
  elif [[ -d "$tmp_extract/bin" ]]; then
    src_dir="$tmp_extract/bin"
  elif [[ -d "$tmp_extract/llama-${VERSION}" ]]; then
    src_dir="$tmp_extract/llama-${VERSION}"
  else
    # Fallback: ищем первую подпапку, содержащую llama-server
    for d in "$tmp_extract"/*/; do
      if [[ -f "${d}llama-server" || -f "${d}llama-server.exe" ]]; then
        src_dir="${d%/}"
        break
      fi
    done
  fi
  if [[ -z "$src_dir" ]]; then
    echo "ERROR: директория с бинарями не найдена в архиве $asset" >&2
    echo "Содержимое архива (top-level):"
    ls -1 "$tmp_extract" 2>/dev/null | sed 's/^/  /'
    rm -rf "$tmp_extract" "$tmp_archive"
    return 1
  fi

  # Копируем всё содержимое
  cp -R "$src_dir/." "$dest_dir/"

  local check_bin="$dest_bin"
  [[ "$triple" == *-pc-windows-msvc ]] && check_bin="$dest_bin_win"
  if [[ ! -f "$check_bin" ]]; then
    echo "ERROR: llama-server не найден после распаковки в $check_bin" >&2
    rm -rf "$tmp_extract" "$tmp_archive"
    return 1
  fi

  case "$triple" in
    *-pc-windows-msvc) ;;
    *)
      # chmod на бинарь и .dylib/.so
      find "$dest_dir" -maxdepth 1 -type f \( -name "llama-*" -o -name "*.dylib" -o -name "*.so" \) -exec chmod +x {} + 2>/dev/null || true
      ;;
  esac

  rm -rf "$tmp_extract" "$tmp_archive"
  echo "[ok] $triple — $check_bin готов"
}

main() {
  if [[ "$FETCH_ALL" -eq 1 ]]; then
    for triple in $SUPPORTED_TRIPLES; do
      fetch_for_triple "$triple"
    done
    return 0
  fi

  if [[ -n "$TARGET_TRIPLE" ]]; then
    fetch_for_triple "$TARGET_TRIPLE"
    return 0
  fi

  local current
  current="$(detect_current_triple)"
  if [[ -z "$current" ]]; then
    echo "ERROR: не удалось определить текущий triple (uname -sm: $(uname -sm))" >&2
    echo "Используй --all или --platform <triple>" >&2
    exit 1
  fi

  echo "[info] текущая платформа: $current, версия: $VERSION"
  fetch_for_triple "$current"
}

main
