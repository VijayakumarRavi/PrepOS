import type { Handle } from '@sveltejs/kit/hooks';

const STOREFRONT_CSP = [
	"default-src 'self'",
	"script-src 'self' 'unsafe-inline' https://static.cloudflareinsights.com/beacon.min.js https://static.cloudflareinsights.com/beacon.min.js/",
	"style-src 'self' 'unsafe-inline' https://fonts.googleapis.com",
	"font-src 'self' https://fonts.gstatic.com data:",
	"img-src 'self' data: blob: https://tile.openstreetmap.org",
	"connect-src 'self' https://nominatim.openstreetmap.org",
	"object-src 'none'",
	"base-uri 'self'",
	"form-action 'self'",
	"frame-ancestors 'none'"
].join('; ');

function withSecurityHeaders(response: Response, url: URL, isHtmlDocument: boolean): Response {
	const headers = new Headers(response.headers);
	headers.set('X-Content-Type-Options', 'nosniff');
	headers.set('X-Frame-Options', 'DENY');
	headers.set('Referrer-Policy', url.pathname.includes('/auth/') ? 'no-referrer' : 'strict-origin-when-cross-origin');
	headers.set('Permissions-Policy', 'camera=(), microphone=(), geolocation=(self)');
	headers.set('Cross-Origin-Opener-Policy', 'same-origin-allow-popups');
	if (url.protocol === 'https:') {
		headers.set('Strict-Transport-Security', 'max-age=31536000; includeSubDomains');
	}
	if (isHtmlDocument) {
		headers.set('Content-Security-Policy', STOREFRONT_CSP);
	}
	// When Workers Cache is enabled at the runtime layer, omit-free Cache-Control ensures
	// responses without explicit public caching directives are never heuristically cached.
	if (url.pathname.startsWith('/api/') || !headers.has('Cache-Control')) {
		headers.set('Cache-Control', 'private, no-store');
	}
	return new Response(response.body, {
		status: response.status,
		statusText: response.statusText,
		headers
	});
}

export const handle: Handle = async ({ event, resolve }) => {
	const { url } = event;
	const response = await resolve(event);
	const contentType = response.headers.get('content-type') ?? '';
	return withSecurityHeaders(response, url, contentType.includes('text/html'));
};
