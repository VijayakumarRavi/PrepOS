<script lang="ts">
	import { page } from '$app/stores';
	import { apiFetch, ApiError } from '$lib/api';
	import { AlertCircle, CheckCircle2, Lock } from 'lucide-svelte';

	let newPassword = '';
	let code = '';
	let confirmPassword = '';
	let errorMsg = '';
	let done = false;
	let loading = false;

	async function submit() {
		errorMsg = '';
		if (newPassword !== confirmPassword) {
			errorMsg = 'Passwords do not match.';
			return;
		}
		const token = $page.url.searchParams.get('token_hash');
		if (!token) {
			errorMsg = 'Missing password reset token.';
			return;
		}
		loading = true;
		try {
			await apiFetch('/api/v1/auth/reset-password', {
				method: 'POST',
				body: JSON.stringify({ token_hash: token, code, new_password: newPassword })
			});
			done = true;
		} catch (e) {
			errorMsg = e instanceof ApiError ? e.message : 'Reset failed.';
		} finally {
			loading = false;
		}
	}
</script>

<div class="max-w-md mx-auto px-4 py-12">
	<div class="bg-surface border border-border rounded-xl p-6 sm:p-8">
		{#if done}
			<CheckCircle2 size={28} class="text-basil mb-3" />
			<h1 class="text-xl font-bold text-ink">Password updated</h1>
			<p class="mt-2 text-sm text-ink-secondary">
				Your password has been changed and all previous sessions were signed out.
			</p>
			<a href="/auth/login" class="mt-6 inline-flex px-5 py-2.5 rounded-lg bg-ember text-white text-sm font-semibold">
				Sign In
			</a>
		{:else}
			<h1 class="text-2xl font-bold text-ink">Choose a new password</h1>
			{#if errorMsg}
				<div role="alert" class="mt-4 p-3 rounded-lg bg-danger-soft border border-danger-border text-danger text-sm flex items-start gap-2">
					<AlertCircle size={16} class="mt-0.5 shrink-0" />
					<span>{errorMsg}</span>
				</div>
			{/if}
			<form on:submit|preventDefault={submit} class="mt-6 space-y-4">
				<div>
					<label for="np" class="block text-sm font-medium text-ink mb-1">New password (min 8 chars)</label>
					<div class="relative">
						<Lock size={16} class="absolute left-3 top-1/2 -translate-y-1/2 text-ink-muted" />
						<input
							id="np" name="np" autocomplete="new-password"
							type="password"
							required
							minlength="8"
							bind:value={newPassword}
							class="w-full pl-9 pr-3 py-2.5 rounded-lg border border-border bg-canvas text-sm focus:outline-none focus:border-ink"
						/>
					</div>
				</div>
				<div>
					<label for="cp" class="block text-sm font-medium text-ink mb-1">Confirm password</label>
					<div class="relative">
						<Lock size={16} class="absolute left-3 top-1/2 -translate-y-1/2 text-ink-muted" />
						<input
							id="cp" name="cp" autocomplete="new-password"
							type="password"
							required
							minlength="8"
							bind:value={confirmPassword}
							class="w-full pl-9 pr-3 py-2.5 rounded-lg border border-border bg-canvas text-sm focus:outline-none focus:border-ink"
						/>
					</div>
				</div>
				<div>
					<label for="reset-code" class="block text-sm font-medium text-ink mb-1">Authenticator code (if enabled)</label>
					<input id="reset-code" name="code" type="text" inputmode="numeric" autocomplete="one-time-code" pattern="[0-9]{6}" bind:value={code}
						class="w-full px-3 py-2.5 rounded-lg border border-border bg-canvas text-sm" />
				</div>
				<button
					type="submit"
					disabled={loading}
					class="w-full py-2.5 px-4 rounded-lg bg-ember text-white font-semibold text-sm disabled:opacity-60"
				>
					{loading ? 'Updating...' : 'Update Password'}
				</button>
			</form>
		{/if}
	</div>
</div>
