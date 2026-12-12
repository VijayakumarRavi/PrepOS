import assert from 'node:assert/strict';
import test from 'node:test';
import { limitAuthRequest } from '../src/lib/server/auth-rate-limit.ts';

function event(path, host = 'shop.example', env = {}, headers = {}) {
	const url = new URL(path, 'https://' + host);
	return { url, request: new Request(url, { method: 'POST', headers }), env };
}
const bindings = { UPSTASH_REDIS_REST_URL: 'https://redis.example', UPSTASH_REDIS_REST_TOKEN: 'test' };

test('login limits both network and normalized account, with expiring counters', async () => {
	const request = event('/api/v1/auth/login', 'shop.example', bindings, { 'cf-connecting-ip': '192.0.2.1' });
	const commands = [];
	const redis = (count) => async (url, init) => {
		assert.equal(init.redirect, 'error');
		assert.equal(url.href, 'https://redis.example/multi-exec');
		const ops = JSON.parse(init.body);
		commands.push(ops);
		assert.deepEqual(ops.map(([op]) => op), ['INCR', 'EXPIRE', 'INCR', 'EXPIRE']);
		assert.deepEqual(ops[1].slice(1), [ops[0][1], 300, 'NX']);
		assert.doesNotMatch(init.body, /@|192\.0\.2\.1/);
		return Response.json([1, 1, count, 0].map(result => ({ result })));
	};
	assert.equal(await limitAuthRequest(request, ' USER@example.org ', redis(15)), null);
	const denied = await limitAuthRequest(request, 'user@example.org', redis(16));
	assert.equal(denied.status, 429);
	assert.equal(denied.headers.get('retry-after'), '300');
	assert.deepEqual(commands[0], commands[1]);
});

test('production fails closed on missing config, untrusted IP or Redis errors', async () => {
	const path = '/api/v1/auth/forgot-password';
	assert.equal((await limitAuthRequest(event(path))).status, 503);
	assert.equal((await limitAuthRequest(event(path, 'shop.example', bindings, { 'x-forwarded-for': 'spoofed' }))).status, 503);
	const request = event(path, 'shop.example', bindings, { 'cf-connecting-ip': '192.0.2.2' });
	assert.equal((await limitAuthRequest(request, 'a@example.org', async () => Response.json([{error:'ERR'}]))).status, 503);
	assert.equal(await limitAuthRequest(event(path, 'localhost')), null);
	assert.equal(await limitAuthRequest(event('/api/v1/menu')), null);
});

test('both Worker runtimes support rejecting redirects on authenticated subrequests', async () => {
	const { readFile } = await import('node:fs/promises');
	for (const config of ['../wrangler.jsonc', '../../wrangler.jsonc']) {
		const worker = JSON.parse(await readFile(new URL(config, import.meta.url), 'utf8'));
		assert.ok(worker.compatibility_flags.includes('fetch_redirect_error'), config);
	}
});
