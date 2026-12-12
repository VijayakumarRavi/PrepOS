<script lang="ts">
	import '../app.css';
	import { onMount } from 'svelte';
	import { page } from '$app/stores';
	import { goto } from '$app/navigation';
	import { auth } from '$lib/stores/auth';
	import { cartSummary } from '$lib/stores/cart';
	import { theme } from '$lib/stores/theme';
	import { formatMoney } from '$lib/api';
	import {
		ChefHat,
		ClipboardList,
		LogOut,
		Moon,
		ShoppingBag,
		Sun,
		User,
		UtensilsCrossed
	} from 'lucide-svelte';

	onMount(() => {
		theme.init();
		auth.refresh();
	});

	$: currentPath = $page.url.pathname;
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
		await auth.logout();
		goto(wasPartner ? '/kitchen/login' : '/');
	}
</script>

<div class="min-h-screen flex flex-col bg-canvas text-ink">
	<a
		href="#main-content"
		class="sr-only focus:not-sr-only focus:fixed focus:top-3 focus:left-3 focus:z-50 focus:px-3.5 focus:py-2 focus:rounded-lg focus:bg-ember focus:text-white focus:text-xs focus:font-semibold"
	>
		Skip to main content
	</a>
	<header class="sticky top-0 z-30 bg-surface/95 backdrop-blur border-b border-border">
		<div class="max-w-7xl mx-auto px-4 sm:px-6 h-16 flex items-center justify-between gap-4">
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
				<!-- Customer Navigation Shell (Zero Kitchen/Partner links or visibility) -->
				<div class="flex items-center gap-6">
					<a href="/" class="flex items-center gap-2.5">
						<span class="w-8 h-8 rounded-lg bg-ember text-white flex items-center justify-center">
							<UtensilsCrossed size={16} strokeWidth={1.75} />
						</span>
						<div class="leading-tight">
							<span class="font-bold text-base tracking-tight text-ink">PrepOS</span>
							<span class="hidden sm:inline-block ml-1.5 text-xs font-medium text-ink-muted">Cloud Kitchen</span>
						</div>
					</a>

					<nav class="hidden md:flex items-center gap-1">
						<a
							href="/"
							class="px-3 py-1.5 rounded-lg text-sm font-medium transition-colors {currentPath === '/'
								? 'bg-subtle text-ink'
								: 'text-ink-secondary hover:text-ink hover:bg-subtle/60'}"
						>
							Home
						</a>
						<a
							href="/menu"
							class="px-3 py-1.5 rounded-lg text-sm font-medium transition-colors {currentPath.startsWith('/menu')
								? 'bg-subtle text-ink'
								: 'text-ink-secondary hover:text-ink hover:bg-subtle/60'}"
						>
							Menu
						</a>
						{#if $auth.user}
							<a
								href="/orders"
								class="px-3 py-1.5 rounded-lg text-sm font-medium inline-flex items-center gap-1.5 transition-colors {currentPath.startsWith('/orders')
									? 'bg-subtle text-ink'
									: 'text-ink-secondary hover:text-ink hover:bg-subtle/60'}"
							>
								<ClipboardList size={15} strokeWidth={1.6} />
								My Orders
							</a>
						{/if}
					</nav>
				</div>
			{/if}

			<div class="flex items-center gap-2">
				{#if !isKitchenRole && $cartSummary.count > 0}
					<a
						href="/menu#cart-panel"
						class="inline-flex items-center gap-2 px-3 py-1.5 rounded-lg bg-ember text-white text-sm font-semibold tabular-nums hover:bg-ember-hover transition-colors"
					>
						<ShoppingBag size={15} strokeWidth={1.75} />
						<span>{$cartSummary.count}</span>
						<span class="opacity-80">·</span>
						<span>{formatMoney($cartSummary.subtotalCents)}</span>
					</a>
				{/if}

				<button
					type="button"
					on:click={() => theme.toggle()}
					title={$theme === 'dark' ? 'Switch to light mode' : 'Switch to dark mode'}
					aria-label="Toggle color theme"
					class="p-2 rounded-lg bg-subtle text-ink-secondary hover:text-ink transition-colors"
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
						title="Sign out"
						class="p-2 rounded-lg text-ink-secondary hover:text-ink hover:bg-subtle transition-colors"
					>
						<LogOut size={16} strokeWidth={1.6} />
					</button>
				{:else if $auth.loaded}
					<a
						href="/auth/login"
						class="inline-flex items-center gap-1.5 px-3.5 py-1.5 rounded-lg bg-subtle text-sm font-medium text-ink hover:opacity-90 transition-opacity"
					>
						<User size={15} strokeWidth={1.6} />
						Sign In
					</a>
					<a
						href="/auth/register"
						class="hidden sm:inline-flex items-center px-3.5 py-1.5 rounded-lg bg-ember hover:bg-ember-hover text-white text-sm font-semibold transition-colors"
					>
						Create Account
					</a>
				{/if}
			</div>
		</div>

		<!-- Mobile compact nav -->
		<div class="md:hidden border-t border-border px-4 py-2 flex items-center gap-2 overflow-x-auto">
			{#if isKitchenRole}
				<a href="/kitchen" class="px-2.5 py-1 rounded text-xs font-medium {currentPath.startsWith('/kitchen') ? 'bg-subtle text-ink' : 'text-ink-secondary'}">Operations Console</a>
				<a href="/profile" class="px-2.5 py-1 rounded text-xs font-medium {currentPath.startsWith('/profile') ? 'bg-subtle text-ink' : 'text-ink-secondary'}">Profile</a>
			{:else}
				<a href="/" class="px-2.5 py-1 rounded text-xs font-medium {currentPath === '/' ? 'bg-subtle text-ink' : 'text-ink-secondary'}">Home</a>
				<a href="/menu" class="px-2.5 py-1 rounded text-xs font-medium {currentPath.startsWith('/menu') ? 'bg-subtle text-ink' : 'text-ink-secondary'}">Menu</a>
				{#if $auth.user}
					<a href="/orders" class="px-2.5 py-1 rounded text-xs font-medium {currentPath.startsWith('/orders') ? 'bg-subtle text-ink' : 'text-ink-secondary'}">My Orders</a>
					<a href="/profile" class="px-2.5 py-1 rounded text-xs font-medium {currentPath.startsWith('/profile') ? 'bg-subtle text-ink' : 'text-ink-secondary'}">Profile</a>
				{/if}
			{/if}
		</div>
	</header>

	<main id="main-content" tabindex="-1" class="flex-1 focus:outline-none">
		<slot />
	</main>

	{#if !isKitchenRole}
		<footer class="border-t border-border bg-surface/40 py-5 px-4 sm:px-6 text-xs text-ink-muted">
			<div class="max-w-7xl mx-auto flex flex-col sm:flex-row items-center justify-between gap-2">
				<span>PrepOS Cloud Kitchen · Fresh small-batch meals cooked to order</span>
				<span>Direct kitchen delivery &amp; pickup · Zero middleman markups</span>
			</div>
		</footer>
	{/if}
</div>
