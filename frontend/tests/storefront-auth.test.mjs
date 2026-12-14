import assert from 'node:assert/strict';
import test from 'node:test';
import { authError, checkOrigin, readAuthInput, authResponse } from '../src/lib/server/storefront-auth.ts';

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

test('mail failures give actionable feedback without exposing provider details', async () => {
	for (const path of ['register', 'resend-verification', 'forgot-password']) {
		const result = authError(new Error('private relay details'), 'v1/auth/' + path);
		assert.equal(result.status, 503);
		const { error } = await result.json();
		assert.equal(error.code, 'AUTH_EMAIL_UNAVAILABLE');
		assert.doesNotMatch(error.message, /sign-in|private relay/i);
	}
});

test('empty Worker POST streams are bodyless, non-empty input still requires JSON', async () => {
	for (const headers of [{}, {'content-type':'application/json'}]) {
		assert.deepEqual(await readAuthInput(event(headers, new Uint8Array()).request), {});
	}
	await assert.rejects(readAuthInput(event({'content-type':'text/plain'}, '{}').request), e => e.status === 415);
	assert.deepEqual(await readAuthInput(event({'content-type':'application/json'}, '{}').request), {});
});
