#!/bin/bash
# Query dictionary.db - Interactive SQLite shell
# Usage: ./scripts/query_dict.sh [optional SQL query]

DB_PATH="$(dirname "$0")/../core/tests/data/dictionary.db"

if [ -z "$1" ]; then
    # Interactive mode
    echo "Dictionary Database: $DB_PATH"
    echo "Schema info:"
    sqlite3 "$DB_PATH" ".tables"
    echo ""
    echo "Entering SQLite shell (type .quit to exit):"
    sqlite3 "$DB_PATH"
else
    # Execute query
    sqlite3 "$DB_PATH" "$1"
fi
