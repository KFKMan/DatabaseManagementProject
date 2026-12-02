# TechMart Retail Information System

**Database Management — Course Project Report**

> Student: Kaan Faruk Kınalı · Student ID: 240417674<br>
> Course: Database Management · Section: Computer Engineering<br>
> Submission: 9 December 2026

---

## 1. Abstract

TechMart is a store back office for a small retail chain. It manages product
categories, suppliers, products, customers, orders and order lines, and provides
sales reports over several joined tables. The system is implemented as a
SQLite 3 / PostgreSQL 16 database, a Rust REST API (Axum + SeaORM), and a
responsive SvelteKit web client. SQLite is compiled into the server, so the
standalone release needs no database installation at all. The database schema
is defined in code and created by migrations, so the project can be rebuilt
from an empty machine with one command or one executable.

All eight database operations required by the assignment are demonstrated in the
user interface and documented in the API. Table 1.1 summarises the delivered
system.

Table — The delivered system at a glance.

| Area | Summary |
| --- | --- |
| **Stack** | SQLite 3 (bundled) / PostgreSQL 16 · Rust (Axum + SeaORM) · SvelteKit 3 (TypeScript, Tailwind CSS 4) · Deno 2 · nginx gateway |
| **Schema** | 7 tables, every column `NOT NULL`, six identity primary keys plus the ISO-4217 currency code, explicit `UNIQUE` / `CHECK` / `FOREIGN KEY` constraints |
| **API** | 22 documented paths / 36 operations, OpenAPI 3.1, RFC 9457 problem documents, typed client generated from the spec |
| **Quality** | 106 Rust tests (93 unit across the server and entity crates + 3 API end-to-end + 3 factories + 7 property-based) · 188 frontend unit tests · 17 mocked + 4 full-stack E2E · mutation testing · 93.81 % Rust and 99.67 % frontend statement coverage |
| **Deployment** | One self-contained executable (SQLite + embedded UI) · or Compose with PostgreSQL → <http://localhost:8080> |

## 2. Problem and scope

A store needs a single place to answer: what do we sell, who supplies it, who buys
it, what did they buy, and how much revenue did each category produce? Spreadsheets
cannot enforce consistency across these questions. The project therefore models the
retail domain as seven related tables and exposes CRUD screens plus three
analytical reports.

Out of scope: authentication, payments, multi-store inventory, and supplier
purchase orders. The project focuses on database design, constraints, joins,
transactional writes and a clear demonstration of each required operation.

## 3. Architecture

![Compose architecture: nginx serves the SvelteKit client and routes /api and the documentation viewers to the Axum API, which reaches PostgreSQL through SeaORM. The standalone release replaces the gateway, frontend and PostgreSQL with one binary serving the embedded UI and a SQLite file.](diagrams/architecture.svg){width=88%}

The request path is deliberately short: the browser talks only to nginx on port
8080; nginx serves the pre-built SvelteKit client and proxies `/api`, `/docs`,
`/redoc` and `/scalar` to the Rust API; the API is the only process that opens a
database connection. Every arrow in Figure 3.1 is a network hop that can be
observed in the Compose stack. The standalone executable keeps the same API and
UI but removes the network hops: Axum serves the embedded assets and opens a
local SQLite file, so only one process is running.

- **Entity crate** — one Rust struct per table; primary keys, relations and
  column types are the single source of truth.
- **Migration crate** — creates the database objects and inserts deterministic
  seed data. Every table is created with explicit NOT NULL, UNIQUE, CHECK and
  FOREIGN KEY constraints.
- **Server crate** — Axum handlers, regex validation, RFC 9457 problem responses,
  transactions for order creation, and OpenAPI 3.1 documentation.
- **Frontend** — SvelteKit 3, TypeScript, Tailwind CSS 4; a typed API client
  generated from the OpenAPI document, so no DTO is written twice. Deno is the
  only frontend toolchain: `deno install`/`deno.lock` resolve dependencies and
  `deno task` runs dev, build, check, lint, tests, API generation and the load
  test, so a checkout needs no Node or npm.

## 4. Database design

The schema contains seven relations. Six are identified by an auto-increment
`id`; `currencies` is a small reference table identified by the natural ISO-4217
code. Every column is `NOT NULL`, and every relationship is binary 1:N with total
participation on the child side. There is no generalization/specialization
hierarchy: products, customers and suppliers are independent entities, while
`order_items` is existence-dependent on `orders` but still carries a surrogate
key so a line can be referenced directly.

Figure 4.1 is the same model in Chen notation: entity types are rectangles,
relationships are diamonds with their cardinality ratio, and key attributes are
underlined ellipses. Every relationship is binary 1:N and there is no
specialization hierarchy, so Figure 4.2 adds the attributes, SQL types and key
constraints.

![Conceptual entity-relationship diagram in Chen notation. Rectangles are entity types, diamonds are relationship types with their cardinality ratio, and ellipses are key attributes; non-key attributes appear in Figure 4.2.](diagrams/er-chen.svg)

