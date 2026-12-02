import { expect, test, type Page } from '@playwright/test';

/**
 * End-to-end tests against the real SvelteKit build with a mocked API.
 * They cover the assignment's critical flows:
 *   - dashboard KPIs from a joined query,
 *   - live language switching (EN ↔ TR),
 *   - server-side search from the product page,
 *   - the "12345 is not a name" validation rule,
 *   - order detail with its joined line items.
 */

/** Money is always integer minor units + the currency's own scale. */
const TRY = { currency: 'TRY', minor_unit: 2 };

const product = {
	id: 1,
	name: 'Milk 1L',
	barcode: '8690000000018',
	price_minor: 2499,
	...TRY,
	stock: 4,
	category_id: 1,
	supplier_id: 1,
	category_name: 'Dairy',
	supplier_name: 'Anadolu Food Co.'
};

const category = {
	id: 1,
	name: 'Dairy',
	description: 'Milk, yogurt and cheese fresh from the farm',
	product_count: 3
};

// The detail endpoints can be newer than the cached list row; editing must
// show the canonical record, so the mock returns visibly different values.
const categoryDetail = { ...category, description: 'Cold chain dairy, restocked daily' };

const supplier = {
	id: 1,
	name: 'Anadolu Food Co.',
	contact_person: 'Ayhan Şahin',
	phone: '+90 532 100 40 50',
	email: 'sales@anadolufood.example.com',
	address: 'İzmir Atatürk OSB, 10020 Sk. No:3',
	product_count: 3
};

const supplierDetail = { ...supplier, phone: '+90 532 999 88 77' };

const customer = {
	id: 1,
	first_name: 'Ayşe',
	last_name: 'Yılmaz',
	email: 'ayse@example.com',
	phone: '+90 505 111 22 33',
	address: 'Kadıköy, İstanbul',
	order_count: 1,
	total_spent_minor: 4998
};

const customerDetail = { ...customer, phone: '+90 505 999 88 77' };

const productDetail = { ...product, stock: 3 };

const currencies = [
	{ code: 'EUR', name: 'Euro', symbol: '€', minor_unit: 2, is_base: false },
	{ code: 'TRY', name: 'Turkish Lira', symbol: '₺', minor_unit: 2, is_base: true },
	{ code: 'USD', name: 'US Dollar', symbol: '$', minor_unit: 2, is_base: false }
];

const order = {
	id: 1,
	customer_id: 1,
	order_date: '2026-06-15T12:00:00',
	status: 'PAID',
	total_amount_minor: 4998,
	...TRY,
	customer_first_name: 'Ayşe',
	customer_last_name: 'Yılmaz',
	customer_email: 'ayse@example.com',
	item_count: 2
};

const orderDetail = {
	...order,
	items: [
		{
			id: 1,
			order_id: 1,
			product_id: 1,
			quantity: 2,
			unit_price_minor: 2499,
			line_total_minor: 4998,
			...TRY,
			product_name: 'Milk 1L',
			product_barcode: '8690000000018'
		}
	]
};

