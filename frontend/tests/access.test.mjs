import assert from 'node:assert/strict';
import test from 'node:test';
import { readFile } from 'node:fs/promises';
import { allowedLocation, appRequest, storefrontCookie } from '../src/lib/server/access.ts';

const origin = 'https://shop.example';
const config = { PUBLIC_APP_URL: origin, PROBE_TOKEN: 'test-only' };
const key = 'local-test-key';
const url = origin + '/api/v1/menu';

test('only Bengaluru visitors reach the public Worker, even for static files', async () => {
	const wrangler = JSON.parse(await readFile(new URL('../wrangler.jsonc', import.meta.url)));
	assert.equal(wrangler.assets.run_worker_first, true);
	assert.equal(wrangler.main, 'worker.ts');
	for (const city of ['Bengaluru', 'Bangalore', 'BANGALORE']) {
		assert.equal(allowedLocation({ url, cf: { country: 'IN', city } }, config), true);
	}
	for (const cf of [undefined, {}, { country: 'IN' }, { country: 'IN', city: 'Mumbai', colo: 'BLR' },
		{ country: 'US', city: 'Bangalore' }]) {
		const req = new Request(origin + '/kitchen-spread.webp', { headers: { 'cf-ipcity': 'Bangalore', 'x-release-check': 'test-only' } });
		assert.equal(allowedLocation(Object.assign(req, {cf}), config), false);
	}
	assert.equal(allowedLocation(new Request('https://localhost'), config), false);
	assert.equal(allowedLocation(new Request('https://localhost', { headers: { 'x-release-check': 'test-only' } }), config), false);
});

test('app requires same-origin fetch, a signed browser cookie and server-managed auth', () => {
	const cookie = storefrontCookie(key).split(';')[0];
	const headers = { cookie, 'sec-fetch-site': 'same-origin', 'sec-fetch-dest': 'empty' };
	const request = (extra, path = url) => new Request(path, { headers: { ...headers, ...extra } });
	assert.ok(appRequest(request({}), key));
	assert.ok(appRequest(request({ 'sec-fetch-dest': 'image' }, origin + '/api/v1/media/file'), key));
	for (const extra of [{ cookie: '' }, { cookie: cookie + '1' }, { authorization: 'Bearer test' },
		{ 'sec-fetch-site': 'cross-site' }, { 'sec-fetch-dest': 'document' }, { origin: 'https://other.example' }]) {
		assert.equal(appRequest(request(extra), key), false);
	}
	assert.equal(appRequest(request({}), 'different'), false);
	assert.equal(appRequest(request({}), key, Date.now() + 86401000), false);
	assert.ok(appRequest(new Request(origin + '/api/v1/auth/callback'), key));
});
