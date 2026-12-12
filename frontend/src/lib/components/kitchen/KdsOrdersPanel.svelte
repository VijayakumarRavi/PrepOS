<script lang="ts">
	import { createEventDispatcher, tick } from 'svelte';
	import { apiFetch, ApiError, formatMoney, formatRelativeTime } from '$lib/api';
	import type {
		KdsBatchItem,
		KitchenSettings,
		MenuItem,
		Order,
		OrderItem,
		OrderStatus
	} from '$lib/types';
	import {
		AlertTriangle,
		Archive,
		Check,
		ChefHat,
		Clock,
		Eye,
		Flame,
		PackageCheck,
		Plus,
		Power,
		Truck,
		UtensilsCrossed,
		X
	} from 'lucide-svelte';

	const dialogExtraAttrs: Record<string, string> = { closedby: 'any' };

	export let orders: Order[] = [];
	export let batchSummary: KdsBatchItem[] = [];
	export let settings: KitchenSettings | null = null;
	export let menuItems: MenuItem[] = [];
	export let isAdmin = false;
	export let refreshMenu: () => Promise<void>;

	const dispatch = createEventDispatcher<{ refresh: void }>();

	type ActiveFilter = 'all' | 'pending' | 'preparing' | 'ready' | 'out_for_delivery';
	type HistoryFilter = 'all' | 'delivered' | 'cancelled';

	// Top-level separation: Active Kitchen Queue vs Completed/Cancelled History
	let queueMode: 'active' | 'history' = 'active';
	let activeFilter: ActiveFilter = 'all';
	let historyFilter: HistoryFilter = 'all';

	const ACTIVE_TABS: Array<{ id: ActiveFilter; label: string }> = [
		{ id: 'all', label: 'All Active' },
		{ id: 'pending', label: 'New Pending' },
		{ id: 'preparing', label: 'Preparing' },
		{ id: 'ready', label: 'Packed / Ready' },
		{ id: 'out_for_delivery', label: 'Out for Delivery' }
	];

	const HISTORY_TABS: Array<{ id: HistoryFilter; label: string }> = [
		{ id: 'all', label: 'Recent Orders' },
		{ id: 'delivered', label: 'Completed' },
		{ id: 'cancelled', label: 'Cancelled' }
	];

	let busyOrderId = '';
	let errorMsg = '';

	// Partner / Aggregator order logging modal
	let showPartnerModal = false;
	let openingPartnerModal = false;
	let partnerChannel = 'swiggy';
	let partnerCustomerName = '';
	let partnerDishId = '';
	let partnerVariantId = '';
	let partnerQty = 1;
	let partnerNotes = '';
	let submittingPartner = false;

	// Dish preview dialog for kitchen staff
	let previewDialogEl: HTMLDialogElement | null = null;
	let previewPressedOutside = false;
	let previewOrderItem: OrderItem | null = null;
	let previewMenuDish: MenuItem | null = null;

	function findDish(orderItem: OrderItem): MenuItem | null {
		return (
			menuItems.find((m) => m.id === orderItem.menu_item_id) ??
			menuItems.find((m) => m.name.toLowerCase() === orderItem.item_name.toLowerCase()) ??
			null
		);
	}

	async function openDishPreview(orderItem: OrderItem) {
		previewOrderItem = orderItem;
		previewMenuDish = findDish(orderItem);
		await tick();
		previewDialogEl?.showModal();
	}

	function closeDishPreview() {
		previewDialogEl?.close();
		previewOrderItem = null;
		previewMenuDish = null;
	}

	function isPreviewOutside(e: PointerEvent): boolean {
		if (!previewDialogEl) return false;
		const r = previewDialogEl.getBoundingClientRect();
		return e.clientX < r.left || e.clientX > r.right || e.clientY < r.top || e.clientY > r.bottom;
	}

	$: activeOrders = orders.filter((o) =>
		['pending', 'accepted', 'preparing', 'ready', 'out_for_delivery'].includes(o.status)
	);
	$: historyOrders = orders.filter((o) => o.status === 'delivered' || o.status === 'cancelled');

	$: displayedOrders =
		queueMode === 'active'
			? activeOrders.filter((o) => {
					if (activeFilter === 'all') return true;
					if (activeFilter === 'preparing') return o.status === 'preparing' || o.status === 'accepted';
					return o.status === activeFilter;
				})
			: historyOrders.filter((o) => (historyFilter === 'all' ? true : o.status === historyFilter));

	$: pendingCount = activeOrders.filter((o) => o.status === 'pending').length;
	$: preparingCount = activeOrders.filter(
		(o) => o.status === 'preparing' || o.status === 'accepted'
	).length;
	$: readyCount = activeOrders.filter(
		(o) => o.status === 'ready' || o.status === 'out_for_delivery'
	).length;

	$: availableDishes = menuItems.filter((item) => item.is_available && item.is_active);
	$: if (!availableDishes.some((item) => item.id === partnerDishId)) {
		partnerDishId = availableDishes[0]?.id ?? '';
	}
	$: selectedMenuDish = availableDishes.find((m) => m.id === partnerDishId);
	$: if (selectedMenuDish && !selectedMenuDish.variants.some((v) => v.id === partnerVariantId)) {
		partnerVariantId = selectedMenuDish.variants[0]?.id ?? '';
	}

	function nextStatusAction(order: Order): { status: OrderStatus; label: string } | null {
		switch (order.status) {
			case 'pending':
				// Accepting a new order moves it directly to the preparing state
				return { status: 'preparing', label: 'Accept & Start Preparing' };
			case 'accepted':
				return { status: 'preparing', label: 'Start Preparing' };
			case 'preparing':
				return { status: 'ready', label: 'Mark Packed & Ready' };
			case 'ready':
				return order.fulfillment_type === 'pickup'
					? { status: 'delivered', label: 'Complete Pickup' }
					: { status: 'out_for_delivery', label: 'Dispatch Rider' };
			case 'out_for_delivery':
				return { status: 'delivered', label: 'Mark Delivered' };
			default:
				return null;
		}
	}

	function channelBadge(channel: string): string {
		switch (channel) {
			case 'swiggy':
				return 'bg-ember-soft text-ember';
			case 'zomato':
				return 'bg-danger-soft text-danger';
			case 'ubereats':
				return 'bg-basil-soft text-basil';
			case 'walk_in':
				return 'bg-subtle text-ink-secondary';
			default:
				return 'bg-ember-soft text-ember';
		}
	}

	async function advance(order: Order, target: OrderStatus) {
		errorMsg = '';
		busyOrderId = order.id;
		try {
			await apiFetch(`/api/v1/kitchen/orders/${order.id}/status`, {
				method: 'PATCH',
				body: JSON.stringify({ status: target })
			});
			dispatch('refresh');
		} catch (e) {
			errorMsg = e instanceof ApiError ? e.message : 'Status update failed.';
		} finally {
			busyOrderId = '';
		}
	}

	async function toggleAcceptingOrders() {
		if (!settings || !isAdmin) return;
		try {
			await apiFetch('/api/v1/kitchen/settings', {
				method: 'PATCH',
				body: JSON.stringify({ is_accepting_orders: !settings.is_accepting_orders })
			});
			dispatch('refresh');
		} catch (e) {
			errorMsg = e instanceof ApiError ? e.message : 'Failed to toggle kitchen status.';
		}
	}

	async function openPartnerModal() {
		openingPartnerModal = true;
		errorMsg = '';
		try {
			await refreshMenu();
			showPartnerModal = true;
		} catch (e) {
			errorMsg = e instanceof ApiError ? e.message : 'Could not refresh the menu.';
		} finally {
			openingPartnerModal = false;
		}
	}

	async function submitPartnerOrder() {
		if (!partnerDishId || !partnerVariantId || !partnerCustomerName.trim()) return;
		submittingPartner = true;
		errorMsg = '';
		try {
			await apiFetch('/api/v1/kitchen/orders', {
				method: 'POST',
				body: JSON.stringify({
					channel: partnerChannel,
					customer_name: partnerCustomerName,
					fulfillment_type: partnerChannel === 'walk_in' ? 'pickup' : 'delivery',
					kitchen_notes: partnerNotes,
					items: [{ menu_item_id: partnerDishId, variant_id: partnerVariantId, quantity: Number(partnerQty) }]
				})
			});
			showPartnerModal = false;
			partnerCustomerName = '';
			partnerNotes = '';
			partnerQty = 1;
			queueMode = 'active';
			dispatch('refresh');
		} catch (e) {
			errorMsg = e instanceof ApiError ? e.message : 'Could not log partner order.';
		} finally {
			submittingPartner = false;
		}
	}
