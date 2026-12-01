import { defineConfig } from '@playwright/test';

/**
 * Config for the full-stack suite: no `webServer`, because the stack must
 * already be running (Compose locally, or the `compose` CI job). Point
 * `FULL_STACK_BASE_URL` at the gateway, e.g. http://localhost:8080.
 */
export default defineConfig({
	testMatch: '**/full-stack.e2e.ts',
	timeout: 30_000,
	expect: { timeout: 10_000 },
	use: {
		baseURL: process.env.FULL_STACK_BASE_URL,
		trace: 'retain-on-failure'
	}
});
