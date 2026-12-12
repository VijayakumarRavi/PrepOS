<script lang="ts">
	import { createEventDispatcher } from 'svelte';
	import { apiFetch, ApiError, formatRelativeTime } from '$lib/api';
	import type { Review } from '$lib/types';
	import {
		AlertTriangle,
		Check,
		Flag,
		Receipt,
		Search,
		Send,
		Sparkles,
		Star,
		X
	} from 'lucide-svelte';

	export let reviews: Review[] = [];

	const dispatch = createEventDispatcher<{
		refresh: void;
		openOrder: { orderId: string };
	}>();

	let filter: 'all' | 'flagged' | 'unreplied' | 'approved' | 'rejected' = 'all';
	let searchQuery = '';
	let selectedId = '';
	let replyDraft = '';
	let busyId = '';
	let sendingReply = false;
	let errorMsg = '';

	$: flaggedCount = reviews.filter(
		(r) => r.moderation_status === 'flagged_nsfw' || r.report_count > 0
	).length;
	$: unrepliedCount = reviews.filter((r) => !r.owner_reply).length;

	$: filteredReviews = reviews.filter((r) => {
		if (filter === 'flagged' && r.moderation_status !== 'flagged_nsfw' && r.report_count === 0) {
			return false;
		}
		if (filter === 'unreplied' && r.owner_reply) return false;
		if (filter === 'approved' && r.moderation_status !== 'approved') return false;
		if (filter === 'rejected' && r.moderation_status !== 'rejected') return false;
		const q = searchQuery.trim().toLowerCase();
		if (!q) return true;
		return (
			r.author_name.toLowerCase().includes(q) ||
			r.title.toLowerCase().includes(q) ||
			r.comment.toLowerCase().includes(q) ||
			(r.dish_name?.toLowerCase().includes(q) ?? false) ||
			(r.order_number?.toLowerCase().includes(q) ?? false)
		);
	});

	$: if (
		filteredReviews.length > 0 &&
		(!selectedId || !filteredReviews.some((r) => r.id === selectedId))
	) {
		selectedId = filteredReviews[0].id;
	}

	$: selected = filteredReviews.find((r) => r.id === selectedId) ?? null;

	function ratingBadgeClass(rating: number): string {
		if (rating >= 4) return 'bg-basil text-white';
		if (rating === 3) return 'bg-warn text-white';
		return 'bg-danger text-white';
	}

	async function updateModeration(
		review: Review,
		moderation_status: 'approved' | 'flagged_nsfw' | 'rejected',
		is_featured = review.is_featured,
		moderation_reason?: string
	) {
		busyId = review.id;
		errorMsg = '';
		try {
			await apiFetch<Review>(`/api/v1/admin/reviews/${review.id}/moderate`, {
				method: 'PATCH',
				body: JSON.stringify({
					moderation_status,
					moderation_reason:
						moderation_reason ??
						(moderation_status === 'approved' ? '' : review.moderation_reason ?? 'Moderated by admin'),
					is_featured
				})
			});
			dispatch('refresh');
		} catch (e) {
			errorMsg = e instanceof ApiError ? e.message : 'Unable to update review moderation status.';
		} finally {
			busyId = '';
		}
	}

	async function sendReply() {
		if (!selected || !replyDraft.trim()) return;
		sendingReply = true;
		errorMsg = '';
		try {
			await apiFetch<Review>(`/api/v1/admin/reviews/${selected.id}/reply`, {
				method: 'POST',
				body: JSON.stringify({ reply: replyDraft.trim() })
			});
			replyDraft = '';
			dispatch('refresh');
		} catch (e) {
			errorMsg = e instanceof ApiError ? e.message : 'Unable to post reply.';
		} finally {
			sendingReply = false;
		}
	}
</script>