### 4.1 Tables and key constraints

Table 4.1 lists the seven relations with their primary keys and the constraints
that protect each one.

Table — Primary keys and important constraints of the seven relations.

| Table | Primary key | Important constraints |
| --- | --- | --- |
| `currencies` | `code` (ISO-4217) | `minor_unit` CHECK between 0 and 4; one `is_base` row (partial unique index); seeded with TRY/USD/EUR |
| `categories` | `id` identity | `name` NOT NULL + UNIQUE + non-empty; `description` NOT NULL + non-empty |
| `suppliers` | `id` identity | `name` UNIQUE; phone length 7–20; e-mail must match `%_@_%._%`; address non-empty |
| `products` | `id` identity | `barcode` NOT NULL + UNIQUE + 6–32 digits; `price_minor BIGINT > 0` + `currency_code` FK; `stock >= 0`; FK category/supplier RESTRICT |
| `customers` | `id` identity | `email` UNIQUE + format CHECK; phone length 7–20; names and address non-empty |
| `orders` | `id` identity | status CHECK in five values; `total_amount_minor BIGINT >= 0` + `currency_code` FK; FK customer CASCADE |
| `order_items` | `id` identity | `quantity > 0`; `unit_price_minor BIGINT > 0` + `currency_code` FK; FK order CASCADE; FK product RESTRICT |

Money is stored as an **integer count of minor units** (`BIGINT`) plus the ISO
currency code, never as a float or a decimal string: 21.50 ₺ is the integer
`2150` with `currency_code = 'TRY'`, and `currencies.minor_unit = 2` tells every
client how many decimals that means. An order can only contain lines in its own
currency, the total is computed with checked integer arithmetic inside the same
transaction, and aggregate reports return `*_minor` sums of base-currency sales
that the UI formats with the base currency's scale.

Every column is `NOT NULL`: the schema contains no nullable business field, which
satisfies requirement IV. The six business tables use auto-increment identity
primary keys (requirement V); the currency relation keeps its natural ISO code.

Figure 4.2 is the enhanced model used by the implementation: it shows every
relation, every attribute and its SQL type, the key of each relation, and the
cardinality of each relationship. The currency relation is shared by products,
orders and order lines because every monetary value is stored with the currency
that gives its minor unit meaning. A partial unique index
(`uq_currencies_single_base`) permits at most one row with `is_base = TRUE`, so
the store has exactly one bookkeeping currency without a second table.

