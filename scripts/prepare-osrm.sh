#!/usr/bin/env bash
set -euo pipefail

DATA_DIR="$(cd "$(dirname "$0")/../data/osrm" && pwd)"
AMBA_BBOX="-59.0,-35.0,-58.0,-34.3"
PROFILE="/opt/car.lua"

echo "==> Downloading Argentina extract from Geofabrik..."
wget -N -P "$DATA_DIR" https://download.geofabrik.de/south-america/argentina-latest.osm.pbf

echo "==> Clipping to AMBA bounding box..."
osmium extract -b "$AMBA_BBOX" "$DATA_DIR/argentina-latest.osm.pbf" -o "$DATA_DIR/amba.osm.pbf" --overwrite

echo "==> Running osrm-extract..."
docker run --rm -v "$DATA_DIR:/data" osrm/osrm-backend osrm-extract -p "$PROFILE" /data/amba.osm.pbf

echo "==> Running osrm-partition..."
docker run --rm -v "$DATA_DIR:/data" osrm/osrm-backend osrm-partition /data/amba.osrm

echo "==> Running osrm-customize..."
docker run --rm -v "$DATA_DIR:/data" osrm/osrm-backend osrm-customize /data/amba.osrm

echo "==> Done. Start OSRM with: docker compose up osrm"
