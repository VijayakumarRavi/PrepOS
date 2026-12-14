<script lang="ts">
	import { createEventDispatcher } from 'svelte';
	import { apiFetch, ApiError, formatMoney } from '$lib/api';
	import BulkEditor from './BulkEditor.svelte';
	import MenuItemDrawer from '$lib/components/kitchen/MenuItemDrawer.svelte';
	import type { Ingredient, MenuCategory, MenuItem } from '$lib/types';
	import { Edit3, ImagePlus, Plus, Search, UtensilsCrossed } from 'lucide-svelte';

	export let categories: MenuCategory[] = [];
	export let items: MenuItem[] = [];
	export let ingredients: Ingredient[] = [];

	const dispatch = createEventDispatcher<{ refresh: void }>();

	let selectedCategoryId = 'all';
	let searchQuery = '';
	let vegFilter: 'all' | 'veg' | 'nonveg' | 'out_of_stock' = 'all';
	let errorMsg = '';

	// Inline Add Category
	let showAddCategory = false;
	let newCatName = '';
	let creatingCat = false;

	// Slide-over Menu Editor Drawer
	let drawerOpen = false;
	let editingItem: MenuItem | null = null;
	let busyId = '';

	$: visibleItems = items.filter((item) => {
		if (selectedCategoryId !== 'all' && item.category_id !== selectedCategoryId) return false;
		if (vegFilter === 'veg' && !item.is_veg) return false;
		if (vegFilter === 'nonveg' && item.is_veg) return false;
		if (vegFilter === 'out_of_stock' && item.is_available && item.is_active) return false;
		const q = searchQuery.trim().toLowerCase();
		if (!q) return true;
		return (
			item.name.toLowerCase().includes(q) ||
			item.description.toLowerCase().includes(q) ||
			item.category_name.toLowerCase().includes(q) ||
			item.variants.some(v=>v.recipe?.some(r=>r.ingredient_name.toLowerCase().includes(q))) ||
			item.add_ons.some(a=>a.name.toLowerCase().includes(q))
		);
	});

	function countInCategory(catId: string): number {
		return items.filter((i) => i.category_id === catId).length;
	}

	function openCreateDrawer() {
		editingItem = null;
		drawerOpen = true;
	}

	function openEditDrawer(item: MenuItem) {
		editingItem = item;
		drawerOpen = true;
	}

	async function toggleItemActive(item: MenuItem) {
		busyId = item.id;
		errorMsg = '';
		try {
			await apiFetch(`/api/v1/admin/menu/${item.id}`, {
				method: 'PATCH',
				body: JSON.stringify({ is_active: !item.is_active })
			});
			dispatch('refresh');
		} catch (e) {
			errorMsg = e instanceof ApiError ? e.message : 'Unable to update item status.';
		} finally {
			busyId = '';
		}
	}

	async function uploadDishPhoto(itemId: string, event: Event) {
		const input = event.target as HTMLInputElement;
		const file = input.files?.[0];
		if (!file) return;
		errorMsg = '';
		try {
			const fd = new FormData();
			fd.append('image', file);
			await apiFetch(`/api/v1/admin/menu/${itemId}/image`, { method: 'POST', body: fd });
			dispatch('refresh');
		} catch (e) {
			errorMsg = e instanceof ApiError ? e.message : 'Dish photo upload failed.';
		} finally {
			input.value = '';
		}
	}

	async function createCategory() {
		if (!newCatName.trim()) return;
		creatingCat = true;
		errorMsg = '';
		try {
			const created = await apiFetch<MenuCategory>('/api/v1/admin/categories', {
				method: 'POST',
				body: JSON.stringify({
					name: newCatName.trim(),
					sort_order: categories.length + 1
				})
			});
			newCatName = '';
			showAddCategory = false;
			selectedCategoryId = created.id;
			dispatch('refresh');
		} catch (e) {
			errorMsg = e instanceof ApiError ? e.message : 'Unable to create category.';
		} finally {
			creatingCat = false;
		}
	}
</script>

