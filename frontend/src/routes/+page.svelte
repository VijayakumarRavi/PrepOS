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
		MapPin,
		CookingPot,
		Bike,
		NotebookTabs
	} from 'lucide-svelte';

	let kitchen: KitchenInfo | null = null;
	let menuItems: MenuItem[] = [];
	let reviewsData: PublicReviewsResponse = {
		average_rating: 0,
		total_reviews: 0,
		reviews: []
	};
	let loading = true;
	let reviewUnavailable = false;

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

	$: signatureDishes = menuItems.filter(d => d.is_available).filter((d,i,list) =>
		list.findIndex(other => other.category_name === d.category_name) === i).slice(0, 4);

	onMount(async () => {
		const [menu, reviews] = await Promise.allSettled([
			apiFetch<{ kitchen: KitchenInfo; items: MenuItem[] }>('/api/v1/menu'),
			apiFetch<PublicReviewsResponse>('/api/v1/reviews')
		]);
		if (menu.status === 'fulfilled') {
			kitchen = menu.value.kitchen;
			menuItems = menu.value.items;
		}
		if (reviews.status === 'fulfilled') reviewsData = reviews.value;
		else reviewUnavailable = true;
		loading = false;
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
				revMsg = 'Review published';
				reviewUnavailable = false;
				reviewsData = await apiFetch<PublicReviewsResponse>('/api/v1/reviews');
			} else {
				revMsg = 'Thanks, your review is awaiting moderation';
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

<svelte:head>
	<script type="application/ld+json">{"@context":"https://schema.org","@type":"Restaurant","name":"PrepOS","url":"https://prepos.vjlab.dev/","hasMenu":"https://prepos.vjlab.dev/menu","image":"https://prepos.vjlab.dev/kitchen-spread.webp","areaServed":"Bengaluru","servesCuisine":"Indian"}</script>
</svelte:head>

<section class="hero wrap">
	<div class="intro">
		<p class="location"><MapPin size={18} strokeWidth={1.8} /> Bengaluru, India</p>
		<h1>Meals that<br />fit your <span>day.</span></h1>
		<p class="lead">Start with fruit and nut overnight oats and fresh ABC juice. Come back for a Creamy Garden Chicken Bowl, a crisp salad or a tangy chaat. Order for delivery or pickup in Bengaluru.</p>
		<div class="actions">
			<a class="primary" href="/menu">View menu <ArrowRight size={20} strokeWidth={1.8} /></a>
			{#if $auth.user}
				<a class="secondary" href="/orders">Track my orders</a>
			{:else}
				<a class="secondary" href="/about">About me</a>
			{/if}
		</div>
	</div>
	<img
		class="meal"
		src="/kitchen-spread.webp"
		srcset="/kitchen-spread-small.webp 640w, /kitchen-spread.webp 1254w"
		sizes="(max-width: 760px) 90vw, (max-width: 1280px) 45vw, 572px"
		width="1254" height="1254" fetchpriority="high"
		alt="Creamy Garden Chicken Bowl, fruit and nut overnight oats and beetroot juice"
	/>
</section>

<section id="how" aria-label="How it works">
	<ol class="wrap">
		<li>
			<NotebookTabs size={36} strokeWidth={1.5} />
			<div><h2>Choose your meal</h2><p>Pick your dishes and extras</p></div>
		</li>
		<li>
			<CookingPot size={36} strokeWidth={1.5} />
			<div><h2>We cook to order</h2><p>Follow the prep in your orders</p></div>
		</li>
		<li>
			<Bike size={36} strokeWidth={1.5} />
			<div><h2>Delivery or pickup</h2><p>At your door or at our kitchen</p></div>
		</li>
	</ol>
</section>

<div class="wrap sections">
	<section aria-labelledby="today">
		<div class="flex flex-wrap items-center justify-between gap-4 mb-6">
			<div>
				<h2 id="today">Today’s menu</h2>
				{#if kitchen && signatureDishes.length}
					<p class="text-sm text-ink-secondary mt-2">
						{kitchen.is_accepting_orders ? 'Kitchen open' : 'Orders paused'}
						{#if kitchen.is_accepting_orders} · About {kitchen.default_prep_minutes} min to prepare{/if}
					</p>
				{/if}
			</div>
			{#if signatureDishes.length}
				<a href="/menu" class="secondary">Full menu <ArrowRight size={18} /></a>
			{/if}
		</div>
		{#if loading}
			<p class="text-ink-secondary" role="status">Checking today’s dishes…</p>
		{:else if !kitchen}
			<p class="text-ink-secondary" role="status">The kitchen menu is temporarily unavailable.</p>
		{:else if !signatureDishes.length}
			<p class="text-ink-secondary">There are no dishes available right now. Check back soon.</p>
		{:else}
			<div class="dishes">
				{#each signatureDishes as dish (dish.id)}
					{@const base = dish.variants.find((v) => v.is_default) ?? dish.variants[0]}
					<a class="dish" href={'/menu?dish=' + encodeURIComponent(dish.id)}>
						{#if dish.image_url}
							<img src={dish.image_url} alt="" loading="lazy" class="w-full aspect-[4/3] object-cover rounded-xl mb-4" />
						{/if}
						<p class="flex items-center gap-2 text-sm text-ink-secondary">
							<span aria-label={dish.is_veg ? 'Vegetarian' : 'Non-vegetarian'} role="img" class={dish.is_veg ? 'veg-mark' : 'nonveg-mark'}></span>
							{dish.category_name} · {dish.prep_time_minutes} min
						</p>
						<h3 class="font-semibold text-lg mt-2">{dish.name}</h3>
						<p class="mt-1 text-sm text-ink-secondary line-clamp-2">{dish.description}</p>
						<div class="mt-4 flex justify-between font-semibold">
							<span>{base ? formatMoney(base.price_direct_cents) : 'See options'}</span>
							<ArrowRight size={20} />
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
				{#if reviewsData.total_reviews}
					<p class="mt-2 text-sm text-ink-secondary tabular-nums">
						{reviewsData.average_rating.toFixed(1)} average across {reviewsData.total_reviews} {reviewsData.total_reviews === 1 ? 'review' : 'reviews'}
					</p>
				{/if}
			</div>

			{#if loading}
				<p role="status">Loading reviews…</p>
			{:else if reviewUnavailable}
				<p role="status">Reviews are temporarily unavailable.</p>
			{:else if reviewsData.reviews.length === 0}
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

<style>
	.wrap {
		max-width: 1280px;
		margin-inline: auto;
		padding-inline: 32px;
	}
	.hero {
		display: grid;
		grid-template-columns: 51% 49%;
		align-items: center;
		padding-block: clamp(48px, 4.2vw, 72px);
	}
	.location {
		display: flex;
		align-items: center;
		gap: 8px;
		font-weight: 600;
		font-size: 15px;
		margin-bottom: 24px;
	}
	.location :global(svg), h1 span { color: var(--color-ember); }
	:global(html.dark) .location :global(svg), :global(html.dark) h1 span { color: #ffac7d; }
	h1, h2 { font-family: Fraunces, Georgia, serif; font-weight: 500; }
	h1 {
		font-size: clamp(48px, 6.4vw, 88px);
		line-height: 1.04;
		letter-spacing: -0.055em;
	}
	.lead {
		margin-block: 24px 32px;
		max-width: 460px;
		color: var(--color-ink-secondary);
		font-size: clamp(16px, 1.3vw, 18px);
		line-height: 1.7;
	}
	.meal {
		justify-self: end; height: auto;
		width: min(100%, 572px);
		filter: drop-shadow(0 16px 14px rgb(32 23 4 / 13%));
	}
	.actions, .primary, .secondary { display: flex; align-items: center; }
	.actions { gap: 32px; flex-wrap: wrap; }
	.primary, .secondary {
		gap: 12px;
		font-size: 16px;
		font-weight: 600;
		min-height: 48px;
	}
	.primary {
		background: var(--color-ember);
		color: white;
		padding: 16px 28px;
		border-radius: 100px;
		transition: background-color 160ms ease-out;
	}
	.primary:hover { background: var(--color-ember-hover); }
	.secondary { text-decoration: underline; text-underline-offset: 6px; text-decoration-thickness: 1px; }
	.secondary:hover { text-decoration-thickness: 2px; }
	#how, #reviews { scroll-margin-top: 96px; }
	#how { background: #183e31; color: #fffaf0; }
	#how ol { display: flex; padding-block: 40px; }
	#how li {
		display: flex;
		align-items: center;
		justify-content: center;
		gap: 20px;
		flex: 1;
	}
	#how li + li { border-left: 1px solid #fffaf044; }
	#how li :global(svg) { color: #ffcd88; flex-shrink: 0; }
	#how h2 { font-size: clamp(18px, 1.8vw, 24px); letter-spacing: -0.02em; }
	#how p { font-size: 14px; color: #e1e8db; margin-top: 4px; }
	.sections { padding-block: 72px; }
	.sections h2 { font-size: clamp(32px, 3.4vw, 48px); letter-spacing: -0.04em; line-height: 1.14; }
	.dishes { display: grid; grid-template-columns: repeat(auto-fit, minmax(min(256px, 100%), 1fr)); gap: 24px; }
	.dish { padding-block: 20px; border-top: 1px solid var(--color-border); }
	.dish:hover h3 { text-decoration: underline; }
	#reviews { margin-top: 64px; padding-top: 56px; border-top: 1px solid var(--color-border); }
	@media (max-width: 960px) {
		#how li { gap: 12px; }
		#how p { font-size: 12px; }
		#how li :global(svg) { width: 28px; }
		.actions { gap: 20px; }
		.lead { padding-right: 16px; }
	}
	@media (max-width: 760px) {
		.wrap { padding-inline: 20px; }
		.hero { grid-template-columns: 1fr; padding-block: 40px; gap: 40px; }
		.intro, .meal { width: min(100%, 480px); justify-self: center; }
		h1 { font-size: clamp(40px, 12vw, 68px); }
		.location { margin-bottom: 16px; font-size: 14px; }
		.lead { margin-block: 16px 24px; padding: 0; }
		.primary, .secondary { font-size: 14px; }
		.primary { padding: 12px 20px; }
		#how ol { flex-direction: column; padding-block: 12px; max-width: 480px; }
		#how li { justify-content: start; padding-block: 20px; gap: 20px; }
		#how li + li { border-left: 0; border-top: 1px solid #fffaf044; }
		#how p { font-size: 14px; }
		.sections { padding-block: 48px; }
		#reviews { margin-top: 40px; padding-top: 40px; }
	}
</style>