async function mockApi(page: Page): Promise<{ productPosts: () => number }> {
	let productPosts = 0;

	await page.route('**/api/health', (route) =>
		route.fulfill({ json: { ok: true, message: 'healthy' } })
	);
	await page.route('**/api/currencies**', (route) => {
		const path = new URL(route.request().url()).pathname;
		if (path.endsWith('/base')) return route.fulfill({ json: currencies[1] });
		const code = path.split('/').pop()?.toUpperCase();
		const row = currencies.find((currency) => currency.code === code);
		return route.fulfill({ json: row ?? currencies });
	});
	await page.route('**/api/dashboard', (route) =>
		route.fulfill({
			json: {
				categories: 3,
				suppliers: 2,
				products: 12,
				customers: 4,
				orders: 7,
				total_revenue_minor: 2_499_900,
				average_order_minor: 357_128,
				low_stock_count: 1,
				low_stock: [{ id: 1, name: 'Milk 1L', stock: 4, category_name: 'Dairy' }],
				recent_orders: [order]
			}
		})
	);

	await page.route('**/api/products**', async (route) => {
		const request = route.request();
		if (request.method() === 'POST') {
			productPosts += 1;
			return route.fulfill({ status: 500, json: { detail: 'must not happen' } });
		}
		const path = new URL(request.url()).pathname;
		if (/\/api\/products\/\d+$/.test(path)) return route.fulfill({ json: productDetail });
		return route.fulfill({ json: { items: [product], total: 1, page: 1, per_page: 10 } });
	});
	await page.route('**/api/categories**', (route) => {
		const path = new URL(route.request().url()).pathname;
		if (/\/api\/categories\/\d+$/.test(path)) return route.fulfill({ json: categoryDetail });
		return route.fulfill({
			json: { items: [category], total: 1, page: 1, per_page: 25 }
		});
	});
	await page.route('**/api/suppliers**', (route) => {
		const path = new URL(route.request().url()).pathname;
		if (/\/api\/suppliers\/\d+$/.test(path)) return route.fulfill({ json: supplierDetail });
		return route.fulfill({
			json: { items: [supplier], total: 1, page: 1, per_page: 25 }
		});
	});
	await page.route('**/api/customers**', (route) => {
		const path = new URL(route.request().url()).pathname;
		if (path.endsWith('/for-order')) return route.fulfill({ json: [customer] });
		if (/\/api\/customers\/\d+$/.test(path)) return route.fulfill({ json: customerDetail });
		return route.fulfill({
			json: { items: [customer], total: 1, page: 1, per_page: 10 }
		});
	});
	await page.route('**/api/orders**', (route) => {
		const url = new URL(route.request().url());
		if (route.request().method() === 'POST') {
			return route.fulfill({ status: 201, json: { ...orderDetail, id: 2 } });
		}
		if (/\/orders\/\d+$/.test(url.pathname)) {
			return route.fulfill({ json: orderDetail });
		}
		return route.fulfill({ json: { items: [order], total: 1, page: 1, per_page: 10 } });
	});

	// The reports page loads both summaries on mount and queries the search
	// endpoint with its date filters. Keep the mock minimal: the test only
	// asserts the request the UI sends.
	await page.route('**/api/reports/sales-by-category', (route) =>
		route.fulfill({
			json: [{ category_id: 1, category_name: 'Dairy', units_sold: 2, revenue_minor: 4998 }]
		})
	);
	await page.route('**/api/reports/top-customers', (route) =>
		route.fulfill({
			json: [
				{
					customer_id: 1,
					first_name: 'Ayşe',
					last_name: 'Yılmaz',
					order_count: 1,
					total_spent_minor: 4998
				}
			]
		})
	);
	await page.route('**/api/reports/search-orders**', (route) => route.fulfill({ json: [] }));

	return { productPosts: () => productPosts };
}

test('dashboard renders KPIs and low-stock products from the API', async ({ page }) => {
	await mockApi(page);
	await page.goto('/');

	await expect(page.getByRole('heading', { name: 'Store at a glance' })).toBeVisible();
	await expect(page.getByText('₺24,999.00')).toBeVisible();
	await expect(page.getByText('Milk 1L').first()).toBeVisible();
	await expect(page.getByText('4 left')).toBeVisible();
});

test('language switch translates the UI and survives a reload', async ({ page }) => {
	await mockApi(page);
	await page.goto('/');

	// The language is only stored once preferences are allowed.
	await page.getByRole('button', { name: 'Accept all' }).click();
	await page.getByRole('button', { name: 'TR', exact: true }).click();
	await expect(page.getByRole('heading', { name: 'Mağazaya genel bakış' })).toBeVisible();

	await page.reload();
	await expect(page.getByRole('heading', { name: 'Mağazaya genel bakış' })).toBeVisible();
});

