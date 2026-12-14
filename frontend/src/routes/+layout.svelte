<script lang="ts">
	import '../app.css';
	import { onMount } from 'svelte';
	import { page as state } from '$app/state';
	import { toStore } from 'svelte/store';
	const page = toStore(() => ({ url: state.url }));
	import { afterNavigate, goto } from '$app/navigation';
	import { auth } from '$lib/stores/auth';
	import { cartSummary } from '$lib/stores/cart';
	import { theme } from '$lib/stores/theme';
	import { formatMoney } from '$lib/api';
	import {
		ChefHat,
		Menu,
		X,
		LogOut,
		Moon,
		ShoppingBag,
		Sun,
		User,
		CookingPot
	} from 'lucide-svelte';

	let menuOpen = false;
	let signingOut = false;
	let logoutError = '';
	afterNavigate(() => { menuOpen = false; });
	onMount(() => {
		auth.refresh();
		function checkSession(event: PageTransitionEvent) {
			if (event.persisted) window.location.reload();
		}
		function signedOut(event: StorageEvent) {
			if (event.key === 'prepos_logout' && $auth.user) window.location.replace('/');
		}
		window.addEventListener('pageshow', checkSession);
		window.addEventListener('storage', signedOut);
		return () => {
			window.removeEventListener('pageshow', checkSession);
			window.removeEventListener('storage', signedOut);
		};
	});

	$: currentPath = $page.url.pathname.replace(/\/$/, '') || '/';
	$: storefrontLinks = [
		['/', 'Home'], ['/#reviews', 'Reviews'], ['/menu', 'Menu'], ['/about', 'About me'],
		...($auth.user ? [['/orders', 'My orders']] : [])
	];
	$: activeLink = currentPath === '/' && $page.url.hash === '#reviews' ? '/#reviews' : currentPath;
	const pages: Record<string, [string,string]> = {
		'/': ['PrepOS | Breakfast and rice bowls in Bengaluru', 'Order overnight oats, fruit bowls, salads and rice bowls from PrepOS in Bengaluru for delivery or pickup.'],
		'/menu': ['Menu and prices | PrepOS Bengaluru', 'Browse breakfast combos, omelettes, chaats, juices and bowls. Pick a portion and customise your order for pickup or delivery.'],
		'/about': ['About me | PrepOS Bengaluru', 'Meet the Bengaluru kitchen behind PrepOS and explore breakfast favourites, lunch bowls and afternoon snacks.']
	};
	$: seo = pages[currentPath];
	$: canonical = 'https://prepos.vjlab.dev' + currentPath;
	$: isKitchenRole = $auth.user?.role === 'admin' || $auth.user?.role === 'kitchen_staff';

	// Keep Customer Storefront and Kitchen/Owner Partner Portal strictly separated
	$: if ($auth.loaded && isKitchenRole) {
		if (
			currentPath === '/' ||
			currentPath.startsWith('/menu') ||
			currentPath.startsWith('/orders') ||
			currentPath.startsWith('/auth')
		) {
			goto('/kitchen');
		}
	}
	$: if ($auth.loaded && $auth.user && !isKitchenRole) {
		if (currentPath === '/kitchen' || currentPath.startsWith('/kitchen/')) {
			goto('/');
		}
	}

	async function handleLogout() {
		const wasPartner = isKitchenRole;
		if (signingOut) return;
		signingOut = true;
		logoutError = '';
		try {
			await auth.logout();
		} catch {
			signingOut = false;
			logoutError = 'Sign-out failed. Refresh the page and try again.';
			return;
		}
		// Discard private page state and recheck the cookie on a fresh load.
		window.location.replace(wasPartner ? '/kitchen/login' : '/');
	}
</script>

