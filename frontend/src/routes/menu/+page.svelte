<script lang="ts">
	import { onMount } from 'svelte';
	import { goto } from '$app/navigation';
	import { apiFetch, ApiError, formatMoney } from '$lib/api';
	import { auth } from '$lib/stores/auth';
	import { cart, cartSummary } from '$lib/stores/cart';
	import LocationPickerDialog from '$lib/components/LocationPickerDialog.svelte';
	import type {
		KitchenInfo,
		MenuAddon,
		MenuCategory,
		MenuItem,
		MenuVariant,
		Order,
		SavedAddress,
		SelectedDeliveryLocation
	} from '$lib/types';
	import {
		AlertCircle,
		Clock,
		MapPin,
		Minus,
		Plus,
		Search,
		ShoppingBag,
		SlidersHorizontal,
		Store,
		Trash2,
		X
	} from 'lucide-svelte';

	let kitchen: KitchenInfo | null = null;
	let categories: MenuCategory[] = [];
	let items: MenuItem[] = [];
	let loading = true;
	let errorMsg = '';

	// Storefront filters
	let selectedCategory = 'all';
	let searchQuery = '';
	let diet = '';
	let option = '';
	let addonGroup = '';
	let availableOnly = false;
	let customizable = false;
	let priceLimit: number | undefined;
	let sort = '';
	$: tags = [...new Set(items.flatMap(i => i.dietary_tags))].filter(t => !['Veg','Egg','Non-Veg','high_protein'].includes(t));
	$: options = [...new Set(items.flatMap(i => i.variants.length > 1 ? i.variants.map(v => v.name) : []))];
	$: groups = [...new Set(items.flatMap(i => i.add_ons.map(a=>a.group_name || 'Other')))];
	function clearFilters() {
		diet = option = addonGroup = searchQuery = sort = '';
		selectedCategory = 'all';
		highProteinOnly = availableOnly = customizable = false;
		priceLimit = undefined;
	}
	function lowest(item: MenuItem) {
		return Math.min(...item.variants.filter(v => !option || v.name === option).map(v=>v.price_direct_cents));
	}
	function macros(variant: MenuVariant | undefined, extras: MenuAddon[]) {
		if (!variant?.nutrition || extras.some(a => !a.nutrition)) return null;
		return variant.nutrition.map((n,i) => Math.round(n + extras.reduce((sum,a)=>sum+a.nutrition![i],0)));
	}
	$: chosen = customizingItem?.variants.find(v=>v.id===selectedVariantId);
	$: nutrition = macros(chosen, customizingItem?.add_ons.filter(a=>selectedAddonIds.includes(a.id)) ?? []);
	let highProteinOnly = false;

	// Customization modal
	let customizingItem: MenuItem | null = null;
	let selectedVariantId = '';
	let selectedAddonIds: string[] = [];

	// Delivery location picker & checkout state
	let fulfillmentType: 'delivery' | 'pickup' = 'delivery';
	let deliveryAddress = '';
	let addressDetails = '';
	let addressLabel = 'Home';
	let deliveryLat: number | null = null;
	let deliveryLng: number | null = null;
	let receiverName = '';
	let receiverPhone = '';
	let showLocationPicker = false;
	let loadedUserId: string | null = null;
	let savedAddresses: SavedAddress[] = [];
	let selectedAddressId = '';

	let kitchenNotes = '';
	let paymentMethod: 'online' | 'cash' = 'online';
	let placingOrder = false;
	let checkoutError = '';

	async function loadMenu() {
		const res = await apiFetch<{
				kitchen: KitchenInfo;
				categories: MenuCategory[];
				items: MenuItem[];
			}>('/api/v1/menu');
		kitchen = res.kitchen;
		categories = res.categories;
		items = res.items;
	}

	onMount(async () => {
		try {
			await loadMenu();
			const dishId = new URL(window.location.href).searchParams.get('dish');
			const dish = items.find((item) => item.id === dishId);
			if (dish) openDetailsModal(dish);
		} catch (e) {
			errorMsg = e instanceof ApiError ? e.message : 'Could not load kitchen menu.';
		} finally {
			loading = false;
		}
	});

	function applySavedAddress(addr: SavedAddress) {
		selectedAddressId = addr.id;
		deliveryAddress = addr.map_address;
		addressDetails = addr.address_details;
		addressLabel = addr.label || 'Home';
		deliveryLat = addr.lat;
		deliveryLng = addr.lng;
		receiverName = addr.receiver_name || $auth.user?.full_name || '';
		receiverPhone = addr.receiver_phone || $auth.user?.phone || '';
	}

	async function loadSavedAddresses() {
		try {
			const res = await apiFetch<{ addresses: SavedAddress[] }>('/api/v1/profile/addresses');
			savedAddresses = res.addresses;
			const def = savedAddresses.find((a) => a.is_default) ?? savedAddresses[0];
			if (def) {
				applySavedAddress(def);
			}
		} catch {
			// fallback to legacy profile fields
		}
	}

	$: if ($auth.user && loadedUserId !== $auth.user.id) {
		loadedUserId = $auth.user.id;
		deliveryAddress = $auth.user.default_address || '';
		addressDetails = $auth.user.address_details || '';
		addressLabel = $auth.user.address_label || 'Home';
		deliveryLat = $auth.user.default_lat;
		deliveryLng = $auth.user.default_lng;
		receiverName = $auth.user.full_name;
		receiverPhone = $auth.user.phone;
		loadSavedAddresses();
	} else if ($auth.loaded && !$auth.user && loadedUserId !== null) {
		loadedUserId = null;
		savedAddresses = [];
		selectedAddressId = '';
		deliveryAddress = '';
		addressDetails = '';
		addressLabel = 'Home';
		deliveryLat = null;
		deliveryLng = null;
		receiverName = '';
		receiverPhone = '';
		kitchenNotes = '';
	}

	$: filteredItems = items.filter((item) => {
		if (selectedCategory !== 'all' && item.category_slug !== selectedCategory) return false;
		if (diet === 'Veg' ? !item.is_veg : diet === 'Non-Veg' ? item.is_veg : diet && !item.dietary_tags.includes(diet)) return false;
		if (availableOnly && !item.is_available) return false;
		if (customizable && item.variants.length < 2 && !item.add_ons.some(a=>a.is_available)) return false;
		if (option && !item.variants.some(v=>v.name===option)) return false;
		if (addonGroup && !item.add_ons.some(a=>a.is_available && (a.group_name || 'Other')===addonGroup)) return false;
		if (priceLimit != null && lowest(item) > priceLimit*100) return false;
		if (highProteinOnly && !item.dietary_tags.includes('high_protein') && !item.variants.some(v=>(v.nutrition?.[1] ?? 0)>=20)) return false;
		if (searchQuery.trim()) {
			const q = searchQuery.trim().toLowerCase();
			if (
				!item.name.toLowerCase().includes(q) &&
				!item.description.toLowerCase().includes(q) &&
				!item.category_name.toLowerCase().includes(q) &&
				!item.variants.some(v=>[v.name,...(v.ingredients ?? [])].join(' ').toLowerCase().includes(q)) &&
				!item.add_ons.some(a=>a.name.toLowerCase().includes(q))
			) {
				return false;
			}
		}
		return true;
	}).sort((a,b)=> sort==='name' ? a.name.localeCompare(b.name) : sort ? (lowest(a)-lowest(b))*(sort==='asc'?1:-1) : 0);

	$: packagingFee = kitchen?.packaging_fee_cents ?? 0;
	$: deliveryFee = fulfillmentType === 'delivery' ? (kitchen?.delivery_fee_cents ?? 0) : 0;
	$: taxCents = Math.floor(($cartSummary.subtotalCents * (kitchen?.tax_rate_bps ?? 500)) / 10000);
	$: grandTotalCents = $cartSummary.subtotalCents + packagingFee + deliveryFee + taxCents;
	$: hasPinnedAddress = Boolean(deliveryAddress.trim() && addressDetails.trim());

	function defaultVariant(item: MenuItem): MenuVariant {
		return item.variants.find((v) => v.is_default) ?? item.variants[0];
	}

	function openDetailsModal(item: MenuItem) {
		if (!item.is_available) return;
		customizingItem = item;
		selectedVariantId = item.variants.find(v=>v.name === option)?.id ??
			(priceLimit != null && defaultVariant(item).price_direct_cents > priceLimit*100
				? item.variants.find(v=>v.price_direct_cents <= priceLimit!*100)?.id : defaultVariant(item)?.id) ?? '';
		selectedAddonIds = [];
	}

	function openCustomizer(item: MenuItem) {
		if (!item.is_available) return;
		if (item.variants.length === 1 && item.add_ons.filter((a) => a.is_available).length === 0) {
			cart.addItem(item, item.variants[0], [], 1);
			return;
		}
		openDetailsModal(item);
	}

	function toggleAddon(id: string) {
		if (selectedAddonIds.includes(id)) {
			selectedAddonIds = selectedAddonIds.filter((a) => a !== id);
		} else {
			selectedAddonIds = [...selectedAddonIds, id];
		}
	}

	function confirmCustomAdd() {
		if (!customizingItem) return;
		const variant =
			customizingItem.variants.find((v) => v.id === selectedVariantId) ??
			defaultVariant(customizingItem);
		const addons: MenuAddon[] = customizingItem.add_ons.filter((a) =>
			selectedAddonIds.includes(a.id)
		);
		cart.addItem(customizingItem, variant, addons, 1);
		customizingItem = null;
	}

	async function handleLocationSaved(e: CustomEvent<SelectedDeliveryLocation>) {
		const loc = e.detail;
		deliveryAddress = loc.mapAddress;
		addressDetails = loc.addressDetails;
		addressLabel = loc.label;
		deliveryLat = loc.lat;
		deliveryLng = loc.lng;
		receiverName = loc.receiverName;
		receiverPhone = loc.receiverPhone;
		checkoutError = '';

		if ($auth.user) {
			try {
				const created = await apiFetch<SavedAddress>('/api/v1/profile/addresses', {
					method: 'POST',
					body: JSON.stringify({
						label: loc.label,
						map_address: loc.mapAddress,
						address_details: loc.addressDetails,
						lat: loc.lat,
						lng: loc.lng,
						receiver_name: loc.receiverName,
						receiver_phone: loc.receiverPhone,
						is_default: true
					})
				});
				savedAddresses = [created, ...savedAddresses.map((a) => ({ ...a, is_default: false }))];
				selectedAddressId = created.id;
				await auth.refresh();
			} catch {
				// non-fatal: checkout still uses selected coordinates & details
			}
		}
	}

	async function handleCheckout() {
		if (placingOrder) return;
		checkoutError = '';
		if (!$auth.user) {
			goto('/auth/login');
			return;
		}
		if ($cart.length === 0) return;
		if (fulfillmentType === 'delivery' && (!deliveryAddress.trim() || !addressDetails.trim())) {
			showLocationPicker = true;
			return;
		}
		placingOrder = true;
		try {
			const body = JSON.stringify({
				fulfillment_type: fulfillmentType,
				delivery_address: deliveryAddress,
				address_details: addressDetails,
				delivery_lat: deliveryLat,
				delivery_lng: deliveryLng,
				customer_name: receiverName || undefined,
				customer_phone: receiverPhone || undefined,
				kitchen_notes: kitchenNotes,
				payment_method: paymentMethod,
				expected_total_cents: grandTotalCents,
				items: $cart.map((line) => ({
					menu_item_id: line.menuItemId,
					variant_id: line.variantId,
					quantity: line.quantity,
					addon_ids: line.addons.map((a) => a.id)
				}))
			});
			const order = await apiFetch<Order>('/api/v1/orders', {
				method: 'POST',
				headers: { 'Idempotency-Key': cart.checkoutKey($auth.user.id, body) },
				body
			});
			cart.clear();
			goto(`/orders/${order.id}`);
		} catch (e) {
			checkoutError = e instanceof ApiError ? e.message : 'Unable to place order.';
			if (e instanceof ApiError && e.code === 'CHECKOUT_PRICE_CHANGED') {
				try {
					await loadMenu();
					cart.refreshPrices(items);
				} catch {
					checkoutError = 'Prices changed and the menu could not refresh. Try again shortly.';
				}
			}
		} finally {
			placingOrder = false;
		}
	}