test('an explicit theme choice survives a reload and beats the OS scheme', async ({ page }) => {
	// Start on a dark OS and pick light: auto would follow the OS, so staying
	// light would prove the explicit choice was stored without cookie consent.
	await page.emulateMedia({ colorScheme: 'dark' });
	await mockApi(page);
	await page.goto('/');

	await page.getByTitle('Light').click();
	await expect(page.locator('html')).not.toHaveClass(/\bdark\b/);

	await page.reload();
	await expect(page.locator('html')).not.toHaveClass(/\bdark\b/);
	await expect(page.getByTitle('Light')).toHaveAttribute('aria-pressed', 'true');

	await page.emulateMedia({ colorScheme: 'light' });
	await page.getByTitle('Dark').click();
	await page.reload();
	await expect(page.locator('html')).toHaveClass(/\bdark\b/);
	await expect(page.getByTitle('Dark')).toHaveAttribute('aria-pressed', 'true');
});

test('cookie banner asks once and remembers the refusal', async ({ page }) => {
	await mockApi(page);
	await page.goto('/');

	const banner = page.getByRole('heading', { name: 'Cookies and local storage' });
	await expect(banner).toBeVisible();

	await page.getByRole('button', { name: 'Choose' }).click();
	await expect(page.getByRole('checkbox', { name: /Strictly necessary/i })).toBeDisabled();
	await page.getByRole('button', { name: 'Save choices' }).click();
	await expect(banner).toBeHidden();

	await page.reload();
	await expect(banner).toBeHidden();

	// The footer link re-opens the panel with the switches.
	await page.getByRole('button', { name: 'Cookie settings' }).click();
	await expect(banner).toBeVisible();
});

test('product search sends the filter to the API', async ({ page }) => {
	await mockApi(page);
	await page.goto('/products');

	const search = page.getByPlaceholder('Name, barcode or category…');
	await search.fill('milk');

	const request = await page.waitForRequest(
		(req) => req.url().includes('/api/products') && req.url().includes('search=milk')
	);
	expect(request.url()).toContain('search=milk');

	await expect(page.getByRole('cell', { name: /Milk 1L/ }).first()).toBeVisible();
});

test('catalog search sends the filter to the API', async ({ page }) => {
	await mockApi(page);
	await page.goto('/catalog');

	await page.getByPlaceholder('Search categories…').fill('dairy');

	const request = await page.waitForRequest(
		(req) => req.url().includes('/api/categories') && req.url().includes('search=dairy')
	);
	expect(request.url()).toContain('search=dairy');

	await expect(page.getByText('Dairy').first()).toBeVisible();
});

test('catalog sorting switches the sort query parameter', async ({ page }) => {
	await mockApi(page);
	await page.goto('/catalog');

	const requestPromise = page.waitForRequest(
		(req) => req.url().includes('/api/suppliers') && req.url().includes('sort=products_desc')
	);
	await page.getByRole('combobox', { name: 'Sort by Suppliers' }).selectOption('products_desc');
	const request = await requestPromise;
	expect(request.url()).toContain('sort=products_desc');
});

test('selecting rows reveals the bulk action bar', async ({ page }) => {
	await mockApi(page);
	await page.goto('/products');

	await page.getByRole('checkbox', { name: 'Select all rows on this page' }).check();
	const bar = page.getByRole('region', { name: 'Bulk actions' });
	await expect(bar).toBeVisible();
	await expect(bar.getByRole('button', { name: 'Delete selected' })).toBeVisible();

	await bar.getByRole('button', { name: 'Clear selection' }).click();
	await expect(bar).toBeHidden();
});

test('a numeric-only product name is rejected before any request', async ({ page }) => {
	const api = await mockApi(page);
	await page.goto('/products');

	await page.getByRole('button', { name: 'New product' }).first().click();
	const dialog = page.getByRole('dialog');
	await dialog.getByLabel('Name').fill('12345');
	await dialog.getByLabel('Barcode').fill('8690000000018');
	await dialog.getByLabel('Price').fill('24.99');
	await dialog.getByLabel('Stock').fill('1');
	await dialog.getByLabel('Category').selectOption('1');
	await dialog.getByLabel('Supplier').selectOption('1');
	await dialog.getByRole('button', { name: 'Create', exact: true }).click();

	await expect(page.getByText('A name cannot consist only of digits')).toBeVisible();
	expect(api.productPosts()).toBe(0);
});

