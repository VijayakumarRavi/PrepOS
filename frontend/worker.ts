import kit from 'prepos-kit';
import { allowedLocation, storefrontCookie, type EdgeConfig } from './src/lib/server/access';

export default {
	async fetch(request: Request, env: Cloudflare.Env & EdgeConfig, ctx: unknown) {
		if (!allowedLocation(request, env)) {
			return new Response('PrepOS is available only in Bengaluru, India.', {
				status: 403, headers: { 'Cache-Control': 'private, no-store' }
			});
		}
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
};
