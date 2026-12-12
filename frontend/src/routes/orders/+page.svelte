<script lang="ts">
	import { onMount } from 'svelte';
	import { apiFetch, ApiError, formatMoney, formatRelativeTime } from '$lib/api';
	import type { Order } from '$lib/types';
	import { Archive, ArrowRight, Clock, Flame, Package } from 'lucide-svelte';

	let orders: Order[] = [];
	let loading = true;
	let errorMsg = '';
	let activeTab: 'active' | 'history' = 'active';

	onMount(async () => {
		try {
			const res = await apiFetch<{ orders: Order[] }>('/api/v1/orders');
			orders = res.orders;
		} catch (e) {
			errorMsg = e instanceof ApiError ? e.message : 'Please sign in to view your orders.';
		} finally {
			loading = false;
		}
	});

	$: activeOrders = orders.filter((o) => o.status !== 'delivered' && o.status !== 'cancelled');
	$: historyOrders = orders.filter((o) => o.status === 'delivered' || o.status === 'cancelled');
	$: shownOrders = activeTab === 'active' ? activeOrders : historyOrders;

	function badgeClass(status: string): string {
		switch (status) {
			case 'delivered':
				return 'bg-basil-soft text-basil';
			case 'cancelled':
				return 'bg-danger-soft text-danger';
			case 'pending':
				return 'bg-warn-soft text-warn';
			default:
				return 'bg-ember-soft text-ember';
		}
	}
</script>

<div class="max-w-4xl mx-auto px-4 sm:px-6 py-8">
	<div class="flex flex-col sm:flex-row sm:items-center justify-between gap-4 mb-6">
		<div>
			<h1 class="text-2xl font-semibold tracking-tight text-ink">My Orders</h1>
			<p class="text-sm text-ink-secondary">Track live kitchen preparation and review past orders.</p>
		</div>
		<a href="/menu" class="px-4 py-2 rounded-xl bg-ink text-canvas text-xs font-semibold self-start sm:self-auto">
			Browse Menu
		</a>
	</div>

	{#if !loading && !errorMsg}
		<div class="inline-flex p-1 rounded-xl bg-surface border border-border mb-5">
			<button
				type="button"
				on:click={() => (activeTab = 'active')}
				class="px-3.5 py-1.5 rounded-lg text-xs font-semibold inline-flex items-center gap-1.5 transition-colors {activeTab === 'active'
					? 'bg-ink text-canvas'
					: 'text-ink-secondary hover:text-ink'}"
			>
				<Flame size={14} />
				Active Orders ({activeOrders.length})
			</button>
			<button
				type="button"
				on:click={() => (activeTab = 'history')}
				class="px-3.5 py-1.5 rounded-lg text-xs font-semibold inline-flex items-center gap-1.5 transition-colors {activeTab === 'history'
					? 'bg-ink text-canvas'
					: 'text-ink-secondary hover:text-ink'}"
			>
				<Archive size={14} />
				Completed & Cancelled ({historyOrders.length})
			</button>
		</div>
	{/if}

	{#if loading}
		<div class="space-y-3">
			{#each [1, 2] as _}
				<div class="h-28 rounded-xl bg-surface animate-pulse"></div>
			{/each}
		</div>
	{:else if errorMsg}
		<div class="bg-surface border border-border rounded-xl p-8 text-center">
			<p class="text-sm font-medium text-ink">{errorMsg}</p>
			<a href="/auth/login" class="mt-4 inline-flex px-4 py-2 rounded-lg bg-ember text-white text-sm font-semibold">
				Sign In
			</a>
		</div>
	{:else if shownOrders.length === 0}
		<div class="bg-surface border border-border rounded-xl p-10 text-center">
			<Package size={28} class="mx-auto text-ink-muted mb-2" />
			<p class="text-base font-medium text-ink">
				{activeTab === 'active' ? 'No active orders right now' : 'No completed or cancelled orders yet'}
			</p>
			<p class="mt-1 text-sm text-ink-secondary">
				{activeTab === 'active'
					? 'Explore our menu to place a freshly cooked meal.'
					: 'Completed deliveries and cancelled orders will appear here.'}
			</p>
		</div>
	{:else}
		<div class="space-y-3">
			{#each shownOrders as order (order.id)}
				<a
					href="/orders/{order.id}"
					class="kitchen-ticket p-4 sm:p-5 flex flex-col sm:flex-row sm:items-center justify-between gap-4 block"
				>
					<div>
						<div class="flex items-center gap-2.5 flex-wrap">
							<span class="font-mono text-sm font-bold text-ink">{order.order_number}</span>
							<span class="px-2.5 py-0.5 rounded-full text-xs font-semibold capitalize {badgeClass(order.status)}">
								{order.status === 'delivered' ? 'Completed' : order.status.replaceAll('_', ' ')}
							</span>
							<span class="text-xs text-ink-muted inline-flex items-center gap-1">
								<Clock size={12} />
								{formatRelativeTime(order.created_at)}
							</span>
						</div>
						<p class="mt-2 text-sm text-ink-secondary">
							{order.items.map((i) => `${i.quantity}× ${i.item_name}`).join(' · ')}
						</p>
					</div>

					<div class="flex items-center justify-between sm:justify-end gap-4">
						<span class="text-base font-semibold tabular-nums text-ink">{formatMoney(order.total_cents)}</span>
						<span class="inline-flex items-center gap-1 text-xs font-semibold text-ember">
							{activeTab === 'active' ? 'Track Live' : 'View Receipt'}
							<ArrowRight size={14} />
						</span>
					</div>
				</a>
			{/each}
		</div>
	{/if}
</div>
