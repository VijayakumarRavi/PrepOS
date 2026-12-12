<script lang="ts">
	import { onMount } from 'svelte';
	import { page } from '$app/stores';
	import { apiFetch, ApiError } from '$lib/api';
	import { AlertCircle, CheckCircle2, Loader2 } from 'lucide-svelte';

	let status: 'verifying' | 'ok' | 'error' = 'verifying';
	let message = 'Verifying your email token...';

	onMount(async () => {
		const token = $page.url.searchParams.get('token_hash');
		if (!token) {
			status = 'error';
			message = 'Verification token is missing from the link.';
			return;
		}
		try {
			const res = await apiFetch<{ message: string }>('/api/v1/auth/verify-email', {
				method: 'POST',
				body: JSON.stringify({ token_hash: token })
			});
			status = 'ok';
			message = res.message;
		} catch (e) {
			status = 'error';
			message = e instanceof ApiError ? e.message : 'Verification failed or link expired.';
		}
	});
</script>

<div class="max-w-md mx-auto px-4 py-14">
	<div class="bg-surface border border-border rounded-xl p-8 text-center">
		{#if status === 'verifying'}
			<Loader2 size={28} class="mx-auto text-ember animate-spin mb-3" />
			<h1 class="text-lg font-bold text-ink">Confirming your email</h1>
			<p class="mt-1 text-sm text-ink-secondary">{message}</p>
		{:else if status === 'ok'}
			<CheckCircle2 size={32} class="mx-auto text-basil mb-3" />
			<h1 class="text-xl font-bold text-ink">Email verified</h1>
			<p class="mt-2 text-sm text-ink-secondary">{message}</p>
			<a
				href="/auth/login"
				class="mt-6 inline-flex px-5 py-2.5 rounded-lg bg-ember text-white text-sm font-semibold"
			>
				Sign In Now
			</a>
		{:else}
			<AlertCircle size={32} class="mx-auto text-danger mb-3" />
			<h1 class="text-xl font-bold text-ink">Verification failed</h1>
			<p class="mt-2 text-sm text-danger">{message}</p>
			<a
				href="/auth/login"
				class="mt-6 inline-flex px-5 py-2.5 rounded-lg border border-border text-sm font-medium text-ink"
			>
				Back to Sign In
			</a>
		{/if}
	</div>
</div>