</script>

<div class="space-y-5">
	<!-- Top Kitchen Control Bar -->
	<div class="bg-surface border border-border rounded-xl p-4 flex flex-wrap items-center justify-between gap-4">
		<div class="flex flex-wrap items-center gap-2.5">
			<div class="flex items-center gap-2 px-3 py-1.5 rounded-lg bg-warn-soft text-warn text-xs font-semibold tabular-nums">
				<AlertTriangle size={14} />
				<span>{pendingCount} Pending</span>
			</div>
			<div class="flex items-center gap-2 px-3 py-1.5 rounded-lg bg-ember-soft text-ember text-xs font-semibold tabular-nums">
				<Flame size={14} />
				<span>{preparingCount} Preparing</span>
			</div>
			<div class="flex items-center gap-2 px-3 py-1.5 rounded-lg bg-basil-soft text-basil text-xs font-semibold tabular-nums">
				<PackageCheck size={14} />
				<span>{readyCount} Ready / Out</span>
			</div>
		</div>

		<div class="flex items-center gap-2.5 flex-wrap">
			{#if isAdmin && settings}
				<button
					type="button"
					on:click={toggleAcceptingOrders}
					class="px-3 py-1.5 rounded-lg text-xs font-semibold inline-flex items-center gap-1.5 {settings.is_accepting_orders
						? 'bg-basil-soft text-basil'
						: 'bg-danger-soft text-danger'}"
				>
					<Power size={14} />
					{settings.is_accepting_orders ? 'Accepting Online Orders' : 'Kitchen Paused'}
				</button>
			{/if}

			<button
				type="button"
				on:click={openPartnerModal}
				disabled={openingPartnerModal}
				class="px-3.5 py-1.5 rounded-lg bg-ink text-canvas text-xs font-semibold inline-flex items-center gap-1.5 hover:opacity-90"
			>
				<Plus size={14} />
				Log Walk-In / Aggregator Order
			</button>
		</div>
	</div>

	{#if errorMsg}
		<div class="p-3 rounded-lg bg-danger-soft border border-danger-border text-danger text-xs font-medium">{errorMsg}</div>
	{/if}

	<!-- Active Kitchen Batch Prep Sheet -->
	{#if queueMode === 'active' && batchSummary.length > 0}
		<section class="bg-surface border border-border rounded-xl p-4">
			<h3 class="text-xs font-semibold text-ink-muted mb-2.5 inline-flex items-center gap-1.5">
				<ChefHat size={14} />
				Batch Prep Queue (Active Tickets)
			</h3>
			<div class="flex flex-wrap gap-2">
				{#each batchSummary as b}
					<div class="px-3 py-1.5 rounded-lg bg-subtle text-xs flex items-center gap-2">
						<span class="font-mono font-bold text-ember tabular-nums">{b.total_quantity}×</span>
						<span class="font-medium text-ink">{b.item_name}</span>
						<span class="text-ink-muted">({b.variant_name})</span>
					</div>
				{/each}
			</div>
		</section>
	{/if}

	<!-- Separate Top-Level Tabs: Active Kitchen Queue vs Completed & Cancelled -->
	<div class="flex flex-col sm:flex-row sm:items-center justify-between gap-3">
		<div class="inline-flex p-1 rounded-xl bg-surface border border-border self-start">
			<button
				type="button"
				on:click={() => (queueMode = 'active')}
				class="px-3.5 py-1.5 rounded-lg text-xs font-semibold inline-flex items-center gap-1.5 transition-colors {queueMode === 'active'
					? 'bg-ink text-canvas'
					: 'text-ink-secondary hover:text-ink'}"
			>
				<Flame size={14} />
				Active Kitchen ({activeOrders.length})
			</button>
			<button
				type="button"
				on:click={() => (queueMode = 'history')}
				class="px-3.5 py-1.5 rounded-lg text-xs font-semibold inline-flex items-center gap-1.5 transition-colors {queueMode === 'history'
					? 'bg-ink text-canvas'
					: 'text-ink-secondary hover:text-ink'}"
			>
				<Archive size={14} />
				Completed & Cancelled ({historyOrders.length})
			</button>
		</div>

		<!-- Sub-Filters per Tab -->
		{#if queueMode === 'active'}
			<div class="flex items-center gap-1.5 overflow-x-auto pb-1">
				{#each ACTIVE_TABS as tab}
					<button
						type="button"
						on:click={() => (activeFilter = tab.id)}
						class="px-3 py-1.5 rounded-lg text-xs font-medium whitespace-nowrap {activeFilter === tab.id
							? 'bg-ember-soft text-ember'
							: 'bg-surface text-ink-secondary hover:text-ink'}"
					>
						{tab.label}
					</button>
				{/each}
			</div>
		{:else}
			<div class="flex items-center gap-1.5">
				{#each HISTORY_TABS as tab}
					<button
						type="button"
						on:click={() => (historyFilter = tab.id)}
						class="px-3 py-1.5 rounded-lg text-xs font-medium whitespace-nowrap {historyFilter === tab.id
							? 'bg-ember-soft text-ember'
							: 'bg-surface text-ink-secondary hover:text-ink'}"
					>
						{tab.label}
					</button>
				{/each}
			</div>
		{/if}
	</div>

	<!-- KDS Ticket Grid -->
	{#if displayedOrders.length === 0}
		<div class="bg-surface border border-border rounded-xl p-10 text-center text-sm text-ink-secondary">
			{queueMode === 'active'
				? 'No active orders in this stage right now.'
				: 'No completed or cancelled orders match this filter.'}
		</div>
	{:else}
		<div class="grid grid-cols-1 md:grid-cols-2 xl:grid-cols-3 gap-4">
			{#each displayedOrders as order (order.id)}
				{@const nextAct = nextStatusAction(order)}
				<article class="kitchen-ticket p-4 flex flex-col justify-between gap-4 {order.status === 'pending' ? 'ring-1 ring-warn-border' : ''}">
					<div>
						<div class="flex items-start justify-between gap-2 pb-3 border-b border-border">
							<div>
								<div class="flex items-center gap-2">
									<span class="font-mono text-sm font-bold text-ink">{order.order_number}</span>
									<span class="px-2 py-0.5 rounded text-[11px] font-semibold uppercase {channelBadge(order.channel)}">
										{order.channel.replace('_', ' ')}
									</span>
								</div>
								<p class="text-xs font-semibold text-ink mt-1">{order.customer_name}</p>
								<p class="text-[11px] text-ink-muted capitalize">
									{order.fulfillment_type}
									{#if order.address_details}
										· {order.address_details}
									{/if}
									· {order.delivery_address || 'Counter pickup'}
								</p>
							</div>

							<div class="text-right shrink-0">
								<span class="inline-flex items-center gap-1 text-[11px] font-mono text-ink-secondary">
									<Clock size={12} />
									{formatRelativeTime(order.created_at)}
								</span>
								<p class="text-xs font-bold tabular-nums text-ink mt-1">{formatMoney(order.total_cents)}</p>
								{#if order.net_profit_cents !== undefined}
									<p class="text-[11px] tabular-nums {order.net_profit_cents >= 0 ? 'text-basil' : 'text-danger'}">
										Net {formatMoney(order.net_profit_cents)}
									</p>
								{/if}
							</div>
						</div>

						<!-- Ticket Items with Dish Images & Preview -->
						<ul class="my-3 space-y-2.5">
							{#each order.items as item}
								{@const matchedDish = findDish(item)}
								<li>
									<button
										type="button"
										on:click={() => openDishPreview(item)}
										class="w-full text-left p-2 -mx-2 rounded-lg hover:bg-subtle/70 transition-colors flex items-start justify-between gap-3 group"
									>
										<div class="flex items-start gap-2.5 min-w-0">
											{#if matchedDish?.image_url}
												<img
													src={matchedDish.image_url}
													alt={item.item_name}
													class="w-11 h-11 rounded-lg object-cover border border-border shrink-0"
												/>
											{:else}
												<div class="w-11 h-11 rounded-lg bg-subtle border border-border flex items-center justify-center text-ink-muted shrink-0">
													<UtensilsCrossed size={15} strokeWidth={1.5} />
												</div>
											{/if}
											<div class="min-w-0">
												<div class="flex items-center gap-1.5">
													{#if matchedDish}
														<span class={matchedDish.is_veg ? 'veg-mark' : 'nonveg-mark'}></span>
													{/if}
													<span class="font-mono text-xs font-bold text-ink">{item.quantity}×</span>
													<span class="text-xs font-medium text-ink group-hover:text-ember truncate transition-colors">
														{item.item_name}
													</span>
												</div>
												<p class="text-[11px] text-ink-muted mt-0.5">{item.variant_name}</p>
												{#if item.add_ons.length > 0}
													<p class="text-[11px] text-ember mt-0.5">+ {item.add_ons.map((a) => a.name).join(', ')}</p>
												{/if}
											</div>
										</div>
										<span class="p-1 text-ink-muted group-hover:text-ink shrink-0" title="Preview dish &amp; prep details">
											<Eye size={14} />
										</span>
									</button>
								</li>
							{/each}
						</ul>

						{#if order.kitchen_notes}
							<div class="p-2.5 rounded-lg bg-warn-soft text-xs text-warn font-medium">
								Note: {order.kitchen_notes}
							</div>
						{/if}
					</div>

					<!-- KDS Ticket Actions -->
					<div class="pt-3 border-t border-border flex items-center gap-2">
						{#if nextAct}
							<button
								type="button"
								disabled={busyOrderId === order.id}
								on:click={() => advance(order, nextAct.status)}
								class="flex-1 py-2 px-3 rounded-lg bg-ember hover:bg-ember-hover text-white text-xs font-semibold inline-flex items-center justify-center gap-1.5 disabled:opacity-60"
							>
								{#if nextAct.status === 'out_for_delivery'}
									<Truck size={14} />
								{:else}
									<Check size={14} />
								{/if}
								{busyOrderId === order.id ? 'Updating...' : nextAct.label}
							</button>
						{:else}
							<span class="flex-1 py-1.5 text-center text-xs font-semibold capitalize rounded-lg {order.status === 'cancelled'
								? 'bg-danger-soft text-danger'
								: 'bg-basil-soft text-basil'}">
								{order.status === 'delivered' ? 'Completed' : order.status.replaceAll('_', ' ')}
							</span>
						{/if}

						{#if order.status !== 'delivered' && order.status !== 'cancelled'}
							<button
								type="button"
								disabled={busyOrderId === order.id}
								on:click={() => advance(order, 'cancelled')}
								title="Cancel & Restore Inventory"
								class="px-2.5 py-2 rounded-lg bg-danger-soft text-danger hover:opacity-85 text-xs font-semibold"
							>
								<X size={14} />
							</button>
						{/if}
					</div>
				</article>
			{/each}
		</div>
	{/if}
</div>

{#if showPartnerModal}
	<div class="fixed inset-0 z-50 bg-black/60 backdrop-blur-sm flex items-center justify-center p-4">
		<div class="bg-surface border border-border rounded-2xl max-w-md w-full p-5 shadow-2xl">
			<div class="flex items-center justify-between pb-3 border-b border-border">
				<h3 class="text-base font-semibold text-ink">Log Aggregator / Walk-In Order</h3>
				<button type="button" on:click={() => (showPartnerModal = false)} class="p-1 text-ink-muted"><X size={18} /></button>
			</div>
			<form on:submit|preventDefault={submitPartnerOrder} class="mt-4 space-y-3">
				<div class="grid grid-cols-2 gap-3">
					<div>
						<label for="pch" class="block text-xs font-medium text-ink-secondary mb-1">Channel</label>
						<select id="pch" bind:value={partnerChannel} class="w-full px-3 py-2 rounded-lg bg-subtle text-xs text-ink">
							<option value="swiggy">Swiggy</option>
							<option value="zomato">Zomato</option>
							<option value="ubereats">UberEats</option>
							<option value="walk_in">Walk-In</option>
						</select>
					</div>
					<div>
						<label for="pcn" class="block text-xs font-medium text-ink-secondary mb-1">Customer / Ref #</label>
						<input id="pcn" type="text" required bind:value={partnerCustomerName} placeholder="Swiggy #4421" class="w-full px-3 py-2 rounded-lg bg-subtle text-xs text-ink" />
					</div>
				</div>

				<div>
					<label for="pdish" class="block text-xs font-medium text-ink-secondary mb-1">Dish</label>
					<select id="pdish" bind:value={partnerDishId} class="w-full px-3 py-2 rounded-lg bg-subtle text-xs text-ink">
						{#each availableDishes as m}
							<option value={m.id}>{m.name}</option>
						{/each}
					</select>
				</div>

				{#if selectedMenuDish}
					<div class="grid grid-cols-2 gap-3">
						<div>
							<label for="pvar" class="block text-xs font-medium text-ink-secondary mb-1">Variant</label>
							<select id="pvar" bind:value={partnerVariantId} class="w-full px-3 py-2 rounded-lg bg-subtle text-xs text-ink">
								{#each selectedMenuDish.variants as v}
									<option value={v.id}>{v.name}</option>
								{/each}
							</select>
						</div>
						<div>
							<label for="pqty" class="block text-xs font-medium text-ink-secondary mb-1">Quantity</label>
							<input id="pqty" type="number" min="1" max="50" bind:value={partnerQty} class="w-full px-3 py-2 rounded-lg bg-subtle text-xs text-ink" />
						</div>
					</div>
				{/if}

				<div>
					<label for="pnotes" class="block text-xs font-medium text-ink-secondary mb-1">Kitchen Notes</label>
					<input id="pnotes" type="text" bind:value={partnerNotes} placeholder="Optional instructions" class="w-full px-3 py-2 rounded-lg bg-subtle text-xs text-ink" />
				</div>

				<button type="submit" disabled={submittingPartner || !partnerVariantId} class="w-full py-2.5 rounded-xl bg-ember text-white text-xs font-semibold">
					{submittingPartner ? 'Logging...' : 'Create Kitchen Ticket'}
				</button>
			</form>
		</div>
	</div>
{/if}

<!-- Native Dish & Recipe Prep Preview Modal for Live Kitchen Orders -->
<dialog
	bind:this={previewDialogEl}
	{...dialogExtraAttrs}
	aria-labelledby="kds-preview-title"
	on:close={() => {
		previewOrderItem = null;
		previewMenuDish = null;
	}}
	on:pointerdown={(e) => (previewPressedOutside = isPreviewOutside(e))}
	on:pointerup={(e) => {
		if (previewPressedOutside && isPreviewOutside(e) && !('closedBy' in HTMLDialogElement.prototype)) {
			closeDishPreview();
		}
	}}
	class="w-full max-w-md rounded-2xl overflow-hidden shadow-2xl"
>
	{#if previewOrderItem}
		{@const matchedVariant = previewMenuDish?.variants.find(
			(v) => v.id === previewOrderItem?.variant_id || v.name === previewOrderItem?.variant_name
		)}
		<div class="bg-surface border border-border rounded-2xl overflow-hidden flex flex-col max-h-[88vh]">
			<div class="px-5 py-4 border-b border-border flex items-start justify-between gap-3">
				<div class="min-w-0">
					<div class="flex items-center gap-2">
						{#if previewMenuDish}
							<span class={previewMenuDish.is_veg ? 'veg-mark' : 'nonveg-mark'}></span>
						{/if}
						<h1 id="kds-preview-title" class="text-base font-semibold text-ink truncate">
							{previewOrderItem.quantity}× {previewOrderItem.item_name}
						</h1>
					</div>
					<p class="text-xs text-ink-muted mt-0.5 tabular-nums">
						{previewOrderItem.variant_name}
						{#if previewMenuDish}
							· {previewMenuDish.category_name} · {previewMenuDish.prep_time_minutes} min prep
						{/if}
					</p>
				</div>

				<button
					type="button"
					on:click={closeDishPreview}
					aria-label="Close dish preview"
					class="p-1.5 rounded-lg text-ink-muted hover:text-ink hover:bg-subtle"
				>
					<X size={16} />
				</button>
			</div>

			<div class="p-5 space-y-4 overflow-y-auto">
				{#if previewMenuDish?.image_url}
					<div class="aspect-[16/10] rounded-xl overflow-hidden bg-subtle border border-border">
						<img
							src={previewMenuDish.image_url}
							alt={previewOrderItem.item_name}
							class="w-full h-full object-cover"
						/>
					</div>
				{:else}
					<div class="aspect-[16/10] rounded-xl bg-subtle border border-border flex items-center justify-center text-ink-muted">
						<UtensilsCrossed size={28} strokeWidth={1.5} />
					</div>
				{/if}

				{#if previewMenuDish?.description}
					<p class="text-xs text-ink-secondary leading-relaxed">
						{previewMenuDish.description}
					</p>
				{/if}

				{#if previewOrderItem.add_ons.length > 0}
					<div class="p-3 rounded-xl bg-ember-soft border border-ember/25 space-y-1">
						<p class="text-[11px] font-semibold uppercase tracking-wider text-ember">Ordered Add-ons</p>
						<p class="text-xs text-ink font-medium">
							{previewOrderItem.add_ons.map((a) => `${previewOrderItem?.quantity}× ${a.name}`).join(', ')}
						</p>
					</div>
				{/if}

				{#if matchedVariant && matchedVariant.recipe && matchedVariant.recipe.length > 0}
					<div class="p-3.5 rounded-xl bg-canvas border border-border space-y-2">
						<p class="text-[11px] font-semibold uppercase tracking-wider text-ink-secondary">
							Prep Ingredients ({previewOrderItem.quantity}× portion)
						</p>
						<ul class="divide-y divide-border text-xs tabular-nums">
							{#each matchedVariant.recipe as line}
								<li class="py-1.5 flex items-center justify-between gap-2">
									<span class="text-ink">{line.ingredient_name}</span>
									<span class="font-mono font-semibold text-ink">
										{(line.quantity_required * previewOrderItem.quantity).toFixed(0)} {line.storage_unit}
									</span>
								</li>
							{/each}
						</ul>
					</div>
				{/if}
			</div>
		</div>
	{/if}
</dialog>
