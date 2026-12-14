import { createHmac, randomUUID, timingSafeEqual } from 'node:crypto';

export interface EdgeConfig {
	PUBLIC_APP_URL?: string;
	PROBE_TOKEN?: string;
	STOREFRONT_KEY?: string;
}

type Visitor = { country?: string | null; city?: string | null };

export function allowedLocation(request: Request & { cf?: Visitor }, env: EdgeConfig) {
	const { origin } = new URL(request.url);
	// Only the private release binding uses this origin and a per-deploy credential.
	if (origin === 'https://localhost') {
		return Boolean(env.PROBE_TOKEN && request.headers.get('x-release-check') === env.PROBE_TOKEN);
	}
	return origin === env.PUBLIC_APP_URL && request.cf?.country === 'IN' &&
		/^(bengaluru|bangalore)$/i.test(request.cf.city ?? '');
}

const name = '__Host-prepos-store';
const lifetime = 86400;

function sign(key: string, payload: string) {
	return createHmac('sha256', key).update('storefront-cookie:' + payload).digest('hex');
}

export function storefrontCookie(key: string, now = Date.now()) {
	const value = (now + lifetime * 1000) + '.' + randomUUID();
	return name + '=' + value + '.' + sign(key, value) + '; Path=/; Secure; HttpOnly; SameSite=Lax; Max-Age=' + lifetime;
}

export function appRequest(request: Request, key: string, now = Date.now()) {
	const { headers, method } = request;
	const url = new URL(request.url);
	if (!key || headers.has('authorization')) return false;
	if (method === 'GET' && url.pathname === '/api/v1/auth/callback') return true;
	if (headers.get('sec-fetch-site') !== 'same-origin') return false;
	if (headers.has('origin') && headers.get('origin') !== url.origin) return false;
	const dest = headers.get('sec-fetch-dest');
	const image = method === 'GET' && dest === 'image' && url.pathname.startsWith('/api/v1/media/');
	const oauth = method === 'GET' && dest === 'document' && /^\/api\/v1\/auth\/oauth\/[^/]+\/start$/.test(url.pathname);
	if (!image && !oauth && dest !== 'empty') return false;
	const cookie = headers.get('cookie')?.split(/;\s*/).find(v => v.startsWith(name + '='))?.slice(name.length + 1);
	const match = cookie?.match(/^(\d{13})\.([a-f0-9-]{36})\.([a-f0-9]{64})$/);
	if (!match || Number(match[1]) <= now) return false;
	return timingSafeEqual(Buffer.from(match[3]), Buffer.from(sign(key, match[1] + '.' + match[2])));
}
