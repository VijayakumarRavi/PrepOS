import type { RequestEvent } from '@sveltejs/kit';

const windowSeconds = 300;
const policies = new Map<string, [string, number]>([
	['POST /api/v1/auth/register', ['mail', 8]],
	['POST /api/v1/auth/resend-verification', ['mail', 8]],
	['POST /api/v1/auth/forgot-password', ['reset', 8]],
	['POST /api/v1/auth/login', ['login', 30]],
	['POST /api/v1/auth/reset-password', ['verify', 20]],
	['POST /api/v1/auth/verify-email', ['verify', 20]],
	['POST /api/v1/auth/login/2fa', ['verify', 20]],
	['POST /api/v1/profile/2fa/enable', ['verify', 20]],
	['POST /api/v1/profile/2fa/disable', ['verify', 20]],
	['GET /api/v1/auth/callback', ['verify', 20]]
]);

function error(status: number, code: string, message: string) {
	const headers = new Headers({ 'Cache-Control': 'private, no-store' });
	if (status === 429) headers.set('Retry-After', String(windowSeconds));
	return Response.json({ error: { code, message } }, { status, headers });
}

export async function limitAuthRequest(
	event: Pick<RequestEvent, 'url' | 'request'> & { env: { UPSTASH_REDIS_REST_URL?: string; UPSTASH_REDIS_REST_TOKEN?: string } },
	email?: unknown,
	transport: typeof fetch = fetch
): Promise<Response | null> {
	const policy = policies.get(`${event.request.method} ${event.url.pathname}`);
	if (!policy) return null;

	const { env } = event;
	const url = env?.UPSTASH_REDIS_REST_URL;
	const token = env?.UPSTASH_REDIS_REST_TOKEN;
	const loopback = ['localhost', '127.0.0.1', '[::1]'].includes(event.url.hostname);
	if (loopback && !url && !token) return null;
	const unavailable = () => error(503, 'RATE_LIMIT_UNAVAILABLE', 'Account requests are temporarily unavailable. Please try again shortly.');
	const ip = event.request.headers.get('cf-connecting-ip');
	if (!url?.startsWith('https://') || !token || !ip) return unavailable();

	const [group, maximum] = policy;
	const counters: [string, string, number][] = [[group + ':ip', ip, maximum]];
	if ((group === 'login' || group === 'reset') && typeof email === 'string' && email.trim()) {
		counters.push([group + ':account', email.trim().toLowerCase(), group === 'login' ? 15 : 5]);
	}

	try {
		const commands: (string | number)[][] = [];
		for (const [bucket, identifier] of counters) {
			const digest = await crypto.subtle.digest('SHA-256', new TextEncoder().encode(identifier));
			const hash = Array.from(new Uint8Array(digest), (b) => b.toString(16).padStart(2, '0')).join('');
			const key = `prepos:auth-limit:${bucket}:${hash}`;
			commands.push(['INCR', key], ['EXPIRE', key, windowSeconds, 'NX']);
		}
		const response = await transport(new URL('/multi-exec', url), {
			method: 'POST',
			headers: { Authorization: `Bearer ${token}`, 'Content-Type': 'application/json' },
			body: JSON.stringify(commands),
			redirect: 'error',
			signal: AbortSignal.timeout(4000)
		});
		if (!response.ok) return unavailable();
		const results = await response.json() as { result?: number }[];
		if (!Array.isArray(results) || results.length !== commands.length ||
			results.some((r) => !Number.isSafeInteger(r?.result))) return unavailable();
		return counters.some(([, , max], i) => results[i * 2].result! > max)
			? error(429, 'TOO_MANY_REQUESTS', 'Too many attempts. Please try again shortly.')
			: null;
	} catch {
		return unavailable();
	}
}
