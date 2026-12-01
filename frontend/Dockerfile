# syntax=docker/dockerfile:1
# ============================================================================
# TechMart front-end — Deno builds AND serves the SvelteKit app
# ----------------------------------------------------------------------------
# Deno is the only frontend toolchain: it resolves `package.json` against
# `deno.lock`, builds the SvelteKit adapter-node output, and runs that output
# with its Node-compatibility layer. No npm, Node runtime or npx is used.
# ============================================================================

# Must match the Deno version used locally (`deno --version`).
FROM denoland/deno:2.9.7 AS builder
WORKDIR /app

# Dependencies first, so editing src/ reuses this layer.
COPY deno.json deno.lock package.json ./
RUN deno install --frozen

COPY . .
RUN deno task build

FROM denoland/deno:2.9.7 AS runtime
WORKDIR /app
USER root
RUN useradd --system --uid 10001 --create-home app

COPY --from=builder --chown=app:app /app/build ./build
# adapter-node externalizes some production packages (e.g. openapi-fetch);
# Deno's node_modules tree and .deno store must travel with the server output.
COPY --from=builder --chown=app:app /app/node_modules ./node_modules
# Deno stores npm package metadata and generated node-compat modules outside
# node_modules. Copy its cache too, so startup works offline without registry
# downloads (including for packages externalized by adapter-node).
COPY --from=builder --chown=app:app /deno-dir/npm /deno-dir/npm
# Bare npm specifiers are resolved through the package manifest at runtime.
COPY --from=builder --chown=app:app /app/package.json /app/deno.json /app/deno.lock ./

USER app
ENV NODE_ENV=production \
    PORT=3000 \
    BODY_SIZE_LIMIT=1M

EXPOSE 3000
HEALTHCHECK --interval=30s --timeout=3s --start-period=10s --retries=3 \
    CMD ["deno", "eval", "--allow-net=localhost:3000", "const r = await fetch('http://localhost:3000/'); if (!r.ok) Deno.exit(1)"]

CMD ["deno", "run", "--cached-only", "--allow-net", "--allow-env", "--allow-read", "--unstable-node-globals", "build/index.js"]
