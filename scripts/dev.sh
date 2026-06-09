#!/usr/bin/env bash
# dev.sh — обёртка над `pnpm tauri dev`
# - Проверяет наличие sidecar-бинаря для текущей платформы
# - Если бинаря нет — подсказывает запустить fetch-sidecar
# - Прокидывает переменные окружения (RUST_LOG по умолчанию info)
# - Принимает любые аргументы tauri cli
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$REPO_ROOT"

# Определяем target triple текущей платформы (та же логика, что в fetch-sidecar.sh)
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

TRIPLE="$(detect_current_triple)"
SIDECAR_PATH="src-tauri/binaries/${TRIPLE}/llama-server"

# Sidecar-бинарь в M0 не используется рантаймом (запуск sidecar — задача M1.T3),
# но мы предупреждаем, чтобы разработчик не забыл его скачать перед M1.
if [[ -n "$TRIPLE" && ! -x "$SIDECAR_PATH" ]]; then
  echo "════════════════════════════════════════════════════════════"
  echo " ⚠  Sidecar-бинарь не найден: $SIDECAR_PATH"
  echo "════════════════════════════════════════════════════════════"
  echo ""
  echo "Для M0 это не критично (sidecar не запускается), но перед M1.T3"
  echo "потребуется. Скачать:"
  echo "  ./scripts/fetch-sidecar.sh"
  echo ""
  echo "Продолжаю запуск dev-сервера…"
  echo ""
fi

# Дефолтный RUST_LOG, можно переопределить через env
export RUST_LOG="${RUST_LOG:-info}"

# Проверяем наличие pnpm
if ! command -v pnpm >/dev/null 2>&1; then
  echo "ERROR: pnpm не найден, установи его: npm i -g pnpm" >&2
  exit 1
fi

echo "[dev] triple: ${TRIPLE:-unknown}"
echo "[dev] RUST_LOG=$RUST_LOG"
echo "[dev] pnpm tauri dev $*"
echo ""

exec pnpm tauri dev "$@"