![Enhanced entity-relationship (EER) diagram. PK/FK/UK mark primary, foreign and unique keys; the tee end is “one” and the crow's foot is “many”. All relationships are 1:N.](diagrams/eer.svg)

### 4.2 Normalisation and integrity

The model is in third normal form (and in BCNF for every relation):

- **1NF** — every attribute is atomic. An order's lines are rows in
  `order_items`, not repeated `product_1 … product_n` columns, and there is no
  repeating group anywhere in the schema.
- **2NF** — no relation has a composite primary key, so a partial dependency is
  impossible. The only non-key determinants (`products.barcode`,
  `customers.email`, `categories.name`, `suppliers.name`, `suppliers.email`,
  `currencies.code`) are candidate keys with their own UNIQUE constraints.
- **3NF / BCNF** — descriptive attributes depend only on their own key. A
  category or supplier name is stored once, and a currency's `symbol` and
  `minor_unit` live in `currencies` instead of being copied into every product,
  order and line.
- **Deliberate derived column** — `orders.total_amount_minor` is a cached sum of
  the order's lines. It is not a transitive dependency: the API writes the
  header and its lines in one transaction, and `CHECK (>= 0)` guards the cache.
  Keeping it avoids re-aggregating lines for every order-list row and keeps the
  printed total exactly equal to the stored lines.
- **Domain integrity** — NOT NULL, CHECK (ranges, e-mail/phone shape, status
  whitelist), UNIQUE (barcode, e-mail, names) and FOREIGN KEY rules are enforced
  by PostgreSQL even when a client bypasses the API. The API repeats the rules
  to return readable field errors before a constraint is reached.

### 4.3 Referential actions and the stock ledger

- Deleting a **customer** cascades to their orders and, in turn, to every order
  line — requirement VIII ("delete data from one table and parallel others").
  The delete runs in one transaction that first returns the stock those lines
  had taken, so the CASCADE never leaves products short of units nobody sold.
- Deleting a **product** is restricted while any order line references it
  (migration 6). Order history is immutable from the catalogue's point of view:
  a cascade would silently remove sold lines and leave the order header total
  pointing at rows that no longer exist. The API checks this before the DELETE
  and returns a readable 409 Conflict.
- Deleting a **category** or **supplier** is restricted while products reference
  it; the API returns a readable 409 Conflict instead of a database error.
- Order creation is one transaction: validate → lock products → check stock →
  insert header → insert lines → decrement stock. Any failure rolls everything
  back.
- The stock ledger follows the order lifecycle: **cancelling** an order returns
  its units, **reopening** a cancelled order takes them out again (and is
  refused when they have been sold since), and deleting a *cancelled* order
  restores nothing — otherwise the same units would come back twice.

Figure 4.3 reduces the schema to its referential integrity graph: every arrow
starts at a foreign key and points at the primary key it references. Solid
arrows delete their children (`ON DELETE CASCADE`); dashed arrows refuse the
delete while a child exists (`ON DELETE RESTRICT`). The graph is the mapping
the database engine enforces, and it is the reason the API can translate a
foreign-key error into a readable 409 Conflict.

![Referential integrity graph. Each arrow runs from a foreign key to the primary key it references; solid arrows are ON DELETE CASCADE and dashed arrows are ON DELETE RESTRICT, with the foreign-key column named on the arrow.](diagrams/relational.svg)

![Order status lifecycle. Solid arrows are the normal forward flow; dashed arrows into CANCELLED restore reserved stock, and reopening a cancelled order consumes it again.](diagrams/order-lifecycle.svg)

The API currently accepts any of the five valid statuses as a target, so the
state machine is a convention rather than a server-enforced guard. The stock
effect is nevertheless derived from the transition itself (`CANCELLED` ↔ any
other status), which is why cancelling and reopening cannot silently lose or
invent units even when a client skips a step.

### 4.4 Indexes and access paths

Indexes are created on every foreign-key column. The order listing uses
`orders(status, order_date, id)` for status-filtered stable paging; the
unfiltered recent-orders dashboard keeps `orders(order_date)`. The product
`(stock, name)` composite supports low-stock scans and stock-sorted catalogues,
while `products(name)` and `customers(last_name)` support the search screens.
Table 4.2 lists the complete index inventory of the final schema.

Table — Index inventory of the final schema; unique constraints are listed last.

| Index | Table | Columns | Serves |
| --- | --- | --- | --- |
| `idx_products_category_id` | `products` | `category_id` | category filter and join |
| `idx_products_supplier_id` | `products` | `supplier_id` | supplier filter and join |
| `idx_orders_customer_id` | `orders` | `customer_id` | customer order history |
| `idx_order_items_order_id` | `order_items` | `order_id` | order detail join |
| `idx_order_items_product_id` | `order_items` | `product_id` | product sales join |
| `idx_products_name` | `products` | `name` | catalogue search |
| `idx_customers_last_name` | `customers` | `last_name` | customer search |
| `idx_orders_order_date` | `orders` | `order_date` | recent orders on the dashboard |
| `idx_orders_status_date_id` | `orders` | `status, order_date, id` | status-filtered paging, stable order |
| `idx_products_stock_name` | `products` | `stock, name` | low-stock list, stock-sorted catalogue |
| `uq_currencies_single_base` | `currencies` | `is_base` (partial) | at most one base currency |
| `UNIQUE` constraints | `categories.name`, `suppliers.name`, `suppliers.email`, `customers.email`, `products.barcode` | one column each | duplicate prevention |

These indexes give usable plans as the tables grow; PostgreSQL still chooses
sequential scans for the tiny seeded fixture, so no measured speedup is claimed.

## 5. Required operations — evidence map

Table 5.1 maps each of the eight required operations to the code that
implements it and to the place where it can be demonstrated during the viva.

Table — The eight required operations, their implementation and their demonstration.

| # | Requirement | Implementation | Evidence in the application |
| --- | --- | --- | --- |
| I | Create database | `connect_and_prepare` creates the SQLite file or the PostgreSQL database if missing | The standalone first start creates `data/techmart.db`; Compose initialises PostgreSQL before the API starts. |
| II | Create tables | `m20260101_000001_create_tables.rs` | The products table exposes NOT NULL, UNIQUE, CHECK and FOREIGN KEY constraints. |
| III | Insert data | Seed migration and all create forms | A product, customer or order added in the UI is stored and appears in the list. |
| IV | No NULL values | Every column is `.not_null()`; API validators reject empty input | An empty form returns 422 with a field-specific error. |
| V | Auto-increment PK | `.auto_increment().primary_key()` on the six identity tables | Inserting two rows produces increasing ids. |
| VI | Search one/many tables | Product/customer search (one table); reports and order detail (JOINs) | “milk” filters the catalogue; Reports combines customers, orders and products. |
| VII | Update without side effects | `PATCH /api/products/{id}`, order status endpoint | Editing one product leaves the other rows unchanged. |
| VIII | Cascade delete | FK `ON DELETE CASCADE`; delete customer with warning | Deleting a customer also removes its orders and order lines. |

## 6. API design and error standard

The API is documented at `/docs` (Swagger UI), `/redoc` (ReDoc), `/scalar`
(Scalar) and `/api/openapi.json`. All three viewers are served by the backend
with committed assets, so each one works without internet access. Every
failure uses RFC 9457 `application/problem+json`:

```json
{
  "type": "https://techmart.example/problems/validation",
  "title": "Unprocessable Entity",
  "status": 422,
  "detail": "A name cannot consist only of digits",
  "instance": "/api/products",
  "field": "name"
}
```

The `instance` member is added by middleware from the request path; unknown API
paths and unsupported methods also return problem documents (404/405). Database
UNIQUE, CHECK and FOREIGN KEY violations are mapped to 409/400 with human-readable
messages instead of leaking SQL.

Reference and detail reads are first-class API operations, not list workarounds:
`GET /api/currencies/base`, `GET /api/currencies/{code}`, `GET /api/categories/{id}`,
`GET /api/suppliers/{id}`, `GET /api/customers/{id}` and
`GET /api/customers/for-order` are documented with the same RFC 9457 404 body.
The Svelte edit dialogs open from the cached row for instant feedback, then
replace it with the detail response; the order wizard uses the small
`for-order` projection instead of downloading full customer pages.

### 6.1 Generated client

The Rust handlers are the only definition of the API. `deno task api:generate`
runs the server binary with `--openapi` (no database needed), writes
`openapi.json`, and regenerates `src/lib/api-schema.d.ts` with
`openapi-typescript` (22 paths / 36 operations, 35 schemas). The document is built **once**: at
build time by that task, and at runtime a single shared instance is served from
`/api/openapi.json` — there is no per-request schema assembly, and a Rust test
(`openapi_snapshot_is_up_to_date`) fails the build when the committed
`openapi.json` no longer matches the code.

The Svelte code calls `openapi-fetch`, whose types come from that file, so a
renamed DTO or a changed query parameter fails `deno task check` instead of
failing in the browser. The `status` query filters and the status-change body
are part of the document as a `$ref` to the `OrderStatus` enum (not a free
string), so Swagger lists the five valid values and the client type is closed. Money is typed as `*_minor: number` next to
`currency: string` and `minor_unit: number`, so a DTO that forgets the currency
does not compile, and order status stays a closed union. Forms are parsed with
Zod schemas whose messages double as the localized field errors.

## 7. Validation — the "12345" case

Typing `12345` into a name field is stopped three times:

1. **Browser** — `validation.ts` applies the same Unicode-aware rule as the API
   and shows "A name cannot consist only of digits"; no request is sent.
2. **API** — `validate::name` rejects values that do not start with a letter.
   Real products such as `Milk 1L` remain valid because digits are allowed after
   the first letter.
3. **Database** — the non-empty CHECK constraint is the final guard.

Playwright test `a numeric-only product name is rejected before any request`
asserts that the error appears and that zero POST requests reach the API.

## 8. User interface

- **Dashboard** — revenue, counts, low-stock list, latest orders, quick actions.
- **Product catalogue** — debounced search, category/supplier filters, sorting,
  pagination, modal create/edit, delete confirmation.
- **Customers** — search, CRUD, order count and lifetime spend, cascade warning.
- **Orders** — status/customer/text filters, detail with line items, status
  change, multi-line creation, delete.
- **Reports** — seven-table joined search, category revenue bars, top customers.
- **Categories & suppliers** — CRUD with protected deletion.
- **Edit freshness** — every edit modal opens immediately from the cached row,
  then fetches that record's detail endpoint and replaces the form only if the
  user has not switched to another row. A failed detail request keeps the row
  snapshot usable; a late response cannot overwrite a newer edit. Products also
  resolve their currency's display scale through
  `GET /api/currencies/{code}`.
- **UX** — responsive sidebar/drawer, skeleton loaders, toasts, keyboard-closable
  modals, accessible labels, EN/TR language switch and locale-aware
  currency/date formatting. List searches are debounced and only the newest
  response may update the table, so fast typing cannot show stale rows.
- **Cookie consent** — first-visit banner with "Accept all", "Only necessary"
  and a category panel. Necessary storage (the decision itself) is locked on;
  the language preference is opt-in and is deleted if consent is withdrawn. The
  footer link re-opens the panel, so the choice is always revisable.

## 9. Testing evidence

The Rust suite, coverage gates, mutation testing, frontend unit/type-check rows
and the mocked E2E suite were re-run on 2 December 2026. The full-stack suite was
last verified on 1 December 2026 against the standalone SQLite binary and on
28 November 2026 against the Compose/PostgreSQL stack. Table 9.1 lists every
executed command with its result.

Table — Verification commands executed on this checkout and their results.

| Layer | Command | Result |
| --- | --- | --- |
| Rust tests | `cargo test --workspace` | 106 passed (92 server unit tests, 1 entity unit test, 3 API end-to-end suites against SQLite, 3 test factories and 7 property-based invariants) |
| API integration | `cargo test -p server --test api` | 1 passed against in-memory SQLite by default; set `TEST_DATABASE_URL` for PostgreSQL |
| Rust coverage | `scripts/coverage.sh` | 93.81 % lines / 92.52 % regions / 91.19 % functions; 90 % gate passed |
| Mutation testing | `scripts/mutation-test.sh --no-fail` | 243/244 viable mutants caught (99.6 %); the survivor is the PostgreSQL-only `CREATE DATABASE` guard |
| Frontend unit tests | `deno task test:unit` | 188 passed |
| Frontend coverage | `deno task test:coverage` | 99.67 % statements / 98.04 % branches / 100 % functions / 100 % lines; 90 % gate passed |
| Type checking | `deno task check` | 0 errors, 0 warnings |
| Lint / format | `deno task lint` | clean (prettier + eslint) |
| End-to-end | `deno task test:e2e` | 17 passed (Chromium, mocked API, incl. 390 px mobile layout, skip link, delete dialog, product/category/supplier/customer edit detail refreshes, report date filters and the three-step order wizard) |
| Full-stack E2E | `FULL_STACK_BASE_URL=... deno task test:e2e:full` | 4 passed against the standalone SQLite binary and against the Compose stack |
| Production build | `deno task build` | success |
| API snapshot / generated client | `deno task api:generate && deno task api:check` | success; 22 paths / 36 operations / 35 schemas |
| Rust quality gates | `cargo fmt --all -- --check && cargo clippy --workspace --all-targets --all-features -- -D warnings` | clean |

The API-integration rows run by default on an in-memory SQLite database, so
they need no service. They cover the money model, validation, portable search
(`REPLACE`/`ESCAPE` instead of PostgreSQL-only `translate`), 404/409/400/422
problem documents, duplicate and foreign-key conflicts, transactional order
creation, stock ledgers, filters, dashboard/report aggregates, CSV export and the
partial bulk-operation paths. Set
`TEST_DATABASE_URL=postgres://...` to execute the same assertions against
PostgreSQL. The full-stack row was also re-executed against the embedded-UI
standalone binary (SQLite) on 1 December 2026 and against the live Compose stack
on 28 November 2026; it passed in both deployments.

Covered cases include: digits-only names, real names with digits, e-mail/phone/
barcode/price/stock/quantity boundaries, product-delete protection while order
lines exist, `LIKE` wildcard escaping, pagination clamping, RFC 9457 decoding,
network failure mapping, dictionary completeness (both EN and TR keys),
language persistence, consent persistence and withdrawal, server-side search,
debounce timing, validation blocking, detail-endpoint refreshes (including a
stale response that must not overwrite a newer edit), order detail joins,
minor-unit ↔ decimal money conversions (including a scale-0 and a scale-3
currency), the OpenAPI money schema, and the error layer (RFC 9457 type →
translation key, localised detail, field mapping).

Two extra layers keep the backend honest. `proptest` runs the real helpers on
generated inputs: a user's `%`, `_` and `\` always reach `LIKE` escaped (and
only they are escaped), page/page-size are always clamped to sane bounds with
a matching offset, and price/stock/quantity accept exactly their documented
range. The OpenAPI snapshot test fails the build whenever a DTO changes without
regenerating `frontend/openapi.json`.

