<script lang="ts">
	import { onDestroy, onMount } from 'svelte';
	import { goto } from '$app/navigation';
	import { apiFetch, ApiError } from '$lib/api';
	import { connectLiveStream, type LiveStreamHandle } from '$lib/liveStream';
	import { auth } from '$lib/stores/auth';
	import KdsOrdersPanel from '$lib/components/kitchen/KdsOrdersPanel.svelte';
	import OrderHistoryPanel from '$lib/components/kitchen/OrderHistoryPanel.svelte';
	import InventoryPanel from '$lib/components/kitchen/InventoryPanel.svelte';
	import SalesAnalyticsPanel from '$lib/components/kitchen/SalesAnalyticsPanel.svelte';
	import MenuRecipesPanel from '$lib/components/kitchen/MenuRecipesPanel.svelte';
	import UsersPanel from '$lib/components/kitchen/UsersPanel.svelte';
	import ModerationPanel from '$lib/components/kitchen/ModerationPanel.svelte';
	import type {
		Expense,
		Ingredient,
		InventoryTransaction,
		KdsBatchItem,
		KitchenSettings,
		MenuCategory,
		MenuItem,
		Order,
		Review,
		SalesAnalyticsReport
	} from '$lib/types';
	import {
		Users,
		BarChart3,
		Boxes,
		ChefHat,
		History,
		MessageSquare,
		RefreshCw,
		Utensils
	} from 'lucide-svelte';

	type PartnerTab = 'kds' | 'history' | 'menu' | 'inventory' | 'sales' | 'reviews' | 'users';

	let activeTab: PartnerTab = 'kds';
	let historyFocusOrderId = '';
	let loading = true;
	let errorMsg = '';
	let queueError = '';
	let signedIn = false;
	let tabRequest = 0;
	let usersPanel: UsersPanel | undefined;
	let historyPanel: OrderHistoryPanel | undefined;

	let orders: Order[] = [];
	let batchSummary: KdsBatchItem[] = [];
	let settings: KitchenSettings | null = null;
	let ingredients: Ingredient[] = [];
	let lowStock: Ingredient[] = [];
	let transactions: InventoryTransaction[] = [];
	let report: SalesAnalyticsReport | null = null;
	let expenses: Expense[] = [];
	let categories: MenuCategory[] = [];
	let menuItems: MenuItem[] = [];
	let adminReviews: Review[] = [];
	let togglingOnline = false;

	let liveStream: LiveStreamHandle | null = null;
	let destroyed = false;
	let queueRefresh: Promise<void> | null = null;
	let queueDirty = false;

	$: isAdmin = $auth.user?.role === 'admin';
	$: flaggedOrUnrepliedCount = adminReviews.filter(
		(r) => r.moderation_status === 'flagged_nsfw' || r.report_count > 0 || !r.owner_reply
	).length;
	$: activeOrderCount = orders.filter(
		(o) => o.status !== 'delivered' && o.status !== 'cancelled'
	).length;

	const TAB_TITLES: Record<PartnerTab, string> = {
		kds: 'Live Kitchen Orders',
		history: 'Order History',
		menu: 'Menu Editor & Costing',
		inventory: 'Inventory & Stock Ledger',
		sales: 'Sales & Profit Reporting',
		users: 'Users and customers',
		reviews: 'Customer Reviews'
	};

	function refreshQueue() {
		queueDirty = true;
		return (queueRefresh ??= loadQueue());
	}

	async function loadQueue() {
		try {
			do {
				queueDirty = false;
				try {
					const data = await apiFetch<{
						orders: Order[];
						batch_summary: KdsBatchItem[];
						settings: KitchenSettings;
					}>('/api/v1/kitchen/orders');
					if (destroyed) return;
					orders = data.orders;
					batchSummary = data.batch_summary;
					settings = data.settings;
					queueError = '';
				} catch (e) {
					queueError = e instanceof ApiError ? e.message : 'Unable to load kitchen orders.';
				}
			} while (queueDirty && !destroyed);
		} finally {
			queueRefresh = null;
		}
	}

	function selectTab(tab: PartnerTab, orderId = '') {
		if (tab === activeTab && !orderId) return;
		activeTab = tab;
		historyFocusOrderId = orderId;
		if (signedIn) void loadTab(tab, tab !== 'history');
	}

	function fetchMenu() {
		return apiFetch<{ categories: MenuCategory[]; items: MenuItem[] }>(
			$auth.user?.role === 'admin' ? '/api/v1/admin/menu' : '/api/v1/menu'
		);
	}

	async function refreshPartnerMenu() {
		const menu = await fetchMenu();
		if (!destroyed && activeTab === 'kds') menuItems = menu.items;
	}

	async function loadTab(tab: PartnerTab, showLoading = false) {
		const request = ++tabRequest;
		const isCurrent = () => !destroyed && request === tabRequest;
		loading = showLoading;
		errorMsg = '';
		try {
			if (tab === 'kds' || tab === 'menu') {
				const [menu, inventory] = await Promise.all([
					fetchMenu(),
					tab === 'menu'
						? apiFetch<{ ingredients: Ingredient[]; low_stock: Ingredient[] }>('/api/v1/inventory')
						: refreshQueue().then(() => null)
				]);
				if (!isCurrent()) return;
				categories = menu.categories;
				menuItems = menu.items;
				if (inventory) {
					ingredients = inventory.ingredients;
					lowStock = inventory.low_stock;
				}
			} else if (tab === 'inventory') {
				const [inventory, ledger] = await Promise.all([
					apiFetch<{ ingredients: Ingredient[]; low_stock: Ingredient[] }>('/api/v1/inventory'),
					apiFetch<{ transactions: InventoryTransaction[] }>('/api/v1/inventory/transactions')
				]);
				if (!isCurrent()) return;
				ingredients = inventory.ingredients;
				lowStock = inventory.low_stock;
				transactions = ledger.transactions;
			} else if (tab === 'sales') {
				const [analytics, costs] = await Promise.all([
					apiFetch<SalesAnalyticsReport>('/api/v1/admin/analytics?days=30'),
					apiFetch<{ expenses: Expense[] }>('/api/v1/admin/expenses')
				]);
				if (!isCurrent()) return;
				report = analytics;
				expenses = costs.expenses;
			} else if (tab === 'reviews') {
				const data = await apiFetch<{ reviews: Review[] }>('/api/v1/admin/reviews');
				if (isCurrent()) adminReviews = data.reviews;
			}
		} catch (e) {
			if (isCurrent()) errorMsg = e instanceof ApiError ? e.message : 'Unable to load this tab.';
		} finally {
			if (isCurrent()) loading = false;
		}
	}

	function refreshActiveTab() {
		if (!signedIn || loading) return;
		if (activeTab === 'history') historyPanel?.refresh();
		else if (activeTab === 'users') void usersPanel?.refresh();
		else void loadTab(activeTab);
	}

	async function toggleKitchenOnline() {
		if (!settings || !isAdmin) return;
		togglingOnline = true;
		try {
			settings = await apiFetch<KitchenSettings>('/api/v1/kitchen/settings', {
				method: 'PATCH',
				body: JSON.stringify({ is_accepting_orders: !settings.is_accepting_orders })
			});
			void refreshQueue();
		} catch (e) {
			errorMsg = e instanceof ApiError ? e.message : 'Unable to update kitchen settings.';
		} finally {
			togglingOnline = false;
		}
	}

	onMount(async () => {
		const user = await auth.refresh();
		if (destroyed) return;
		if (!user || (user.role !== 'admin' && user.role !== 'kitchen_staff')) {
			goto('/kitchen/login');
			return;
		}
		signedIn = true;
		void loadTab(activeTab, activeTab !== 'history');

		liveStream = connectLiveStream({
			url: '/api/v1/kitchen/stream',
			events: ['connected', 'resync', 'kitchen_order_event'],
			onRefresh: refreshQueue
		});
		if (activeTab !== 'kds') void refreshQueue();
	});

	onDestroy(() => {
		destroyed = true;
		liveStream?.stop();
		liveStream = null;
	});
