import type { Handle } from '@sveltejs/kit';

const STOREFRONT_CSP = [
	"default-src 'self'",
	"script-src 'self' 'unsafe-inline'",
	"style-src 'self' 'unsafe-inline' https://fonts.googleapis.com",
	"font-src 'self' https://fonts.gstatic.com data:",
	"img-src 'self' data: blob: https://tile.openstreetmap.org",
	"connect-src 'self' https://nominatim.openstreetmap.org",
	"object-src 'none'",
	"base-uri 'self'",
	"form-action 'self'",
	"frame-ancestors 'none'"
].join('; ');

const PUBLIC_CACHEABLE_API_GET = /^\/api\/v1\/(?:menu|reviews|media\/.+)$/;
const MENU_CACHE_INVALIDATING_MUTATION =
	/^\/api\/v1\/(?:admin\/menu|admin\/categories|kitchen\/settings|inventory|orders|kitchen\/orders)/;
const REVIEWS_CACHE_INVALIDATING_MUTATION = /^\/api\/v1\/(?:reviews|admin\/reviews)/;

function getEdgeCache(): Cache | null {
	const maybeCaches = globalThis as unknown as { caches?: { default?: Cache } };
	return maybeCaches.caches?.default ?? null;
}

function withSecurityHeaders(response: Response, url: URL, isHtmlDocument: boolean): Response {
	const headers = new Headers(response.headers);
	headers.set('X-Content-Type-Options', 'nosniff');
	headers.set('X-Frame-Options', 'DENY');
	headers.set('Referrer-Policy', 'strict-origin-when-cross-origin');
	headers.set('Permissions-Policy', 'camera=(), microphone=(), geolocation=(self)');
	headers.set('Cross-Origin-Opener-Policy', 'same-origin-allow-popups');
	if (url.protocol === 'https:') {
		headers.set('Strict-Transport-Security', 'max-age=31536000; includeSubDomains');
	}
	if (isHtmlDocument) {
		headers.set('Content-Security-Policy', STOREFRONT_CSP);
		if (!headers.has('Cache-Control')) {
			headers.set('Cache-Control', 'private, no-store');
		}
	}
	return new Response(response.body, {
		status: response.status,
		statusText: response.statusText,
		headers
	});
}

function purgePublicEdgeCaches(
	cache: Cache | null,
	waitUntil: ((p: Promise<unknown>) => void) | undefined,
	url: URL
) {
	if (!cache || !waitUntil) return;
	const purge = (path: string) => {
		const target = `${url.origin}${path}`;
		waitUntil(cache.delete(new Request(target, { method: 'GET' })));
	};
	if (MENU_CACHE_INVALIDATING_MUTATION.test(url.pathname)) {
		purge('/api/v1/menu');
	}
	if (REVIEWS_CACHE_INVALIDATING_MUTATION.test(url.pathname)) {
		purge('/api/v1/reviews');
	}
}

export const handle: Handle = async ({ event, resolve }) => {
	const { url, request } = event;
	const waitUntil = event.platform?.ctx?.waitUntil
		? (p: Promise<unknown>) => event.platform?.ctx?.waitUntil(p)
		: undefined;

	// Route /api/* over the zero-cost Worker Service Binding (`env.API` -> `prepos-api`),
	// falling back to local `wrangler dev` only on localhost during local Vite development.
	if (url.pathname.startsWith('/api/')) {
		const edgeCache = getEdgeCache();
		const isCacheablePublicGet =
			request.method === 'GET' && PUBLIC_CACHEABLE_API_GET.test(url.pathname);
		const cacheKey = isCacheablePublicGet
			? new Request(url.toString(), { method: 'GET' })
			: null;

		if (edgeCache && cacheKey) {
			const cached = await edgeCache.match(cacheKey);
			if (cached) {
				const hitHeaders = new Headers(cached.headers);
				hitHeaders.set('X-Edge-Cache', 'HIT');
				return withSecurityHeaders(
					new Response(cached.body, {
						status: cached.status,
						statusText: cached.statusText,
						headers: hitHeaders
					}),
					url,
					false
				);
			}
		}

		const headers = new Headers(request.headers);
		headers.delete('host');
		headers.delete('connection');
		headers.set('x-forwarded-host', url.host);
		headers.set('x-forwarded-proto', url.protocol.replace(':', ''));
		const clientIp = headers.get('cf-connecting-ip');
		if (clientIp && !headers.has('x-forwarded-for')) {
			headers.set('x-forwarded-for', clientIp);
		}

		const init: RequestInit = {
			method: request.method,
			headers,
			redirect: 'manual'
		};
		if (request.method !== 'GET' && request.method !== 'HEAD') {
			init.body = request.body;
			// @ts-expect-error duplex required by Node undici fetch when forwarding ReadableStream bodies
			init.duplex = 'half';
		}

		try {
			const apiBinding = event.platform?.env?.API;
			let response: Response;
			if (apiBinding) {
				const forwarded = new Request(
					`https://prepos-api.internal${url.pathname}${url.search}`,
					init
				);
				response = await apiBinding.fetch(forwarded);
			} else {
				const isLocalhost = url.hostname === 'localhost' || url.hostname === '127.0.0.1';
				const localOrigin =
					(typeof process !== 'undefined' ? process.env?.API_ORIGIN : undefined) ||
					(isLocalhost ? 'http://127.0.0.1:8787' : '');

				if (!localOrigin) {
					console.error(
						JSON.stringify({ event: 'api_binding_missing', path: url.pathname })
					);
					return withSecurityHeaders(
						Response.json(
							{
								error: {
									code: 'API_SERVICE_UNBOUND',
									message: 'Backend API service binding is not configured.'
								}
							},
							{ status: 503, headers: { 'Cache-Control': 'no-store' } }
						),
						url,
						false
					);
				}

				const targetUrl = `${localOrigin.replace(/\/$/, '')}${url.pathname}${url.search}`;
				response = await fetch(targetUrl, init);
			}

			if (
				edgeCache &&
				cacheKey &&
				response.status === 200 &&
				!response.headers.has('Set-Cookie') &&
				waitUntil
			) {
				const toCache = response.clone();
				waitUntil(edgeCache.put(cacheKey, toCache));
			}

			if (request.method !== 'GET' && request.method !== 'HEAD' && response.ok) {
				purgePublicEdgeCaches(edgeCache, waitUntil, url);
			}

			return withSecurityHeaders(response, url, false);
		} catch (error) {
			console.error(
				JSON.stringify({
					event: 'api_proxy_error',
					path: url.pathname,
					message: error instanceof Error ? error.message : 'Upstream fetch failed'
				})
			);
			return withSecurityHeaders(
				Response.json(
					{
						error: {
							code: 'UPSTREAM_UNAVAILABLE',
							message: 'Kitchen server is temporarily unreachable.'
						}
					},
					{ status: 502, headers: { 'Cache-Control': 'no-store' } }
				),
				url,
				false
			);
		}
	}

	const response = await resolve(event);
	const contentType = response.headers.get('content-type') ?? '';
	return withSecurityHeaders(response, url, contentType.includes('text/html'));
};
