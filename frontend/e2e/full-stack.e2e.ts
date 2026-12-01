import { expect, test } from '@playwright/test';

/**
 * Full-stack end-to-end tests: a real browser talks to the gateway/standalone
 * binary, the SvelteKit UI, the Axum API and the real database — no mocked
 * routes. The default standalone release uses SQLite; Compose uses PostgreSQL.
 *
 * They only run when `FULL_STACK_BASE_URL` points at a running stack, so the
 * normal `deno task test:e2e` (mocked API, no database) stays fast.
 *
 *   FULL_STACK_BASE_URL=http://localhost:8080 deno task test:e2e:full
 */

const baseURL = process.env.FULL_STACK_BASE_URL;

test.skip(!baseURL, 'Set FULL_STACK_BASE_URL to run the full-stack suite');

/** Products created by the suite, removed again even if a test is aborted. */
const createdIds: number[] = [];

test.afterAll(async ({ request }) => {
	for (const id of createdIds.splice(0)) {
		await request.delete(`/api/products/${id}`).catch(() => {});
	}
});

test('the gateway serves the SPA and live dashboard figures', async ({ page }) => {
	await page.goto('/');

	await expect(page.getByRole('heading', { name: 'Store at a glance' })).toBeVisible();
	await expect(page.getByText('Revenue', { exact: true })).toBeVisible();
	await expect(page.getByText('Products', { exact: true })).toBeVisible();
	await expect(page.getByText('Could not load')).toHaveCount(0);
});

test('catalogue search reaches the database through the API', async ({ page }) => {
	await page.goto('/products');

	await page.getByRole('searchbox', { name: 'Search' }).fill('Milk 1L');
	await expect(page.getByRole('row').filter({ hasText: 'Milk 1L' }).first()).toBeVisible();
});

test('all three documentation viewers are served through the gateway', async ({
	page,
	request
}) => {
	const views = [
		['/docs/', 'Swagger'],
		['/redoc', 'ReDoc'],
		['/scalar', 'Scalar']
	];

	for (const [path, name] of views) {
		const response = await request.get(path);
		expect(response.status(), `${path} responds`).toBe(200);
		expect(response.headers()['content-type']).toContain('text/html');
		const html = await response.text();
		expect(html).not.toContain('cdn.');
		expect(html.toLowerCase()).toContain(name.toLowerCase());
	}

	for (const asset of ['/api/docs/redoc-2.5.0.js', '/api/docs/scalar-1.78.1.js']) {
		const response = await request.get(asset);
		expect(response.status(), `${asset} responds`).toBe(200);
		expect(response.headers()['content-type']).toContain('application/javascript');
	}

	await page.goto('/docs/');
	await expect(page.locator('.swagger-ui').last()).toBeVisible();

	await page.goto('/redoc');
	await expect(page.locator('.redoc-wrap')).toBeVisible({ timeout: 15_000 });

	await page.goto('/scalar');
	await expect(page).toHaveTitle(/Scalar/);
	await expect(
		page.getByRole('heading', { name: /TechMart Retail Information System API/ }).first()
	).toBeVisible({ timeout: 15_000 });
});

test('a product round-trips through the real API and database', async ({ page, request }) => {
	// Categories and suppliers are paged on the server; currencies is a list.
	const [categoryRows, supplierRows, currencies] = await Promise.all([
		request.get('/api/categories').then((response) => response.json()),
		request.get('/api/suppliers').then((response) => response.json()),
		request.get('/api/currencies').then((response) => response.json())
	]);
	const categories = categoryRows.items ?? categoryRows;
	const suppliers = supplierRows.items ?? supplierRows;

	const name = `E2E Widget ${Date.now()}`;
	const barcode = `99${Date.now().toString().slice(-10)}`;
	const baseCurrency = currencies.find((row: { is_base: boolean }) => row.is_base) ?? currencies[0];

	const created = await request.post('/api/products', {
		data: {
			name,
			barcode,
			price_minor: 1234,
			stock: 3,
			category_id: categories[0].id,
			supplier_id: suppliers[0].id,
			currency: baseCurrency.code
		}
	});
	expect(created.status(), await created.text()).toBe(201);
	const id = (await created.json()).id as number;
	createdIds.push(id);

	try {
		await page.goto('/products');
		await page.getByRole('searchbox', { name: 'Search' }).fill(name);
		await expect(page.getByRole('row').filter({ hasText: name }).first()).toBeVisible();

		const stored = await request.get(`/api/products?search=${encodeURIComponent(name)}`);
		expect((await stored.json()).items).toHaveLength(1);
	} finally {
		createdIds.splice(createdIds.indexOf(id), 1);
		const deleted = await request.delete(`/api/products/${id}`);
		expect(deleted.status()).toBe(200);
	}

	await page.reload();
	await page.getByRole('searchbox', { name: 'Search' }).fill(name);
	await expect(page.getByText('No products match these filters')).toBeVisible();
});