The frontend unit suite is deliberately split into three Vitest projects: Node
tests for pure logic, `happy-dom` tests for focus/scroll-lock/theme/media
queries, and browser tests only for Svelte components that need one. The DOM
project means the unit job installs no Chromium. Because Deno's `localStorage`
is process-wide, storage-dependent tests inject a private in-memory `Storage`
and reset modules between cases; this removed the cross-file flakiness that
would otherwise make consent, theme, language and table-preference tests
order-dependent. The API-client contract test asserts method, path, query and
body for every operation in the generated document, including the new detail
reads.

Measured coverage on this checkout is given in Table 9.2.

Table — Measured statement, branch and function coverage per layer.

| Layer | Statements / lines | Branches / regions | Functions |
| --- | --- | --- | --- |
| Rust workspace (`cargo-llvm-cov`) | **93.81 % lines** | **92.52 % regions** | **91.19 %** |
| Frontend logic (`@vitest/coverage-v8`) | **99.67 % statements / 100 % lines** | **98.04 % branches** | **100 %** |

Tests, benches, migrations and the `main.rs` process bootstrap are excluded
from the Rust denominator; Svelte components and route pages are exercised by
Playwright and are therefore not counted as untested TypeScript lines. The Vitest
configuration excludes only spec files, generated API types and the empty
`src/lib/index.ts` placeholder. Both gates fail below 90 %.

