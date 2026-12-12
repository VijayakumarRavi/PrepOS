/// <reference path="../worker-configuration.d.ts" />

declare global {
	namespace App {
		interface Platform {
			env?: Cloudflare.Env;
			ctx?: {
				waitUntil(promise: Promise<unknown>): void;
			};
		}
	}
}

export {};
