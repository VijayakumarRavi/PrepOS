export class ApiError extends Error {
	status: number;
	code: string;

	constructor(status: number, code: string, message: string) {
		super(message);
		this.status = status;
		this.code = code;
	}
}

export async function apiFetch<T>(path: string, init: RequestInit = {}): Promise<T> {
	const headers = new Headers(init.headers);
	if (!(init.body instanceof FormData) && !headers.has('Content-Type') && init.body) {
		headers.set('Content-Type', 'application/json');
	}

	const resp = await fetch(path, {
		...init,
		headers,
		credentials: 'include'
	});

	if (!resp.ok) {
		let code = 'HTTP_ERROR';
		let message = `Request failed (${resp.status})`;
		try {
			const data = await resp.json();
			if (data?.error?.message) {
				message = data.error.message;
				code = data.error.code || code;
			}
		} catch {
			// ignore non-JSON error body
		}
		throw new ApiError(resp.status, code, message);
	}

	if (resp.status === 204) {
		return undefined as T;
	}
	return (await resp.json()) as T;
}

const inrFormatter = new Intl.NumberFormat('en-IN', {
	style: 'currency',
	currency: 'INR',
	minimumFractionDigits: 2,
	maximumFractionDigits: 2
});

export function formatMoney(paise: number): string {
	return inrFormatter.format(paise / 100);
}

export function formatRelativeTime(iso: string): string {
	const diffMs = Date.now() - new Date(iso).getTime();
	const mins = Math.max(0, Math.floor(diffMs / 60000));
	if (mins < 1) return 'just now';
	if (mins < 60) return `${mins}m ago`;
	const hrs = Math.floor(mins / 60);
	if (hrs < 24) return `${hrs}h ${mins % 60}m ago`;
	return new Date(iso).toLocaleDateString();
}