### 9.1 Mutation testing

`cargo-mutants` rewrites production code one mutation at a time and runs the
Rust suite against every mutant. The script scores only caught, missed and
timed-out mutants (unviable mutants are reported separately), writes
`backend/mutants.out/outcomes.json`, and exits non-zero below the configured
gate. The entity/server run on this checkout found **244 viable mutants, of
which 243 were caught and 1 survived (99.6 %)**. Migrations and the `main.rs`
process bootstrap are excluded, matching the coverage scope: they are exercised
by packaging and full-stack smoke tests, not by the fast unit/API loop that
every mutant runs.

The initial full run caught 207 of the 244 viable mutants (84.8 %). The 37
survivors were reviewed and the real test gaps were closed with exact-message,
sort-mapping, cache-header, order-line-cap and display tests; targeted reruns
of those mutants caught 36 of the 37. The remaining survivor is the `!exists`
guard around `CREATE DATABASE` in `connect_and_prepare`, which requires a live
PostgreSQL server and is exercised by the Compose smoke path rather than the
offline SQLite suite. The 1,184 unviable mutants are excluded from the score.

The Playwright suite also checks the responsive shell at a 390 px viewport: the
document does not scroll sideways, the navigation drawer opens as a labelled
dialog, Escape closes it and focus returns to the menu button. Modals and the
drawer share one focus trap and a reference-counted body scroll lock
(`src/lib/focus.ts`, `src/lib/scroll-lock.ts`).

