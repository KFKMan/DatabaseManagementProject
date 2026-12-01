import { enhancedImages } from '@sveltejs/enhanced-img';
import tailwindcss from '@tailwindcss/vite';
import { defineConfig } from 'vitest/config';
import { playwright } from '@vitest/browser-playwright';
import adapterNode from '@sveltejs/adapter-node';
import adapterStatic from '@sveltejs/adapter-static';
import { sveltekit } from '@sveltejs/kit/vite';

export default defineConfig({
	plugins: [
		enhancedImages(),
		tailwindcss(),
		sveltekit({
			compilerOptions: {
				// Force runes mode for the project, except for libraries. Can be removed in svelte 6.
				runes: ({ filename }) =>
					filename.split(/[/\\]/).includes('node_modules') ? undefined : true
			},

			// Two deployment shapes share one source tree:
			//  * normal build → adapter-node for the existing Docker stack;
			//  * STATIC_EMBED=1 → a plain SPA that the Rust release binary embeds,
			//    so end users need neither Node nor Deno at runtime.
			adapter:
				process.env.STATIC_EMBED === '1'
					? adapterStatic({
							pages: 'build',
							assets: 'build',
							fallback: 'index.html',
							strict: false
						})
					: adapterNode({ out: 'build' })
		})
	],
	// The Svelte UI talks to the Axum server through these paths, so the dev
	// server proxies them and the browser always uses a same-origin URL.
	server: {
		proxy: {
			'/api': { target: process.env.API_PROXY ?? 'http://localhost:8080', changeOrigin: true },
			'/docs': { target: process.env.API_PROXY ?? 'http://localhost:8080', changeOrigin: true },
			'/redoc': { target: process.env.API_PROXY ?? 'http://localhost:8080', changeOrigin: true },
			'/scalar': { target: process.env.API_PROXY ?? 'http://localhost:8080', changeOrigin: true }
		}
	},
	test: {
		expect: { requireAssertions: true },
		coverage: {
			provider: 'v8',
			reporter: ['text', 'lcov'],
			reportsDirectory: '../coverage/frontend',
			// Unit tests exercise the TypeScript logic layer. Svelte components
			// and route pages are covered by the Playwright suites instead, so
			// counting their uncovered lines here would only distort the gate.
			include: ['src/lib/**/*.ts'],
			exclude: [
				'src/lib/**/*.spec.ts',
				'src/lib/api-schema.d.ts',
				'src/lib/index.ts', // SvelteKit's placeholder barrel holds only a comment.
				'src/app.d.ts'
			],
			thresholds: { statements: 90, branches: 90, functions: 90, lines: 90 }
		},
		projects: [
			{
				extends: './vite.config.ts',
				test: {
					name: 'client',
					browser: {
						enabled: true,
						provider: playwright(),
						instances: [{ browser: 'chromium', headless: true }]
					},
					include: ['src/**/*.svelte.{test,spec}.{js,ts}'],
					exclude: ['src/lib/server/**', 'src/**/*.dom.spec.ts']
				}
			},

			{
				extends: './vite.config.ts',
				test: {
					name: 'server',
					environment: 'node',
					include: ['src/**/*.{test,spec}.{js,ts}'],
					exclude: ['src/**/*.svelte.{test,spec}.{js,ts}', 'src/**/*.dom.spec.ts']
				}
			},

			{
				extends: './vite.config.ts',
				test: {
					// Browser APIs (focus, scroll lock, theme media queries) with a
					// lightweight DOM: no Chromium download in the unit-test job.
					name: 'dom',
					environment: 'happy-dom',
					include: ['src/**/*.dom.spec.ts']
				}
			}
		]
	}
});
