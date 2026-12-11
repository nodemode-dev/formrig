#!/usr/bin/env bash
FRG_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
export FRG_ROOT
export FRG_BACKEND_PORT_DEFAULT=8370 FRG_FRONTEND_PORT_DEFAULT=5370
frg_port() { echo "${FORMRIG_PORT:-$FRG_BACKEND_PORT_DEFAULT}"; }
frg_frontend_port() { echo "${FORMRIG_FRONTEND_PORT:-$FRG_FRONTEND_PORT_DEFAULT}"; }
if [ -t 1 ] && [ -z "${NO_COLOR:-}" ]; then
  FRG_C_OK=$'\033[32m'; FRG_C_BAD=$'\033[31m'; FRG_C_WARN=$'\033[33m'; FRG_C_DIM=$'\033[2m'; FRG_C_OFF=$'\033[0m'
else
  FRG_C_OK=""; FRG_C_BAD=""; FRG_C_WARN=""; FRG_C_DIM=""; FRG_C_OFF=""
fi
frg_say() { printf '[formrig] %s\n' "$*"; }
frg_die() { printf '[formrig] error: %s\n' "$*" >&2; exit 1; }
frg_os() {
  case "$(uname -s 2>/dev/null)" in
    Darwin) echo macos ;;
    Linux) echo linux ;;
    MINGW*|MSYS*|CYGWIN*|*_NT-*) echo windows ;;
    *) echo unknown ;;
  esac
}
frg_python() {
  local c
  for c in python3.14 python3.13 python3.12 python3 python; do
    if command -v "$c" >/dev/null 2>&1 && "$c" -c 'import sys; raise SystemExit(0 if sys.version_info >= (3, 12) else 1)' 2>/dev/null; then
      echo "$c"
      return 0
    fi
  done
  return 1
}
frg_venv() {
  local act="$FRG_ROOT/backend/venv/bin/activate"
  [ -f "$act" ] || act="$FRG_ROOT/backend/venv/Scripts/activate"
  [ -f "$act" ] || frg_die "backend venv missing, run ./formrig install"
  # shellcheck disable=SC1090
  source "$act"
}
frg_venv_python() {
  if [ -x "$FRG_ROOT/backend/venv/bin/python" ]; then echo "$FRG_ROOT/backend/venv/bin/python"
  elif [ -f "$FRG_ROOT/backend/venv/Scripts/python.exe" ]; then echo "$FRG_ROOT/backend/venv/Scripts/python.exe"
  else return 1; fi
}
frg_target_triple() {
  if [ -n "${FRG_TARGET:-}" ]; then echo "$FRG_TARGET"; return 0; fi
  command -v rustc >/dev/null 2>&1 || return 1
  rustc -vV | awk '/^host:/ {print $2}'
}
frg_exe() { [ "$(frg_os)" = windows ] && echo ".exe" || echo ""; }
frg_native_path() { if [ "$(frg_os)" = windows ] && command -v cygpath >/dev/null 2>&1; then cygpath -w "$1"; else printf '%s' "$1"; fi; }
frg_rust_env() {
  [ -d "$HOME/.cargo/bin" ] && PATH="$HOME/.cargo/bin:$PATH"
  export PATH
  unset RUSTC RUSTC_WORKSPACE_WRAPPER RUSTFLAGS CARGO_ENCODED_RUSTFLAGS CARGO_BUILD_RUSTFLAGS CARGO_BUILD_TARGET CARGO_TARGET_DIR CARGO_BUILD_TARGET_DIR CARGO_BUILD_RUSTC
  export RUSTC_WRAPPER="" CARGO_BUILD_RUSTC_WRAPPER=""
}
frg_rust_fresh() {
  local target="$FRG_ROOT/src-tauri/target" now
  now="$(rustc -vV 2>/dev/null | tr '\n' ' ')"
  if [ -d "$target/release" ] && [ "$(cat "$target/.formrig-rustc" 2>/dev/null)" != "$now" ]; then
    frg_say "the Rust compiler differs from the one that built src-tauri/target; cleaning it"
    ( cd "$FRG_ROOT/src-tauri" && cargo clean )
  fi
  mkdir -p "$target"
  printf '%s' "$now" > "$target/.formrig-rustc"
}
frg_port_busy() { (exec 3<>"/dev/tcp/127.0.0.1/$1") 2>/dev/null; }
