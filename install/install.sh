#!/bin/sh
# Installs the `dovetail` command for Dovetail UI on macOS and Linux, for
# this user, with no administrator (M31, D0039):
#
#     curl -fsSL https://github.com/obsidianreachltd/dovetail-ui/releases/latest/download/install.sh | sh
#
# Run it again, or `dovetail update`, to update. Remove it with:
#
#     curl -fsSL https://github.com/obsidianreachltd/dovetail-ui/releases/latest/download/install.sh | sh -s -- --uninstall
#
# Settings, all optional:
#   DOVETAIL_VERSION          the version to install, such as 0.2.0, instead of the latest
#   DOVETAIL_HOME             where to install, instead of ~/.dovetail; the command goes in its bin folder
#   DOVETAIL_ARCHIVE          install from this archive on disk instead of downloading one
#   DOVETAIL_SUMS             a SHA256SUMS file to check DOVETAIL_ARCHIVE against
#   DOVETAIL_NO_MODIFY_PATH   set to 1 to leave the shell's start-up files alone

set -eu

REPOSITORY="https://github.com/obsidianreachltd/dovetail-ui"
MARK="# Added by the Dovetail installer"

say() {
  printf '%s\n' "$*"
}

fail() {
  printf 'dovetail install: %s\n' "$*" >&2
  exit 1
}

usage() {
  say "Usage: install.sh [--uninstall]"
  say "Installs the dovetail command into ${DOVETAIL_HOME:-~/.dovetail}/bin."
}

# Downloads $1 to the file $2.
download() {
  if command -v curl >/dev/null 2>&1; then
    curl -fsSL --proto '=https' --tlsv1.2 -o "$2" "$1" || fail "cannot download $1"
  elif command -v wget >/dev/null 2>&1; then
    wget -q --https-only -O "$2" "$1" || fail "cannot download $1"
  else
    fail "this needs curl or wget to download Dovetail; install one of them first"
  fi
}

# The SHA-256 of the file $1.
sha256() {
  if command -v sha256sum >/dev/null 2>&1; then
    sha256sum "$1" | cut -d ' ' -f 1
  elif command -v shasum >/dev/null 2>&1; then
    shasum -a 256 "$1" | cut -d ' ' -f 1
  else
    fail "this needs sha256sum or shasum to check the download"
  fi
}

# The release target for this system and processor.
target() {
  os=$(uname -s)
  arch=$(uname -m)
  case "$os" in
    Darwin)
      say "universal-apple-darwin"
      ;;
    Linux)
      case "$arch" in
        x86_64 | amd64) say "x86_64-unknown-linux-gnu" ;;
        aarch64 | arm64) say "aarch64-unknown-linux-gnu" ;;
        *) fail "there is no dovetail for Linux on $arch yet" ;;
      esac
      ;;
    MINGW* | MSYS* | CYGWIN*)
      fail "on Windows, install with install.ps1 in PowerShell instead"
      ;;
    *)
      fail "there is no dovetail for $os yet"
      ;;
  esac
}

# The shell start-up files this script may change.
profiles() {
  say "$HOME/.profile"
  say "$HOME/.bashrc"
  say "$HOME/.bash_profile"
  say "$HOME/.zshrc"
}

# Adds $1 to the PATH in the user's shell start-up file, once.
add_to_path() {
  bin=$1
  case ":${PATH:-}:" in
    *":$bin:"*) return 0 ;;
  esac
  if [ "${DOVETAIL_NO_MODIFY_PATH:-0}" = 1 ]; then
    say "Add $bin to your PATH to use dovetail."
    return 0
  fi
  shell_name=$(basename "${SHELL:-sh}")
  case "$shell_name" in
    fish)
      file="$HOME/.config/fish/conf.d/dovetail.fish"
      mkdir -p "$(dirname "$file")"
      printf '%s\nfish_add_path "%s"\n' "$MARK" "$bin" >"$file"
      ;;
    zsh) file="$HOME/.zshrc" ;;
    bash)
      if [ "$(uname -s)" = Darwin ]; then
        file="$HOME/.bash_profile"
      else
        file="$HOME/.bashrc"
      fi
      ;;
    *) file="$HOME/.profile" ;;
  esac
  if [ "$shell_name" != fish ]; then
    if [ -f "$file" ] && grep -q "$MARK" "$file"; then
      return 0
    fi
    printf '\nexport PATH="%s:$PATH" %s\n' "$bin" "$MARK" >>"$file"
  fi
  say "Added $bin to your PATH in $file."
  say "Open a new terminal, or run this, to use dovetail now:"
  say ""
  say "    export PATH=\"$bin:\$PATH\""
}

