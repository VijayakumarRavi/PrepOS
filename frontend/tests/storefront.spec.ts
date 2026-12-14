import { expect, test } from '@playwright/test';

test.beforeEach(async ({ page }) => {
	await page.route('**/api/v1/profile', (route) => route.fulfill({ status: 401, json: {} }));
	await page.route('**/api/v1/reviews', (route) => route.fulfill({ json: { average_rating: 0, total_reviews: 0, reviews: [] } }));
});

test('landing page supports navigation even during a menu outage', async ({ page, isMobile }) => {
	await page.route('**/api/v1/menu', (route) => route.fulfill({ status: 503, json: {} }));
	await page.goto('/');
	await expect(page.getByText('The kitchen menu is temporarily unavailable.')).toBeVisible();
	await expect(page.getByText('Kitchen open')).toHaveCount(0);
	await expect(page.locator('img.meal')).toHaveJSProperty('complete', true);
	expect(await page.locator('img.meal').evaluate((image: HTMLImageElement) => image.naturalWidth)).toBeGreaterThan(0);
	expect(await page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth)).toBe(true);
	if (isMobile) await page.getByRole('button', { name: 'Navigation' }).click();
	await page.getByRole('navigation').getByRole('link', { name: 'Reviews' }).click();
	await expect(page.getByRole('heading', { name: 'Customer reviews' })).toBeInViewport();
	await page.getByRole('link', { name: 'Sign in to review' }).click();
	await expect(page).toHaveURL(/\/auth\/login\/?$/);
});

test('today’s dishes link straight to the selected meal and cart', async ({ page }) => {
	await page.route('**/api/v1/menu', (route) => route.fulfill({
		json: {
			kitchen: { name: 'PrepOS', is_accepting_orders: true, default_prep_minutes: 25 },
			categories: [],
			items: [{
				id: 'thali', name: 'Lunch thali', category_name: 'Meals', description: 'Dal with rice',
				is_available: true, is_veg: true, dietary_tags: [], prep_time_minutes: 25,
				variants: [{ id: 'regular', name: 'Regular', price_direct_cents: 15000, is_default: true }],
				add_ons: []
			}]
		}
	}));
	await page.goto('/');
	await expect(page.getByText(/Kitchen open.*25 min/)).toBeVisible();
	await page.getByRole('link', { name: /Lunch thali/ }).click();
	await expect(page).toHaveURL(/\/menu\/?\?dish=thali$/);
	await page.getByRole('button', { name: 'Add to Order', exact: true }).click();
	await expect(page.locator('#cart-panel')).toContainText('Lunch thali');
});

test('a new kitchen with no dishes shows an honest empty state', async ({ page }) => {
	await page.route('**/api/v1/menu', (route) => route.fulfill({
		json: { kitchen: { name: 'PrepOS', is_accepting_orders: true }, categories: [], items: [] }
	}));
	await page.goto('/');
	await expect(page.getByText(/There are no dishes available/)).toBeVisible();
	await expect(page.getByText('Kitchen open')).toHaveCount(0);
	await page.getByRole('link', { name: 'View menu' }).click();
	await expect(page).toHaveURL(/\/menu\/?$/);
	await expect(page.getByText(/There are no dishes available/)).toBeVisible();
	await expect(page.getByText('Kitchen open')).toHaveCount(0);
});

test('admin updates a customer phone and exports the selected directory safely', async ({ page }) => {
	const customer = {
		id: 'example', full_name: '=1+1', email: 'test@example.test', phone: '', role: 'customer',
		is_active: true, email_verified: true, created_at: '2026-01-01T00:00:00Z'
	};
	await page.route('**/api/v1/profile', route => route.fulfill({json: {...customer, id: 'admin', role: 'admin'}}));
	await page.route('**/api/v1/admin/menu', route => route.fulfill({json: {categories: [], items: []}}));
	await page.route('**/api/v1/kitchen/stream', route => route.fulfill({status:204}));
	await page.route('**/api/v1/kitchen/orders', route => route.fulfill({json: {orders: [], batch_summary: [], settings: null}}));
	await page.route('**/api/v1/admin/users?*', route => route.fulfill({json: {total: 2, customers: 1, users: [customer]}}));
	await page.route('**/api/v1/admin/users/example/phone', route => {
		customer.phone = route.request().postDataJSON().phone;
		return route.fulfill({json: {phone: customer.phone}});
	});
	await page.goto('/kitchen');
	await page.getByRole('button', {name:'Users',exact:true}).click();
	await page.getByRole('button', {name:/Edit phone for/}).click();
	await page.getByLabel('Contact phone').fill('9876543210');
	await page.getByRole('button', {name:'Save',exact:true}).click();
	await expect(page.getByText('Contact number updated.')).toBeVisible();
	const pending = page.waitForEvent('download');
	await page.getByRole('button', {name:'Export CSV (1)'}).click();
	const file = await pending;
	const {readFile} = await import('node:fs/promises');
	const csv = await readFile(await file.path(),'utf8');
	expect(csv).toContain('"\'=1+1","test@example.test","9876543210"');
});
