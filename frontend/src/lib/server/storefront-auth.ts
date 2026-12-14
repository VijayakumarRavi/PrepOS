import { createServerClient } from '@supabase/ssr';
import { createClient, isAuthError, type Provider, type SupabaseClient, type User } from '@supabase/supabase-js';
import type { RequestEvent } from '@sveltejs/kit';
import type { UserProfile } from '../types';

export interface AuthBindings {
	SUPABASE_URL?: string;
	SUPABASE_PUBLISHABLE_KEY?: string;
	SUPABASE_OAUTH_PROVIDERS?: string;
}

export function failure(message: string, status = 400, code = 'AUTH_ERROR') {
	return Response.json({ error: { code, message } }, { status });
}

export function isAuthPath(path: string) {
	return path.startsWith('v1/auth/') || path === 'v1/profile/change-password' || path.startsWith('v1/profile/2fa/');
}

export function checkOrigin(event: RequestEvent, authPath: boolean) {
	const { request, url } = event;
	if (['GET', 'HEAD', 'OPTIONS'].includes(request.method)) return true;
	const origin = request.headers.get('Origin');
	if (origin) return origin === url.origin;
	// Headless API clients may supply their own bearer. Browser writes need an origin.
	return !authPath && !request.headers.has('Cookie') && request.headers.has('Authorization');
}

export async function readAuthInput(request: Request): Promise<Record<string, unknown>> {
	if (!request.body) return {};
	if (request.headers.get('Content-Type')?.split(';')[0].trim() !== 'application/json') {
		throw failure('Send the request as JSON.', 415);
	}
	const reader = request.body.getReader();
	const decoder = new TextDecoder();
	let bytes = 0;
	let text = '';
	for (;;) {
		const { value, done } = await reader.read();
		if (done) break;
		bytes += value.byteLength;
		if (bytes > 8192) {
			await reader.cancel();
			throw failure('Request is too large.', 413);
		}
		text += decoder.decode(value, { stream: true });
	}
	try {
		const data = JSON.parse(text + decoder.decode());
		if (data && typeof data === 'object' && !Array.isArray(data)) return data;
	} catch { /* invalid request body */ }
	throw failure('Invalid JSON request.');
}

function field(body: Record<string, unknown>, key: string) {
	const value = body[key];
	if (typeof value !== 'string' || !value) throw failure('Please complete the required fields.');
	return value;
}

function password(body: Record<string, unknown>, key: string) {
	const value = field(body, key);
	const bytes = new TextEncoder().encode(value).length;
	if (bytes < 8 || bytes > 72) throw failure('Use a password between 8 and 72 bytes.');
	return value;
}

function credentials(env: AuthBindings) {
	if (!env.SUPABASE_URL || !env.SUPABASE_PUBLISHABLE_KEY) throw failure('Sign-in is unavailable.', 503);
	return [env.SUPABASE_URL, env.SUPABASE_PUBLISHABLE_KEY] as const;
}

export function sessionClient(event: RequestEvent, env: AuthBindings) {
	const secure = event.url.protocol === 'https:';
	return createServerClient(...credentials(env), {
		cookieOptions: { name: secure ? '__Host-prepos-auth' : 'prepos-auth', path: '/', httpOnly: true, secure, sameSite: 'lax' },
		cookies: {
			encode: 'tokens-only',
			getAll: () => event.cookies.getAll(),
			setAll(changes) {
				for (const { name, value, options } of changes) {
					event.cookies.set(name, value, { ...options, path: '/', httpOnly: true, secure, sameSite: 'lax' });
				}
			}
		}
	});
}

// Verification and recovery must never sign the browser into the identity named by an emailed link.
function transientClient(env: AuthBindings) {
	return createClient(...credentials(env), {
		auth: { persistSession: false, autoRefreshToken: false, detectSessionInUrl: false }
	});
}