test('editing a product refreshes the row from its detail endpoint', async ({ page }) => {
	await mockApi(page);
	await page.goto('/products');

	await page.getByRole('button', { name: 'Edit: Milk 1L' }).click();
	const dialog = page.getByRole('dialog');
	await expect(dialog).toBeVisible();
	await expect(dialog.getByLabel('Name')).toHaveValue('Milk 1L');
	await expect(dialog.getByLabel('Barcode')).toHaveValue('8690000000018');
	await expect(dialog.getByLabel('Price')).toHaveValue('24.99');
	// The list row says 4; the detail endpoint is the source of truth.
	await expect(dialog.getByLabel('Stock')).toHaveValue('3');
});

test('catalog edit modals load the category and supplier details', async ({ page }) => {
	await mockApi(page);
	await page.goto('/catalog');

	await page.getByRole('button', { name: 'Edit: Dairy' }).click();
	const categoryDialog = page.getByRole('dialog');
	await expect(categoryDialog.getByLabel('Name')).toHaveValue('Dairy');
	await expect(categoryDialog.getByLabel('Description')).toHaveValue(
		'Cold chain dairy, restocked daily'
	);
	await page.keyboard.press('Escape');
	await expect(categoryDialog).toBeHidden();

	await page.getByRole('button', { name: 'Edit: Anadolu Food Co.' }).click();
	const supplierDialog = page.getByRole('dialog');
	await expect(supplierDialog.getByLabel('Phone')).toHaveValue('+90 532 999 88 77');
});

test('editing a customer refreshes the row from its detail endpoint', async ({ page }) => {
	await mockApi(page);
	await page.goto('/customers');

	await page.getByRole('button', { name: 'Edit: Ayşe Yılmaz' }).click();
	const dialog = page.getByRole('dialog');
	await expect(dialog.getByLabel('Phone')).toHaveValue('+90 505 999 88 77');
	await expect(dialog.getByLabel('E-mail')).toHaveValue('ayse@example.com');
});

test('the customers table fits its card and keeps row actions visible', async ({ page }) => {
	await mockApi(page);

	for (const width of [1280, 1440, 1536]) {
		await page.setViewportSize({ width, height: 900 });
		await page.goto('/customers');

		const scroller = page.locator('.table-scroll');
		await expect(scroller).toBeVisible();
		const sizes = await scroller.evaluate((el) => ({
			scroll: el.scrollWidth,
			client: el.clientWidth
		}));
		expect(sizes.scroll, `${width}px table overflow`).toBeLessThanOrEqual(sizes.client + 1);

		const lastDelete = page.getByRole('button', { name: /^Delete: / }).last();
		const buttonBox = await lastDelete.boundingBox();
		const scrollerBox = await scroller.boundingBox();
		expect(buttonBox && scrollerBox).toBeTruthy();
		if (buttonBox && scrollerBox) {
			expect(buttonBox.x + buttonBox.width, `${width}px clipped row actions`).toBeLessThanOrEqual(
				scrollerBox.x + scrollerBox.width + 1
			);
		}
	}
});

test('the currencies page shows the base currency and the ISO table', async ({ page }) => {
	await mockApi(page);
	await page.goto('/currencies');

	await expect(page.getByRole('heading', { name: 'Currencies', level: 2 })).toBeVisible();
	await expect(page.getByRole('heading', { name: 'Turkish Lira' })).toBeVisible();
	await expect(page.getByText('Base currency')).toBeVisible();
	await expect(page.getByRole('row').filter({ hasText: 'USD' })).toContainText('US Dollar');
});

