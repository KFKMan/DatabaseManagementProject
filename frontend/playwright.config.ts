import { defineConfig } from '@playwright/test';

// Deno owns every frontend task, so the Playwright web server must not shell
// out to npm (there are no npm scripts). `preview` serves the production build.
export default defineConfig({
	webServer: {
		command: 'deno task build && deno task preview',
		port: 4173,
		reuseExistingServer: !process.env.CI
	},
	testMatch: '**/*.e2e.{ts,js}',
	// The full-stack suite needs a running Compose stack; see
	// playwright.full-stack.config.ts and `deno task test:e2e:full`.
	testIgnore: '**/full-stack.e2e.ts'
});
