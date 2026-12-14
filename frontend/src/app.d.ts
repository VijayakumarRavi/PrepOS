/// <reference path="../worker-configuration.d.ts" />

declare module 'cloudflare:workers' {
	export abstract class WorkerEntrypoint<T> {
		protected env: T;
		protected ctx: unknown;
	}
	export const env: Cloudflare.Env & import('./lib/server/access').EdgeConfig & {
		API_ORIGIN?: string;
		UPSTASH_REDIS_REST_URL?: string;
		UPSTASH_REDIS_REST_TOKEN?: string;
	} & import('./lib/server/storefront-auth').AuthBindings;
}

declare module 'prepos-kit' {
	const kit: { fetch(req: Request, env: Cloudflare.Env, ctx: unknown): Promise<Response> };
	export default kit;
}