### 9.2 Benchmarks and one measured optimisation

Criterion benchmarks (`crates/server/benches/validation.rs`, `--quick`) on this
machine are shown in Table 9.3.

Table — Criterion benchmark timings for the validation and search helpers.

| Bench | Time |
| --- | --- |
| valid product name | ~40 ns |
| digits-only rejection | ~27 ns |
| e-mail normalisation | ~45 ns |
| price parsing | ~47 ns |
| `like_pattern` escaping (15 chars) | ~78 ns |

The search helper originally lowercased, replaced with a regex and formatted
three separate strings: ~296 ns per call. It is now one pre-sized buffer with an
ASCII fast path — **~78 ns, a 74% reduction** — which matters because every
product, customer and order search builds this pattern.

### 9.3 Load test (throughput and error rate)

`frontend/scripts/load-test.ts` (`deno task load`) is a closed-loop generator
built on Deno's `fetch`, with no benchmarking dependency. It reports requests
per second, success/error counts and rate, the status-code distribution, and
p50/p75/p90/p95/p99/max latency, and it exits non-zero if any request failed.
Each response is validated (expected status, `application/json`, parseable
body), so a misrouted request cannot be counted as a fast success.

```bash
cd frontend
deno task load --target http://localhost:8080 --concurrency 60 --duration 30 \
  --path /api/health,/api/dashboard,/api/products?per_page=20,\
/api/orders?per_page=20,/api/reports/sales-by-category
```

A prior PostgreSQL-backed mixed-read run at 200 concurrency measured 7,327.88
requests/s, 0 errors and p99 67.95 ms. This is a machine-specific reference,
not a portable guarantee; repeat the command on the target environment.

## 10. Deployment

### 10.1 Standalone binary (default for end users)

Tagged releases publish one executable per platform: Linux x86_64 (static
musl), macOS Intel, macOS Apple silicon and Windows x86_64 (static CRT). The
binary embeds the SvelteKit SPA and a bundled SQLite engine, creates
`data/techmart.db` on first start and runs the same migrations and seed as the
PostgreSQL deployment. No Node.js, Deno, npm, PostgreSQL or system SQLite is
installed on the target machine. The release workflow also publishes a SHA-256
checksum and a short `RUN.txt` with every archive. The build script produces the
same single-file executable locally. Deno is used only at build time to produce
the static SPA; the generated HTML, JavaScript and CSS are embedded with
`rust-embed`, so the shipped executable contains no Deno or Node runtime.

### 10.2 Compose and PostgreSQL

`docker compose up --build` or `podman compose up --build` starts four services:

1. `db` — PostgreSQL 16 with a health check and persistent volume.
2. `backend` — multi-stage Rust image; migrations run at startup.
3. `frontend` — SvelteKit adapter-node output built and served by Deno 2; the
   image includes the Deno npm cache so runtime startup needs no registry access.
4. `gateway` — nginx; `/` to the UI, `/api` and the docs views (`/docs`,
   `/redoc`, `/scalar`) to the API.

The Compose configuration and running stack were verified with Podman Compose;
Docker CLI was unavailable in the verification environment, so Docker itself was
not independently exercised. GitHub Actions (`.github/workflows/ci.yml`) repeats
the Rust/frontend gates, runs the API suite against a PostgreSQL 16 service,
checks the standalone SQLite + embedded-UI process and then runs the full-stack
Playwright suite against the Compose stack. A `v*` tag runs
`.github/workflows/release.yml`, which builds all four standalone archives in
parallel and publishes them with checksums (no automatic deployment).
Configuration comes from `.env` (`APP_PORT`, `POSTGRES_*`, `POSTGRES_PORT`).
`DB_AUTO_MIGRATE=false` supports deployments where migrations run separately.
Migration 3 upgrades existing PostgreSQL numeric money columns in place and is
skipped on SQLite (SQLite support starts at the current schema); migration 4
adds query indexes, migration 5 replaces the redundant status/stock indexes
with composites, and migration 6 protects historical order lines with a
RESTRICT product foreign key. These migrations do not require deleting the
database volume.

## 11. Limitations and future work

