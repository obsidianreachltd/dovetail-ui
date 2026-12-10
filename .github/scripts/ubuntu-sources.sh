#!/usr/bin/env bash
# Gives apt Ubuntu's own archive when the runner has none.
#
# Some GitHub-hosted ubuntu-26.04 runners (image 20261207.23.1) start with
# an empty /etc/apt/sources.list.d/ubuntu.sources, so apt sees only
# Microsoft's repository and cannot find packages such as
# mesa-vulkan-drivers. See actions/runner-images#15501. On a runner with
# its sources in place this does nothing. Remove it, and the steps that
# call it, once that issue is fixed.
set -euo pipefail

if grep -qsE '^[[:space:]]*(URIs:|deb[[:space:]])' \
  /etc/apt/sources.list.d/ubuntu.sources /etc/apt/sources.list; then
  exit 0
fi

. /etc/os-release
case "$(dpkg --print-architecture)" in
  amd64 | i386)
    archive=http://archive.ubuntu.com/ubuntu
    security=http://security.ubuntu.com/ubuntu
    ;;
  *)
    archive=http://ports.ubuntu.com/ubuntu-ports
    security=$archive
    ;;
esac

echo "::warning::The runner had no Ubuntu apt source; using ${archive} for ${VERSION_CODENAME} (actions/runner-images#15501)."
sudo tee /etc/apt/sources.list.d/ubuntu.sources > /dev/null <<EOF
Types: deb
URIs: ${archive}
Suites: ${VERSION_CODENAME} ${VERSION_CODENAME}-updates ${VERSION_CODENAME}-backports
Components: main restricted universe multiverse
Signed-By: /usr/share/keyrings/ubuntu-archive-keyring.gpg

Types: deb
URIs: ${security}
Suites: ${VERSION_CODENAME}-security
Components: main restricted universe multiverse
Signed-By: /usr/share/keyrings/ubuntu-archive-keyring.gpg
EOF
