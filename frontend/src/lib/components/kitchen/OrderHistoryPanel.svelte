<script lang="ts">
	import { onDestroy, onMount } from 'svelte';
	import { apiFetch, ApiError, formatMoney } from '$lib/api';
	import type { Order } from '$lib/types';
	import {
		Check,
		Clock,
		Download,
		MapPin,
		Package,
		Phone,
		Receipt,
		Search,
		User,
		X
	} from 'lucide-svelte';

	export let isAdmin = false;
	export let initialSelectedId = '';

	const endpoint = '/api/v1/kitchen/order-history';
	const pageSize = 30;

	let orders: Order[] = [];
	let searchQuery = '';
	let statusFilter: 'all' | 'delivered' | 'cancelled' | 'active' = 'all';
	let dateFilter: 'all' | 'today' | '7d' | '30d' = 'all';
	let selectedId = '';
	let focusedOrder: Order | null = null;
	let focusError = '';
	let loading = true;
	let hasMore = false;
	let offset = 0;
	let errorMsg = '';
	let mounted = false;
	let filters = new URLSearchParams();
	let debounce: ReturnType<typeof setTimeout> | undefined;
	let pageRequest: AbortController | undefined;
	let focusRequest: AbortController | undefined;

	$: if (mounted) applyFilters(searchQuery, statusFilter, dateFilter);
	$: selected =
		orders.find((order) => order.id === selectedId) ??
		(focusedOrder?.id === selectedId ? focusedOrder : null) ??
		orders[0] ??
		null;
	$: exportUrl = csvUrl(filters);

	onMount(() => {
		if (initialSelectedId) {
			selectedId = initialSelectedId;
			void loadFocusedOrder(initialSelectedId);
		}
		mounted = true;
	});

	onDestroy(() => {
		clearTimeout(debounce);
		pageRequest?.abort();
		focusRequest?.abort();
	});

	function makeFilters(query: string, status: typeof statusFilter, range: typeof dateFilter) {
		const params = new URLSearchParams({ status });
		if (query.trim()) params.set('q', query.trim());
		if (range !== 'all') {
			const start = new Date();
			if (range === 'today') start.setHours(0, 0, 0, 0);
			else start.setDate(start.getDate() - (range === '7d' ? 7 : 30));
			params.set('from', start.toISOString());
		}
		return params;
	}

	function csvUrl(activeFilters: URLSearchParams) {
		const params = new URLSearchParams(activeFilters);
		params.set('format', 'csv');
		return `${endpoint}?${params}`;
	}

	function applyFilters(query: string, status: typeof statusFilter, range: typeof dateFilter) {
		const firstLoad = !filters.has('status');
		if (!firstLoad) {
			focusRequest?.abort();
			focusedOrder = null;
			focusError = '';
			selectedId = '';
		}
		clearTimeout(debounce);
		pageRequest?.abort();
		filters = makeFilters(query, status, range);
		orders = [];
		hasMore = false;
		offset = 0;
		loading = true;
		errorMsg = '';
		if (firstLoad) void loadPage(0);
		else debounce = setTimeout(() => void loadPage(0), 250);
	}

	export function refresh() {
		clearTimeout(debounce);
		filters = makeFilters(searchQuery, statusFilter, dateFilter);
		if (focusedOrder && focusedOrder.id === selectedId) void loadFocusedOrder(focusedOrder.id);
		void loadPage(0);
	}

	async function loadFocusedOrder(id: string) {
		focusRequest?.abort();
		const request = new AbortController();
		focusRequest = request;
		focusError = '';
		try {
			const order = await apiFetch<Order>(`/api/v1/orders/${encodeURIComponent(id)}`, {
				signal: request.signal
			});
			if (!request.signal.aborted) focusedOrder = order;
		} catch (e) {
			if (!request.signal.aborted) {
				focusError = e instanceof ApiError ? e.message : 'Unable to open this order.';
			}
		}
	}

	async function loadPage(nextOffset: number) {
		pageRequest?.abort();
		const request = new AbortController();
		pageRequest = request;
		const params = new URLSearchParams(filters);
		params.set('limit', String(pageSize));
		params.set('offset', String(nextOffset));
		loading = true;
		errorMsg = '';
		try {
			const page = await apiFetch<{ orders: Order[]; has_more: boolean }>(
				`${endpoint}?${params}`,
				{ signal: request.signal }
			);
			if (request.signal.aborted) return;
			orders = page.orders;
			hasMore = page.has_more;
			offset = nextOffset;
		} catch (e) {
			if (!request.signal.aborted) {
				errorMsg = e instanceof ApiError ? e.message : 'Unable to load order history.';
			}
		} finally {
			if (!request.signal.aborted) loading = false;
		}
	}

	function formatTimeOnly(iso: string | null): string {
		if (!iso) return '—';
		return new Date(iso).toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' });
	}

	function formatListDate(iso: string): string {
		return new Date(iso).toLocaleString([], {
			day: '2-digit',
			month: 'short',
			hour: '2-digit',
			minute: '2-digit'
		});
	}

	function durationText(order: Order): string {
		const endIso = order.delivered_at ?? order.cancelled_at;
		if (!endIso) return `Est ${order.estimated_prep_minutes}m`;
		const mins = Math.max(
			1,
			Math.round((new Date(endIso).getTime() - new Date(order.created_at).getTime()) / 60_000)
		);
		const hrs = Math.floor(mins / 60);
		const rem = mins % 60;
		return hrs > 0
			? `Completed in ${hrs}h ${rem}m`
			: `Completed in ${mins} min`;
	}

	function statusPill(status: string): string {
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

	function buildTimelineSteps(order: Order) {
		if (order.status === 'cancelled') {
			return [
				{ label: 'Placed', time: order.created_at, done: true, cancelled: false },
				{ label: 'Cancelled', time: order.cancelled_at ?? order.updated_at, done: true, cancelled: true }
			];
		}
		const base = [
			{ label: 'Placed', time: order.created_at, done: true, cancelled: false },
			{ label: 'Accepted', time: order.accepted_at, done: !!order.accepted_at, cancelled: false },
			{ label: 'Preparing', time: order.preparing_at, done: !!order.preparing_at, cancelled: false },
			{ label: 'Ready', time: order.ready_at, done: !!order.ready_at, cancelled: false }
		];
		if (order.fulfillment_type === 'delivery') {
			base.push({
				label: 'Out for delivery',
				time: order.dispatched_at,
				done: !!order.dispatched_at,
				cancelled: false
			});
			base.push({
				label: 'Delivered',
				time: order.delivered_at,
				done: !!order.delivered_at,
				cancelled: false
			});
		} else {
			base.push({
				label: 'Picked up',
				time: order.delivered_at,
				done: !!order.delivered_at,
				cancelled: false
			});
		}
		return base;
	}
</script>

<div class="space-y-4">
	<!-- Filter & Search Controls -->
	<div class="bg-surface border border-border rounded-xl p-4 flex flex-wrap items-center justify-between gap-3">
		<div class="relative flex-1 min-w-[220px] max-w-md">
			<Search size={15} class="absolute left-3 top-1/2 -translate-y-1/2 text-ink-muted" />
			<input
				type="search"
				bind:value={searchQuery}
				aria-label="Search orders"
				placeholder="Search order ID, customer, or dish"
				class="w-full pl-9 pr-3 py-2 rounded-lg border border-border bg-canvas text-xs text-ink placeholder:text-ink-muted focus:outline-none focus:border-ember"
			/>
		</div>

		<div class="flex flex-wrap items-center gap-2">
			<select
				bind:value={dateFilter}
				aria-label="Date range"
				class="px-3 py-2 rounded-lg border border-border bg-canvas text-xs text-ink"
			>
				<option value="all">All dates</option>
				<option value="today">Today</option>
				<option value="7d">Last 7 days</option>
				<option value="30d">Last 30 days</option>
			</select>

			<select
				bind:value={statusFilter}
				aria-label="Status filter"
				class="px-3 py-2 rounded-lg border border-border bg-canvas text-xs text-ink"
			>
				<option value="all">All statuses</option>
				<option value="delivered">Delivered</option>
				<option value="cancelled">Cancelled</option>
				<option value="active">Active in kitchen</option>
			</select>

			<a
				href={exportUrl}
				download
				class="px-3 py-2 rounded-lg border border-border bg-canvas hover:bg-subtle text-xs font-medium text-ink inline-flex items-center gap-1.5 transition-colors"
			>
				<Download size={14} />
				<span>Export CSV</span>
			</a>
		</div>
	</div>

	{#if errorMsg || focusError}
		<p role="alert" class="rounded-xl border border-danger-border bg-danger-soft p-4 text-sm text-danger">
			{errorMsg || focusError}
		</p>
	{/if}

	{#if loading && orders.length === 0 && !selected}
		<p class="rounded-xl border border-border bg-surface p-4 text-sm text-ink-secondary" role="status">
			Loading orders…
		</p>
	{:else if orders.length === 0 && !selected && !errorMsg}
		<div class="bg-surface border border-border rounded-xl p-10 text-center text-sm text-ink-secondary">
			No orders match the current filters.
		</div>
	{:else if orders.length || selected}
		<div class="grid grid-cols-1 lg:grid-cols-12 gap-4 items-start">
			<!-- Left List Pane -->
			<div class="lg:col-span-5 bg-surface border border-border rounded-xl divide-y divide-border overflow-hidden max-h-[72vh] overflow-y-auto">
				{#each orders as ord (ord.id)}
					{@const active = selected?.id === ord.id}
					<button
						type="button"
						on:click={() => (selectedId = ord.id)}
						class="w-full text-left p-4 transition-colors space-y-2 border-l-2 {active
							? 'bg-subtle border-l-ember'
							: 'border-l-transparent hover:bg-subtle/50'}"
					>
						<div class="flex items-center justify-between gap-2">
							<span class="px-2 py-0.5 rounded text-[11px] font-semibold uppercase {statusPill(ord.status)}">
								{ord.status === 'delivered' ? 'Delivered' : ord.status.replaceAll('_', ' ')}
							</span>
							<span class="text-[11px] text-ink-muted tabular-nums">{formatListDate(ord.created_at)}</span>
						</div>

						<div class="flex items-center justify-between gap-2">
							<span class="font-mono text-xs font-semibold text-ink">ID: {ord.order_number}</span>
							<span class="text-xs text-ink-secondary truncate">By {ord.customer_name}</span>
						</div>

						<div class="flex items-center justify-between gap-3 text-xs pt-0.5">
							<span class="text-ink-muted truncate">
								{ord.items.map((i) => `${i.quantity}× ${i.item_name}`).join(', ')}
							</span>
							<span class="font-medium text-ink tabular-nums shrink-0">{formatMoney(ord.total_cents)}</span>
						</div>
					</button>
				{/each}
			</div>

			<!-- Right Order Detail Pane -->
			{#if selected}
				{@const timelineSteps = buildTimelineSteps(selected)}
				<div class="lg:col-span-7 bg-surface border border-border rounded-xl p-5 space-y-6">
					<!-- Header -->
					<div class="flex flex-wrap items-center justify-between gap-3 pb-4 border-b border-border">
						<div class="flex items-center gap-2.5">
							<span class="px-2.5 py-1 rounded text-xs font-semibold uppercase {statusPill(selected.status)}">
								{selected.status.replaceAll('_', ' ')}
							</span>
							<span class="font-mono text-sm font-semibold text-ink">{selected.order_number}</span>
							<span class="px-2 py-0.5 rounded bg-subtle text-[11px] text-ink-secondary capitalize">
								{selected.channel.replace('_', ' ')}
							</span>
						</div>
					</div>

					<!-- Order Timeline (Connected horizontal stepper matching Zomato Partner) -->
					<div class="space-y-4">
						<div class="flex items-center justify-between text-xs">
							<span class="font-medium text-ink-secondary uppercase tracking-wider">Order Timeline</span>
							<span class="text-ink-muted inline-flex items-center gap-1 tabular-nums">
								<Clock size={12} />
								{durationText(selected)}
							</span>
						</div>

						<div class="overflow-x-auto pb-1">
							<div class="flex items-start min-w-[480px] pt-1">
								{#each timelineSteps as step, idx}
									<div class="relative flex-1 flex flex-col items-center text-center px-1">
										{#if idx > 0}
											<div
												class="absolute top-3.5 right-1/2 w-full h-0.5 {step.done
													? step.cancelled
														? 'bg-danger'
														: 'bg-basil'
													: 'bg-border'}"
											></div>
										{/if}

										<span
											class="relative z-10 w-7 h-7 rounded-full flex items-center justify-center ring-4 ring-surface {step.cancelled
												? 'bg-danger text-white'
												: step.done
													? 'bg-basil text-white'
													: 'bg-subtle border border-border text-ink-muted'}"
										>
											{#if step.cancelled}
												<X size={13} strokeWidth={2.25} />
											{:else if step.done}
												<Check size={13} strokeWidth={2.25} />
											{:else}
												<Clock size={12} strokeWidth={1.75} />
											{/if}
										</span>

										<span class="mt-2.5 text-xs font-medium leading-tight {step.done ? 'text-ink' : 'text-ink-muted'}">
											{step.label}
										</span>
										<span class="mt-0.5 text-[11px] font-mono text-ink-muted tabular-nums">
											{formatTimeOnly(step.time)}
										</span>
									</div>
								{/each}
							</div>
						</div>

						{#if selected.cancellation_reason}
							<p class="text-xs text-danger bg-danger-soft border border-danger-border rounded-lg px-3 py-2">
								Cancellation reason: {selected.cancellation_reason}
							</p>
						{/if}
					</div>

					<!-- Order Details & Tax Bill -->
					<div class="space-y-3 pt-4 border-t border-border">
						<div class="flex items-center justify-between">
							<span class="text-xs font-medium text-ink-secondary uppercase tracking-wider flex items-center gap-1.5">
								<Receipt size={13} />
								Order Details
							</span>
							<span class="text-xs text-ink-muted tabular-nums">
								{selected.items.reduce((acc, i) => acc + i.quantity, 0)} items
							</span>
						</div>

						<ul class="divide-y divide-border text-xs">
							{#each selected.items as item}
								<li class="py-2.5 flex items-start justify-between gap-4">
									<div>
										<p class="font-medium text-ink">
											{item.quantity} × {item.item_name}
											<span class="text-ink-muted font-normal">({item.variant_name})</span>
										</p>
										{#if item.add_ons.length > 0}
											<p class="text-[11px] text-ink-secondary mt-0.5">
												+ {item.add_ons.map((a) => a.name).join(', ')}
											</p>
										{/if}
									</div>
									<span class="font-mono font-medium text-ink tabular-nums">
										{formatMoney(item.line_total_cents)}
									</span>
								</li>
							{/each}
						</ul>

						<dl class="pt-3 border-t border-border space-y-1.5 text-xs tabular-nums">
							<div class="flex justify-between text-ink-secondary">
								<dt>Subtotal</dt>
								<dd>{formatMoney(selected.subtotal_cents)}</dd>
							</div>
							{#if selected.packaging_fee_cents > 0}
								<div class="flex justify-between text-ink-secondary">
									<dt>Packaging charges</dt>
									<dd>{formatMoney(selected.packaging_fee_cents)}</dd>
								</div>
							{/if}
							{#if selected.delivery_fee_cents > 0}
								<div class="flex justify-between text-ink-secondary">
									<dt>Delivery fee</dt>
									<dd>{formatMoney(selected.delivery_fee_cents)}</dd>
								</div>
							{/if}
							<div class="flex justify-between text-ink-secondary">
								<dt>Taxes</dt>
								<dd>{formatMoney(selected.tax_cents)}</dd>
							</div>
							{#if selected.discount_cents > 0}
								<div class="flex justify-between text-basil">
									<dt>Discount</dt>
									<dd>-{formatMoney(selected.discount_cents)}</dd>
								</div>
							{/if}
							<div class="flex justify-between items-center pt-2 border-t border-border text-sm font-semibold text-ink">
								<dt class="inline-flex items-center gap-2">
									<span>Total Bill</span>
									<span class="px-1.5 py-0.5 rounded bg-subtle text-[10px] font-medium uppercase text-ink-secondary">
										{selected.payment_status}
									</span>
								</dt>
								<dd class="font-mono">{formatMoney(selected.total_cents)}</dd>
							</div>
						</dl>
					</div>

					<!-- Customer & Unit Economics Details -->
					<div class="grid grid-cols-1 sm:grid-cols-2 gap-4 pt-4 border-t border-border text-xs">
						<div class="p-3.5 rounded-xl bg-canvas border border-border space-y-2">
							<p class="font-medium text-ink-secondary uppercase tracking-wider flex items-center gap-1.5">
								<User size={13} />
								Customer Details
							</p>
							<p class="font-semibold text-ink">{selected.customer_name}</p>
							{#if selected.customer_phone}
								<p class="text-ink-secondary inline-flex items-center gap-1.5">
									<Phone size={12} />
									{selected.customer_phone}
								</p>
							{/if}
							{#if selected.fulfillment_type === 'delivery' && selected.delivery_address}
								<p class="text-ink-secondary flex items-start gap-1.5">
									<MapPin size={12} class="shrink-0 mt-0.5 text-ember" />
									<span>
										{#if selected.address_details}<strong class="text-ink">{selected.address_details}</strong> · {/if}
										{selected.delivery_address}
									</span>
								</p>
							{:else}
								<p class="text-ink-secondary inline-flex items-center gap-1.5">
									<Package size={12} />
									Self-Pickup at Kitchen Counter
								</p>
							{/if}
						</div>

						{#if isAdmin}
							<div class="p-3.5 rounded-xl bg-canvas border border-border space-y-1.5 tabular-nums">
								<p class="font-medium text-ink-secondary uppercase tracking-wider mb-2">Unit Economics</p>
								<div class="flex justify-between text-ink-secondary">
									<span>Platform commission</span>
									<span>-{formatMoney(selected.platform_commission_cents ?? 0)}</span>
								</div>
								<div class="flex justify-between text-ink-secondary">
									<span>Net payout</span>
									<span>{formatMoney(selected.net_payout_cents ?? selected.total_cents)}</span>
								</div>
								<div class="flex justify-between text-ink-secondary">
									<span>Recipe &amp; pack COGS</span>
									<span>-{formatMoney(selected.total_cogs_cents ?? 0)}</span>
								</div>
								<div class="flex justify-between pt-1.5 border-t border-border font-semibold text-basil">
									<span>Net profit</span>
									<span>{formatMoney(selected.net_profit_cents ?? 0)}</span>
								</div>
							</div>
						{/if}
					</div>
				</div>
			{/if}
		</div>
	{/if}

	{#if offset > 0 || hasMore}
		<div class="flex justify-end gap-2">
			<button
				type="button"
				disabled={loading || offset === 0}
				on:click={() => loadPage(offset - pageSize)}
				class="rounded-lg border border-border bg-surface px-3 py-2 text-xs font-medium text-ink hover:bg-subtle disabled:opacity-60"
			>
				Previous page
			</button>
			<button
				type="button"
				disabled={loading || !hasMore}
				on:click={() => loadPage(offset + pageSize)}
				class="rounded-lg border border-border bg-surface px-3 py-2 text-xs font-medium text-ink hover:bg-subtle disabled:opacity-60"
			>
				Next page
			</button>
		</div>
	{/if}
</div>
