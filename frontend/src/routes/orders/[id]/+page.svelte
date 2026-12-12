<script lang="ts">
	import { onDestroy, onMount } from 'svelte';
	import { page as state } from '$app/state';
	import { toStore } from 'svelte/store';
	const page = toStore(() => ({ params: state.params }));
	import { apiFetch, ApiError, formatMoney } from '$lib/api';
	import { connectLiveStream, type LiveStreamHandle } from '$lib/liveStream';
	import type { Order } from '$lib/types';
	import {
		AlertCircle,
		Camera,
		CheckCircle2,
		ChefHat,
		Clock,
		MapPin,
		PackageCheck,
		Star,
		Truck,
		XCircle
	} from 'lucide-svelte';

	let order: Order | null = null;
	let loading = true;
	let errorMsg = '';
	let cancelling = false;
	let liveStream: LiveStreamHandle | null = null;
	let orderRead = 0;
	let mounted = false;

	// Delivered order feedback state
	let revRating = 5;
	let revTitle = '';
	let revComment = '';
	let revFiles: File[] = [];
	let submittingReview = false;
	let reviewError = '';
	let reviewSuccess = '';

	async function submitOrderReview() {
		if (!order) return;
		reviewError = '';
		submittingReview = true;
		try {
			const created = await apiFetch<{ id: string; moderation_status: string }>('/api/v1/reviews', {
				method: 'POST',
				body: JSON.stringify({
					order_id: order.id,
					rating: revRating,
					title: revTitle,
					comment: revComment
				})
			});
			for (const file of revFiles.slice(0, 3)) {
				const fd = new FormData();
				fd.append('image', file);
				await apiFetch(`/api/v1/reviews/${created.id}/images`, {
					method: 'POST',
					body: fd
				});
			}
			reviewSuccess =
				created.moderation_status === 'flagged_nsfw'
					? 'Submitted for moderation review before public listing.'
					: 'Thank you! Your verified order review is now published.';
			revTitle = '';
			revComment = '';
			revFiles = [];
		} catch (e) {
			reviewError = e instanceof ApiError ? e.message : 'Unable to submit review.';
		} finally {
			submittingReview = false;
		}
	}

	function handleReviewFiles(ev: Event) {
		const list = (ev.currentTarget as HTMLInputElement).files;
		revFiles = list ? Array.from(list).slice(0, 3) : [];
	}

	const DELIVERY_STEPS = [
		{ key: 'pending', label: 'Order Placed', desc: 'Sent to kitchen queue' },
		{ key: 'preparing', label: 'Preparing', desc: 'Accepted & cooking fresh' },
		{ key: 'ready', label: 'Packed', desc: 'Sealed & quality checked' },
		{ key: 'out_for_delivery', label: 'Out for Delivery', desc: 'Rider on the way' },
		{ key: 'delivered', label: 'Delivered', desc: 'Handed over' }
	];

	const PICKUP_STEPS = [
		{ key: 'pending', label: 'Order Placed', desc: 'Sent to kitchen queue' },
		{ key: 'preparing', label: 'Preparing', desc: 'Accepted & cooking fresh' },
		{ key: 'ready', label: 'Ready for Pickup', desc: 'Waiting at counter' },
		{ key: 'delivered', label: 'Picked Up', desc: 'Order completed' }
	];

	$: orderId = $page.params.id;
	$: steps = order?.fulfillment_type === 'pickup' ? PICKUP_STEPS : DELIVERY_STEPS;
	$: normalizedStatus = order?.status === 'accepted' ? 'preparing' : order?.status;
	$: activeIdx = order ? steps.findIndex((s) => s.key === normalizedStatus) : -1;

	async function loadOrder(id: string) {
		const read = ++orderRead;
		try {
			const current = await apiFetch<Order>(`/api/v1/orders/${id}`);
			if (read !== orderRead || id !== orderId) return;
			order = current;
			errorMsg = '';
			if (current.status === 'delivered' || current.status === 'cancelled') {
				liveStream?.stop();
				liveStream = null;
			}
		} catch (e) {
			if (read !== orderRead || id !== orderId) return;
			errorMsg = e instanceof ApiError ? e.message : 'Unable to load order details.';
		} finally {
			if (read === orderRead && id === orderId) loading = false;
		}
	}

	function trackOrder(id: string) {
		liveStream?.stop();
		order = null;
		loading = true;
		loadOrder(id);
		liveStream = connectLiveStream({
			url: `/api/v1/orders/${id}/stream`,
			events: ['snapshot', 'status_update', 'resync'],
			onRefresh: () => {
				if (id === orderId) loadOrder(id);
			}
		});
	}

	$: if (mounted && orderId) trackOrder(orderId);
	onMount(() => { mounted = true; });

	onDestroy(() => {
		++orderRead;
		liveStream?.stop();
		liveStream = null;
	});

	async function handleCancel() {
		if (!order) return;
		const id = order.id;
		cancelling = true;
		try {
			const cancelled = await apiFetch<Order>(`/api/v1/orders/${id}/cancel`, {
				method: 'POST',
				body: JSON.stringify({ reason: 'Cancelled by customer' })
			});
			if (id === orderId) {
				++orderRead;
				order = cancelled;
			}
		} catch (e) {
			if (id === orderId) errorMsg = e instanceof ApiError ? e.message : 'Cancellation failed.';
		} finally {
			cancelling = false;
		}
	}
