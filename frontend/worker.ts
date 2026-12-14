import { WorkerEntrypoint } from 'cloudflare:workers';
import kit from 'prepos-kit';
import { allowedLocation, storefrontCookie, type EdgeConfig } from './src/lib/server/access';

type Env = Cloudflare.Env & EdgeConfig;

async function serve(request: Request, env: Env, ctx: unknown) {
	const response = await kit.fetch(request, env, ctx);
	if (request.method !== 'GET' || !response.ok || !response.headers.get('content-type')?.includes('text/html')) {
		return response;
	}
	if (!env.STOREFRONT_KEY) return new Response('Service unavailable', { status: 503 });
	const page = new Response(response.body, response);
	page.headers.append('Set-Cookie', storefrontCookie(env.STOREFRONT_KEY));
	page.headers.set('Cache-Control', 'private, no-store');
	return page;
}

export default {
	fetch(request: Request, env: Env, ctx: unknown) {
		if (!allowedLocation(request, env)) {
			return new Response('PrepOS is available only in Bengaluru, India.', {
				status: 403, headers: { 'Cache-Control': 'private, no-store' }
			});
		}
		return serve(request, env, ctx);
	}
};

// No HTTP route. Only authenticated service bindings can select this entrypoint.
const checks = new Set([
	'GET /', 'GET /api/v1/health', 'GET /api/v1/menu', 'GET /api/v1/profile',
	'GET /api/v1/admin/menu', 'POST /api/v1/auth/login', 'POST /api/v1/auth/logout',
	'POST /api/v1/auth/register'
]);

export class ReleaseCheck extends WorkerEntrypoint<Env> {
	async fetch(request: Request) {
		const url = new URL(request.url);
		if (url.search || !checks.has(request.method + ' ' + url.pathname)) {
			return new Response(null, { status: 403 });
		}
		if (url.pathname === '/api/v1/auth/register' && await request.clone().text() !== '{}') {
			return new Response(null, { status: 403 });
		}
		// The binding transport can rewrite URL metadata. Construct the same-origin
		// browser request here, after the private entrypoint and route checks.
		const origin = 'https://localhost';
		const headers = new Headers(request.headers);
		headers.set('Origin', origin);
		headers.set('Sec-Fetch-Site', 'same-origin');
		headers.set('Sec-Fetch-Dest', 'empty');
		const local = new Request(origin + url.pathname, {
			method: request.method, headers, body: request.body, redirect: 'manual'
		});
		return serve(local, this.env, this.ctx);
	}
}