<div class="space-y-4">
	<BulkEditor {items} on:refresh />
	<!-- Top Toolbar -->
	<div class="bg-surface border border-border rounded-xl p-4 flex flex-wrap items-center justify-between gap-3">
		<div class="relative flex-1 min-w-[220px] max-w-md">
			<Search size={15} class="absolute left-3 top-1/2 -translate-y-1/2 text-ink-muted" />
			<input
				type="search"
				bind:value={searchQuery}
				placeholder="Search dishes, ingredients, or category"
				class="w-full pl-9 pr-3 py-2 rounded-lg border border-border bg-canvas text-xs text-ink placeholder:text-ink-muted focus:outline-none focus:border-ember"
			/>
		</div>

		<div class="flex flex-wrap items-center gap-2">
			<select bind:value={vegFilter} aria-label="Dietary and stock filter" class="px-3 py-2 rounded-lg border border-border bg-canvas text-xs text-ink">
				<option value="all">All items ({items.length})</option>
				<option value="veg">Pure Veg</option>
				<option value="nonveg">Non-Veg</option>
				<option value="out_of_stock">Out of stock / Hidden</option>
			</select>

			<button
				type="button"
				on:click={openCreateDrawer}
				class="px-3.5 py-2 rounded-lg bg-ember hover:bg-ember-hover text-white text-xs font-semibold inline-flex items-center gap-1.5 transition-colors"
			>
				<Plus size={14} />
				<span>Add New Item</span>
			</button>
		</div>
	</div>

	{#if errorMsg}
		<div class="p-3 rounded-lg bg-danger-soft border border-danger-border text-danger text-xs">{errorMsg}</div>
	{/if}

	<!-- Two-Column Category Tree + Dish List -->
	<div class="grid grid-cols-1 lg:grid-cols-12 gap-4 items-start">
		<!-- Left Category Rail -->
		<div class="lg:col-span-4 bg-surface border border-border rounded-xl overflow-hidden">
			<div class="px-4 py-3 border-b border-border flex items-center justify-between">
				<span class="text-xs font-semibold text-ink">Categories ({categories.length})</span>
				<button
					type="button"
					on:click={() => (showAddCategory = !showAddCategory)}
					class="text-xs font-medium text-ember hover:underline inline-flex items-center gap-1"
				>
					<Plus size={13} />
					Add Category
				</button>
			</div>

			{#if showAddCategory}
				<form on:submit|preventDefault={createCategory} class="p-3 border-b border-border bg-canvas flex gap-2">
					<input
						type="text"
						required
						bind:value={newCatName}
						placeholder="e.g. Healthy Salads"
						class="flex-1 px-2.5 py-1.5 rounded-lg border border-border bg-surface text-xs text-ink focus:outline-none focus:border-ember"
					/>
					<button
						type="submit"
						disabled={creatingCat}
						class="px-3 py-1.5 rounded-lg bg-ink text-canvas text-xs font-semibold disabled:opacity-50"
					>
						Add
					</button>
				</form>
			{/if}

			<div class="divide-y divide-border">
				<button
					type="button"
					on:click={() => (selectedCategoryId = 'all')}
					class="w-full px-4 py-3 text-left text-xs flex items-center justify-between border-l-2 transition-colors {selectedCategoryId === 'all'
						? 'bg-subtle border-l-ember font-semibold text-ink'
						: 'border-l-transparent text-ink-secondary hover:bg-subtle/40 hover:text-ink'}"
				>
					<span>All Menu Items</span>
					<span class="font-mono text-ink-muted tabular-nums">({items.length})</span>
				</button>

				{#each categories as cat (cat.id)}
					<button
						type="button"
						on:click={() => (selectedCategoryId = cat.id)}
						class="w-full px-4 py-3 text-left text-xs flex items-center justify-between border-l-2 transition-colors {selectedCategoryId === cat.id
							? 'bg-subtle border-l-ember font-semibold text-ink'
							: 'border-l-transparent text-ink-secondary hover:bg-subtle/40 hover:text-ink'}"
					>
						<span>{cat.name}</span>
						<span class="font-mono text-ink-muted tabular-nums">({countInCategory(cat.id)})</span>
					</button>
				{/each}
			</div>
		</div>

		<!-- Right Items List -->
		<div class="lg:col-span-8 bg-surface border border-border rounded-xl overflow-hidden">
			<div class="px-4 py-3 border-b border-border flex items-center justify-between gap-2">
				<span class="text-xs font-semibold text-ink">
					{selectedCategoryId === 'all'
						? 'All Categories'
						: categories.find((c) => c.id === selectedCategoryId)?.name ?? 'Menu Items'}
					<span class="text-ink-muted font-normal ml-1 tabular-nums">({visibleItems.length})</span>
				</span>
				<span class="text-[11px] text-ink-muted">Visibility controls customer menu · Stock syncs with ingredients</span>
			</div>

			{#if visibleItems.length === 0}
				<div class="p-10 text-center text-sm text-ink-secondary">
					No dishes match this category or search filter.
				</div>
			{:else}
				<div class="divide-y divide-border">
					{#each visibleItems as item (item.id)}
						{@const base = item.variants.find((v) => v.is_default) ?? item.variants[0]}
						{@const cogs = base?.calculated_cogs_cents ?? 0}
						{@const margin = base && base.price_direct_cents > 0 ? (((base.price_direct_cents - cogs) / base.price_direct_cents) * 100).toFixed(0) : '0'}
						<div class="p-4 flex flex-col sm:flex-row sm:items-center justify-between gap-4 hover:bg-subtle/30 transition-colors {!item.is_active ? 'opacity-65' : ''}">
							<div class="flex items-start gap-3.5 min-w-0 flex-1">
								<div class="relative w-16 h-16 rounded-lg overflow-hidden bg-subtle border border-border shrink-0 group">
									{#if item.image_url}
										<img src={item.image_url} alt={item.name} class="w-full h-full object-cover" />
									{:else}
										<div class="w-full h-full flex items-center justify-center text-ink-muted">
											<UtensilsCrossed size={18} strokeWidth={1.5} />
										</div>
									{/if}
									<label
										title="Upload new dish photo"
										class="absolute inset-0 bg-black/55 text-white opacity-0 group-hover:opacity-100 flex items-center justify-center cursor-pointer transition-opacity"
									>
										<ImagePlus size={14} />
										<input type="file" accept="image/png,image/jpeg,image/webp" on:change={(e) => uploadDishPhoto(item.id, e)} class="hidden" />
									</label>
								</div>

								<div class="min-w-0 space-y-1">
									<div class="flex items-center gap-2 flex-wrap">
										<span class={item.is_veg ? 'veg-mark' : 'nonveg-mark'}></span>
										<button
											type="button"
											on:click={() => openEditDrawer(item)}
											class="text-sm font-semibold text-ink hover:text-ember text-left transition-colors"
										>
											{item.name}
										</button>
										{#if !item.is_active}
											<span class="px-2 py-0.5 rounded bg-subtle text-[11px] font-medium text-ink-muted">Hidden</span>
										{:else if item.is_available}
											<span class="px-2 py-0.5 rounded bg-basil-soft text-[11px] font-medium text-basil">In Stock</span>
										{:else}
											<span class="px-2 py-0.5 rounded bg-danger-soft text-[11px] font-medium text-danger">Stocked Out</span>
										{/if}
									</div>

									<p class="text-xs text-ink-secondary tabular-nums">
										<span class="font-medium text-ink">{base ? formatMoney(base.price_direct_cents) : '—'}</span>
										{#if item.variants.length > 1 || item.add_ons.length > 0}
											<span> | customisable</span>
										{/if}
										<span> · {item.prep_time_minutes}m prep</span>
										<span> · COGS {formatMoney(cogs)} {base?.price_direct_cents ? (100*cogs/base.price_direct_cents).toFixed(1)+"%" : ""}</span>
										<span class="text-basil font-medium"> ({margin}% GM)</span>
									</p>
								</div>
							</div>

							<div class="flex items-center gap-2 shrink-0 self-end sm:self-center">
								<button
									type="button"
									role="switch"
									aria-checked={item.is_active}
									title={item.is_active ? 'Visible on customer menu — click to hide' : 'Hidden from customer menu — click to publish'}
									disabled={busyId === item.id}
									on:click={() => toggleItemActive(item)}
									class="px-3 py-1.5 rounded-lg border text-xs font-medium inline-flex items-center gap-2 transition-colors {item.is_active
										? 'border-basil-border bg-basil-soft text-basil hover:opacity-90'
										: 'border-ember/30 bg-ember-soft text-ember hover:opacity-90'}"
								>
									<span class="w-2 h-2 rounded-full {item.is_active ? 'bg-basil' : 'bg-ember'}"></span>
									<span>{item.is_active ? 'Shown on Menu' : 'Hidden (Click to Show)'}</span>
								</button>

								<button
									type="button"
									on:click={() => openEditDrawer(item)}
									class="px-3 py-1.5 rounded-lg border border-border bg-canvas hover:bg-subtle text-xs font-semibold text-ink inline-flex items-center gap-1.5 transition-colors"
								>
									<Edit3 size={13} />
									<span>Edit</span>
								</button>
							</div>
						</div>
					{/each}
				</div>
			{/if}
		</div>
	</div>
</div>

<MenuItemDrawer
	bind:open={drawerOpen}
	item={editingItem}
	{categories}
	{ingredients}
	on:saved={() => dispatch('refresh')}
/>