</script>

<div class="max-w-[1440px] mx-auto px-4 sm:px-6 py-6 flex flex-col lg:flex-row gap-6 items-start">
	<!-- Left Partner Navigation Rail (Zomato Partner style sidebar) -->
	<aside class="w-full lg:w-60 shrink-0 bg-surface border border-border rounded-xl p-2 lg:sticky lg:top-20">
		<div class="hidden lg:block px-3 py-2.5 border-b border-border mb-1.5">
			<div class="flex items-center gap-2">
				<span class={settings?.is_accepting_orders !== false ? 'live-dot' : 'live-dot-ember'}></span>
				<span class="text-xs font-medium text-ink truncate">
					{settings?.kitchen_name ?? 'PrepOS Cloud Kitchen'}
				</span>
			</div>
			<p class="text-[11px] text-ink-muted mt-0.5">
				{isAdmin ? 'Owner Partner Console' : 'Kitchen Staff KDS'}
			</p>
		</div>

		<nav class="flex lg:flex-col gap-1 overflow-x-auto lg:overflow-visible">
			<button
				type="button"
				on:click={() => selectTab('kds')}
				class="h-9 px-3 rounded-lg text-xs font-medium inline-flex items-center justify-between gap-2 whitespace-nowrap transition-colors {activeTab === 'kds'
					? 'bg-subtle text-ink'
					: 'text-ink-secondary hover:text-ink hover:bg-subtle/50'}"
			>
				<span class="inline-flex items-center gap-2.5">
					<ChefHat size={16} strokeWidth={1.5} class="shrink-0" />
					<span>Orders</span>
				</span>
				{#if activeOrderCount > 0}
					<span class="font-mono text-[11px] text-ember tabular-nums">{activeOrderCount}</span>
				{/if}
			</button>

			<button
				type="button"
				on:click={() => selectTab('history')}
				class="h-9 px-3 rounded-lg text-xs font-medium inline-flex items-center justify-between gap-2 whitespace-nowrap transition-colors {activeTab === 'history'
					? 'bg-subtle text-ink'
					: 'text-ink-secondary hover:text-ink hover:bg-subtle/50'}"
			>
				<span class="inline-flex items-center gap-2.5">
					<History size={16} strokeWidth={1.5} class="shrink-0" />
					<span>Order history</span>
				</span>
			</button>

			{#if isAdmin}
				<button
					type="button"
					on:click={() => selectTab('menu')}
					class="h-9 px-3 rounded-lg text-xs font-medium inline-flex items-center justify-between gap-2 whitespace-nowrap transition-colors {activeTab === 'menu'
						? 'bg-subtle text-ink'
						: 'text-ink-secondary hover:text-ink hover:bg-subtle/50'}"
				>
					<span class="inline-flex items-center gap-2.5">
						<Utensils size={16} strokeWidth={1.5} class="shrink-0" />
						<span>Menu</span>
					</span>
					<span class="font-mono text-[11px] text-ink-muted tabular-nums">{menuItems.length}</span>
				</button>
			{/if}

			<button
				type="button"
				on:click={() => selectTab('inventory')}
				class="h-9 px-3 rounded-lg text-xs font-medium inline-flex items-center justify-between gap-2 whitespace-nowrap transition-colors {activeTab === 'inventory'
					? 'bg-subtle text-ink'
					: 'text-ink-secondary hover:text-ink hover:bg-subtle/50'}"
			>
				<span class="inline-flex items-center gap-2.5">
					<Boxes size={16} strokeWidth={1.5} class="shrink-0" />
					<span>Inventory</span>
				</span>
				{#if lowStock.length > 0}
					<span class="font-mono text-[11px] text-danger tabular-nums">{lowStock.length} low</span>
				{/if}
			</button>

			{#if isAdmin}
				<button
					type="button"
					on:click={() => selectTab('sales')}
					class="h-9 px-3 rounded-lg text-xs font-medium inline-flex items-center gap-2.5 whitespace-nowrap transition-colors {activeTab === 'sales'
						? 'bg-subtle text-ink'
						: 'text-ink-secondary hover:text-ink hover:bg-subtle/50'}"
				>
					<BarChart3 size={16} strokeWidth={1.5} class="shrink-0" />
					<span>Reporting</span>
				</button>

				<button type="button" on:click={() => selectTab('users')}
          class="h-9 px-3 rounded-lg text-xs font-medium inline-flex items-center gap-2 {activeTab === 'users' ? 'bg-subtle text-ink' : 'text-ink-secondary hover:bg-subtle/50'}">
          <Users size={16} strokeWidth={1.5} /> Users
        </button>
				<button
					type="button"
					on:click={() => selectTab('reviews')}
					class="h-9 px-3 rounded-lg text-xs font-medium inline-flex items-center justify-between gap-2 whitespace-nowrap transition-colors {activeTab === 'reviews'
						? 'bg-subtle text-ink'
						: 'text-ink-secondary hover:text-ink hover:bg-subtle/50'}"
				>
					<span class="inline-flex items-center gap-2.5">
						<MessageSquare size={16} strokeWidth={1.5} class="shrink-0" />
						<span>Reviews</span>
					</span>
					{#if flaggedOrUnrepliedCount > 0}
						<span class="font-mono text-[11px] text-ember tabular-nums">{flaggedOrUnrepliedCount}</span>
					{/if}
				</button>
			{/if}
		</nav>
	</aside>

	<!-- Fluid Workspace Pane -->
	<div class="flex-1 min-w-0 w-full space-y-5">
		<div class="flex flex-wrap items-center justify-between gap-3">
			<h1 class="text-2xl font-semibold tracking-tight text-ink">
				{TAB_TITLES[activeTab]}
			</h1>

			<div class="flex items-center gap-2">
				{#if isAdmin && settings}
					<button
						type="button"
						disabled={togglingOnline}
						on:click={toggleKitchenOnline}
						class="h-9 px-3.5 rounded-lg border border-border text-xs font-medium inline-flex items-center gap-2 transition-colors {settings.is_accepting_orders
							? 'bg-basil-soft text-basil border-basil-border'
							: 'bg-danger-soft text-danger border-danger-border'}"
					>
						<span class="w-2 h-2 rounded-full {settings.is_accepting_orders ? 'bg-basil' : 'bg-danger'}"></span>
						<span>{settings.is_accepting_orders ? 'Online' : 'Offline'}</span>
					</button>
				{/if}
				<button
					type="button"
					on:click={refreshActiveTab}
					class="h-9 px-3 rounded-lg border border-border bg-surface hover:bg-subtle text-xs font-medium text-ink inline-flex items-center gap-1.5"
				>
					<RefreshCw size={13} />
					<span>Refresh</span>
				</button>
			</div>
		</div>

		{#if errorMsg || (activeTab === 'kds' && queueError)}
			<div class="p-4 rounded-xl bg-danger-soft border border-danger-border text-danger text-sm">
				{errorMsg || queueError}
			</div>
		{/if}
		{#if loading}
			<div class="h-64 rounded-xl bg-surface border border-border animate-pulse"></div>
		{:else if activeTab === 'kds'}
			<KdsOrdersPanel {orders} {batchSummary} {settings} {menuItems} {isAdmin} refreshMenu={refreshPartnerMenu} on:refresh={() => loadTab('kds')} />
		{:else if activeTab === 'history'}
			<OrderHistoryPanel bind:this={historyPanel} {isAdmin} initialSelectedId={historyFocusOrderId} />
		{:else if activeTab === 'menu' && isAdmin}
			<MenuRecipesPanel {categories} items={menuItems} {ingredients} on:refresh={() => loadTab('menu')} />
		{:else if activeTab === 'inventory'}
			<InventoryPanel {ingredients} {lowStock} {transactions} on:refresh={() => loadTab('inventory')} />
		{:else if activeTab === 'sales' && isAdmin}
			<SalesAnalyticsPanel {report} {expenses} on:refresh={() => loadTab('sales')} />
		{:else if activeTab === 'users' && isAdmin}
			<UsersPanel bind:this={usersPanel} />
		{:else if activeTab === 'reviews' && isAdmin}
			<ModerationPanel
				reviews={adminReviews}
				on:refresh={() => loadTab('reviews')}
				on:openOrder={(e) => selectTab('history', e.detail.orderId)}
			/>
		{/if}
	</div>
</div>