<svelte:head>
	<title>{seo?.[0] ?? 'PrepOS — Cloud Kitchen'}</title>
	{#if seo}
		<meta name="description" content={seo[1]} />
		<link rel="canonical" href={canonical} />
		<meta property="og:title" content={seo[0]} />
		<meta property="og:description" content={seo[1]} />
		<meta property="og:type" content="website" />
		<meta property="og:url" content={canonical} />
		<meta property="og:image" content={currentPath === '/about' ? 'https://prepos.vjlab.dev/garden-bowls.webp' : 'https://prepos.vjlab.dev/kitchen-spread.webp'} />
		<meta name="twitter:card" content="summary_large_image" />
	{:else}<meta name="robots" content="noindex,nofollow" />{/if}
</svelte:head>
<svelte:window on:keydown={(event) => { if (event.key === 'Escape') menuOpen = false; }} />

<div class:storefront={!isKitchenRole && !currentPath.startsWith('/kitchen')} class="min-h-screen flex flex-col bg-canvas text-ink">
	<a
		href="#main-content"
		class="sr-only focus:not-sr-only focus:fixed focus:top-3 focus:left-3 focus:z-50 focus:px-3.5 focus:py-2 focus:rounded-lg focus:bg-ember focus:text-white focus:text-xs focus:font-semibold"
	>
		Skip to main content
	</a>
	<header class="sticky top-0 z-30 bg-canvas border-b border-border">
		<div class="max-w-7xl mx-auto px-4 sm:px-8 h-[76px] flex items-center justify-between gap-2">
			{#if isKitchenRole}
				<!-- Partner / Kitchen Staff Navigation Shell -->
				<div class="flex items-center gap-6">
					<a href="/kitchen" class="flex items-center gap-2.5">
						<span class="w-8 h-8 rounded-lg bg-ember text-white flex items-center justify-center">
							<ChefHat size={17} strokeWidth={1.75} />
						</span>
						<div class="leading-tight">
							<span class="font-bold text-base tracking-tight text-ink">PrepOS</span>
							<span class="ml-1.5 text-xs font-semibold text-ember">
								{$auth.user?.role === 'admin' ? 'Owner Portal' : 'Kitchen KDS'}
							</span>
						</div>
					</a>

					<nav class="hidden md:flex items-center gap-1">
						<a
							href="/kitchen"
							class="px-3 py-1.5 rounded-lg text-sm font-medium inline-flex items-center gap-1.5 transition-colors {currentPath.startsWith('/kitchen')
								? 'bg-subtle text-ink'
								: 'text-ink-secondary hover:text-ink hover:bg-subtle/60'}"
						>
							<ChefHat size={15} strokeWidth={1.6} />
							Operations Console
						</a>
					</nav>
				</div>
			{:else}
				<a class="wordmark" href="/" aria-label="PrepOS home">
					<CookingPot size={32} strokeWidth={1.8} class="text-ember" />
					PrepOS
				</a>
				<nav class="links hidden lg:flex" aria-label="Main">
					{#each storefrontLinks as [href, label]}
						<a {href} aria-current={activeLink === href ? (href === '/#reviews' ? 'location' : 'page') : undefined}>{label}</a>
					{/each}
				</nav>
			{/if}

			<div class="flex items-center gap-2">
				{#if !isKitchenRole && $cartSummary.count > 0}
					<a
						href="/menu#cart-panel"
						class="inline-flex items-center gap-2 px-3 py-1.5 rounded-lg bg-ember text-white text-sm font-semibold tabular-nums hover:bg-ember-hover transition-colors"
					>
						<ShoppingBag size={15} strokeWidth={1.75} />
						<span>{$cartSummary.count}</span>
						<span class="hidden sm:inline opacity-80">·</span>
						<span class="hidden sm:inline">{formatMoney($cartSummary.subtotalCents)}</span>
					</a>
				{/if}

				<button
					type="button"
					on:click={() => theme.toggle()}
					title={$theme === 'dark' ? 'Switch to light mode' : 'Switch to dark mode'}
					aria-label="Toggle color theme"
					class="p-2 rounded-lg text-ink-secondary hover:text-ink transition-colors"
				>
					{#if $theme === 'dark'}
						<Sun size={16} strokeWidth={1.75} />
					{:else}
						<Moon size={16} strokeWidth={1.75} />
					{/if}
				</button>

				{#if $auth.user}
					<a
						href="/profile"
						class="inline-flex items-center gap-2 px-2.5 py-1.5 rounded-lg bg-subtle hover:opacity-90 transition-opacity"
					>
						{#if $auth.user.avatar_url}
							<img
								src={$auth.user.avatar_url}
								alt={$auth.user.full_name}
								class="w-6 h-6 rounded-full object-cover border border-border"
							/>
						{:else}
							<span class="w-6 h-6 rounded-full bg-surface text-ink-secondary text-xs font-semibold flex items-center justify-center">
								{$auth.user.full_name.slice(0, 1).toUpperCase()}
							</span>
						{/if}
						<span class="hidden sm:inline text-sm font-medium text-ink max-w-[130px] truncate">
							{$auth.user.full_name}
						</span>
					</a>
					<button
						type="button"
						on:click={handleLogout}
						disabled={signingOut}
						aria-label="Sign out"
						title="Sign out"
						class="p-2 rounded-lg text-ink-secondary hover:text-ink hover:bg-subtle transition-colors"
					>
						<LogOut size={16} strokeWidth={1.6} />
					</button>
				{:else if $auth.loaded}
					<a
						href="/auth/login"
						class="inline-flex items-center gap-2 px-2 py-2 text-sm font-semibold text-ink hover:text-ember transition-colors"
					>
						<User size={15} strokeWidth={1.6} />
						Sign in
					</a>
					<a
						href="/auth/register"
						class="hidden sm:inline-flex items-center px-4 h-10 rounded-full bg-ember hover:bg-ember-hover text-white text-sm font-semibold transition-colors"
					>
						Create account
					</a>
				{/if}
				{#if !isKitchenRole}
					<button class="lg:hidden p-2" type="button" aria-label="Navigation" aria-expanded={menuOpen}
						on:click={() => menuOpen = !menuOpen}>
						{#if menuOpen}<X size={22}/>{:else}<Menu size={22}/>{/if}
					</button>
				{/if}
			</div>
		</div>
		{#if menuOpen && !isKitchenRole}
			<nav class="links lg:hidden flex flex-col p-5 border-t border-border" aria-label="Mobile">
				{#each storefrontLinks as [href, label]}
					<a {href} aria-current={activeLink === href ? (href === '/#reviews' ? 'location' : 'page') : undefined}>{label}</a>
				{/each}
				{#if $auth.user}
					<a href="/profile">Profile</a>
				{:else}
					<a class="sm:hidden" href="/auth/register">Create account</a>
				{/if}
			</nav>
		{/if}
		{#if logoutError}
			<p role="alert" class="px-4 pb-3 text-center text-sm font-semibold">{logoutError}</p>
		{/if}
	</header>

	<main id="main-content" tabindex="-1" class="flex-1 focus:outline-none">
		<slot />
	</main>

	{#if !isKitchenRole}
		<footer class="border-t border-border bg-surface/40 py-5 px-4 sm:px-6 text-xs text-ink-muted">
			<div class="max-w-7xl mx-auto flex flex-col sm:flex-row items-center justify-between gap-2">
				<span>PrepOS · Bengaluru</span>
				<span>Delivery &amp; pickup</span>
			</div>
		</footer>
	{/if}
</div>

<style>
	.storefront {
		--color-canvas: #fffaf0;
		--color-surface: #fffdf7;
		--color-ink: #183e31;
		--color-ink-secondary: #43564c;
		--color-ink-muted: #62695f;
		--color-subtle: #f4efe4;
		--color-ember: #bf4218;
		--color-ember-hover: #a33313;
	}
	:global(html.dark) .storefront {
		--color-canvas: #14251f;
		--color-surface: #1e332a;
		--color-subtle: #2b4136;
		--color-ink: #fffaf0;
		--color-ink-secondary: #e2e4d9;
		--color-ink-muted: #bdc9bd;
	}
	.wordmark {
		display: inline-flex;
		align-items: center;
		gap: 8px;
		font: 600 32px/1 Fraunces, Georgia, serif;
		letter-spacing: -0.05em;
	}
	.links { gap: 32px; font-size: 15px; font-weight: 600; }
	.links a:hover, .links a[aria-current] { color: var(--color-ember); }
	:global(html.dark) .links a:hover, :global(html.dark) .links a[aria-current] { color: #ffac7d; }
	@media (max-width: 1023px) {
		.links { gap: 20px; }
		.wordmark { font-size: 24px; gap: 4px; }
	}
	@media (max-width: 420px) {
		.wordmark :global(svg) { display: none; }
	}
</style>
