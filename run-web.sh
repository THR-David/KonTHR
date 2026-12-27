#!/bin/bash
set -e

echo "Starting Bokföring backend on http://127.0.0.1:3001..."
cargo run --bin web-server &
SERVER_PID=$!

echo "Starting Vite frontend on http://localhost:5173..."
(cd frontend && npm run dev) &
VITE_PID=$!

trap "kill $SERVER_PID $VITE_PID 2>/dev/null; exit" INT TERM
wait
