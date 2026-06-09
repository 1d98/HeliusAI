#!/usr/bin/env bash
# sync-version.sh — синхронизирует version между тремя файлами
#   package.json            "version": "X.Y.Z"
#   src-tauri/Cargo.toml    version = "X.Y.Z"
#   src-tauri/tauri.conf.json  "version": "X.Y.Z"
#
# Использование:
#   ./scripts/sync-version.sh 0.1.0
#   ./scripts/sync-version.sh 0.2.0-rc.1
#
# Поддерживает SemVer: X.Y.Z или X.Y.Z-prerelease+build
set -euo pipefail

if [[ $# -ne 1 ]]; then
  echo "Usage: $0 <version>" >&2
  echo "Example: $0 0.1.0" >&2
  exit 2
fi

VERSION="$1"

# Разрешаем SemVer: 0.1.0, 0.1.0-rc.1, 1.2.3-alpha+build, 0.0.0
if [[ ! "$VERSION" =~ ^[0-9]+\.[0-9]+\.[0-9]+([.-][A-Za-z0-9._-]+)?(\+[A-Za-z0-9._-]+)?$ ]]; then
  echo "ERROR: version '$VERSION' не соответствует SemVer (X.Y.Z[-prerelease][+build])" >&2
  exit 2
fi

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$REPO_ROOT"

PKG_JSON="package.json"
CARGO_TOML="src-tauri/Cargo.toml"
TAURI_CONF="src-tauri/tauri.conf.json"

for f in "$PKG_JSON" "$CARGO_TOML" "$TAURI_CONF"; do
  if [[ ! -f "$f" ]]; then
    echo "ERROR: файл не найден: $f" >&2
    exit 1
  fi
done

if ! command -v python3 >/dev/null 2>&1; then
  echo "ERROR: python3 не найден, установи его (есть на macOS/Linux из коробки)" >&2
  exit 1
fi

echo "Syncing version → $VERSION"

VERSION="$VERSION" python3 - <<'PY'
import json, os, re, sys

ver = os.environ["VERSION"]
errors = []

# 1. package.json
with open("package.json") as f:
    pkg = json.load(f)
if "version" not in pkg:
    errors.append("package.json: ключ 'version' не найден")
else:
    pkg["version"] = ver
    with open("package.json", "w") as f:
        json.dump(pkg, f, indent=2)
        f.write("\n")
    print(f"  [ok] {'package.json':32s} → {ver}")

# 2. tauri.conf.json
with open("src-tauri/tauri.conf.json") as f:
    tcfg = json.load(f)
if "version" not in tcfg:
    errors.append("src-tauri/tauri.conf.json: ключ 'version' не найден")
else:
    tcfg["version"] = ver
    with open("src-tauri/tauri.conf.json", "w") as f:
        json.dump(tcfg, f, indent=2)
        f.write("\n")
    print(f"  [ok] {'src-tauri/tauri.conf.json':32s} → {ver}")

# 3. Cargo.toml — заменяем ПЕРВОЕ вхождение version = "..." в [package] секции
#    (в файле могут быть version = "..." у зависимостей, их не трогаем)
cargo_path = "src-tauri/Cargo.toml"
with open(cargo_path) as f:
    content = f.read()

# Ищем [package] секцию до первой следующей [section]
m_pkg = re.search(r'^\[package\]\s*\n(.*?)(?=^\[|\Z)', content, re.MULTILINE | re.DOTALL)
if not m_pkg:
    errors.append(f"{cargo_path}: секция [package] не найдена")
else:
    pkg_body = m_pkg.group(1)
    new_pkg_body, n = re.subn(
        r'^(\s*version\s*=\s*)"[^"]+"',
        lambda mm: f'{mm.group(1)}"{ver}"',
        pkg_body,
        count=1,
        flags=re.MULTILINE,
    )
    if n == 0:
        errors.append(f"{cargo_path}: version = \"...\" не найдена в [package]")
    else:
        new_content = content[:m_pkg.start(1)] + new_pkg_body + content[m_pkg.end(1):]
        with open(cargo_path, "w") as f:
            f.write(new_content)
        print(f"  [ok] {cargo_path:32s} → {ver}")

# Верификация: читаем обратно
def verify_json(path, label):
    with open(path) as f:
        data = json.load(f)
    actual = data.get("version", "<missing>")
    if actual != ver:
        errors.append(f"VERIFY FAIL {label}: {actual!r} != {ver!r}")
    return actual

pkg_v = verify_json("package.json", "package.json")
tcfg_v = verify_json("src-tauri/tauri.conf.json", "tauri.conf.json")

with open(cargo_path) as f:
    c2 = f.read()
m2 = re.search(r'^\[package\]\s*\n(.*?)(?=^\[|\Z)', c2, re.MULTILINE | re.DOTALL)
cargo_v = "<missing>"
if m2:
    m3 = re.search(r'^\s*version\s*=\s*"([^"]+)"', m2.group(1), re.MULTILINE)
    if m3:
        cargo_v = m3.group(1)
if cargo_v != ver:
    errors.append(f"VERIFY FAIL Cargo.toml: {cargo_v!r} != {ver!r}")

if errors:
    print("\nERROR: верификация провалилась:", file=sys.stderr)
    for e in errors:
        print("  " + e, file=sys.stderr)
    sys.exit(1)
PY

echo "Done."
