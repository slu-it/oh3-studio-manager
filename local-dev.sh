#!/usr/bin/env bash
# local-dev.sh — start OH3 Studio Manager from source for development (macOS or Linux).
#
# Usage:
#   ./local-dev.sh [--watch] [--theme dark|light] [--release] [--data-dir DIR]
#
#   (no options)     build and start the app once (`cargo run`); Ctrl-C or closing the window ends it.
#   --watch          rebuild and restart the app whenever a source file changes (*.rs, *.toml incl. translation
#                    files, Cargo.lock; not in gitignored folders). Each restart closes the window and opens a new
#                    one; on a compile error the errors stay in the terminal and the next save tries again. Closing
#                    the window leaves the watch waiting for the next change; Ctrl-C ends it.
#                    Needs watchexec: `brew install watchexec` or `cargo install --locked watchexec-cli`.
#   --theme T        force the dark or light theme instead of following the system (sets OH3_THEME).
#   --release        optimized build (slower to compile, faster to run).
#   --data-dir DIR   data folder to use (default: tmp/dev-data in the repository, so the real data in
#                    ~/Library/Application Support/de.oh3-studios.manager is never touched). Sets OH3_DATA_DIR.
#
# Logging goes to the terminal at level info (override with RUST_LOG, e.g. RUST_LOG=debug ./local-dev.sh).
# The UI language follows the system language. Rust has no hot code reload: --watch restarts the whole app.

set -euo pipefail

# CDPATH= : with an exported CDPATH, `cd` to a relative path prints it and the captured path breaks.
root="$(CDPATH='' cd -- "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
watch=0
profile=()
data_dir="$root/tmp/dev-data"

usage() { sed -n '2,/^$/p' "${BASH_SOURCE[0]}" | sed -E 's/^# ?//'; }

while [ $# -gt 0 ]; do
  case "$1" in
    --watch) watch=1 ;;
    --theme)
      [ $# -ge 2 ] || { echo "local-dev: --theme needs dark or light" >&2; exit 1; }
      case "$2" in
        dark|light) export OH3_THEME="$2" ;;
        *) echo "local-dev: --theme must be dark or light" >&2; exit 1 ;;
      esac
      shift ;;
    --release) profile=(--release) ;;
    --data-dir)
      [ $# -ge 2 ] || { echo "local-dev: --data-dir needs a folder" >&2; exit 1; }
      data_dir="$2"
      shift ;;
    -h|--help) usage; exit 0 ;;
    *) echo "local-dev: unknown option '$1' (see --help)" >&2; exit 1 ;;
  esac
  shift
done

if ! command -v cargo >/dev/null 2>&1; then
  echo "local-dev: cargo not found; install Rust from https://rustup.rs" >&2
  exit 1
fi

mkdir -p "$data_dir"
export OH3_DATA_DIR
OH3_DATA_DIR="$(CDPATH='' cd -- "$data_dir" && pwd)"
export RUST_LOG="${RUST_LOG:-info}"

cd "$root"
# ${a[@]+...}: an empty array is "unbound" under set -u in bash 3.2, the bash macOS ships.
run=(cargo run ${profile[@]+"${profile[@]}"} --bin oh3-studio-manager)
echo "local-dev: data folder $OH3_DATA_DIR"

if [ "$watch" -eq 0 ]; then
  exec "${run[@]}"
fi

if ! command -v watchexec >/dev/null 2>&1; then
  echo "local-dev: --watch needs watchexec: 'brew install watchexec' or 'cargo install --locked watchexec-cli'" >&2
  exit 1
fi
echo "local-dev: watching for changes; Ctrl-C to stop"
# --restart: stop the running app and start a new build on each change. The whole repository is watched (watching
# single files can miss editors that save by replacing the file); --exts limits it to sources, and watchexec skips
# .gitignore'd paths, so build output (target/), dev data (tmp/) and agent worktrees never trigger a restart.
# No --clear: it would wipe the data folder line above.
exec watchexec --restart --watch . --exts rs,toml,lock -- "${run[@]}"