- Authentication/roles are not implemented; the API is a teaching system.
- Product and order lists are paginated; report search is capped at 1,000 lines
  and the UI displays a notice when that cap is reached. Top customers is capped
  at ten rows.
- Money is never converted between currencies: the dashboard, category revenue
  and top-customer aggregates only count base-currency orders. A customer's
  lifetime spend on the customer list still sums stored minor units, so a
  multi-currency dataset would need FX rates and per-currency totals. The seeded
  store trades entirely in TRY.
- The status endpoint accepts any of the five valid statuses rather than
  enforcing the transition graph in Figure 4.4. The stock ledger remains correct
  for every transition into or out of `CANCELLED`, but a direct API client can
  still skip a step that the UI would not offer.
- Future: purchase orders and stock movements, optimistic locking on edits,
  audit history, an enforced status-transition policy, and a small analytics
  dashboard over the existing JOIN queries.

## 12. Screenshots

Captured from the running application with the seeded dataset and real API
responses. The Swagger screenshot was refreshed on 2 December 2026 for the new
detail routes; the remaining UI captures retain the 28 November 2026 layout.

### 12.1 Dashboard

KPIs, low stock and recent orders, all read live from the active database
(SQLite in the standalone release, PostgreSQL in Compose).

![Dashboard with KPIs, low stock and recent orders](screenshots/01-dashboard.png)

### 12.2 Product catalogue search

The `milk` filter is sent to the API and matched against name, barcode and
category name in SQL.

![Product catalogue filtered by milk](screenshots/02-products-search.png)

### 12.3 Product validation

The digits-only name `12345` is rejected before any request is sent.

![New product modal showing the digits-only name error](screenshots/03-product-validation.png)

### 12.4 Cascade delete confirmation

The dialog states how many orders and lines the database will remove with the
customer (`ON DELETE CASCADE`).

![Customer delete confirmation with the affected order count](screenshots/04-customer-delete.png)

### 12.5 Order detail

Header joined with the customer and lines joined with their products.

![Order detail with joined line items](screenshots/05-order-detail.png)

### 12.6 Reports

Revenue per category (cancelled orders excluded) and top customers by spend.

![Reports page with category revenue and top customers](screenshots/06-reports.png)

### 12.7 Swagger UI

`/docs` serves the same OpenAPI 3.1 document the frontend is typed from — 22
paths and 36 operations, including the `{id}`, `base` and `for-order` detail
reads. ReDoc (`/redoc`) and Scalar (`/scalar`) render the same document; all
three load their assets from this process, so they work offline as well.

![Swagger UI at /docs](screenshots/07-swagger.png)

### 12.8 Database schema and table rows

The products table structure (keys, indexes and checks) and the first five
`order_items` rows.

![psql output for products and order_items](screenshots/08-psql.png)

### 12.9 Three-step order wizard

Customer → items → review, with per-step validation; the review step shows the
resolved customer, the line items and the grand total before the single
transactional submit.

![Order creation wizard on the review step](screenshots/09-order-wizard.png)

## 13. Conclusion

TechMart meets every assignment requirement with a single, reproducible stack:
a code-first SQLite/PostgreSQL schema (seven tables, all columns `NOT NULL`, six
identity primary keys plus the ISO-4217 currency code, and explicit
`UNIQUE`/`CHECK`/`FOREIGN KEY` constraints), a typed Rust/Axum API that maps
every failure to RFC 9457 problem documents, and a SvelteKit client generated
from that same OpenAPI document so no DTO is written twice. The eight required
operations are each demonstrated in the UI and mapped to their implementation
in §5, and the transactional order flow keeps stock and header totals
consistent across create, cancel, reopen and delete.

Quality is enforced by a layered test suite — 93 Rust unit tests, 3 API
end-to-end suites (SQLite by default, PostgreSQL when requested), 3 factories,
7 property-based invariants, 188 frontend unit tests, 17 mocked-API and 4
full-stack Playwright tests, and a server-code mutation run — plus
type-checking, linting, an OpenAPI snapshot test and Criterion benchmarks, all
green at the last verification. Coverage is **93.81 %** for Rust lines (92.52 %
regions, 91.19 % functions) and **99.67 %** for frontend statements (98.04 %
branches, 100 % functions, 100 % lines); the mutation score is **99.6 %**. The same
source produces a dependency-free standalone executable for Linux, macOS and
Windows, while Compose remains available for a PostgreSQL-backed deployment. The remaining limitations in §11 (no authentication,
single-currency bookkeeping, capped report search and an advisory rather than
enforced status graph) are deliberate scope boundaries rather than defects, and
the migration path in §10 means the schema evolves without ever dropping the
data volume.

## 14. References

1. PostgreSQL Global Development Group. *PostgreSQL 16 Documentation*.
   <https://www.postgresql.org/docs/16/>
2. SQLite Consortium. *SQLite Documentation*.
   <https://www.sqlite.org/docs.html>
3. SeaQL. *SeaORM Documentation*. <https://www.sea-ql.org/SeaORM/>
4. Tokio project. *axum — ergonomic and modular web framework for Rust*.
   <https://docs.rs/axum/latest/axum/>