uninstall() {
  home=$1
  if [ -f "$home/bin/dovetail" ]; then
    rm -rf "$home"
    say "Removed $home."
  else
    say "dovetail is not installed in $home."
  fi
  for file in $(profiles); do
    if [ -f "$file" ] && grep -q "$MARK" "$file"; then
      # Rewritten in place, so the file keeps its owner and permissions.
      grep -v "$MARK" "$file" >"$file.dovetail-tmp" || true
      cat "$file.dovetail-tmp" >"$file"
      rm -f "$file.dovetail-tmp"
      say "Removed dovetail from the PATH in $file."
    fi
  done
  rm -f "$HOME/.config/fish/conf.d/dovetail.fish"
}

main() {
  remove=0
  for arg in "$@"; do
    case "$arg" in
      --uninstall) remove=1 ;;
      -h | --help)
        usage
        exit 0
        ;;
      *) fail "unknown option $arg" ;;
    esac
  done

  home=${DOVETAIL_HOME:-$HOME/.dovetail}
  bin="$home/bin"
  if [ "$remove" = 1 ]; then
    uninstall "$home"
    return 0
  fi

  target=$(target)
  tmp=$(mktemp -d)
  trap 'rm -rf "$tmp"' EXIT INT TERM

  if [ -n "${DOVETAIL_ARCHIVE:-}" ]; then
    archive=$DOVETAIL_ARCHIVE
    name=$(basename "$archive")
    sums=${DOVETAIL_SUMS:-}
  else
    if [ -n "${DOVETAIL_VERSION:-}" ]; then
      base="$REPOSITORY/releases/download/v${DOVETAIL_VERSION#v}"
    else
      base="$REPOSITORY/releases/latest/download"
    fi
    sums="$tmp/SHA256SUMS"
    download "$base/SHA256SUMS" "$sums"
    # The archive's name, with its version, from the list of checksums.
    name=$(grep -- "-$target.tar.gz\$" "$sums" | awk '{ print $2 }' | head -n 1)
    [ -n "$name" ] || fail "the release has no dovetail for $target"
    archive="$tmp/$name"
    say "Downloading $name"
    download "$base/$name" "$archive"
  fi

  if [ -n "$sums" ]; then
    want=$(grep -- " \*\{0,1\}$name\$" "$sums" | awk '{ print $1 }' | head -n 1)
    [ -n "$want" ] || fail "SHA256SUMS has no checksum for $name"
    got=$(sha256 "$archive")
    [ "$want" = "$got" ] || fail "the checksum of $name does not match; try again"
  else
    say "No SHA256SUMS given, so $name is not checked."
  fi

  tar -xzf "$archive" -C "$tmp"
  folder="$tmp/${name%.tar.gz}"
  [ -f "$folder/dovetail" ] || fail "$name has no dovetail in it"

  mkdir -p "$bin"
  for program in dovetail dovetail-installer; do
    if [ -f "$folder/$program" ]; then
      # Copied beside it, then renamed over it, which works while the old
      # one runs, as it does under `dovetail update`.
      cp "$folder/$program" "$bin/.$program.new"
      chmod 755 "$bin/.$program.new"
      mv -f "$bin/.$program.new" "$bin/$program"
    fi
  done
  for file in LICENSE-MIT LICENSE-APACHE NOTICE README.txt; do
    if [ -f "$folder/$file" ]; then
      cp "$folder/$file" "$home/$file"
    fi
  done

  say "Installed $("$bin/dovetail" --version) in $bin."
  add_to_path "$bin"

  if ! command -v cargo >/dev/null 2>&1 && [ ! -x "$HOME/.cargo/bin/cargo" ]; then
    say ""
    say "Dovetail needs Rust to build applications. Install it from https://rustup.rs."
  fi
  say ""
  say "Make an application and run it:"
  say ""
  say "    dovetail new my-app"
  say "    cd my-app"
  say "    dovetail dev"
}

main "$@"