test('mobile layout does not overflow and the drawer closes with Escape', async ({ page }) => {
	await page.setViewportSize({ width: 390, height: 844 });
	await mockApi(page);
	await page.goto('/');

	// Tables scroll inside their card, so the document itself must stay put.
	const overflow = await page.evaluate(
		() => document.documentElement.scrollWidth - window.innerWidth
	);
	expect(overflow).toBeLessThanOrEqual(1);

	const menu = page.getByRole('button', { name: 'Open menu' });
	await menu.click();
	const drawer = page.getByRole('dialog', { name: 'Main navigation' });
	await expect(drawer).toBeVisible();
	await expect(drawer.getByRole('link', { name: 'Dashboard' })).toBeVisible();

	await page.keyboard.press('Escape');
	await expect(drawer).toBeHidden();
	await expect(menu).toBeFocused();
});

test('the skip link moves focus to the main landmark', async ({ page }) => {
	await mockApi(page);
	await page.goto('/');

	await page.keyboard.press('Tab');
	const skip = page.getByRole('link', { name: 'Skip to main content' });
	await expect(skip).toBeFocused();

	await page.keyboard.press('Enter');
	await expect(page.locator('main#main')).toBeFocused();
});

test('the shared delete dialog opens with context and closes on Escape', async ({ page }) => {
	await mockApi(page);
	await page.goto('/products');

	await page.getByRole('button', { name: 'Delete: Milk 1L' }).click();
	const dialog = page.getByRole('dialog', { name: 'Delete product' });
	await expect(dialog).toBeVisible();
	await expect(dialog).toContainText('Milk 1L');

	await page.keyboard.press('Escape');
	await expect(dialog).toBeHidden();
});

test('report date filters are sent to the API', async ({ page }) => {
	await mockApi(page);
	await page.goto('/reports');

	await page.getByLabel('From date').fill('2026-06-01');
	await page.getByLabel('To date').fill('2026-06-30');

	const requestPromise = page.waitForRequest((req) =>
		req.url().includes('/api/reports/search-orders')
	);
	await page.getByRole('button', { name: 'Search', exact: true }).click();
	const request = await requestPromise;
	const url = new URL(request.url());
	expect(url.searchParams.get('from')).toBe('2026-06-01');
	expect(url.searchParams.get('to')).toBe('2026-06-30');
});

test('order detail shows the joined line items', async ({ page }) => {
	await mockApi(page);
	await page.goto('/orders');

	await page.getByRole('button', { name: '#1', exact: true }).click();
	const dialog = page.getByRole('dialog');
	await expect(dialog).toBeVisible();
	await expect(dialog.getByText('Milk 1L')).toBeVisible();
	await expect(dialog.getByText('Ayşe Yılmaz · ayse@example.com')).toBeVisible();
});

test('the order wizard walks customer → items → review and submits', async ({ page }) => {
	await mockApi(page);
	await page.goto('/orders');

	await page.getByRole('button', { name: 'New order' }).first().click();
	const dialog = page.getByRole('dialog');

	// Step 1: pick the customer; Next without one shows the select hint.
	const next = dialog.getByRole('button', { name: 'Next' });
	await expect(next).toBeEnabled();
	await next.click();
	await expect(dialog.getByText('Please choose an option.')).toBeVisible();

	await dialog.getByLabel('Customer').selectOption({ index: 1 });
	await next.click();

	// Step 2: add a line with a product and quantity.
	await dialog.getByLabel('Product').selectOption({ index: 1 });
	await dialog.getByLabel('Quantity').fill('2');
	await next.click();

	// Step 3: review shows the customer, the lines and the grand total.
	await expect(dialog.getByText('Ayşe Yılmaz')).toBeVisible();
	await expect(dialog.getByText('Milk 1L')).toBeVisible();
	// The amount appears twice: once per line item, once as the grand total.
	await expect(dialog.getByText('₺49.98').first()).toBeVisible();
	await expect(dialog.getByText('Order total')).toBeVisible();

	const requestPromise = page.waitForRequest(
		(req) => req.method() === 'POST' && req.url().includes('/api/orders')
	);
	await dialog.getByRole('button', { name: 'Create', exact: true }).click();
	const request = await requestPromise;
	expect(request.postDataJSON()).toEqual({
		customer_id: 1,
		items: [{ product_id: 1, quantity: 2 }]
	});
});