5. Svelte. *SvelteKit Documentation*. <https://svelte.dev/docs/kit>
6. Nottingham, M., Wilde, E., and Dalal, S. *Problem Details for HTTP APIs*,
   RFC 9457, IETF, 2023. <https://www.rfc-editor.org/rfc/rfc9457>
7. OpenAPI Initiative. *OpenAPI Specification 3.1.0*.
   <https://spec.openapis.org/oas/v3.1.0>
8. Microsoft. *Playwright Documentation*. <https://playwright.dev/>

## Appendix A. Data dictionary

Table A.1 is the complete logical schema: every relation, column, SQL type and
constraint as created by the migrations. `PK` marks a primary key, `FK` a
foreign key, `UK` a unique column; RESTRICT and CASCADE are the `ON DELETE`
actions of the foreign key.

Table — Complete data dictionary of the seven relations.

| Table | Column | Type | Key / constraints |
| --- | --- | --- | --- |
| `currencies` | `code` | `CHAR(3)` | PK, length 3 |
| `currencies` | `name` | `VARCHAR(64)` | NOT NULL, non-empty |
| `currencies` | `symbol` | `VARCHAR(8)` | NOT NULL, non-empty |
| `currencies` | `minor_unit` | `SMALLINT` | NOT NULL, `0 … 4` |
| `currencies` | `is_base` | `BOOLEAN` | NOT NULL, one true row (partial unique) |
| `categories` | `id` | `INTEGER` | PK, auto-increment |
| `categories` | `name` | `VARCHAR(100)` | NOT NULL, UK, non-empty |
| `categories` | `description` | `VARCHAR(500)` | NOT NULL, non-empty |
| `suppliers` | `id` | `INTEGER` | PK, auto-increment |
| `suppliers` | `name` | `VARCHAR(150)` | NOT NULL, UK, non-empty |
| `suppliers` | `contact_person` | `VARCHAR(150)` | NOT NULL, non-empty |
| `suppliers` | `phone` | `VARCHAR(20)` | NOT NULL, length 7–20 |
| `suppliers` | `email` | `VARCHAR(150)` | NOT NULL, UK, e-mail shape |
| `suppliers` | `address` | `VARCHAR(255)` | NOT NULL, non-empty |
| `products` | `id` | `INTEGER` | PK, auto-increment |
| `products` | `name` | `VARCHAR(150)` | NOT NULL, non-empty |
| `products` | `barcode` | `VARCHAR(32)` | NOT NULL, UK |
| `products` | `price_minor` | `BIGINT` | NOT NULL, `> 0` |
| `products` | `currency_code` | `CHAR(3)` | NOT NULL, default `TRY`, FK → `currencies.code` (RESTRICT) |
| `products` | `stock` | `INTEGER` | NOT NULL, `>= 0` |
| `products` | `category_id` | `INTEGER` | NOT NULL, FK → `categories.id` (RESTRICT) |
| `products` | `supplier_id` | `INTEGER` | NOT NULL, FK → `suppliers.id` (RESTRICT) |
| `customers` | `id` | `INTEGER` | PK, auto-increment |
| `customers` | `first_name` | `VARCHAR(100)` | NOT NULL, non-empty |
| `customers` | `last_name` | `VARCHAR(100)` | NOT NULL, non-empty |
| `customers` | `email` | `VARCHAR(150)` | NOT NULL, UK, e-mail shape |
| `customers` | `phone` | `VARCHAR(20)` | NOT NULL, length 7–20 |
| `customers` | `address` | `VARCHAR(255)` | NOT NULL, non-empty |
| `orders` | `id` | `INTEGER` | PK, auto-increment |
| `orders` | `customer_id` | `INTEGER` | NOT NULL, FK → `customers.id` (CASCADE) |
| `orders` | `order_date` | `TIMESTAMP` | NOT NULL, default `CURRENT_TIMESTAMP` |
| `orders` | `status` | `VARCHAR(20)` | NOT NULL, one of five lifecycle states |
| `orders` | `total_amount_minor` | `BIGINT` | NOT NULL, default `0`, `>= 0` |
| `orders` | `currency_code` | `CHAR(3)` | NOT NULL, default `TRY`, FK → `currencies.code` (RESTRICT) |
| `order_items` | `id` | `INTEGER` | PK, auto-increment |
| `order_items` | `order_id` | `INTEGER` | NOT NULL, FK → `orders.id` (CASCADE) |
| `order_items` | `product_id` | `INTEGER` | NOT NULL, FK → `products.id` (RESTRICT) |
| `order_items` | `quantity` | `INTEGER` | NOT NULL, `> 0` |
| `order_items` | `unit_price_minor` | `BIGINT` | NOT NULL, `> 0` |
| `order_items` | `currency_code` | `CHAR(3)` | NOT NULL, default `TRY`, FK → `currencies.code` (RESTRICT) |