<div class="space-y-4">
	<!-- Top Toolbar -->
	<div class="bg-surface border border-border rounded-xl p-4 flex flex-wrap items-center justify-between gap-3">
		<div class="relative flex-1 min-w-[220px] max-w-md">
			<Search size={15} class="absolute left-3 top-1/2 -translate-y-1/2 text-ink-muted" />
			<input
				type="search"
				bind:value={searchQuery}
				placeholder="Search reviews by customer, order ID, or dish"
				class="w-full pl-9 pr-3 py-2 rounded-lg border border-border bg-canvas text-xs text-ink placeholder:text-ink-muted focus:outline-none focus:border-ember"
			/>
		</div>

		<div class="flex flex-wrap items-center gap-1.5 bg-canvas border border-border rounded-lg p-1 text-xs font-medium">
			<button
				type="button"
				on:click={() => (filter = 'all')}
				class="px-2.5 py-1 rounded-md {filter === 'all' ? 'bg-ink text-canvas' : 'text-ink-secondary hover:text-ink'}"
			>
				All ({reviews.length})
			</button>
			<button
				type="button"
				on:click={() => (filter = 'unreplied')}
				class="px-2.5 py-1 rounded-md {filter === 'unreplied' ? 'bg-ink text-canvas' : 'text-ink-secondary hover:text-ink'}"
			>
				Needs Reply ({unrepliedCount})
			</button>
			<button
				type="button"
				on:click={() => (filter = 'flagged')}
				class="px-2.5 py-1 rounded-md inline-flex items-center gap-1 {filter === 'flagged'
					? 'bg-danger text-white'
					: 'text-ink-secondary hover:text-ink'}"
			>
				<Flag size={12} />
				<span>Flagged ({flaggedCount})</span>
			</button>
			<button
				type="button"
				on:click={() => (filter = 'approved')}
				class="px-2.5 py-1 rounded-md {filter === 'approved' ? 'bg-ink text-canvas' : 'text-ink-secondary hover:text-ink'}"
			>
				Approved
			</button>
			<button
				type="button"
				on:click={() => (filter = 'rejected')}
				class="px-2.5 py-1 rounded-md {filter === 'rejected' ? 'bg-ink text-canvas' : 'text-ink-secondary hover:text-ink'}"
			>
				Rejected
			</button>
		</div>
	</div>

	{#if errorMsg}
		<div class="p-3 rounded-lg bg-danger-soft border border-danger-border text-danger text-xs">
			{errorMsg}
		</div>
	{/if}

	{#if filteredReviews.length === 0}
		<div class="bg-surface border border-border rounded-xl p-10 text-center text-sm text-ink-secondary">
			No customer reviews match this filter.
		</div>
	{:else}
		<div class="grid grid-cols-1 lg:grid-cols-12 gap-4 items-start">
			<!-- Left Review Inbox List (Zomato Customer Reviews split layout) -->
			<div class="lg:col-span-5 bg-surface border border-border rounded-xl divide-y divide-border overflow-hidden max-h-[72vh] overflow-y-auto">
				{#each filteredReviews as rev (rev.id)}
					{@const active = selected?.id === rev.id}
					<button
						type="button"
						on:click={() => {
							selectedId = rev.id;
							replyDraft = rev.owner_reply ?? '';
						}}
						class="w-full text-left p-4 space-y-2 border-l-2 transition-colors {active
							? 'bg-subtle border-l-ember'
							: 'border-l-transparent hover:bg-subtle/50'}"
					>
						<div class="flex items-start justify-between gap-2">
							<div class="flex items-center gap-2.5 min-w-0">
								{#if rev.author_avatar_url}
									<img src={rev.author_avatar_url} alt={rev.author_name} class="w-8 h-8 rounded-full object-cover shrink-0" />
								{:else}
									<span class="w-8 h-8 rounded-full bg-canvas border border-border text-xs font-medium text-ink-secondary flex items-center justify-center shrink-0">
										{rev.author_name.slice(0, 1).toUpperCase()}
									</span>
								{/if}
								<div class="min-w-0">
									<p class="text-xs font-semibold text-ink truncate">{rev.author_name}</p>
									<p class="text-[11px] text-ink-muted truncate">
										{rev.verified_purchase ? 'Verified order' : 'Customer review'}
										{#if rev.order_number} · {rev.order_number}{/if}
									</p>
								</div>
							</div>

							<div class="flex flex-col items-end gap-1 shrink-0">
								<span class="px-1.5 py-0.5 rounded text-[11px] font-semibold inline-flex items-center gap-0.5 tabular-nums {ratingBadgeClass(rev.rating)}">
									{rev.rating}
									<Star size={10} class="fill-current" />
								</span>
								<span class="text-[10px] text-ink-muted">{formatRelativeTime(rev.created_at)}</span>
							</div>
						</div>

						<p class="text-xs text-ink-secondary line-clamp-2 leading-relaxed">
							{rev.title ? `${rev.title} — ` : ''}{rev.comment}
						</p>

						<div class="flex items-center justify-between gap-2 text-[11px]">
							<div class="flex items-center gap-1.5 flex-wrap">
								{#if rev.moderation_status === 'flagged_nsfw'}
									<span class="px-1.5 py-0.5 rounded bg-warn-soft text-warn font-medium">NSFW Flagged</span>
								{:else if rev.moderation_status === 'rejected'}
									<span class="px-1.5 py-0.5 rounded bg-danger-soft text-danger font-medium">Hidden</span>
								{/if}
								{#if rev.report_count > 0}
									<span class="text-danger font-mono tabular-nums">{rev.report_count} report(s)</span>
								{/if}
							</div>
							<span class="{rev.owner_reply ? 'text-basil' : 'text-ember'} font-medium">
								{rev.owner_reply ? 'Replied' : 'Awaiting reply'}
							</span>
						</div>
					</button>
				{/each}
			</div>

			<!-- Right Review Conversation & Moderation Thread -->
			{#if selected}
				<div class="lg:col-span-7 bg-surface border border-border rounded-xl flex flex-col min-h-[520px] max-h-[72vh]">
					<!-- Header -->
					<div class="px-5 py-4 border-b border-border flex flex-wrap items-center justify-between gap-3 shrink-0">
						<div>
							<p class="text-sm font-semibold text-ink">
								{selected.dish_name ?? 'PrepOS Cloud Kitchen'}
							</p>
							<p class="text-xs text-ink-muted tabular-nums">
								{new Date(selected.created_at).toLocaleDateString()}
								{#if selected.order_number}
									· <span class="font-mono">Order ID: {selected.order_number}</span>
								{/if}
							</p>
						</div>

						<div class="flex flex-wrap items-center gap-2">
							{#if selected.order_id}
								<button
									type="button"
									on:click={() =>
										selected?.order_id && dispatch('openOrder', { orderId: selected.order_id })}
									class="px-2.5 py-1.5 rounded-lg border border-border bg-canvas hover:bg-subtle text-xs font-medium text-ink inline-flex items-center gap-1"
								>
									<Receipt size={13} />
									Order details
								</button>
							{/if}

							{#if selected.moderation_status !== 'approved'}
								<button
									type="button"
									disabled={busyId === selected.id}
									on:click={() => updateModeration(selected, 'approved', selected.is_featured, '')}
									class="px-2.5 py-1.5 rounded-lg bg-basil text-white text-xs font-semibold inline-flex items-center gap-1 hover:opacity-90 disabled:opacity-50"
								>
									<Check size={13} />
									Approve
								</button>
							{/if}

							{#if selected.moderation_status !== 'rejected'}
								<button
									type="button"
									disabled={busyId === selected.id}
									on:click={() =>
										updateModeration(
											selected,
											'rejected',
											false,
											selected.moderation_reason || 'Hidden by admin moderation'
										)}
									class="px-2.5 py-1.5 rounded-lg border border-danger-border bg-danger-soft text-danger text-xs font-semibold inline-flex items-center gap-1 hover:opacity-90 disabled:opacity-50"
								>
									<X size={13} />
									Hide
								</button>
							{/if}

							{#if selected.moderation_status === 'approved'}
								<button
									type="button"
									disabled={busyId === selected.id}
									on:click={() => updateModeration(selected, 'approved', !selected.is_featured)}
									class="px-2.5 py-1.5 rounded-lg border border-border bg-canvas hover:bg-subtle text-xs font-medium text-ink inline-flex items-center gap-1 disabled:opacity-50"
								>
									<Sparkles size={13} class={selected.is_featured ? 'text-ember' : 'text-ink-muted'} />
									{selected.is_featured ? 'Featured' : 'Feature'}
								</button>
							{/if}
						</div>
					</div>

					<!-- Thread Body -->
					<div class="flex-1 overflow-y-auto p-5 space-y-5">
						<div class="space-y-3 pb-4 border-b border-border">
							<div class="flex items-center justify-between gap-2">
								<div class="flex items-center gap-2.5">
									<span class="w-8 h-8 rounded-full bg-subtle text-xs font-semibold text-ink-secondary flex items-center justify-center">
										{selected.author_name.slice(0, 1).toUpperCase()}
									</span>
									<div>
										<p class="text-sm font-semibold text-ink">{selected.author_name}</p>
										<p class="text-[11px] text-ink-muted">
											{selected.verified_purchase ? 'Verified purchase' : 'Guest feedback'}
										</p>
									</div>
								</div>

								<span class="px-2 py-0.5 rounded text-xs font-semibold inline-flex items-center gap-1 tabular-nums {ratingBadgeClass(selected.rating)}">
									{selected.rating}
									<Star size={11} class="fill-current" />
								</span>
							</div>

							{#if selected.title}
								<p class="text-sm font-medium text-ink">{selected.title}</p>
							{/if}
							<p class="text-sm text-ink-secondary leading-relaxed whitespace-pre-line">{selected.comment}</p>

							{#if selected.moderation_reason}
								<div class="p-2.5 rounded-lg bg-warn-soft border border-warn-border text-warn text-xs inline-flex items-center gap-1.5">
									<AlertTriangle size={13} />
									<span>Moderation note: {selected.moderation_reason}</span>
								</div>
							{/if}

							{#if selected.image_urls.length > 0}
								<div class="flex flex-wrap gap-2 pt-1">
									{#each selected.image_urls as imgUrl}
										<a href={imgUrl} target="_blank" rel="noreferrer">
											<img
												src={imgUrl}
												alt="Customer uploaded dish"
												class="w-24 h-24 rounded-lg object-cover border border-border hover:opacity-90"
											/>
										</a>
									{/each}
								</div>
							{/if}
						</div>

						<!-- Owner Reply Bubble (Right-aligned like Zomato Partner Reply) -->
						{#if selected.owner_reply}
							<div class="flex justify-end">
								<div class="max-w-md rounded-2xl rounded-tr-sm bg-ember-soft border border-ember/25 px-4 py-3 space-y-1.5">
									<p class="text-xs sm:text-sm text-ink leading-relaxed">{selected.owner_reply}</p>
									<p class="text-[11px] text-ink-muted text-right">
										Kitchen Owner · {selected.owner_replied_at ? formatRelativeTime(selected.owner_replied_at) : 'Just now'}
									</p>
								</div>
							</div>
						{/if}
					</div>

					<!-- Reply Composer Footer -->
					<form on:submit|preventDefault={sendReply} class="p-4 border-t border-border bg-canvas rounded-b-xl flex items-center gap-2.5 shrink-0">
						<input
							type="text"
							required
							minlength="2"
							maxlength="800"
							bind:value={replyDraft}
							placeholder="Type your reply here"
							class="flex-1 px-3.5 py-2.5 rounded-lg border border-border bg-surface text-xs sm:text-sm text-ink placeholder:text-ink-muted focus:outline-none focus:border-ember"
						/>
						<button
							type="submit"
							disabled={sendingReply || !replyDraft.trim()}
							aria-label="Send reply"
							class="h-10 px-4 rounded-lg bg-ember hover:bg-ember-hover text-white text-xs font-semibold inline-flex items-center gap-1.5 disabled:opacity-50 transition-colors shrink-0"
						>
							<Send size={14} />
							<span>{selected.owner_reply ? 'Update Reply' : 'Reply'}</span>
						</button>
					</form>
				</div>
			{/if}
		</div>
	{/if}
</div>
