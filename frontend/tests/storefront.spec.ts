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
	expect(await page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth)).toBe(true);
	if (isMobile) await page.getByRole('button', { name: 'Navigation' }).click();
	expect((await page.getByRole('navigation').getByRole('link').allTextContents()).slice(0, 4)).toEqual(['Home', 'Reviews', 'Menu', 'About me']);
	await expect(page.getByRole('link', {name: 'My orders'})).toHaveCount(0);
	await expect(page.getByRole('link', {name: 'Create account'})).toHaveCount(1);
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
				id: 'thali', name: 'Lunch thali', category_name: 'Meals', description: 'Dal with rice', image_url: '/dishes/example.webp',
				is_available: true, is_veg: true, dietary_tags: [], prep_time_minutes: 25,
				variants: [{ id: 'regular', name: 'Regular', price_direct_cents: 15000, is_default: true }],
				add_ons: []
			}]
		}
	}));
	await page.goto('/');
	await expect(page.getByText(/Kitchen open.*25 min/)).toBeVisible();
	await expect(page.locator('.dish img')).toHaveAttribute('src', '/dishes/example.webp');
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

test('public pages have unique metadata, canonical paths and a working icon', async ({page}) => {
	await page.route('**/api/v1/menu', route=>route.fulfill({json:{categories:[],items:[]}}));
	const titles = new Set<string>();
	for(const path of ['/','/menu','/about']) {
		const response = await page.goto(path);
		const policy = response?.headers()['content-security-policy'] ?? '';
		expect(policy).toContain('https://static.cloudflareinsights.com/beacon.min.js/');
		titles.add(await page.title());
		await expect(page.locator('head meta[name=description]')).toHaveAttribute('content',/.{50,}/);
		await expect(page.locator('link[rel=canonical]')).toHaveAttribute('href','https://prepos.vjlab.dev'+path);
		await expect(page.locator('h1')).toHaveCount(1);
		if (path !== '/menu') {
			const hero = page.locator('main img[fetchpriority=high]');
			const file = path === '/' ? '/kitchen-spread.webp' : '/garden-bowls.webp';
			await expect(hero).toHaveAttribute('src', file);
			await expect(page.locator('meta[property="og:image"]')).toHaveAttribute('content', 'https://prepos.vjlab.dev' + file);
			await expect.poll(() => hero.evaluate((img: HTMLImageElement) => img.naturalWidth)).toBeGreaterThan(0);
		}
		await expect(page.locator('nav a[href="/#how"]')).toHaveCount(0);
		await expect(page.locator('link[rel=icon]')).toHaveJSProperty('href',new URL('/favicon.svg',page.url()).href);
	}
	expect(titles.size).toBe(3);
	for(const file of ['/favicon.svg','/robots.txt','/sitemap.xml']) expect((await page.request.get(file)).ok()).toBeTruthy();
});

test('filters combine, reset and update serving nutrition for options and extras', async ({page})=>{
	const oats={id:'o',name:'Overnight oats',description:'Breakfast',category_name:'Oats',category_slug:'oats',is_available:true,is_veg:true,dietary_tags:['Veg'],
		variants:[{id:'v',name:'Regular',price_direct_cents:19900,is_default:true,nutrition:[320,10,50,9]},
			{id:'alt',name:'Oat milk',price_direct_cents:13900,nutrition:[280,8,48,6]}],
		add_ons:[{id:'a',name:'Whey',price_cents:8900,is_available:true,nutrition:[120,22,3,2],group_name:'Boosters'}]};
	await page.route('**/api/v1/menu',route=>route.fulfill({json:{kitchen:{name:'PrepOS',is_accepting_orders:true},categories:[],items:[oats,{...oats,id:'e',name:'Eggs',is_veg:false,dietary_tags:['Egg'],add_ons:[]}]}}));
	await page.goto('/menu');
	await page.getByLabel('Diet',{exact:true}).selectOption('Veg');
	await page.getByLabel('Maximum price').fill('150');
	await expect(page.locator('article')).toHaveCount(1);
	await page.getByRole('button',{name:'Add',exact:true}).click();
	await expect(page.getByText('280',{exact:true})).toBeVisible();
	await page.getByLabel(/Whey/).check();
	await expect(page.getByText('400',{exact:true})).toBeVisible();
	await page.getByLabel('Close dish details').click();
	await page.getByText('Reset filters').click();
	await expect(page.locator('article')).toHaveCount(2);
});