</script>

<div class="max-w-7xl mx-auto px-4 sm:px-6 py-6">
	<!-- Kitchen Hero Strip (Calm surface hierarchy, zero cluttered borders) -->
	<section class="bg-surface rounded-2xl p-5 sm:p-6 mb-6 border border-border">
		<div class="flex flex-col lg:flex-row lg:items-center justify-between gap-4">
			<div>
				{#if kitchen && items.some((item) => item.is_available)}
					<div class="flex items-center gap-3 flex-wrap">
						{#if kitchen.is_accepting_orders}
							<span class="inline-flex items-center gap-2 text-basil text-sm font-medium">
								Kitchen open
							</span>
							<span class="inline-flex items-center gap-1 text-sm text-ink-secondary tabular-nums">
								<Clock size={16} strokeWidth={1.5} />
								Prep {kitchen.default_prep_minutes} min
							</span>
						{:else}
							<span class="text-danger text-sm font-medium">Orders temporarily paused</span>
						{/if}
					</div>
				{/if}
				<h1 class="mt-2.5 text-2xl sm:text-3xl font-semibold tracking-tight text-ink">
					{kitchen?.name ?? 'PrepOS Cloud Kitchen'}
				</h1>
				<p class="mt-1 text-sm text-ink-secondary">
					Choose delivery or pick up your order at our Bengaluru kitchen.
				</p>
			</div>

			<!-- Search & Fulfillment Toggle -->
			<div class="flex flex-col sm:flex-row items-stretch sm:items-center gap-2.5">
				<div class="inline-flex p-1 rounded-xl bg-subtle">
					<button
						type="button"
						on:click={() => (fulfillmentType = 'delivery')}
						class="px-3 py-1.5 rounded-lg text-xs font-medium inline-flex items-center gap-1.5 transition-colors {fulfillmentType === 'delivery'
							? 'bg-surface text-ink'
							: 'text-ink-secondary hover:text-ink'}"
					>
						<MapPin size={14} strokeWidth={1.5} />
						Delivery
					</button>
					<button
						type="button"
						on:click={() => (fulfillmentType = 'pickup')}
						class="px-3 py-1.5 rounded-lg text-xs font-medium inline-flex items-center gap-1.5 transition-colors {fulfillmentType === 'pickup'
							? 'bg-surface text-ink'
							: 'text-ink-secondary hover:text-ink'}"
					>
						<Store size={14} strokeWidth={1.5} />
						Self-Pickup
					</button>
				</div>

				<div class="relative min-w-[230px]">
					<Search size={15} strokeWidth={1.5} class="absolute left-3 top-1/2 -translate-y-1/2 text-ink-muted" />
					<input
						type="search"
						bind:value={searchQuery}
						placeholder="Search dishes"
						class="w-full pl-9 pr-3 py-2 rounded-xl bg-subtle text-sm text-ink placeholder:text-ink-muted focus:outline-none focus:ring-1 focus:ring-ember"
					/>
				</div>
			</div>
		</div>

		<!-- Categories & Dietary Pills -->
		<div class="mt-4 pt-4 border-t border-border flex flex-wrap items-center justify-between gap-3">
			<div class="flex items-center gap-1.5 flex-wrap pb-1">
				<button
					type="button"
					on:click={() => (selectedCategory = 'all')}
					class="px-3 py-1.5 rounded-lg text-xs font-medium whitespace-nowrap transition-colors {selectedCategory === 'all'
						? 'bg-ink text-canvas'
						: 'bg-subtle text-ink-secondary hover:text-ink'}"
				>
					All Dishes
				</button>
				{#each categories as cat}
					<button
						type="button"
						on:click={() => (selectedCategory = cat.slug)}
						class="px-3 py-1.5 rounded-lg text-xs font-medium whitespace-nowrap transition-colors {selectedCategory === cat.slug
							? 'bg-ink text-canvas'
							: 'bg-subtle text-ink-secondary hover:text-ink'}"
					>
						{cat.name}
					</button>
				{/each}
			</div>

			<div class="filters flex items-center flex-wrap gap-2 text-xs w-full">
				<span class="inline-flex gap-1"><SlidersHorizontal size={14}/> Filters</span>
				<select aria-label="Diet" bind:value={diet}>
					<option value="">All diets</option><option value="Veg">Pure Veg</option>
					<option value="Egg">Egg</option><option value="Non-Veg">Non-veg including egg</option>
					{#each tags as tag}<option value={tag}>{tag.replaceAll('_',' ')}</option>{/each}
				</select>
				{#if options.length}<select aria-label="Variant" bind:value={option}><option value="">All variants</option>{#each options as v}<option>{v}</option>{/each}</select>{/if}
				{#if groups.length}<select aria-label="Add-on group" bind:value={addonGroup}><option value="">All add-ons</option>{#each groups as g}<option>{g}</option>{/each}</select>{/if}
				<input class="w-28" type="number" min="0" placeholder="Max ₹" aria-label="Maximum price" bind:value={priceLimit}/>
				<select aria-label="Sort menu" bind:value={sort}><option value="">Menu order</option><option value="asc">Lowest price</option><option value="desc">Highest price</option><option value="name">Name A–Z</option></select>
				<button aria-pressed={highProteinOnly} on:click={()=>highProteinOnly=!highProteinOnly}>High Protein</button>
				<button aria-pressed={availableOnly} on:click={()=>availableOnly=!availableOnly}>Available</button>
				<button aria-pressed={customizable} on:click={()=>customizable=!customizable}>Customizable</button>
				<button on:click={clearFilters}>Reset filters</button>
				<span role="status">{filteredItems.length} dishes</span>
			</div>
		</div>
	</section>

	{#if errorMsg}
		<div class="p-4 rounded-xl bg-danger-soft border border-danger-border text-danger text-sm flex items-center gap-2">
			<AlertCircle size={16} />
			<span>{errorMsg}</span>
		</div>
	{:else if loading}
		<div class="grid grid-cols-1 lg:grid-cols-3 gap-6">
			<div class="lg:col-span-2 grid grid-cols-1 sm:grid-cols-2 gap-4">
				{#each [1, 2, 3, 4] as _}
					<div class="h-44 rounded-xl bg-surface animate-pulse"></div>
				{/each}
			</div>
		</div>
	{:else}
		<div class="grid grid-cols-1 lg:grid-cols-12 gap-6 items-start">
			<!-- Menu Grid -->
			<div class="lg:col-span-8">
				{#if !items.length}
					<p class="text-ink-secondary py-8">There are no dishes available right now. Check back soon.</p>
				{:else if filteredItems.length === 0}
					<div class="bg-surface border border-border rounded-xl p-10 text-center">
						<p class="text-base font-medium text-ink">No dishes match your filters</p>
						<p class="mt-1 text-sm text-ink-secondary">Try clearing the search query or dietary filters.</p>
					</div>
				{:else}
					<div class="grid grid-cols-1 sm:grid-cols-2 gap-4">
						{#each filteredItems as item (item.id)}
							{@const baseVariant = item.variants.find(v=>v.name===option) ?? defaultVariant(item)}
							<article class="kitchen-ticket p-4 flex flex-col justify-between gap-4 {!item.is_available ? 'opacity-60' : ''}">
								<div class="flex items-start justify-between gap-3">
									<div class="flex-1 min-w-0">
										<div class="flex items-center gap-2 mb-1.5">
											<span class={item.is_veg ? 'veg-mark' : 'nonveg-mark'} title={item.is_veg ? 'Vegetarian' : 'Non-Vegetarian'}></span>
											<span class="text-xs text-ink-muted">
												{item.category_name} · <span class="tabular-nums">{item.prep_time_minutes}m</span>
											</span>
										</div>

										<button
											type="button"
											on:click={() => openDetailsModal(item)}
											disabled={!item.is_available}
											class="text-left group"
										>
											<h2 class="text-base font-semibold text-ink leading-snug group-hover:text-ember transition-colors">{item.name}</h2>
											<p class="mt-1 text-[11px] text-ink-muted">Ingredients &amp; nutrition</p>
										</button>
									</div>

									{#if item.image_url}
										<img
											src={item.image_url}
											alt={item.name}
											class="w-20 h-20 rounded-lg object-cover shrink-0"
										/>
									{/if}
								</div>

								<div class="flex items-center justify-between gap-2 pt-1">
									<div>
										<span class="text-base font-semibold text-ink tabular-nums">
											{item.variants.length>1 && !option ? 'From ' : ''}{baseVariant ? formatMoney(lowest(item)) : '—'}
										</span>
										{#if item.variants.length > 1 || item.add_ons.length > 0}
											<span class="block text-[11px] text-ink-muted">Customizable</span>
										{/if}
									</div>

									{#if item.is_available}
										<button
											type="button"
											on:click={() => openCustomizer(item)}
											class="px-3.5 py-1.5 rounded-lg bg-ember-soft text-ember hover:bg-ember hover:text-white text-xs font-semibold transition-colors inline-flex items-center gap-1"
										>
											<Plus size={14} strokeWidth={2} />
											Add
										</button>
									{:else}
										<span class="px-2.5 py-1 rounded-lg bg-danger-soft text-danger text-[11px] font-medium">
											{item.unavailable_reason ?? 'Sold Out'}
										</span>
									{/if}
								</div>
							</article>
						{/each}
					</div>
				{/if}
			</div>

			<!-- Sticky Cart & Checkout Panel -->
			<aside id="cart-panel" class="lg:col-span-4 bg-surface border border-border rounded-xl p-5 sticky top-20">
				<div class="flex items-center justify-between pb-3 border-b border-border">
					<h2 class="text-base font-semibold text-ink inline-flex items-center gap-2">
						<ShoppingBag size={17} strokeWidth={1.6} />
						Your Order
					</h2>
					{#if $cart.length > 0}
						<button
							type="button"
							on:click={() => cart.clear()}
							class="text-xs text-ink-muted hover:text-danger inline-flex items-center gap-1"
						>
							<Trash2 size={13} />
							Clear
						</button>
					{/if}
				</div>

				{#if $cart.length === 0}
					<div class="py-8 text-center">
						<p class="text-sm font-medium text-ink-secondary">Your bag is empty</p>
						<p class="mt-1 text-xs text-ink-muted">Add dishes from the menu to place a live kitchen order.</p>
					</div>
				{:else}
					<ul class="divide-y divide-border my-2 max-h-60 overflow-y-auto">
						{#each $cart as line (line.key)}
							{@const lineAddons = line.addons.reduce((s, a) => s + a.price_cents, 0)}
							<li class="py-3 flex items-start justify-between gap-2">
								<div class="min-w-0 flex-1">
									<div class="flex items-center gap-1.5">
										<span class={line.isVeg ? 'veg-mark' : 'nonveg-mark'}></span>
										<p class="text-sm font-medium text-ink truncate">{line.itemName}</p>
									</div>
									<p class="text-xs text-ink-muted mt-0.5">{line.variantName}</p>
									{#if line.addons.length > 0}
										<p class="text-[11px] text-ink-secondary mt-0.5">
											+ {line.addons.map((a) => a.name).join(', ')}
										</p>
									{/if}
								</div>

								<div class="flex flex-col items-end gap-1.5 shrink-0">
									<div class="inline-flex items-center rounded-lg bg-subtle">
										<button
											type="button"
											on:click={() => cart.setQty(line.key, line.quantity - 1)}
											class="p-1.5 text-ink-secondary hover:text-ink"
										>
											<Minus size={12} />
										</button>
										<span class="px-2 text-xs font-semibold tabular-nums">{line.quantity}</span>
										<button
											type="button"
											on:click={() => cart.setQty(line.key, line.quantity + 1)}
											class="p-1.5 text-ink-secondary hover:text-ink"
										>
											<Plus size={12} />
										</button>
									</div>
									<span class="text-xs font-semibold tabular-nums text-ink">
										{formatMoney((line.unitPriceCents + lineAddons) * line.quantity)}
									</span>
								</div>
							</li>
						{/each}
					</ul>

					<!-- Delivery Location & Notes -->
					<div class="mt-4 pt-3 border-t border-border space-y-3">
						{#if fulfillmentType === 'delivery'}
							<div class="p-3 rounded-xl bg-subtle space-y-2">
								<div class="flex items-center justify-between gap-2">
									<span class="text-xs font-semibold text-ink-secondary inline-flex items-center gap-1">
										<MapPin size={13} class="text-ember" />
										Deliver to
									</span>
									<button
										type="button"
										on:click={() => (showLocationPicker = true)}
										class="text-xs font-semibold text-ember hover:underline"
									>
										+ Add new address
									</button>
								</div>

								{#if savedAddresses.length > 0}
									<div class="space-y-1.5 max-h-40 overflow-y-auto">
										{#each savedAddresses as addr (addr.id)}
											<button
												type="button"
												on:click={() => applySavedAddress(addr)}
												class="w-full text-left p-2.5 rounded-lg border transition-colors {selectedAddressId === addr.id
													? 'bg-surface border-ember'
													: 'bg-canvas/60 border-border hover:bg-surface'}"
											>
												<div class="flex items-center justify-between gap-2">
													<span class="text-xs font-semibold text-ink">
														{addr.label} · {addr.address_details}
													</span>
													{#if addr.is_default}
														<span class="text-[10px] text-basil font-medium">Default</span>
													{/if}
												</div>
												<p class="text-[11px] text-ink-secondary line-clamp-1 mt-0.5">{addr.map_address}</p>
											</button>
										{/each}
									</div>
								{:else if hasPinnedAddress}
									<p class="text-xs font-semibold text-ink">{addressLabel} · {addressDetails}</p>
									<p class="text-[11px] text-ink-secondary line-clamp-2">{deliveryAddress}</p>
								{:else}
									<p class="text-xs text-ink-muted">
										Choose "+ Add new address" to drop a pin and enter your flat or house details.
									</p>
								{/if}
							</div>
						{/if}

						<div>
							<label for="notes" class="block text-xs font-medium text-ink-secondary mb-1">
								Cooking instructions
							</label>
							<input
								id="notes"
								type="text"
								bind:value={kitchenNotes}
								placeholder="Spice level, allergies, cutlery"
								class="w-full px-3 py-2 rounded-lg bg-subtle text-xs text-ink placeholder:text-ink-muted focus:outline-none focus:ring-1 focus:ring-ember"
							/>
						</div>

						<div class="flex items-center gap-2">
							<button
								type="button"
								on:click={() => (paymentMethod = 'online')}
								class="flex-1 py-2 rounded-lg text-xs font-semibold transition-colors {paymentMethod === 'online'
									? 'bg-ink text-canvas'
									: 'bg-subtle text-ink-secondary'}"
							>
								Pay Online
							</button>
							<button
								type="button"
								on:click={() => (paymentMethod = 'cash')}
								class="flex-1 py-2 rounded-lg text-xs font-semibold transition-colors {paymentMethod === 'cash'
									? 'bg-ink text-canvas'
									: 'bg-subtle text-ink-secondary'}"
							>
								Cash on {fulfillmentType === 'delivery' ? 'Delivery' : 'Pickup'}
							</button>
						</div>
					</div>

					<!-- Bill Breakdown -->
					<dl class="mt-4 pt-3 border-t border-border space-y-1.5 text-xs tabular-nums">
						<div class="flex justify-between text-ink-secondary">
							<dt>Item Subtotal</dt>
							<dd>{formatMoney($cartSummary.subtotalCents)}</dd>
						</div>
						<div class="flex justify-between text-ink-secondary">
							<dt>Eco Packaging</dt>
							<dd>{formatMoney(packagingFee)}</dd>
						</div>
						{#if fulfillmentType === 'delivery'}
							<div class="flex justify-between text-ink-secondary">
								<dt>Delivery Fee</dt>
								<dd>{formatMoney(deliveryFee)}</dd>
							</div>
						{/if}
						<div class="flex justify-between text-ink-secondary">
							<dt>Taxes ({((kitchen?.tax_rate_bps ?? 500) / 100).toFixed(1)}%)</dt>
							<dd>{formatMoney(taxCents)}</dd>
						</div>
						<div class="flex justify-between text-sm font-semibold text-ink pt-2 border-t border-border">
							<dt>Total to Pay</dt>
							<dd>{formatMoney(grandTotalCents)}</dd>
						</div>
					</dl>

					{#if checkoutError}
						<p class="mt-3 text-xs text-danger font-medium">{checkoutError}</p>
					{/if}

					<button
						type="button"
						disabled={placingOrder || kitchen?.is_accepting_orders === false}
						on:click={handleCheckout}
						class="mt-4 w-full py-2.5 px-4 rounded-xl bg-ember hover:bg-ember-hover text-white font-semibold text-sm transition-colors disabled:opacity-60"
					>
						{#if !$auth.user}
							Sign In to Place Order
						{:else if placingOrder}
							Placing Order...
						{:else if fulfillmentType === 'delivery' && !hasPinnedAddress}
							Choose Delivery Address · {formatMoney(grandTotalCents)}
						{:else}
							Place Order · {formatMoney(grandTotalCents)}
						{/if}
					</button>
				{/if}
			</aside>
		</div>
	{/if}
</div>

<LocationPickerDialog
	bind:open={showLocationPicker}
	initialAddress={deliveryAddress}
	initialDetails={addressDetails}
	initialLabel={addressLabel}
	initialLat={deliveryLat}
	initialLng={deliveryLng}
	{receiverName}
	{receiverPhone}
	on:save={handleLocationSaved}
/>

<!-- Variant & Add-on Customizer Modal -->
{#if customizingItem}
	<div class="fixed inset-0 z-50 bg-black/60 backdrop-blur-sm flex items-center justify-center p-4">
		<div class="bg-surface border border-border rounded-2xl max-w-md w-full max-h-[90dvh] overflow-y-auto p-5 shadow-2xl">
			<div class="flex items-start justify-between gap-3 pb-3 border-b border-border">
				<div class="flex items-start gap-3 min-w-0">
					{#if customizingItem.image_url}
						<img
							src={customizingItem.image_url}
							alt={customizingItem.name}
							class="w-16 h-16 rounded-lg object-cover border border-border shrink-0"
						/>
					{/if}
					<div class="min-w-0">
						<div class="flex items-center gap-2">
							<span class={customizingItem.is_veg ? 'veg-mark' : 'nonveg-mark'}></span>
							<h3 class="text-base font-semibold text-ink">{customizingItem.name}</h3>
						</div>
						<p class="text-xs text-ink-secondary mt-1 leading-relaxed">{customizingItem.description}</p>
					</div>
				</div>
				<button type="button" on:click={() => (customizingItem = null)} aria-label="Close dish details" class="p-1 text-ink-muted hover:text-ink shrink-0">
					<X size={18} />
				</button>
			</div>

			<div class="mt-4 space-y-4">
				<section class="rounded-xl bg-subtle p-3 text-sm space-y-2">
					<h4 class="font-semibold">Nutritional info per serving</h4>
					{#if nutrition}
						<div class="grid grid-cols-4 gap-1 text-center">
							{#each ['kcal','Protein','Carbs','Fat'] as label,i}
								<div><strong>{nutrition[i]}{i ? ' g' : ''}</strong><br/>{label}</div>
							{/each}
						</div>
						<p class="text-xs">Estimated for your selection, including extras. Actual portions may vary.</p>
					{:else}<p>Nutrition unavailable for this selection.</p>{/if}
					{#if chosen?.ingredients?.length}<p class="text-xs">Estimated ingredients · {chosen.ingredients.join(', ')}. Check with the kitchen about allergies.</p>{/if}
				</section>
				<div>
					<p class="text-xs font-semibold text-ink-muted mb-2">Choose an option</p>
					<div class="space-y-2">
						{#each customizingItem.variants as v}
							<label class="flex items-center justify-between p-2.5 rounded-xl cursor-pointer {selectedVariantId === v.id ? 'bg-ember-soft text-ink' : 'bg-subtle/70'}">
								<span class="flex items-center gap-2 text-sm font-medium text-ink">
									<input type="radio" bind:group={selectedVariantId} value={v.id} />
									{v.name}
								</span>
								<span class="text-sm font-semibold tabular-nums text-ink">{formatMoney(v.price_direct_cents)}</span>
							</label>
						{/each}
					</div>
				</div>

				{#if customizingItem.add_ons.some((a) => a.is_available)}
					{@const available = customizingItem.add_ons.filter((a) => a.is_available)}
					<div>
						<div class="space-y-2">
							{#each available as addon, index}
								{#if index === 0 || addon.group_name !== available[index - 1].group_name}
									<h3 class="text-sm font-semibold text-ink pt-2">{addon.group_name || 'Add-ons'}</h3>
								{/if}
								<label class="flex items-center justify-between p-2.5 rounded-xl cursor-pointer {selectedAddonIds.includes(addon.id) ? 'bg-ember-soft text-ink' : 'bg-subtle/70'}">
									<span class="flex items-center gap-2 text-sm text-ink">
										<input
											type="checkbox"
											checked={selectedAddonIds.includes(addon.id)}
											on:change={() => toggleAddon(addon.id)}
										/>
										{addon.name}
									</span>
									<span class="text-xs font-semibold tabular-nums text-ink">+{formatMoney(addon.price_cents)}</span>
								</label>
							{/each}
						</div>
					</div>
				{/if}
			</div>

			<button
				type="button"
				on:click={confirmCustomAdd}
				class="mt-5 w-full py-2.5 px-4 rounded-xl bg-ember hover:bg-ember-hover text-white font-semibold text-sm"
			>
				Add to Order
			</button>
		</div>
	</div>
{/if}

<style>
	.filters select,.filters button,.filters input { background:var(--color-subtle); padding:.55rem .7rem; border-radius:.6rem; max-width:min(100%,13rem); }
	.filters button[aria-pressed=true] { background:var(--color-ink); color:var(--color-canvas); }
</style>
