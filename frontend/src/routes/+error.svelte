<script lang="ts">
	import { page as state } from '$app/state';
	import { toStore } from 'svelte/store';
	const page = toStore(() => ({ status: state.status, error: state.error }));
	import { auth } from '$lib/stores/auth';
	import { AlertTriangle, ArrowLeft, Home, UtensilsCrossed } from 'lucide-svelte';

	$: status = $page.status || 404;
	$: isKitchenRole = $auth.user?.role === 'admin' || $auth.user?.role === 'kitchen_staff';

	function errorTitle(code: number): string {
		if (code === 404) return 'Page not found';
		if (code === 403) return 'Access restricted';
		if (code === 401) return 'Sign in required';
		if (code >= 500) return 'Something went wrong';
		return 'Unable to load this page';
	}

	function errorDescription(code: number, rawMessage?: string): string {
		if (code === 404) {
			return 'The link you followed may be outdated or the page no longer exists.';
		}
		if (code === 403) {
			return 'You do not have permission to open this area with your current account.';
		}
		if (code === 401) {
			return 'Please sign in to continue to this page.';
		}
		if (code >= 500) {
			return 'An unexpected error interrupted your request. Please try again in a moment.';
		}
		return rawMessage || 'Please verify the address or return to the main page.';
	}
</script>

<div class="max-w-xl mx-auto px-4 sm:px-6 py-20">
	<div class="bg-surface border border-border rounded-2xl p-8 sm:p-10 text-center space-y-5">
		<div class="inline-flex items-center justify-center w-12 h-12 rounded-xl bg-ember-soft text-ember mx-auto">
			<AlertTriangle size={22} strokeWidth={1.5} />
		</div>

		<div class="space-y-2">
			<p class="font-mono text-xs font-medium text-ink-muted tabular-nums">Error {status}</p>
			<h1 class="text-2xl font-semibold tracking-tight text-ink">{errorTitle(status)}</h1>
			<p class="text-sm text-ink-secondary leading-relaxed">
				{errorDescription(status, $page.error?.message)}
			</p>
		</div>

		<div class="pt-2 flex flex-wrap items-center justify-center gap-3">
			{#if isKitchenRole}
				<a
					href="/kitchen"
					class="h-10 px-5 rounded-lg bg-ember hover:bg-ember-hover text-white text-xs font-semibold inline-flex items-center gap-2 transition-colors"
				>
					<ArrowLeft size={14} />
					<span>Back to Partner Console</span>
				</a>
			{:else}
				<a
					href="/"
					class="h-10 px-5 rounded-lg bg-ember hover:bg-ember-hover text-white text-xs font-semibold inline-flex items-center gap-2 transition-colors"
				>
					<Home size={14} />
					<span>Go Home</span>
				</a>
				<a
					href="/menu"
					class="h-10 px-5 rounded-lg bg-surface border border-border hover:bg-subtle text-ink text-xs font-medium inline-flex items-center gap-2 transition-colors"
				>
					<UtensilsCrossed size={14} />
					<span>Browse Menu</span>
				</a>
			{/if}
		</div>
	</div>
</div>
