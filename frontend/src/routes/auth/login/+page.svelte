<script lang="ts">
	import { onMount } from 'svelte';
	import { goto } from '$app/navigation';
	import { page } from '$app/stores';
	import { apiFetch, ApiError } from '$lib/api';
	import { auth } from '$lib/stores/auth';
	import type { OAuthProvider, UserProfile } from '$lib/types';
	import { AlertCircle, ArrowRight, CheckCircle2, KeyRound, Lock, Mail } from 'lucide-svelte';

	let email = '';
	let password = '';
	let mfaRequired = false;
	let oauthMfa = false;
	let totpCode = '';
	let errorMsg = '';
	let infoMsg = '';
	let needsVerification = false;
	let loading = false;
	let providers: OAuthProvider[] = [];

	onMount(async () => {
		const urlErr = $page.url.searchParams.get('error');
		if (urlErr) errorMsg = urlErr;
		oauthMfa = $page.url.searchParams.get('oauth_mfa') === '1';
		try {
			const res = await apiFetch<{ providers: OAuthProvider[] }>('/api/v1/auth/providers');
			providers = res.providers;
		} catch {
			// ignore provider discovery failure
		}
	});

	type LoginApiResult =
		| { mfa_required: true }
		| { mfa_required?: false; user: UserProfile };

	function completeLogin(user: UserProfile) {
		auth.setUser(user);
		const next = oauthMfa ? $page.url.searchParams.get('next') : null;
		if (next?.startsWith('/') && !next.startsWith('//') && !next.includes('\\') &&
			new URL(next, window.location.origin).origin === window.location.origin) {
			goto(next);
		} else if (user.role === 'admin' || user.role === 'kitchen_staff') {
			goto('/kitchen');
		} else {
			goto('/');
		}
	}

	async function handleLogin() {
		errorMsg = '';
		infoMsg = '';
		needsVerification = false;
		loading = true;
		try {
			const res = await apiFetch<LoginApiResult>('/api/v1/auth/login', {
				method: 'POST',
				body: JSON.stringify({ email, password })
			});
			if ('mfa_required' in res && res.mfa_required) {
				mfaRequired = true;
				totpCode = '';
				infoMsg = 'Two-factor authentication is enabled on this account.';
				return;
			}
			if ('user' in res) {
				completeLogin(res.user);
			}
		} catch (e) {
			if (e instanceof ApiError) {
				errorMsg = e.message;
				if (e.code === 'EMAIL_NOT_VERIFIED') {
					needsVerification = true;
				}
			} else {
				errorMsg = 'Unable to sign in right now.';
			}
		} finally {
			loading = false;
		}
	}

	async function handleVerify2fa() {
		errorMsg = '';
		infoMsg = '';
		loading = true;
		try {
			const res = await apiFetch<{ user: UserProfile }>('/api/v1/auth/login/2fa', {
				method: 'POST',
				body: JSON.stringify({ code: totpCode.trim() })
			});
			completeLogin(res.user);
		} catch (e) {
			errorMsg = e instanceof ApiError ? e.message : 'Invalid verification code.';
			infoMsg = 'Start sign-in again to request another verification attempt.';
		} finally {
			loading = false;
		}
	}

	function resetMfaStep() {
		mfaRequired = false;
		oauthMfa = false;
		totpCode = '';
		errorMsg = '';
		infoMsg = '';
	}

	async function resendVerification() {
		infoMsg = '';
		try {
			await apiFetch('/api/v1/auth/resend-verification', {
				method: 'POST',
				body: JSON.stringify({ email })
			});
			infoMsg = 'Verification email queued. Check your inbox to activate your account.';
		} catch {
			errorMsg = 'Could not resend verification email.';
		}
	}
</script>