test('bulk editor submits only selected prices and resets between option types', async ({page})=>{
	const items = ['Oats','Pudding'].map((name,i)=>({
		id:String(i),name,category_name:'Breakfast',description:'',dietary_tags:[],is_active:true,is_available:true,
		variants:[{id:'v'+i,name:'Milk',price_direct_cents:19900,price_aggregator_cents:20900,is_default:true,recipe:[]}],
		add_ons:[{id:'a'+i,name:'Whey',price_cents:8900}]
	}));
	await page.route('**/api/v1/profile', route=>route.fulfill({json:{id:'admin',role:'admin',full_name:'Admin'}}));
	await page.route('**/api/v1/admin/menu',route=>route.fulfill({json:{items,categories:[]}}));
	await page.route('**/api/v1/inventory',route=>route.fulfill({json:{ingredients:[],low_stock:[]}}));
	await page.route('**/api/v1/kitchen/stream',route=>route.fulfill({status:204}));
	await page.route('**/api/v1/kitchen/orders',route=>route.fulfill({json:{orders:[],batch_summary:[],settings:null}}));
	await page.route('**/api/v1/admin/menu/bulk',route=>route.fulfill({json:{updated:2}}));
	page.on('dialog', dialog=>dialog.accept());
	await page.goto('/kitchen');
	await page.getByRole('button',{name:/^Menu \d/}).click();
	await page.getByText('Bulk edit variants and add-ons').click();
	await page.getByText('Select all (2)').click();
	await page.getByLabel('Price ₹',{exact:true}).fill('177');
	const pending=page.waitForRequest('**/api/v1/admin/menu/bulk');
	await page.getByText('Update 2 selected').click();
	expect((await pending).postDataJSON()).toEqual({kind:'variant',changes:[{id:'v0',price:17700},{id:'v1',price:17700}]});
	await page.getByLabel('Option type').selectOption('addon');
	await expect(page.getByText('Update 0 selected')).toBeDisabled();
	await expect(page.getByLabel('Price ₹',{exact:true})).toHaveValue('');
});

test('failed logout stays visible, retry signs out through reload', async ({ page, isMobile }) => {
	let signedIn = true;
	let attempts = 0;
	await page.route('**/api/v1/profile', route => route.fulfill(signedIn
		? { json: { id: 'customer', full_name: 'Test customer', role: 'customer' } }
		: { status: 401, json: {} }));
	await page.route('**/api/v1/profile/addresses', route => route.fulfill({json:{addresses:[]}}));
	await page.route('**/api/v1/menu', route => route.fulfill({json:{items:[]}}));
	await page.route('**/api/v1/auth/logout', route => {
		expect(route.request().method()).toBe('POST');
		expect(route.request().headers()['content-type']).toBe('application/json');
		expect(route.request().postData()).toBe('{}');
		if (++attempts === 1) return route.fulfill({status:415,json:{}});
		signedIn = false;
		return route.fulfill({json:{message:'Signed out.'}});
	});
	await page.goto('/profile');
	const logout = page.getByRole('button', {name:'Sign out', exact:true});
	await expect(logout).toBeVisible();
	if (isMobile) await page.getByRole('button', {name:'Navigation'}).click();
	await expect(page.getByRole('link', {name:'My orders',exact:true})).toBeVisible();
	await logout.click();
	await expect(page.getByText(/Sign-out failed/)).toBeVisible();
	await expect(logout).toBeEnabled();
	await logout.click();
	await expect(page).toHaveURL(/\/$/);
	await expect(page.getByRole('link',{name:'Sign in',exact:true})).toBeVisible();
	await page.reload();
	await expect(page.getByRole('link',{name:'Sign in',exact:true})).toBeVisible();
	await expect(logout).toHaveCount(0);
	expect(attempts).toBe(2);
});

test('dark default, explicit light persists, tablet has one registration link', async ({page}) => {
	await page.setViewportSize({width:840,height:900});
	// The previous release automatically wrote light on the first visit.
	await page.addInitScript(() => localStorage.setItem('prepos_theme', 'light'));
	await page.emulateMedia({colorScheme:'light'});
	await page.goto('/about');
	await expect(page.locator('html')).toHaveClass(/dark/);
	await page.getByRole('button',{name:'Navigation'}).click();
	await expect(page.getByRole('link',{name:'Create account'})).toHaveCount(1);
	await page.getByRole('button',{name:'Toggle color theme'}).click();
	await expect(page.locator('html')).not.toHaveClass(/dark/);
	await page.reload();
	await expect(page.locator('html')).not.toHaveClass(/dark/);
});

test('signing out in one tab clears another open account view', async ({context, page}) => {
	let signedIn = true;
	await context.route('**/api/v1/profile', route => route.fulfill(signedIn
		? {json:{id:'test', role:'customer', full_name:'Test customer'}}
		: {status:401,json:{}}));
	await page.unroute('**/api/v1/profile');
	await context.route('**/api/v1/menu', route => route.fulfill({json:{items:[]}}));
	await context.route('**/api/v1/reviews', route => route.fulfill({json:{reviews:[],total_reviews:0}}));
	await context.route('**/api/v1/profile/addresses', route => route.fulfill({json:{addresses:[]}}));
	await context.route('**/api/v1/auth/logout', route => {
		signedIn = false;
		return route.fulfill({json:{message:'Signed out.'}});
	});
	const other = await context.newPage();
	await other.goto('/profile');
	await expect(other.getByRole('button',{name:'Sign out',exact:true})).toBeVisible();
	await page.goto('/');
	await page.getByRole('button',{name:'Sign out',exact:true}).click();
	await expect(other.getByRole('link',{name:'Sign in',exact:true})).toBeVisible();
	await expect(other).toHaveURL(/\/$/);
});
