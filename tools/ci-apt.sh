#!/usr/bin/env bash
# GitHub's Ubuntu 24.04 images also include unrelated vendor feeds.
# Keep the distribution's existing mirrors, suites and signing rules.
set -euo pipefail
sources=/etc/apt/sources.list.d/ubuntu.sources
if [[ ! -s $sources ]]; then
    echo "Missing Ubuntu package sources at $sources" >&2
    exit 1
fi
exec sudo apt-get -o "Dir::Etc::sourcelist=$sources" -o Dir::Etc::sourceparts=- \
    -o APT::Update::Error-Mode=any "$@"
