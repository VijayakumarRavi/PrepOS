<script lang="ts">
	import { goto } from '$app/navigation';
	import { apiFetch, ApiError } from '$lib/api';
	import { auth } from '$lib/stores/auth';
	import type { UserProfile } from '$lib/types';
	import { AlertCircle, ArrowRight, ChefHat, KeyRound, Lock, Mail } from 'lucide-svelte';

	let email = '';
	let password = '';
	let mfaRequired = false;
	let totpCode = '';
	let errorMsg = '';
	let loading = false;

	type PartnerLoginResult =
		| { mfa_required: true }
		| { mfa_required?: false; user: UserProfile };

	async function finalizePartnerUser(user: UserProfile) {
		if (user.role !== 'admin' && user.role !== 'kitchen_staff') {
			await apiFetch('/api/v1/auth/logout', { method: 'POST' });
			errorMsg = 'This portal is restricted to kitchen staff and owners. Use the customer login instead.';
			mfaRequired = false;
			totpCode = '';
			return;
		}
		auth.setUser(user);
		goto('/kitchen');
	}

	async function handlePartnerLogin() {
		errorMsg = '';
		loading = true;
		try {
			const res = await apiFetch<PartnerLoginResult>('/api/v1/auth/login', {
				method: 'POST',
				body: JSON.stringify({ email, password })
			});
			if ('mfa_required' in res && res.mfa_required) {
				mfaRequired = true;
				totpCode = '';
				return;
			}
			if ('user' in res) {
				await finalizePartnerUser(res.user);
			}
		} catch (e) {
			errorMsg = e instanceof ApiError ? e.message : 'Unable to sign in right now.';
		} finally {
			loading = false;
		}
	}

	async function handlePartner2fa() {
		errorMsg = '';
		loading = true;
		try {
			const res = await apiFetch<{ user: UserProfile }>('/api/v1/auth/login/2fa', {
				method: 'POST',
				body: JSON.stringify({ code: totpCode.trim() })
			});
			await finalizePartnerUser(res.user);
		} catch (e) {
			errorMsg = e instanceof ApiError ? e.message : 'Invalid verification code.';
		} finally {
			loading = false;
		}
	}
</script>

<div class="max-w-md mx-auto px-4 py-12">
	<div class="bg-surface border border-border rounded-xl p-6 sm:p-8">
		<div class="flex items-center gap-2.5 mb-3">
			<span class="w-9 h-9 rounded-lg bg-ember-soft text-ember flex items-center justify-center">
				<ChefHat size={18} />
			</span>
			<div>
				<h1 class="text-xl font-bold tracking-tight text-ink">Kitchen & Owner Partner</h1>
				<p class="text-xs text-ink-secondary">Live KDS, Inventory, Recipes & Sales Console</p>
			</div>
		</div>

		{#if errorMsg}
			<div role="alert" class="mt-4 p-3 rounded-lg bg-danger-soft border border-danger-border text-danger text-sm flex items-start gap-2">
				<AlertCircle size={16} class="mt-0.5 shrink-0" />
				<span>{errorMsg}</span>
			</div>
		{/if}

		{#if mfaRequired}
			<form on:submit|preventDefault={handlePartner2fa} class="mt-6 space-y-4">
				<div>
					<label for="p-totp" class="block text-sm font-medium text-ink mb-1">2FA Verification Code</label>
					<div class="relative">
						<KeyRound size={16} class="absolute left-3 top-1/2 -translate-y-1/2 text-ink-muted" />
						<input
							id="p-totp"
							type="text"
							required
							autocomplete="one-time-code"
							bind:value={totpCode}
							placeholder="6-digit code"
							class="w-full pl-9 pr-3 py-2.5 rounded-lg border border-border bg-canvas text-sm font-mono tracking-wider text-ink focus:outline-none focus:border-ember"
						/>
					</div>
				</div>

				<button
					type="submit"
					disabled={loading}
					class="w-full py-2.5 px-4 rounded-lg bg-ember hover:bg-ember-hover text-white font-semibold text-sm inline-flex items-center justify-center gap-2 transition-colors disabled:opacity-60"
				>
					<span>{loading ? 'Verifying...' : 'Verify & Open Console'}</span>
					<ArrowRight size={16} />
				</button>

				<button
					type="button"
					on:click={() => {
						mfaRequired = false;
						totpCode = '';
						errorMsg = '';
					}}
					class="w-full py-1.5 text-xs font-medium text-ink-secondary hover:text-ink"
				>
					Back to credentials
				</button>
			</form>
		{:else}
		<form on:submit|preventDefault={handlePartnerLogin} class="mt-6 space-y-4">
			<div>
				<label for="p-email" class="block text-sm font-medium text-ink mb-1">Staff or Owner Email</label>
				<div class="relative">
					<Mail size={16} class="absolute left-3 top-1/2 -translate-y-1/2 text-ink-muted" />
					<input
						id="p-email" name="p-email" autocomplete="username" spellcheck="false"
						type="email"
						required
						bind:value={email}
						placeholder="staff@yourkitchen.com"
						class="w-full pl-9 pr-3 py-2.5 rounded-lg border border-border bg-canvas text-sm text-ink focus:outline-none focus:border-ember"
					/>
				</div>
			</div>

			<div>
				<label for="p-pass" class="block text-sm font-medium text-ink mb-1">Password</label>
				<div class="relative">
					<Lock size={16} class="absolute left-3 top-1/2 -translate-y-1/2 text-ink-muted" />
					<input
						id="p-pass" name="p-pass" autocomplete="current-password"
						type="password"
						required
						bind:value={password}
						placeholder="Enter password"
						class="w-full pl-9 pr-3 py-2.5 rounded-lg border border-border bg-canvas text-sm text-ink focus:outline-none focus:border-ember"
					/>
				</div>
			</div>

			<button
				type="submit"
				disabled={loading}
				class="w-full py-2.5 px-4 rounded-lg bg-ember hover:bg-ember-hover text-white font-semibold text-sm inline-flex items-center justify-center gap-2 transition-colors disabled:opacity-60"
			>
				<span>{loading ? 'Signing in...' : 'Open Partner Console'}</span>
				<ArrowRight size={16} />
			</button>
		</form>
		{/if}

		<p class="mt-6 pt-5 border-t border-border text-center text-xs text-ink-muted">
			Looking to order food? <a href="/auth/login" class="font-semibold text-ember hover:underline">Customer Sign In</a>
		</p>
	</div>
</div>
