#!/usr/bin/env bash
# ============================================================================
# TechMart launcher — Linux, macOS and Windows (Git Bash / WSL)
# ----------------------------------------------------------------------------
#   ./start.sh              build what changed and start the whole stack
#   ./start.sh up --no-build   start without rebuilding images
#   ./start.sh down         stop and remove the containers (data survives)
#   ./start.sh logs         follow the container logs
#   ./start.sh status       show container state
#   ./start.sh reset        stop and DELETE the database volume (asks first)
#
# Works with Docker Compose and Podman Compose; no other tooling is required.
# ============================================================================
set -euo pipefail
cd "$(dirname "$0")"

if [ -t 1 ]; then
	BOLD=$'\033[1m'
	DIM=$'\033[2m'
	RED=$'\033[31m'
	GREEN=$'\033[32m'
	YELLOW=$'\033[33m'
	RESET=$'\033[0m'
else
	BOLD='' DIM='' RED='' GREEN='' YELLOW='' RESET=''
fi

info() { printf '%s\n' "$1"; }
step() { printf '%s→%s %s\n' "$DIM" "$RESET" "$1"; }
warn() { printf '%s!%s %s\n' "$YELLOW" "$RESET" "$1" >&2; }
die() { printf '%serror:%s %s\n' "$RED" "$RESET" "$1" >&2; exit 1; }

usage() {
	sed -n '2,13p' "$0" | sed 's/^# \{0,1\}//'
}

# --- pick a container engine ------------------------------------------------
if command -v docker >/dev/null 2>&1 && docker compose version >/dev/null 2>&1; then
	ENGINE=docker
	COMPOSE=(docker compose)
elif command -v podman >/dev/null 2>&1 && podman compose version >/dev/null 2>&1; then
	ENGINE=podman
	COMPOSE=(podman compose)
else
	die "no Compose provider found. Install Docker Desktop / Docker Engine with the compose plugin, or Podman with 'podman compose'."
fi

if ! "$ENGINE" info >/dev/null 2>&1; then
	die "'$ENGINE' is installed but its engine is not running. Start Docker Desktop or 'podman machine start' and try again."
fi

# --- first run: .env --------------------------------------------------------
if [ ! -f .env ]; then
	cp .env.example .env
	info "Created .env from .env.example (edit it to change ports or passwords)."
fi

env_value() {
	local value
	value=$(sed -n "s/^$1=//p" .env | tail -n 1)
	printf '%s' "${value:-$2}"
}

APP_PORT=$(env_value APP_PORT 8080)
APP_URL="http://localhost:${APP_PORT}"

wait_for_gateway() {
	local attempts=60
	step "Waiting for ${APP_URL} to answer"
	for _ in $(seq 1 "$attempts"); do
		if command -v curl >/dev/null 2>&1; then
			if curl -fsS --max-time 3 "${APP_URL}/api/health" >/dev/null 2>&1; then
				return 0
			fi
		elif command -v wget >/dev/null 2>&1; then
			if wget -q -T 3 -O /dev/null "${APP_URL}/api/health" 2>/dev/null; then
				return 0
			fi
		else
			sleep 5
			return 0
		fi
		sleep 1
	done
	warn "The gateway did not answer within ${attempts}s. Run './start.sh logs' to see why."
	return 1
}

COMMAND=${1:-up}
case "$COMMAND" in
up)
	BUILD=1
	if [ "${2:-}" = "--no-build" ]; then BUILD=0; fi
	if [ "$BUILD" = 1 ]; then
		step "Building and starting with ${COMPOSE[*]}"
		"${COMPOSE[@]}" up -d --build
	else
		step "Starting with ${COMPOSE[*]} (no rebuild)"
		"${COMPOSE[@]}" up -d
	fi
	wait_for_gateway || true
	printf '\n%sTechMart is up%s\n' "$BOLD" "$RESET"
	printf '  Web UI   %s\n' "$APP_URL"
	printf '  API docs %s/docs\n' "$APP_URL"
	printf '  Database localhost:%s\n\n' "$(env_value POSTGRES_PORT 15432)"
	info "${DIM}Logs: ./start.sh logs   Stop: ./start.sh down${RESET}"
	;;
down)
	step "Stopping the stack (the database volume is kept)"
	"${COMPOSE[@]}" down
	info "Stopped."
	;;
logs)
	exec "${COMPOSE[@]}" logs -f --tail=200
	;;
status)
	"${COMPOSE[@]}" ps
	;;
reset)
	warn "This deletes the PostgreSQL volume and every row in it."
	printf 'Type "yes" to continue: '
	read -r answer
	if [ "$answer" != "yes" ]; then
		info "Cancelled."
		exit 0
	fi
	"${COMPOSE[@]}" down -v
	info "Removed. Run './start.sh' to start from an empty, freshly seeded database."
	;;
help | -h | --help)
	usage
	;;
*)
	warn "Unknown command: $COMMAND"
	usage
	exit 2
	;;
esac