<div class="max-w-md mx-auto px-4 py-12">
	<div class="bg-surface border border-border rounded-xl p-6 sm:p-8">
		<h1 class="text-2xl font-bold tracking-tight text-ink">Customer Sign In</h1>
		<p class="mt-1.5 text-sm text-ink-secondary">
			Order fresh dishes and track live kitchen preparation.
		</p>

		{#if errorMsg}
			<div role="alert" class="mt-4 p-3 rounded-lg bg-danger-soft border border-danger-border text-danger text-sm flex items-start gap-2">
				<AlertCircle size={16} class="mt-0.5 shrink-0" />
				<div class="flex-1">
					<p>{errorMsg}</p>
					{#if needsVerification && email}
						<button
							type="button"
							on:click={resendVerification}
							class="mt-1.5 text-xs font-semibold underline hover:no-underline"
						>
							Resend verification email
						</button>
					{/if}
				</div>
			</div>
		{/if}

		{#if infoMsg}
			<div class="mt-4 p-3 rounded-lg bg-basil-soft border border-basil-border text-basil text-sm flex items-start gap-2">
				<CheckCircle2 size={16} class="mt-0.5 shrink-0" />
				<span>{infoMsg}</span>
			</div>
		{/if}

		{#if mfaRequired || oauthMfa}
			<form on:submit|preventDefault={handleVerify2fa} class="mt-6 space-y-4">
				<div>
					<label for="totp-code" class="block text-sm font-medium text-ink mb-1">
						Authenticator code
					</label>
					<div class="relative">
						<KeyRound size={16} class="absolute left-3 top-1/2 -translate-y-1/2 text-ink-muted" />
						<input
							id="totp-code"
							type="text"
							required
							autocomplete="one-time-code"
							bind:value={totpCode}
							placeholder="6-digit code"
							class="w-full pl-9 pr-3 py-2.5 rounded-lg border border-border bg-canvas text-sm font-mono tracking-wider text-ink focus:outline-none focus:border-ember"
						/>
					</div>
					<p class="mt-1.5 text-xs text-ink-muted">
						Enter the 6-digit code from your authenticator app.
					</p>
				</div>

				<button
					type="submit"
					disabled={loading}
					class="w-full py-2.5 px-4 rounded-lg bg-ember hover:bg-ember-hover text-white font-semibold text-sm inline-flex items-center justify-center gap-2 transition-colors disabled:opacity-60"
				>
					<span>{loading ? 'Verifying...' : 'Verify & Sign In'}</span>
					<ArrowRight size={16} />
				</button>

				<button
					type="button"
					on:click={resetMfaStep}
					class="w-full py-2 text-xs font-medium text-ink-secondary hover:text-ink"
				>
					Use a different email or password
				</button>
			</form>
		{:else}
		<form on:submit|preventDefault={handleLogin} class="mt-6 space-y-4">
			<div>
				<label for="email" class="block text-sm font-medium text-ink mb-1">Email address</label>
				<div class="relative">
					<Mail size={16} class="absolute left-3 top-1/2 -translate-y-1/2 text-ink-muted" />
					<input
						id="email" name="email" autocomplete="username" spellcheck="false"
						type="email"
						required
						bind:value={email}
						placeholder="you@example.com"
						class="w-full pl-9 pr-3 py-2.5 rounded-lg border border-border bg-canvas text-sm text-ink focus:outline-none focus:border-ember"
					/>
				</div>
			</div>

			<div>
				<div class="flex items-center justify-between mb-1">
					<label for="password" class="block text-sm font-medium text-ink">Password</label>
					<a href="/auth/forgot-password" class="text-xs font-medium text-ember hover:underline">
						Forgot password?
					</a>
				</div>
				<div class="relative">
					<Lock size={16} class="absolute left-3 top-1/2 -translate-y-1/2 text-ink-muted" />
					<input
						id="password" name="password" autocomplete="current-password"
						type="password"
						required
						bind:value={password}
						placeholder="Enter your password"
						class="w-full pl-9 pr-3 py-2.5 rounded-lg border border-border bg-canvas text-sm text-ink focus:outline-none focus:border-ember"
					/>
				</div>
			</div>

			<button
				type="submit"
				disabled={loading}
				class="w-full py-2.5 px-4 rounded-lg bg-ember hover:bg-ember-hover text-white font-semibold text-sm inline-flex items-center justify-center gap-2 transition-colors disabled:opacity-60"
			>
				<span>{loading ? 'Signing in...' : 'Sign In'}</span>
				<ArrowRight size={16} />
			</button>
		</form>
		{/if}

		{#if providers.length > 0}
			<div class="mt-6">
				<div class="relative flex items-center justify-center text-xs text-ink-muted">
					<span class="border-t border-border w-full"></span>
					<span class="px-3 bg-surface shrink-0">Or continue with</span>
					<span class="border-t border-border w-full"></span>
				</div>
				<div class="mt-4 space-y-2">
					{#each providers as p}
						<a
							href={p.start_url}
							class="w-full py-2.5 px-4 rounded-lg border border-border bg-subtle/40 hover:bg-subtle text-sm font-medium text-ink flex items-center justify-center gap-2 transition-colors"
						>
							<span>Sign in with {p.name}</span>
						</a>
					{/each}
				</div>
			</div>
		{/if}

		<p class="mt-6 pt-5 border-t border-border text-center text-sm text-ink-secondary">
			New here? <a href="/auth/register" class="font-semibold text-ember hover:underline">Create an account</a>
		</p>
	</div>
</div>
