import assert from 'node:assert/strict';
import test from 'node:test';
import { checkOrigin, readAuthInput, authResponse } from '../src/lib/server/storefront-auth.ts';

const url = new URL('https://kitchen.example/api/v1/auth/login');
const event = (headers, body) => ({ url, request: new Request(url, { method: 'POST', headers, body }) });
test('browser account mutations require a matching origin', () => {
	for (const origin of ['https://other.example', 'null']) assert.equal(checkOrigin(event({ origin }), true), false);
	assert.equal(checkOrigin(event({ cookie: 'session=x' }), true), false);
	assert.equal(checkOrigin(event({ origin: url.origin }), true), true);
});
test('invalid or oversized auth input fails before contacting the provider', async () => {
	for (const [body,status] of [['[]',400], ['x'.repeat(8193),413]]) {
		await assert.rejects(readAuthInput(event({'content-type':'application/json'},body).request), e => e.status === status);
	}
});
test('only configured OAuth providers appear in sign-in options', async () => {
	const response = await authResponse({url,request:new Request(url)}, {SUPABASE_OAUTH_PROVIDERS:'google,custom:kitchen,bad'}, 'v1/auth/providers', {}, assert.fail);
	assert.deepEqual((await response.json()).providers.map(p => p.id), ['google','custom:kitchen']);
});