export function authError(error: unknown, path?: string) {
	if (error instanceof Response) return error;
	if (isAuthError(error)) {
		if (error.code === 'email_not_confirmed') return failure('Verify your email before signing in.', 403, 'EMAIL_NOT_VERIFIED');
		if (error.status === 429) return failure('Too many attempts. Try again later.', 429);
		if (error.status && error.status < 500) return failure(error.message, error.status);
	}
	if (path === 'v1/auth/register' || path === 'v1/auth/resend-verification' || path === 'v1/auth/forgot-password') {
		return failure('We could not send the email. Please try again later.', 503, 'AUTH_EMAIL_UNAVAILABLE');
	}
	return failure('The sign-in service is temporarily unavailable.', 503);
}

function verifiedFactor(user: User) {
	return user.factors?.find((f) => f.factor_type === 'totp' && f.status === 'verified');
}

async function challenge(client: SupabaseClient, id: string, body: Record<string, unknown>) {
	const { error } = await client.auth.mfa.challengeAndVerify({ factorId: id, code: field(body, 'code') });
	if (error) throw error;
}

function enabledProviders(value = '') {
	return value.split(',').map((id) => id.trim()).filter((id): id is 'google' | `custom:${string}` =>
		id === 'google' || /^custom:[a-z0-9][a-z0-9_-]*$/.test(id));
}

