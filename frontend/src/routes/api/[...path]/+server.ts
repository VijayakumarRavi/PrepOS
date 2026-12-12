import { env as localEnv } from '$env/dynamic/private';
import type { RequestHandler } from './$types';
import type { RequestEvent } from '@sveltejs/kit';
import { authError, authResponse, checkOrigin, failure, isAuthPath, readAuthInput, sessionClient, type AuthBindings } from '$lib/server/storefront-auth';
import { limitAuthRequest } from '$lib/server/auth-rate-limit';

function forward(event: RequestEvent, path: string, init: RequestInit) {
	const binding = event.platform?.env?.API;
	if (binding) return binding.fetch(new Request(`https://prepos-api.internal${path}`, init));
	if (event.url.hostname !== 'localhost' && event.url.hostname !== '127.0.0.1') {
		throw failure('Kitchen server is unavailable.', 503);
	}
	return fetch(`${(localEnv.API_ORIGIN || 'http://127.0.0.1:8787').replace(/\/$/, '')}${path}`, init);
}

const handle: RequestHandler = async (event) => {
	const path = event.params.path;
	const authPath = isAuthPath(path);
	if (!checkOrigin(event, authPath)) return failure('Cross-origin request rejected.', 403);
	const bindings: AuthBindings = event.platform?.env as AuthBindings ?? localEnv;
	try {
		if (authPath) {
			const body = event.request.method === 'POST' ? await readAuthInput(event.request) : {};
			const limited = await limitAuthRequest(event, body.email);
			if (limited) return limited;
			return await authResponse(event, bindings, path, body, (token) =>
				forward(event, '/api/v1/profile', { headers: { Authorization: `Bearer ${token}` }, redirect: 'manual' }));
		}
		const headers = new Headers(event.request.headers);
		headers.delete('cookie');
		headers.delete('host');
		headers.delete('connection');
		headers.set('x-forwarded-host', event.url.host);
		headers.set('x-forwarded-proto', event.url.protocol.slice(0, -1));
		const sessionCookie = event.url.protocol === 'https:' ? '__Host-prepos-auth' : 'prepos-auth';
		if (!headers.has('Authorization') && event.cookies.getAll().some(({ name }) => name === sessionCookie || name.startsWith(sessionCookie + '.'))) {
			const { data } = await sessionClient(event, bindings).auth.getSession();
			if (data.session) headers.set('Authorization', `Bearer ${data.session.access_token}`);
		}
		const init = { method: event.request.method, headers, redirect: 'manual', body: event.request.body, duplex: 'half' } as RequestInit;
		const response = await forward(event, event.url.pathname + event.url.search, init);
		// SvelteKit appends refreshed cookies to the response, which requires mutable headers.
		return new Response(response.body, { status: response.status, headers: response.headers });
	} catch (err) {
		return authError(err);
	}
};

export { handle as GET, handle as POST, handle as PATCH, handle as PUT, handle as DELETE, handle as OPTIONS };
