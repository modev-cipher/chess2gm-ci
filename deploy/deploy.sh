#!/usr/bin/env bash
set -euo pipefail
set +x

SCRIPT_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd -- "${SCRIPT_DIR}/.." && pwd)"
COMPOSE_FILE="${CHESS2GM_COMPOSE_FILE:-${SCRIPT_DIR}/docker-compose.prod.yml}"
CADDYFILE="${SCRIPT_DIR}/Caddyfile"
WEB_DIST_INDEX="${REPO_ROOT}/apps/web/dist/index.html"
ENV_FILE="${CHESS2GM_ENV_FILE:-/etc/chess2gm/chess2gm.env}"
HEALTH_READY_URL="${CHESS2GM_HEALTH_READY_URL:-http://127.0.0.1:3001/api/health/ready}"
MAX_WAIT_ATTEMPTS="${CHESS2GM_READY_ATTEMPTS:-30}"
WAIT_SECONDS="${CHESS2GM_READY_INTERVAL_SECONDS:-2}"

die() {
  printf 'deploy error: %s\n' "$1" >&2
  exit 1
}

[[ -f "${COMPOSE_FILE}" ]] || die "compose file not found: ${COMPOSE_FILE}"
[[ -f "${CADDYFILE}" ]] || die "Caddyfile not found: ${CADDYFILE}"
[[ -f "${WEB_DIST_INDEX}" ]] || die "built web bundle not found: ${WEB_DIST_INDEX} (run npm run build:web first)"
[[ -f "${ENV_FILE}" ]] || die "runtime env file not found: ${ENV_FILE}"
[[ -r "${ENV_FILE}" ]] || die "runtime env file is not readable: ${ENV_FILE}"
env_mode="$(stat -L -c '%a' -- "${ENV_FILE}" 2>/dev/null || stat -L -f '%Lp' -- "${ENV_FILE}" 2>/dev/null || true)"
[[ "${env_mode}" =~ ^[0-7]{3,4}$ ]] || die "could not inspect permissions of runtime env file: ${ENV_FILE}"
if (( (8#${env_mode} & 077) != 0 )); then
  die "runtime env file ${ENV_FILE} must not be group- or world-accessible (mode ${env_mode})"
fi
[[ -n "${MIGRATION_DATABASE_URL:-}" ]] || die "MIGRATION_DATABASE_URL must be set for step 1 (migrate)"
[[ -n "${HEALTH_READY_URL}" ]] || die "CHESS2GM_HEALTH_READY_URL must not be empty"

if grep -Eq '^[[:space:]]*(export[[:space:]]+)?MIGRATION_DATABASE_URL[[:space:]]*=' -- "${ENV_FILE}"; then
  die "MIGRATION_DATABASE_URL must not be present in runtime env file ${ENV_FILE}"
fi

if grep -Eq '^[[:space:]]*export[[:space:]]+' -- "${ENV_FILE}"; then
  die "runtime env file ${ENV_FILE} must not use shell 'export' prefixes (Docker Compose env_file does not strip them)"
fi

if ! grep -Eq '^[[:space:]]*DATABASE_URL[[:space:]]*=[[:space:]]*("[^"[:space:]]+"[[:space:]]*$|'\''[^'\''[:space:]]+'\''[[:space:]]*$|[^[:space:]"'\''#][^[:space:]"'\'']*[[:space:]]*$)' -- "${ENV_FILE}"; then
  die "runtime DATABASE_URL must be set to a non-empty value in ${ENV_FILE}"
fi

command -v docker >/dev/null 2>&1 || die "docker CLI is required"
command -v curl >/dev/null 2>&1 || die "curl is required"

if [[ ! "${MAX_WAIT_ATTEMPTS}" =~ ^[1-9][0-9]*$ ]]; then
  die "CHESS2GM_READY_ATTEMPTS must be a positive integer"
fi
if [[ ! "${WAIT_SECONDS}" =~ ^[1-9][0-9]*$ ]]; then
  die "CHESS2GM_READY_INTERVAL_SECONDS must be a positive integer"
fi

compose=(docker compose -f "${COMPOSE_FILE}")
caddy_image="$(awk '/^[[:space:]]*image:[[:space:]]*caddy:/ { print $2; exit }' "${COMPOSE_FILE}")"
[[ -n "${caddy_image}" ]] || die "could not determine caddy image from ${COMPOSE_FILE}"

printf 'pre-flight: validating %s with Caddy\n' "${CADDYFILE}"
docker run --rm --network none \
  -e "CHESS2GM_SITE_ADDRESS=${CHESS2GM_SITE_ADDRESS:-chess2gm.torkiv.com}" \
  -e "CHESS2GM_API_UPSTREAM=${CHESS2GM_API_UPSTREAM:-api:3001}" \
  -e "API_ORIGIN=${API_ORIGIN:-}" \
  -v "${CADDYFILE}:/etc/caddy/Caddyfile:ro" \
  "${caddy_image}" \
  caddy validate --config /etc/caddy/Caddyfile --adapter caddyfile

printf 'step 1/4: running database migrations with migration role\n'
CHESS2GM_ENV_FILE="${ENV_FILE}" DATABASE_URL="${MIGRATION_DATABASE_URL}" \
  "${compose[@]}" run --rm --no-deps --entrypoint /usr/local/bin/migrate -e DATABASE_URL api

unset MIGRATION_DATABASE_URL

printf 'step 2/4: restarting chess2gm-api with least-privilege runtime DATABASE_URL\n'
CHESS2GM_ENV_FILE="${ENV_FILE}" "${compose[@]}" up -d --no-deps --force-recreate api

printf 'step 3/4: polling %s until ready\n' "${HEALTH_READY_URL}"
attempt=1
ready=0
while (( attempt <= MAX_WAIT_ATTEMPTS )); do
  status="$(curl --silent --max-time 5 --output /dev/null --write-out '%{http_code}' -- "${HEALTH_READY_URL}" || true)"
  status="${status:-000}"
  if [[ "${status}" == "200" ]]; then
    printf 'ready after %d attempt(s) (HTTP %s)\n' "${attempt}" "${status}"
    ready=1
    break
  fi
  printf 'waiting for readiness (attempt %d/%d, HTTP %s)\n' "${attempt}" "${MAX_WAIT_ATTEMPTS}" "${status}"
  if (( attempt < MAX_WAIT_ATTEMPTS )); then
    sleep "${WAIT_SECONDS}"
  fi
  attempt=$(( attempt + 1 ))
done

if (( ready != 1 )); then
  die "API failed readiness check after ${MAX_WAIT_ATTEMPTS} attempt(s)"
fi

printf 'step 4/4: recreating caddy after API readiness\n'
# Recreate Caddy so atomic-rename edits to the single-file Caddyfile bind mount take effect.
CHESS2GM_ENV_FILE="${ENV_FILE}" "${compose[@]}" up -d --no-deps --force-recreate caddy
