# TechMart frontend

SvelteKit 3 + TypeScript + Tailwind CSS 4. **Deno is the only toolchain** here:
it installs dependencies from `package.json`, owns `deno.lock`, and runs every
task. Node and npm are not needed. The production container runs the generated
adapter-node server through Deno 2 (Node compatibility), with cached npm
packages and `--cached-only` so application startup does not require registry
access.

```bash
deno install          # resolve dependencies into node_modules (uses deno.lock)
deno task dev         # http://localhost:5173 — proxies /api and docs views to :8080
deno task build       # production build (adapter-node output → build/, served by Deno in containers)
STATIC_EMBED=1 deno task build  # static SPA for the self-contained Rust release
# Windows PowerShell: $env:STATIC_EMBED='1'; deno task build
deno task preview     # serve the node-adapter production build locally
```

The release binary embeds the static build; end users never need Deno, Node or
`node_modules`. The normal adapter-node build remains the Docker path.

## Where things live

| Path                    | What                                                                                      |
| ----------------------- | ----------------------------------------------------------------------------------------- |
| `src/routes/`           | One folder per page: dashboard, products, customers, orders, reports, catalog, currencies |
| `src/lib/api.ts`        | The only HTTP client; every failure becomes an `ApiProblem`                               |
| `src/lib/validation.ts` | Zod schemas that validate a form _and_ parse it into the API payload                      |
| `src/lib/i18n/`         | English source dictionary plus the Turkish translation, typed key by key                  |
| `src/lib/components/`   | Shared UI: modal, table controls, toasts, pagination, confirm dialog                      |
| `src/lib/problems.ts`   | RFC 9457 error → localised sentence or field-level message                                |
| `src/lib/*.spec.ts`     | Vitest unit suites (formatting, money, validation, i18n, consent, API client)             |
| `e2e/`                  | Playwright suites: mocked API, full stack, and the keyboard/mobile a11y checks            |
| `scripts/load-test.ts`  | Dependency-free throughput / error-rate / latency harness (`deno task load`)              |

## Quality gates

```bash
deno task check       # svelte-check (0 errors, 0 warnings)
deno task lint        # prettier --check + eslint
deno task format      # prettier --write
deno task test:unit   # vitest (formatting, money, validation, i18n, consent, API)
deno task test:e2e    # playwright, mocked API (run `deno task test:e2e:install` once)

# Full-stack: real gateway/standalone binary + API + database
FULL_STACK_BASE_URL=http://localhost:8080 deno task test:e2e:full
```

## API contract

`src/lib/api.ts` is an `openapi-fetch` client typed by `src/lib/api-schema.d.ts`,
which is generated from the backend's OpenAPI document — never edited by hand.

```bash
deno task api:generate   # runs the server with --openapi and regenerates both files
deno task api:types      # openapi.json → api-schema.d.ts (Prettier-formatted)
deno task api:check      # fails when the committed openapi.json is stale
```

## Load test

```bash
deno task load --target http://localhost:8080 --concurrency 32 --duration 15 \
  --path /api/health,/api/dashboard,/api/products?per_page=20
```

Reports requests per second, error rate, status codes and p50/p95/p99 latency;
`--json` prints the same data as a single object. See `scripts/load-test.ts`.
