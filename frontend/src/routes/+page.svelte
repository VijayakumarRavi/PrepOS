<script lang="ts">
	import { onMount } from 'svelte';
	import { apiFetch, ApiError, formatMoney, formatRelativeTime } from '$lib/api';
	import { auth } from '$lib/stores/auth';
	import type { KitchenInfo, MenuItem, PublicReviewsResponse, Review } from '$lib/types';
	import {
		AlertCircle,
		ArrowRight,
		Camera,
		CheckCircle2,
		Flag,
		Star,
		UtensilsCrossed
	} from 'lucide-svelte';

	let kitchen: KitchenInfo | null = null;
	let menuItems: MenuItem[] = [];
	let reviewsData: PublicReviewsResponse = {
		average_rating: 0,
		total_reviews: 0,
		reviews: []
	};
	let loading = true;

	// Customer Review Composer
	let rating = 5;
	let revTitle = '';
	let revComment = '';
	let revDishId = '';
	let revFiles: File[] = [];
	let submittingRev = false;
	let revMsg = '';
	let revErr = '';
	let reportedIds: string[] = [];

	$: signatureDishes = menuItems.filter((d) => d.is_available).slice(0, 4);

	onMount(async () => {
		try {
			const [menuRes, revRes] = await Promise.all([
				apiFetch<{ kitchen: KitchenInfo; items: MenuItem[] }>('/api/v1/menu'),
				apiFetch<PublicReviewsResponse>('/api/v1/reviews')
			]);
			kitchen = menuRes.kitchen;
			menuItems = menuRes.items;
			reviewsData = revRes;
		} catch {
			// graceful initial state
		} finally {
			loading = false;
		}
	});

	function handleFilePick(e: Event) {
		const input = e.target as HTMLInputElement;
		revFiles = Array.from(input.files ?? []).slice(0, 3);
	}

	async function submitReview() {
		revMsg = '';
		revErr = '';
		submittingRev = true;
		try {
			const created = await apiFetch<Review>('/api/v1/reviews', {
				method: 'POST',
				body: JSON.stringify({
					menu_item_id: revDishId || null,
					rating,
					title: revTitle,
					comment: revComment
				})
			});

			for (const file of revFiles) {
				const fd = new FormData();
				fd.append('image', file);
				await apiFetch(`/api/v1/reviews/${created.id}/images`, {
					method: 'POST',
					body: fd
				});
			}

			revTitle = '';
			revComment = '';
			revDishId = '';
			revFiles = [];

			if (created.moderation_status === 'approved') {
				revMsg = 'Review published to verified feedback list';
				reviewsData = await apiFetch<PublicReviewsResponse>('/api/v1/reviews');
			} else {
				revMsg = 'Submitted for safety moderation review before public listing';
			}
		} catch (e) {
			revErr = e instanceof ApiError ? e.message : 'Unable to submit review';
		} finally {
			submittingRev = false;
		}
	}

	async function reportReview(id: string) {
		try {
			await apiFetch(`/api/v1/reviews/${id}/report`, {
				method: 'POST',
				body: JSON.stringify({ reason: 'nsfw_or_abuse' })
			});
			reportedIds = [...reportedIds, id];
		} catch {
			// ignore
		}
	}
</script>