export async function authResponse(
	event: RequestEvent, env: AuthBindings, path: string, body: Record<string, unknown>,
	loadProfile: (token: string) => Promise<Response>
) {
	const callback = new URL('/api/v1/auth/callback', event.url).href;
	const redirect = (target: string) => new Response(null, { status: 303, headers: { Location: target } });
	const message = (message: string) => Response.json({ message });
	const providers = enabledProviders(env.SUPABASE_OAUTH_PROVIDERS);

	if (event.request.method === 'GET') {
		if (path === 'v1/auth/providers') return Response.json({ providers: providers.map((id) => ({
			id, name: id === 'google' ? 'Google' : id.slice(7), start_url: `/api/v1/auth/oauth/${id}/start`
		})) });
		if (path === 'v1/auth/callback') {
			const code = event.url.searchParams.get('code');
			if (!code) return redirect('/auth/login?error=Sign-in%20link%20expired');
			const client = sessionClient(event, env);
			const { data, error } = await client.auth.exchangeCodeForSession(code);
			if (error || !data.session || !data.user) return redirect('/auth/login?error=Sign-in%20link%20expired');
			if (verifiedFactor(data.user)) return redirect('/auth/login?oauth_mfa=1');
			const response = await loadProfile(data.session.access_token);
			if (!response.ok) {
				await client.auth.signOut({ scope: 'local' });
				return redirect('/auth/login?error=Account%20unavailable');
			}
			const profile: UserProfile = await response.json();
			return redirect(profile.role === 'customer' ? '/' : '/kitchen');
		}
		const provider = providers.find((id) => path === `v1/auth/oauth/${id}/start`);
		if (provider) {
			const { data, error } = await sessionClient(event, env).auth.signInWithOAuth({
				provider: provider as Provider, options: { redirectTo: callback, skipBrowserRedirect: true }
			});
			if (error) throw error;
			return redirect(data.url);
		}
		return failure('Unknown sign-in route.', 404);
	}
	if (event.request.method !== 'POST') return failure('Method not allowed.', 405);
	const client = sessionClient(event, env);
	const auth = client.auth;

	const profileResponse = async () => {
		// Only the access token is used. The Hono API authenticates it and authorizes the profile.
		const { data, error } = await auth.getSession();
		if (error) throw error;
		if (!data.session) throw failure('Sign in to continue.', 401);
		const result = await loadProfile(data.session.access_token);
		if (!result.ok) throw result;
		return await result.json() as UserProfile;
	};

	switch (path) {
		case 'v1/auth/register': {
			const full_name = field(body, 'full_name').trim();
			if (!full_name || full_name.length > 120) throw failure('Enter a name up to 120 characters.');
			const phone = typeof body.phone === 'string' ? body.phone.trim() : '';
			if (phone.length > 32) throw failure('Enter a phone number up to 32 characters.');
			const { error } = await auth.signUp({ email: field(body, 'email').trim(), password: password(body, 'password'),
				options: { emailRedirectTo: callback, data: { full_name, phone } } });
			if (error) throw error;
			return message('Check your inbox for your confirmation link.');
		}
		case 'v1/auth/resend-verification': {
			const { error } = await auth.resend({ type: 'signup', email: field(body, 'email').trim(), options: { emailRedirectTo: callback } });
			if (error) throw error;
			return message('Check your inbox for your confirmation link.');
		}
		case 'v1/auth/verify-email': {
			const isolated = transientClient(env);
			const { error } = await isolated.auth.verifyOtp({ token_hash: field(body, 'token_hash'), type: 'signup' });
			if (error) throw error;
			await isolated.auth.signOut({ scope: 'local' });
			return message('Email verified. You can now sign in.');
		}
		case 'v1/auth/login': {
			const { data, error } = await auth.signInWithPassword({ email: field(body, 'email').trim(), password: field(body, 'password') });
			if (error) throw error;
			if (verifiedFactor(data.user)) return Response.json({ mfa_required: true });
			return Response.json({ user: await profileResponse() });
		}
		case 'v1/auth/login/2fa': {
			const { data, error } = await auth.getUser();
			if (error) throw error;
			const factor = verifiedFactor(data.user);
			if (!factor) throw failure('Sign in again to start verification.', 401);
			await challenge(client, factor.id, body);
			return Response.json({ user: await profileResponse() });
		}
		case 'v1/auth/logout': {
			const { error } = await auth.signOut({ scope: 'local' });
			if (error) throw error;
			return message('Signed out.');
		}
		case 'v1/auth/forgot-password': {
			const { error } = await auth.resetPasswordForEmail(field(body, 'email').trim(), { redirectTo: callback });
			if (error) throw error;
			return message('Check your inbox for a password reset link.');
		}
		case 'v1/auth/reset-password': {
			const newPassword = password(body, 'new_password');
			const isolated = transientClient(env);
			const { data, error } = await isolated.auth.verifyOtp({ token_hash: field(body, 'token_hash'), type: 'recovery' });
			if (error) throw error;
			try {
				const factor = data.user && verifiedFactor(data.user);
				if (factor) await challenge(isolated, factor.id, body);
				const { error } = await isolated.auth.updateUser({ password: newPassword });
				if (error) throw error;
			} catch (error) {
				await isolated.auth.signOut({ scope: 'local' });
				throw error;
			}
			const signedOut = await isolated.auth.signOut({ scope: 'global' });
			if (signedOut.error) throw signedOut.error;
			return message('Password updated.');
		}
		case 'v1/profile/change-password': {
			const profile = await profileResponse();
			const { error } = await auth.updateUser({
				password: password(body, 'new_password'),
				...(profile.has_password && { current_password: field(body, 'current_password') })
			});
			if (error) throw error;
			return message('Password updated.');
		}
		case 'v1/profile/2fa/setup': {
			const profile = await profileResponse();
			if (profile.totp_enabled) throw failure('An authenticator is already enabled.', 409);
			const { data, error } = await auth.mfa.enroll({ factorType: 'totp', issuer: 'PrepOS' });
			if (error) throw error;
			return Response.json({ id: data.id, secret: data.totp.secret, qr_code: data.totp.qr_code });
		}
		case 'v1/profile/2fa/enable':
			await profileResponse();
			await challenge(client, field(body, 'factor_id'), body);
			return message('Authenticator enabled.');
		case 'v1/profile/2fa/disable': {
			const profile = await profileResponse();
			if (profile.has_password) {
				const isolated = transientClient(env);
				const { data, error } = await isolated.auth.signInWithPassword({ email: profile.email, password: field(body, 'current_password') });
				if (error) throw error;
				await isolated.auth.signOut({ scope: 'local' });
				if (data.user.id !== profile.id) throw failure('Unable to confirm your password.', 403);
			}
			const { data, error } = await auth.getUser();
			if (error) throw error;
			const factor = verifiedFactor(data.user);
			if (!factor) throw failure('Authenticator is unavailable.');
			await challenge(client, factor.id, body);
			const removed = await auth.mfa.unenroll({ factorId: factor.id });
			if (removed.error) throw removed.error;
			return message('Authenticator disabled.');
		}
		default: return failure('Unknown sign-in route.', 404);
	}
}
