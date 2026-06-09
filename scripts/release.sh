#!/usr/bin/env bash
# release.sh — заглушка-инструкция для `pnpm tauri build`
# Этот скрипт НЕ собирает релиз автоматически — он:
#   1. Проверяет окружение
#   2. Напоминает про платформо-специфичные переменные (signing, notarization)
#   3. Делегирует сборку pnpm tauri build
#
# Полный pipeline релиза описан в .github/workflows/release.yml (M0.T4).
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$REPO_ROOT"

# Проверка синхронности версий (мягкая, не fatal)
if [[ -f scripts/sync-version.sh ]]; then
  PKG_VER="$(grep -E '^\s*"version"' package.json | head -n1 | sed -E 's/.*"version":\s*"([^"]+)".*/\1/')"
  TAURI_VER="$(grep -E '^\s*"version"' src-tauri/tauri.conf.json | head -n1 | sed -E 's/.*"version":\s*"([^"]+)".*/\1/')"
  CARGO_VER="$(grep -E '^version\s*=' src-tauri/Cargo.toml | head -n1 | sed -E 's/.*=\s*"([^"]+)".*/\1/')"

  if [[ -n "$PKG_VER" && -n "$TAURI_VER" && "$PKG_VER" != "$TAURI_VER" ]]; then
    echo "WARN: package.json ($PKG_VER) != tauri.conf.json ($TAURI_VER)" >&2
  fi
  if [[ -n "$PKG_VER" && -n "$CARGO_VER" && "$PKG_VER" != "$CARGO_VER" ]]; then
    echo "WARN: package.json ($PKG_VER) != Cargo.toml ($CARGO_VER)" >&2
  fi
fi

cat <<EOF
═══════════════════════════════════════════════════════════════
 release.sh — заглушка (см. .github/workflows/release.yml)
═══════════════════════════════════════════════════════════════

Перед релизом:
  1. Версии синхронны:    ./scripts/sync-version.sh <version>
  2. Sidecar-бинари есть:  ./scripts/fetch-sidecar.sh --all
  3. Тесты зелёные:        pnpm test && pnpm typecheck && pnpm lint
                          cargo test && cargo clippy -- -D warnings
  4. CHANGELOG.md обновлён

Платформо-специфичные переменные окружения:

  macOS (Developer ID):
    APPLE_SIGNING_IDENTITY="Developer ID Application: <Name> (<TeamID>)"
    APPLE_CERTIFICATE="<base64-pfx>"
    APPLE_CERTIFICATE_PASSWORD="<password>"
    APPLE_ID="<apple-id-email>"
    APPLE_PASSWORD="<app-specific-password>"
    APPLE_TEAM_ID="<TEAMID>"

  Windows (EV code signing):
    WINDOWS_CERT_FILE="<path-to-.pfx>"
    WINDOWS_CERT_PASSWORD="<password>"

  Linux:
    TAURI_SIGNING_PRIVATE_KEY="<path-or-env>"
    TAURI_SIGNING_PRIVATE_KEY_PASSWORD="<password>"

Запуск сборки:
  pnpm tauri build

Универсальный macOS binary (lipo):
  rustup target add aarch64-apple-darwin x86_64-apple-darwin
  pnpm tauri build --target universal-apple-darwin

EOF

# Проверяем, что pnpm есть
if ! command -v pnpm >/dev/null 2>&1; then
  echo "ERROR: pnpm не найден" >&2
  exit 1
fi

# Если передан флаг --run, реально запускаем сборку
if [[ "${1:-}" == "--run" ]]; then
  shift
  echo "[release] pnpm tauri build $*"
  exec pnpm tauri build "$@"
fi

# По умолчанию — только инструкции
echo "Этот скрипт ничего не собрал. Передай --run для запуска сборки:"
echo "  ./scripts/release.sh --run"
exit 0
