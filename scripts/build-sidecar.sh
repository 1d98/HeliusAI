#!/usr/bin/env bash
# build-sidecar.sh — сборка llama-server из исходников
# ВАЖНО: используется ТОЛЬКО когда prebuilt-бинарь с GitHub Releases недоступен
#        (неподдерживаемая платформа, нужна кастомная сборка с патчами и т.п.)
# По умолчанию используй fetch-sidecar.sh — он быстрее на порядки.
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$REPO_ROOT"

VERSION="${LLAMA_VERSION:-b5046}"

# TODO(build-from-source): реализовать полную сборку под все целевые triple.
# Это требует:
#   1. Клонировать https://github.com/ggml-org/llama.cpp @ $VERSION
#   2. Применить submodule init (third-party зависимости ~GiB)
#   3. cmake -B build -DGGML_NATIVE=OFF -DGGML_METAL=ON (macOS) / -DGGML_CUDA=ON (NVIDIA)
#   4. cmake --build build --config Release --target llama-server -j
#   5. Скопировать build/bin/llama-server в src-tauri/binaries/<triple>/
#
# Пока скрипт только проверяет toolchain и печатает инструкции.

echo "════════════════════════════════════════════════════════════"
echo " build-sidecar.sh — заглушка (build from source)"
echo "════════════════════════════════════════════════════════════"
echo ""
echo "Целевая версия llama.cpp: $VERSION"
echo ""
echo "Prebuilt-бинарь с GitHub Releases: используй fetch-sidecar.sh:"
echo "  LLAMA_VERSION=$VERSION ./scripts/fetch-sidecar.sh"
echo ""
echo "Build из исходников нужен только если:"
echo "  • Нет prebuilt для твоей платформы/архитектуры"
echo "  • Нужна кастомная сборка (отладка, патчи, статическая линковка)"
echo ""

# Проверка toolchain
MISSING=0
for tool in cmake make git; do
  if command -v "$tool" >/dev/null 2>&1; then
    echo "  [ok]   $tool: $(command -v "$tool")"
  else
    echo "  [miss] $tool: НЕ НАЙДЕН"
    MISSING=1
  fi
done

# C/C++ compiler
if command -v cc >/dev/null 2>&1; then
  echo "  [ok]   cc: $(cc --version 2>/dev/null | head -n1)"
elif command -v clang >/dev/null 2>&1; then
  echo "  [ok]   clang: $(clang --version 2>/dev/null | head -n1)"
else
  echo "  [miss] C compiler: НЕ НАЙДЕН"
  MISSING=1
fi

echo ""
if [[ "$MISSING" -eq 1 ]]; then
  echo "ERROR: отсутствуют необходимые инструменты, установи их и перезапусти" >&2
  exit 1
fi

cat <<EOF

Команды для ручной сборки (после установки зависимостей):

  git clone --branch $VERSION --depth 1 https://github.com/ggml-org/llama.cpp
  cd llama.cpp
  cmake -B build -DCMAKE_BUILD_TYPE=Release \\
    -DGGML_NATIVE=OFF \\
    -DGGML_METAL=ON                  # macOS: Metal backend
    # -DGGML_CUDA=ON                 # Linux/Windows + NVIDIA GPU
    # -DGGML_VULKAN=ON               # Vulkan
  cmake --build build --config Release --target llama-server -j

После сборки:
  cp build/bin/llama-server ../src-tauri/binaries/<your-triple>/llama-server
  chmod +x ../src-tauri/binaries/<your-triple>/llama-server

EOF

echo "Этот скрипт пока ничего не делает. Используй fetch-sidecar.sh для prebuilt."
exit 0
