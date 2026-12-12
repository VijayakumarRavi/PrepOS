<script lang="ts">
	import { apiFetch, ApiError } from '$lib/api';
	import { CheckCircle2, Mail } from 'lucide-svelte';

	let email = '';
	let sent = false;
	let errorMsg = '';
	let loading = false;

	async function submit() {
		loading = true;
		errorMsg = '';
		try {
			await apiFetch('/api/v1/auth/forgot-password', {
				method: 'POST',
				body: JSON.stringify({ email })
			});
			sent = true;
		} catch (e) {
			errorMsg = e instanceof ApiError ? e.message : 'Could not send a reset link.';
		} finally {
			loading = false;
		}
	}
</script>

<div class="max-w-md mx-auto px-4 py-12">
	<div class="bg-surface border border-border rounded-xl p-6 sm:p-8">
		{#if sent}
			<CheckCircle2 size={28} class="text-basil mb-3" />
			<h1 class="text-xl font-bold text-ink">Check your inbox</h1>
			<p class="mt-2 text-sm text-ink-secondary leading-relaxed">
				If an active verified account exists for <strong class="text-ink">{email}</strong>, a
				time-limited password reset link has been queued.
			</p>
			<a href="/auth/login" class="mt-6 inline-flex px-4 py-2 rounded-lg bg-ink text-canvas text-sm font-semibold">
				Return to Sign In
			</a>
		{:else}
			<h1 class="text-2xl font-bold text-ink">Reset password</h1>
			<p class="mt-1.5 text-sm text-ink-secondary">
				Enter your verified email address and we will send a single-use reset link.
			</p>
			{#if errorMsg}<p role="alert" class="mt-4 text-sm text-danger">{errorMsg}</p>{/if}
			<form on:submit|preventDefault={submit} class="mt-6 space-y-4">
				<div>
					<label for="fp-email" class="block text-sm font-medium text-ink mb-1">Email address</label>
					<div class="relative">
						<Mail size={16} class="absolute left-3 top-1/2 -translate-y-1/2 text-ink-muted" />
						<input
							id="fp-email" name="fp-email" autocomplete="username" spellcheck="false"
							type="email"
							required
							bind:value={email}
							class="w-full pl-9 pr-3 py-2.5 rounded-lg border border-border bg-canvas text-sm focus:outline-none focus:border-ink"
						/>
					</div>
				</div>
				<button
					type="submit"
					disabled={loading}
					class="w-full py-2.5 px-4 rounded-lg bg-ink text-canvas font-semibold text-sm disabled:opacity-60"
				>
					{loading ? 'Sending...' : 'Send Reset Link'}
				</button>
			</form>
		{/if}
	</div>
</div>
