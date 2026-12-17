#!/bin/sh
# Fetches the IANA time zone database's source (public domain) into tools/tzdata/VERSION/,
# outside git; tools/gen_tz.py compiles it into src/intl/data/zones.z. A newer release: run
# this with its version (and change VERSION in gen_tz.py), then gen_tz.py.
#   sh tools/get_tzdata.sh [2025b]
set -e
V="${1:-2025b}"
D="$(dirname "$0")/tzdata/$V"
mkdir -p "$D"
curl -fsSL "https://data.iana.org/time-zones/releases/tzdata$V.tar.gz" -o "$D/tzdata$V.tar.gz"
tar -xzf "$D/tzdata$V.tar.gz" -C "$D"
echo "tzdata $V in $D"