<div class="max-w-7xl mx-auto px-4 sm:px-6 py-10 space-y-16">
	<!-- Editorial Culinary Hero (Asymmetric split with live dish showcase) -->
	<section class="grid grid-cols-1 lg:grid-cols-12 gap-8 lg:gap-12 items-center pt-2">
		<div class="lg:col-span-6 space-y-6">
			<div class="flex items-center gap-3 text-xs text-ink-secondary tabular-nums">
				<span class="inline-flex items-center gap-2 text-ink font-medium">
					<span class={kitchen?.is_accepting_orders !== false ? 'live-dot' : 'live-dot-ember'}></span>
					{kitchen?.is_accepting_orders !== false ? 'Kitchen open' : 'Orders paused'}
				</span>
				<span class="text-ink-muted">·</span>
				<span>Avg prep {kitchen?.default_prep_minutes ?? 20} min</span>
				<span class="text-ink-muted">·</span>
				<span>Bengaluru delivery &amp; pickup</span>
			</div>

			<h1 class="text-4xl sm:text-5xl font-medium tracking-tight text-ink leading-[1.06]">
				Chargrilled bowls &amp; slow-dum biryani, cooked to order
			</h1>

			<p class="text-base sm:text-lg text-ink-secondary leading-relaxed max-w-xl">
				Every dish is fired fresh in small batches when you place your order, packed in sealed kraft containers, and delivered straight from our kitchen across Bengaluru.
			</p>

			<div class="flex flex-wrap items-center gap-3 pt-1">
				<a
					href="/menu"
					class="h-11 px-5 rounded-lg bg-ember hover:bg-ember-hover text-white font-medium text-sm inline-flex items-center gap-2 transition-colors"
				>
					<span>Order from menu</span>
					<ArrowRight size={16} strokeWidth={1.5} />
				</a>
				{#if $auth.user}
					<a
						href="/orders"
						class="h-11 px-5 rounded-lg bg-surface border border-border hover:bg-subtle text-ink font-medium text-sm inline-flex items-center transition-colors"
					>
						Track my orders
					</a>
				{:else}
					<a
						href="/auth/register"
						class="h-11 px-5 rounded-lg bg-surface border border-border hover:bg-subtle text-ink font-medium text-sm inline-flex items-center transition-colors"
					>
						Create account
					</a>
				{/if}
			</div>

			<dl class="grid grid-cols-2 gap-6 pt-4 border-t border-border max-w-sm tabular-nums">
				<div>
					<dt class="text-xs text-ink-muted">Guest rating</dt>
					<dd class="mt-1 text-xl font-medium text-ink">
						{reviewsData.total_reviews > 0 ? `${reviewsData.average_rating.toFixed(1)} / 5` : 'New'}
					</dd>
				</div>
				<div>
					<dt class="text-xs text-ink-muted">Avg prep time</dt>
					<dd class="mt-1 text-xl font-medium text-ink">{kitchen?.default_prep_minutes ?? 20} min</dd>
				</div>
			</dl>
		</div>

		<!-- Hero Visual Moment: PrepOS Culinary Brand Showcase -->
		<div class="lg:col-span-6">
			<div class="bg-surface border border-border rounded-2xl p-6 sm:p-8 space-y-6">
				<div class="flex items-center gap-4">
					<span class="w-14 h-14 rounded-2xl bg-ember text-white flex items-center justify-center shrink-0">
						<UtensilsCrossed size={26} strokeWidth={1.6} />
					</span>
					<div>
						<p class="text-xl font-semibold tracking-tight text-ink">
							{kitchen?.name ?? 'PrepOS Cloud Kitchen'}
						</p>
						<p class="text-xs text-ink-secondary mt-0.5">
							Small-batch Bengaluru kitchen · Crafted fresh to order
						</p>
					</div>
				</div>

				<div class="grid grid-cols-1 sm:grid-cols-2 gap-3 pt-2 border-t border-border text-xs">
					<div class="p-3 rounded-xl bg-canvas border border-border space-y-1">
						<span class="text-ink-muted">Kitchen Hours</span>
						<p class="font-medium text-ink">Daily · 11:00 AM – 11:30 PM</p>
					</div>
					<div class="p-3 rounded-xl bg-canvas border border-border space-y-1">
						<span class="text-ink-muted">Delivery Zones</span>
						<p class="font-medium text-ink">Indiranagar, Horamavu &amp; Koramangala</p>
					</div>
				</div>

				<div class="flex flex-wrap items-center justify-between gap-2 text-xs text-ink-secondary pt-1">
					<span>Sealed eco-kraft packaging · Direct kitchen prices</span>
					<a href="/menu" class="font-medium text-ember hover:underline">Explore menu &rarr;</a>
				</div>
			</div>
		</div>
	</section>

	<!-- Signature Dishes with Real Photography -->
	<section class="space-y-6">
		<div class="flex items-end justify-between gap-4 border-b border-border pb-4">
			<div>
				<h2 class="text-2xl font-medium tracking-tight text-ink">Today on the pass</h2>
				<p class="mt-1 text-sm text-ink-secondary">Live menu items synced directly with today’s kitchen prep stock</p>
			</div>
			<a href="/menu" class="text-sm font-medium text-ember hover:underline inline-flex items-center gap-1 shrink-0">
				<span>Full menu</span>
				<ArrowRight size={15} strokeWidth={1.5} />
			</a>
		</div>

		{#if loading}
			<div class="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-4 gap-5">
				{#each [1, 2, 3, 4] as _}
					<div class="h-64 rounded-2xl bg-surface border border-border animate-pulse"></div>
				{/each}
			</div>
		{:else}
			<div class="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-4 gap-5">
				{#each signatureDishes as dish (dish.id)}
					{@const base = dish.variants.find((v) => v.is_default) ?? dish.variants[0]}
					<a
						href="/menu"
						class="bg-surface border border-border rounded-2xl p-3 flex flex-col justify-between gap-3 hover:border-ink-muted/30 transition-colors"
					>
						<div class="space-y-3">
							<div class="aspect-[4/3] rounded-xl overflow-hidden bg-subtle">
								{#if dish.image_url}
									<img
										src={dish.image_url}
										alt={dish.name}
										loading="lazy"
										class="w-full h-full object-cover"
									/>
								{:else}
									<div class="w-full h-full flex items-center justify-center text-ink-muted">
										<UtensilsCrossed size={24} strokeWidth={1.5} />
									</div>
								{/if}
							</div>

							<div class="px-1">
								<div class="flex items-center gap-2 text-xs text-ink-muted tabular-nums">
									<span class={dish.is_veg ? 'veg-mark' : 'nonveg-mark'}></span>
									<span>{dish.category_name}</span>
									<span>·</span>
									<span>{dish.prep_time_minutes}m</span>
								</div>
								<h3 class="mt-1.5 text-sm font-medium text-ink leading-snug">{dish.name}</h3>
								<p class="mt-1 text-xs text-ink-secondary line-clamp-2 leading-relaxed">{dish.description}</p>
							</div>
						</div>

						<div class="px-1 pt-2 border-t border-border flex items-center justify-between text-sm">
							<span class="font-medium text-ink tabular-nums">
								{base ? formatMoney(base.price_direct_cents) : '—'}
							</span>
							<span class="text-xs font-medium text-ember">Order</span>
						</div>
					</a>
				{/each}
			</div>
		{/if}
	</section>

	<!-- Customer Reviews & Photo Feedback -->
	<section id="reviews" class="grid grid-cols-1 lg:grid-cols-12 gap-8 items-start">
		<div class="lg:col-span-7 space-y-5">
			<div>
				<h2 class="text-2xl font-medium tracking-tight text-ink">Customer reviews</h2>
				<p class="mt-1 text-sm text-ink-secondary tabular-nums">
					{reviewsData.average_rating.toFixed(1)} average across {reviewsData.total_reviews} {reviewsData.total_reviews === 1 ? 'review' : 'reviews'}
				</p>
			</div>

			{#if reviewsData.reviews.length === 0}
				<div class="bg-surface border border-border rounded-2xl p-6 text-sm text-ink-secondary">
					No reviews published yet. Share photos and feedback from your recent order
				</div>
			{:else}
				<div class="space-y-4">
					{#each reviewsData.reviews as rev (rev.id)}
						<article class="bg-surface border border-border rounded-2xl p-5 space-y-3">
							<div class="flex items-start justify-between gap-3">
								<div class="flex items-center gap-3 min-w-0">
									{#if rev.author_avatar_url}
										<img
											src={rev.author_avatar_url}
											alt={rev.author_name}
											loading="lazy"
											class="w-9 h-9 rounded-full object-cover shrink-0"
										/>
									{:else}
										<span class="w-9 h-9 rounded-full bg-subtle text-ink-secondary text-xs font-medium flex items-center justify-center shrink-0">
											{rev.author_name.slice(0, 1).toUpperCase()}
										</span>
									{/if}
									<div class="min-w-0">
										<div class="flex items-center gap-2 flex-wrap">
											<span class="text-sm font-medium text-ink truncate">{rev.author_name}</span>
											{#if rev.verified_purchase}
												<span class="px-2 py-0.5 rounded bg-basil-soft text-basil text-[11px] font-medium">
													Verified order
												</span>
											{/if}
										</div>
										<p class="text-xs text-ink-muted truncate">
											{formatRelativeTime(rev.created_at)}
											{#if rev.dish_name}
												· {rev.dish_name}
											{/if}
										</p>
									</div>
								</div>

								<div class="flex items-center gap-0.5 shrink-0 tabular-nums" aria-label="{rev.rating} out of 5 stars">
									{#each [1, 2, 3, 4, 5] as s}
										<Star
											size={14}
											strokeWidth={1.5}
											class={s <= rev.rating ? 'text-ember fill-ember' : 'text-ink-muted'}
										/>
									{/each}
								</div>
							</div>

							{#if rev.title}
								<h3 class="text-sm font-medium text-ink">{rev.title}</h3>
							{/if}
							<p class="text-sm text-ink-secondary leading-relaxed">{rev.comment}</p>

							{#if rev.image_urls.length > 0}
								<div class="flex flex-wrap gap-2 pt-1">
									{#each rev.image_urls as url}
										<a href={url} target="_blank" rel="noreferrer">
											<img
												src={url}
												alt="Customer meal upload"
												loading="lazy"
												class="w-24 h-24 rounded-lg object-cover border border-border"
											/>
										</a>
									{/each}
								</div>
							{/if}

							{#if rev.owner_reply}
								<div class="p-3 rounded-xl bg-subtle border-l-2 border-l-ember text-xs space-y-1">
									<div class="flex items-center justify-between gap-2 text-ink-muted">
										<span class="font-medium text-ink">Kitchen reply</span>
										{#if rev.owner_replied_at}
											<span>{formatRelativeTime(rev.owner_replied_at)}</span>
										{/if}
									</div>
									<p class="text-ink-secondary leading-relaxed">{rev.owner_reply}</p>
								</div>
							{/if}

							{#if $auth.user && $auth.user.id !== rev.user_id}
								<div class="pt-1 flex justify-end">
									{#if reportedIds.includes(rev.id)}
										<span class="text-xs text-ink-muted">Reported for moderation</span>
									{:else}
										<button
											type="button"
											on:click={() => reportReview(rev.id)}
											class="text-xs text-ink-muted hover:text-danger inline-flex items-center gap-1 transition-colors"
										>
											<Flag size={12} strokeWidth={1.5} />
											Report
										</button>
									{/if}
								</div>
							{/if}
						</article>
					{/each}
				</div>
			{/if}
		</div>

		<!-- Share Feedback + Photo Upload Form -->
		<aside class="lg:col-span-5 bg-surface border border-border rounded-2xl p-6 space-y-4">
			<div>
				<h3 class="text-base font-medium text-ink">Share your feedback</h3>
				<p class="text-xs text-ink-secondary mt-1">
					Attach up to 3 meal photos (5 MB max per image)
				</p>
			</div>

			{#if !$auth.user}
				<div class="p-4 rounded-xl bg-subtle space-y-3">
					<p class="text-xs text-ink-secondary leading-relaxed">
						Sign in with your verified customer account to post a review or upload meal photos
					</p>
					<a href="/auth/login" class="inline-flex h-9 items-center px-4 rounded-lg bg-ember hover:bg-ember-hover text-white text-xs font-medium transition-colors">
						Sign in to review
					</a>
				</div>
			{:else}
				{#if revErr}
					<div class="p-3 rounded-lg bg-danger-soft border border-danger-border text-danger text-xs flex items-center gap-2">
						<AlertCircle size={15} strokeWidth={1.5} />
						<span>{revErr}</span>
					</div>
				{/if}
				{#if revMsg}
					<div class="p-3 rounded-lg bg-basil-soft border border-basil-border text-basil text-xs flex items-center gap-2">
						<CheckCircle2 size={15} strokeWidth={1.5} />
						<span>{revMsg}</span>
					</div>
				{/if}

				<form on:submit|preventDefault={submitReview} class="space-y-3">
					<div>
						<span class="block text-xs font-medium text-ink-secondary mb-1.5">Rating</span>
						<div class="flex items-center gap-1.5">
							{#each [1, 2, 3, 4, 5] as s}
								<button
									type="button"
									on:click={() => (rating = s)}
									aria-label={`Rate ${s} stars`}
									class="p-1.5 rounded-lg bg-subtle hover:opacity-90 transition-opacity"
								>
									<Star size={16} strokeWidth={1.5} class={s <= rating ? 'text-ember fill-ember' : 'text-ink-muted'} />
								</button>
							{/each}
						</div>
					</div>

					<div>
						<label for="rev-dish" class="block text-xs font-medium text-ink-secondary mb-1">Dish</label>
						<select id="rev-dish" bind:value={revDishId} class="w-full px-3 py-2 rounded-lg bg-subtle text-xs text-ink border border-border">
							<option value="">General kitchen feedback</option>
							{#each menuItems as d}
								<option value={d.id}>{d.name}</option>
							{/each}
						</select>
					</div>

					<div>
						<label for="rev-title" class="block text-xs font-medium text-ink-secondary mb-1">Headline</label>
						<input
							id="rev-title"
							type="text"
							bind:value={revTitle}
							placeholder="Warm biryani and crisp packaging"
							class="w-full px-3 py-2 rounded-lg bg-subtle border border-border text-xs text-ink placeholder:text-ink-muted focus:outline-none focus:border-ember"
						/>
					</div>

					<div>
						<label for="rev-comment" class="block text-xs font-medium text-ink-secondary mb-1">Comment</label>
						<textarea
							id="rev-comment"
							rows="3"
							required
							minlength="4"
							bind:value={revComment}
							placeholder="Taste, portion size, warmth, and delivery"
							class="w-full px-3 py-2 rounded-lg bg-subtle border border-border text-xs text-ink placeholder:text-ink-muted focus:outline-none focus:border-ember"
						></textarea>
					</div>

					<div>
						<label class="inline-flex items-center gap-1.5 px-3 py-2 rounded-lg bg-subtle border border-border hover:opacity-90 text-xs font-medium text-ink cursor-pointer">
							<Camera size={14} strokeWidth={1.5} />
							<span>{revFiles.length > 0 ? `${revFiles.length} photo(s) selected` : 'Attach up to 3 photos'}</span>
							<input type="file" accept="image/png,image/jpeg,image/webp" multiple on:change={handleFilePick} class="hidden" />
						</label>
					</div>

					<button
						type="submit"
						disabled={submittingRev}
						class="w-full h-10 rounded-lg bg-ember hover:bg-ember-hover text-white text-xs font-medium disabled:opacity-60 transition-colors"
					>
						{submittingRev ? 'Submitting...' : 'Publish review'}
					</button>
				</form>
			{/if}
		</aside>
	</section>
</div>