</script>

<div class="max-w-4xl mx-auto px-4 sm:px-6 py-8">
	<a href="/orders" class="text-xs font-semibold text-ink-secondary hover:text-ink">&larr; All Orders</a>

	{#if loading}
		<div class="mt-4 h-64 rounded-xl bg-surface animate-pulse"></div>
	{:else if errorMsg}
		<div class="mt-4 p-5 rounded-xl bg-danger-soft border border-danger-border text-danger text-sm flex items-center gap-2">
			<AlertCircle size={18} />
			<span>{errorMsg}</span>
		</div>
	{:else if order}
		<section class="mt-4 bg-surface border border-border rounded-xl p-6">
			<div class="flex flex-col sm:flex-row sm:items-center justify-between gap-4 pb-5 border-b border-border">
				<div>
					<div class="flex items-center gap-2.5">
						<span class="font-mono text-sm font-bold px-2.5 py-0.5 rounded bg-subtle text-ink">
							{order.order_number}
						</span>
						{#if order.status !== 'delivered' && order.status !== 'cancelled'}
							<span class="inline-flex items-center gap-1.5 text-xs font-semibold text-ember">
								<span class="live-dot-ember"></span>
								Live Tracking Active
							</span>
						{/if}
					</div>
					<h1 class="mt-2 text-2xl font-semibold text-ink capitalize">
						{order.status === 'cancelled'
							? 'Order Cancelled'
							: steps[activeIdx]?.label ?? order.status.replaceAll('_', ' ')}
					</h1>
					<p class="mt-1 text-sm text-ink-secondary">
						{#if order.status === 'cancelled'}
							{order.cancellation_reason ?? 'This order was cancelled and deducted stock was restored.'}
						{:else}
							Estimated kitchen prep: ~{order.estimated_prep_minutes} mins ·
							{order.fulfillment_type === 'delivery' ? 'Doorstep Delivery' : 'Counter Pickup'}
						{/if}
					</p>
				</div>

				{#if order.status === 'pending' || order.status === 'accepted'}
					<button
						type="button"
						disabled={cancelling}
						on:click={handleCancel}
						class="px-4 py-2 rounded-lg bg-danger-soft text-danger hover:opacity-85 text-xs font-semibold"
					>
						{cancelling ? 'Cancelling...' : 'Cancel Order'}
					</button>
				{/if}
			</div>

			{#if order.status !== 'cancelled'}
				<div class="mt-6 grid grid-cols-2 sm:grid-cols-5 gap-3">
					{#each steps as step, idx}
						{@const reached = idx <= activeIdx}
						{@const isCurrent = idx === activeIdx}
						<div class="flex flex-col gap-1.5">
							<div class="h-1.5 rounded-full {reached ? 'bg-ember' : 'bg-subtle'}"></div>
							<div class="flex items-center gap-1.5 mt-1">
								{#if step.key === 'preparing'}
									<ChefHat size={14} class={reached ? 'text-ember' : 'text-ink-muted'} />
								{:else if step.key === 'ready'}
									<PackageCheck size={14} class={reached ? 'text-ember' : 'text-ink-muted'} />
								{:else if step.key === 'out_for_delivery'}
									<Truck size={14} class={reached ? 'text-ember' : 'text-ink-muted'} />
								{:else if step.key === 'delivered'}
									<CheckCircle2 size={14} class={reached ? 'text-basil' : 'text-ink-muted'} />
								{:else}
									<Clock size={14} class={reached ? 'text-ember' : 'text-ink-muted'} />
								{/if}
								<span class="text-xs font-semibold {isCurrent ? 'text-ember' : reached ? 'text-ink' : 'text-ink-muted'}">
									{step.label}
								</span>
							</div>
							<p class="text-[11px] text-ink-muted leading-tight">{step.desc}</p>
						</div>
					{/each}
				</div>
			{:else}
				<div class="mt-5 p-3.5 rounded-lg bg-danger-soft border border-danger-border text-danger text-xs flex items-center gap-2">
					<XCircle size={16} />
					<span>Payment status: <strong class="uppercase">{order.payment_status}</strong></span>
				</div>
			{/if}
		</section>

		<div class="mt-6 grid grid-cols-1 md:grid-cols-12 gap-6">
			<section class="md:col-span-7 bg-surface border border-border rounded-xl p-5">
				<h2 class="text-xs font-semibold text-ink-muted mb-4">Detailed Kitchen & Delivery Log</h2>
				<ol class="space-y-4 border-l-2 border-border ml-2 pl-4">
					{#each order.timeline as ev}
						<li class="relative">
							<span class="absolute -left-[21px] top-1 w-2.5 h-2.5 rounded-full bg-ember border-2 border-surface"></span>
							<div class="flex items-center justify-between gap-2">
								<span class="text-sm font-semibold text-ink">{ev.title}</span>
								<span class="text-[11px] font-mono text-ink-muted tabular-nums">
									{new Date(ev.created_at).toLocaleTimeString([], { hour: '2-digit', minute: '2-digit', second: '2-digit' })}
								</span>
							</div>
							<p class="text-xs text-ink-secondary mt-0.5">{ev.description}</p>
						</li>
					{/each}
				</ol>
			</section>

			<section class="md:col-span-5 bg-surface border border-border rounded-xl p-5">
				<h2 class="text-xs font-semibold text-ink-muted mb-3">Order Summary</h2>
				<div class="text-xs text-ink-secondary flex items-start gap-1.5 pb-3 border-b border-border">
					<MapPin size={14} class="shrink-0 mt-0.5 text-ember" />
					<div>
						{#if order.address_details}
							<p class="font-semibold text-ink">{order.address_details}</p>
						{/if}
						<span>{order.delivery_address || 'Self-Pickup'}</span>
					</div>
				</div>

				<ul class="divide-y divide-border my-2">
					{#each order.items as item}
						<li class="py-2.5 flex justify-between gap-2 text-xs">
							<div>
								<p class="font-medium text-ink">{item.quantity}× {item.item_name}</p>
								<p class="text-ink-muted">{item.variant_name}</p>
								{#if item.add_ons.length > 0}
									<p class="text-ink-secondary">+ {item.add_ons.map((a) => a.name).join(', ')}</p>
								{/if}
							</div>
							<span class="font-semibold tabular-nums text-ink">{formatMoney(item.line_total_cents)}</span>
						</li>
					{/each}
				</ul>

				<dl class="pt-3 border-t border-border space-y-1.5 text-xs tabular-nums">
					<div class="flex justify-between text-ink-secondary">
						<dt>Subtotal</dt>
						<dd>{formatMoney(order.subtotal_cents)}</dd>
					</div>
					<div class="flex justify-between text-ink-secondary">
						<dt>Packaging</dt>
						<dd>{formatMoney(order.packaging_fee_cents)}</dd>
					</div>
					{#if order.delivery_fee_cents > 0}
						<div class="flex justify-between text-ink-secondary">
							<dt>Delivery</dt>
							<dd>{formatMoney(order.delivery_fee_cents)}</dd>
						</div>
					{/if}
					<div class="flex justify-between text-ink-secondary">
						<dt>Taxes</dt>
						<dd>{formatMoney(order.tax_cents)}</dd>
					</div>
					<div class="flex justify-between text-sm font-semibold text-ink pt-2 border-t border-border">
						<dt>Total ({order.payment_method})</dt>
						<dd>{formatMoney(order.total_cents)}</dd>
					</div>
				</dl>
			</section>
		</div>

		{#if order.status === 'delivered'}
			<section class="mt-6 bg-surface border border-border rounded-xl p-6">
				<div class="flex flex-wrap items-start justify-between gap-3 mb-4">
					<div>
						<h2 class="text-base font-semibold text-ink flex items-center gap-2">
							<Star size={16} class="text-ember fill-ember" />
							<span>Rate & Review Order #{order.order_number}</span>
						</h2>
						<p class="text-xs text-ink-secondary mt-0.5">
							Your delivery invoice email has been queued. Share dish photos and feedback for our public reviews page.
						</p>
					</div>
					<a href="/#reviews" class="text-xs font-semibold text-ember hover:underline">
						View All Reviews →
					</a>
				</div>

				{#if reviewError}
					<div class="mb-4 p-3 rounded-lg bg-danger-soft border border-danger-border text-danger text-xs">
						{reviewError}
					</div>
				{/if}

				{#if reviewSuccess}
					<div class="p-3 rounded-lg bg-basil-soft border border-basil-border text-basil text-xs font-medium">
						{reviewSuccess}
					</div>
				{:else}
					<form on:submit|preventDefault={submitOrderReview} class="space-y-3">
						<div class="flex items-center gap-2">
							<span class="text-xs font-medium text-ink-secondary">Rating:</span>
							<div class="flex items-center gap-1">
								{#each [1, 2, 3, 4, 5] as star}
									<button
										type="button"
										on:click={() => (revRating = star)}
										aria-label="{star} stars"
										class="p-1 rounded hover:bg-subtle transition-colors"
									>
										<Star
											size={18}
											class={star <= revRating ? 'text-ember fill-ember' : 'text-ink-muted'}
										/>
									</button>
								{/each}
							</div>
						</div>

						<div class="grid grid-cols-1 sm:grid-cols-2 gap-3">
							<input
								type="text"
								required
								minlength="3"
								bind:value={revTitle}
								placeholder="Headline (e.g. Piping hot dum biryani)"
								class="px-3 py-2 rounded-lg border border-border bg-canvas text-xs text-ink focus:outline-none focus:border-ember"
							/>
							<label class="px-3 py-2 rounded-lg border border-border bg-canvas hover:bg-subtle text-xs text-ink-secondary inline-flex items-center gap-2 cursor-pointer">
								<Camera size={14} class="text-ember" />
								<span>{revFiles.length > 0 ? `${revFiles.length} photo(s) selected` : 'Add up to 3 meal photos'}</span>
								<input
									type="file"
									multiple
									accept="image/png,image/jpeg,image/webp"
									class="hidden"
									on:change={handleReviewFiles}
								/>
							</label>
						</div>

						<textarea
							required
							minlength="5"
							rows="3"
							bind:value={revComment}
							placeholder="How was packaging, warmth, spice balance, and delivery?"
							class="w-full px-3 py-2 rounded-lg border border-border bg-canvas text-xs text-ink focus:outline-none focus:border-ember"
						></textarea>

						<button
							type="submit"
							disabled={submittingReview}
							class="px-4 py-2 rounded-lg bg-ember hover:bg-ember-hover text-white text-xs font-semibold disabled:opacity-60"
						>
							{submittingReview ? 'Submitting Review...' : 'Post Verified Review'}
						</button>
					</form>
				{/if}
			</section>
		{/if}
	{/if}
</div>
