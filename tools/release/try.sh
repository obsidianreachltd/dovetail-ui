#!/bin/sh
# Tries a release archive as a user would (M31): installs it with the
# install script into a temporary home, makes a new project with the
# installed `dovetail`, builds it, and uninstalls it, checking that nothing
# is left. The release workflow and CI run it on each system.
#
#     tools/release/try.sh <archive> [--path <copy of Dovetail>] [--full]
#
# --path   makes the project with the framework from that copy, as
#          `dovetail new --path` does, instead of from where the command
#          came from.
# --full   also runs the project's tests and packages it, as the release
#          does.
#
# On Windows it runs in Git Bash, and installs with install.ps1 in Windows
# PowerShell; elsewhere with install.sh.

set -eu

[ $# -ge 1 ] || {
  echo "usage: try.sh <archive> [--path <copy of Dovetail>] [--full]" >&2
  exit 2
}
archive=$(cd "$(dirname "$1")" && pwd)/$(basename "$1")
shift
path=""
full=0
while [ $# -gt 0 ]; do
  case "$1" in
    --path)
      path=$2
      shift 2
      ;;
    --full)
      full=1
      shift
      ;;
    *)
      echo "try.sh: unknown option $1" >&2
      exit 2
      ;;
  esac
done

repo=$(cd "$(dirname "$0")/../.." && pwd)
work="${RUNNER_TEMP:-${TMPDIR:-/tmp}}/dovetail-try-$$"
home="$work/home"
rm -rf "$work"
mkdir -p "$work"

windows=0
case "$(uname -s)" in
  MINGW* | MSYS* | CYGWIN*) windows=1 ;;
esac
# Paths as the installer reads them.
native() {
  if [ "$windows" = 1 ]; then cygpath -w "$1"; else printf '%s' "$1"; fi
}

name=$(basename "$archive")
if command -v sha256sum >/dev/null 2>&1; then
  sum=$(sha256sum "$archive" | cut -d ' ' -f 1)
else
  sum=$(shasum -a 256 "$archive" | cut -d ' ' -f 1)
fi
printf '%s  %s\n' "$sum" "$name" >"$work/SHA256SUMS"

DOVETAIL_HOME=$(native "$home")
DOVETAIL_ARCHIVE=$(native "$archive")
DOVETAIL_SUMS=$(native "$work/SHA256SUMS")
DOVETAIL_NO_MODIFY_PATH=1
export DOVETAIL_HOME DOVETAIL_ARCHIVE DOVETAIL_SUMS DOVETAIL_NO_MODIFY_PATH

installer() {
  if [ "$windows" = 1 ]; then
    powershell -NoProfile -ExecutionPolicy Bypass -File "$(native "$repo/install/install.ps1")"
  else
    sh "$repo/install/install.sh" "$@"
  fi
}

echo "::group::Install $name"
installer
echo "::endgroup::"
PATH="$home/bin:$PATH"
export PATH
dovetail --version
for program in dovetail dovetail-installer; do
  if [ "$windows" = 1 ]; then program="$program.exe"; fi
  [ -f "$home/bin/$program" ] || {
    echo "try.sh: $program was not installed" >&2
    exit 1
  }
done

cd "$work"
if [ -n "$path" ]; then
  dovetail new hello --path "$(native "$path")"
else
  dovetail new hello
fi
cd hello
sed -n '/^\[dependencies\]/,/^\[dev-dependencies\]/p' Cargo.toml
echo "::group::Build the new project"
dovetail build
echo "::endgroup::"
if [ "$full" = 1 ]; then
  echo "::group::Test and package the new project"
  cargo test
  dovetail build --package
  echo "::endgroup::"
fi

cd "$work"
echo "::group::Uninstall"
if [ "$windows" = 1 ]; then
  DOVETAIL_UNINSTALL=1 installer
else
  installer --uninstall
fi
echo "::endgroup::"
if [ -e "$home" ]; then
  echo "try.sh: uninstalling left $home behind" >&2
  exit 1
fi
rm -rf "$work"
echo "Tried $name: installed, made, built and uninstalled."
