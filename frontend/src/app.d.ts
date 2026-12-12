/// <reference path="../worker-configuration.d.ts" />

declare module 'cloudflare:workers' {
	export const env: Cloudflare.Env & {
		API_ORIGIN?: string;
		UPSTASH_REDIS_REST_URL?: string;
		UPSTASH_REDIS_REST_TOKEN?: string;
	} & import('./lib/server/storefront-auth').AuthBindings;
}
