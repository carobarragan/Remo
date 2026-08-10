#!/bin/bash
set -e

echo "Running migrations..."
sqlx migrate run --source migrations --database-url "$DATABASE_URL"

echo "Starting Remo server..."
exec ./remo
