<script lang="ts">
	import { createEventDispatcher, tick } from 'svelte';
	import { apiFetch, ApiError, formatMoney } from '$lib/api';
	import type { Ingredient, MenuCategory, MenuItem } from '$lib/types';
	import { ImagePlus, Plus, Trash2, UtensilsCrossed, X } from 'lucide-svelte';

	const dialogExtraAttrs: Record<string, string> = { closedby: 'any' };

	export let open = false;
	export let item: MenuItem | null = null;
	export let categories: MenuCategory[] = [];
	export let ingredients: Ingredient[] = [];

	const dispatch = createEventDispatcher<{
		close: void;
		saved: void;
	}>();

	interface DraftRecipeLine {
		ingredient_id: string;
		quantity_required: number;
		is_essential: boolean;
	}

	interface DraftVariant {
		id?: string;
		name: string;
		priceDirectDollars: string;
		priceAggDollars: string;
		is_default: boolean;
		recipe: DraftRecipeLine[];
	}

	interface DraftAddon {
		id?: string;
		name: string;
		priceDollars: string;
		ingredient_id: string;
		quantity_required: number;
	}

	let dialogEl: HTMLDialogElement | null = null;
	let pressedOutside = false;

	let name = '';
	let description = '';
	let categoryId = '';
	let prepTime = 15;
	let isVeg = true;
	let isActive = true;
	let dietaryTagsRaw = '';
	let variants: DraftVariant[] = [];
	let addons: DraftAddon[] = [];
	let saving = false;
	let uploadingImg = false;
	let errorMsg = '';

	$: if (open && dialogEl && !dialogEl.open) {
		openDrawer();
	} else if (!open && dialogEl && dialogEl.open) {
		dialogEl.close();
	}

	async function openDrawer() {
		errorMsg = '';
		if (item) {
			name = item.name;
			description = item.description;
			categoryId = item.category_id;
			prepTime = item.prep_time_minutes;
			isVeg = item.is_veg;
			isActive = item.is_active;
			dietaryTagsRaw = item.dietary_tags.join(', ');
			variants = item.variants.map((v, idx) => ({
				id: v.id,
				name: v.name,
				priceDirectDollars: (v.price_direct_cents / 100).toFixed(2),
				priceAggDollars: (v.price_aggregator_cents / 100).toFixed(2),
				is_default: v.is_default || idx === 0,
				recipe: (v.recipe ?? []).map((r) => ({
					ingredient_id: r.ingredient_id,
					quantity_required: r.quantity_required,
					is_essential: r.is_essential
				}))
			}));
			addons = item.add_ons.map((a) => ({
				id: a.id,
				name: a.name,
				priceDollars: (a.price_cents / 100).toFixed(2),
				ingredient_id: a.ingredient_id ?? '',
				quantity_required: a.quantity_required
			}));
		} else {
			name = '';
			description = '';
			categoryId = categories[0]?.id ?? '';
			prepTime = 15;
			isVeg = true;
			isActive = true;
			dietaryTagsRaw = '';
			variants = [
				{
					name: 'Regular',
					priceDirectDollars: '14.99',
					priceAggDollars: '17.99',
					is_default: true,
					recipe: ingredients[0]
						? [{ ingredient_id: ingredients[0].id, quantity_required: 150, is_essential: true }]
						: []
				}
			];
			addons = [];
		}

		dialogEl?.showModal();
		await tick();
	}

	function closeSelf() {
		open = false;
		if (dialogEl?.open) dialogEl.close();
		dispatch('close');
	}

	function isOutside(e: PointerEvent): boolean {
		if (!dialogEl) return false;
		const r = dialogEl.getBoundingClientRect();
		return e.clientX < r.left || e.clientX > r.right || e.clientY < r.top || e.clientY > r.bottom;
	}

	function addVariant() {
		variants = [
			...variants,
			{
				name: 'Large',
				priceDirectDollars: '18.99',
				priceAggDollars: '21.99',
				is_default: variants.length === 0,
				recipe: []
			}
		];
	}

	function removeVariant(idx: number) {
		if (variants.length <= 1) return;
		variants = variants.filter((_, i) => i !== idx);
		if (!variants.some((v) => v.is_default) && variants[0]) {
			variants[0].is_default = true;
		}
	}

	function setDefaultVariant(idx: number) {
		variants = variants.map((v, i) => ({ ...v, is_default: i === idx }));
	}

	function addRecipeLine(vIdx: number) {
		const fallbackId = ingredients[0]?.id ?? '';
		if (!fallbackId) return;
		variants = variants.map((v, i) =>
			i === vIdx
				? {
						...v,
						recipe: [
							...v.recipe,
							{ ingredient_id: fallbackId, quantity_required: 50, is_essential: true }
						]
					}
				: v
		);
	}

	function removeRecipeLine(vIdx: number, rIdx: number) {
		variants = variants.map((v, i) =>
			i === vIdx ? { ...v, recipe: v.recipe.filter((_, ri) => ri !== rIdx) } : v
		);
	}

	function addAddon() {
		addons = [
			...addons,
			{ name: 'Extra Sauce', priceDollars: '1.99', ingredient_id: '', quantity_required: 0 }
		];
	}

	function removeAddon(idx: number) {
		addons = addons.filter((_, i) => i !== idx);
	}

	function previewDirectCents(list: DraftVariant[]): number {
		const def = list.find((v) => v.is_default) ?? list[0];
		return Math.round(parseFloat(def?.priceDirectDollars || '0') * 100) || 0;
	}

	function variantCogsCents(v: DraftVariant): number {
		return v.recipe.reduce((sum, line) => {
			const ing = ingredients.find((i) => i.id === line.ingredient_id);
			if (!ing) return sum;
			return sum + Math.round(line.quantity_required * ing.storage_cost_per_unit_cents);
		}, 0);
	}

	async function handleImageUpload(e: Event) {
		if (!item) return;
		const input = e.target as HTMLInputElement;
		const file = input.files?.[0];
		if (!file) return;
		uploadingImg = true;
		errorMsg = '';
		try {
			const fd = new FormData();
			fd.append('image', file);
			const updated = await apiFetch<MenuItem>(`/api/v1/admin/menu/${item.id}/image`, {
				method: 'POST',
				body: fd
			});
			item = updated;
			dispatch('saved');
		} catch (err) {
			errorMsg = err instanceof ApiError ? err.message : 'Dish photo upload failed.';
		} finally {
			uploadingImg = false;
			input.value = '';
		}
	}

	async function handleSave() {
		errorMsg = '';
		if (!name.trim()) {
			errorMsg = 'Dish name is required.';
			return;
		}
		if (variants.length === 0) {
			errorMsg = 'At least one portion variant is required.';
			return;
		}

		saving = true;
		const payload = {
			category_id: categoryId,
			name: name.trim(),
			description: description.trim(),
			dietary_tags: dietaryTagsRaw
				.split(',')
				.map((s) => s.trim())
				.filter(Boolean),
			prep_time_minutes: Number(prepTime) || 15,
			is_veg: isVeg,
			is_active: isActive,
			variants: variants.map((v, i) => ({
				id: v.id,
				name: v.name.trim() || 'Regular',
				price_direct_cents: Math.max(0, Math.round(parseFloat(v.priceDirectDollars || '0') * 100)),
				price_aggregator_cents: Math.max(0, Math.round(parseFloat(v.priceAggDollars || '0') * 100)),
				is_default: v.is_default || i === 0,
				recipe: v.recipe
					.filter((r) => r.ingredient_id && r.quantity_required > 0)
					.map((r) => ({
						ingredient_id: r.ingredient_id,
						quantity_required: Number(r.quantity_required),
						is_essential: r.is_essential
					}))
			})),
			add_ons: addons
				.filter((a) => a.name.trim())
				.map((a) => ({
					id: a.id,
					name: a.name.trim(),
					price_cents: Math.max(0, Math.round(parseFloat(a.priceDollars || '0') * 100)),
					ingredient_id: a.ingredient_id || null,
					quantity_required: a.ingredient_id ? Number(a.quantity_required) || 0 : 0
				}))
		};

		try {
			if (item) {
				await apiFetch<MenuItem>(`/api/v1/admin/menu/${item.id}`, {
					method: 'PATCH',
					body: JSON.stringify(payload)
				});
			} else {
				await apiFetch<MenuItem>('/api/v1/admin/menu', {
					method: 'POST',
					body: JSON.stringify(payload)
				});
			}
			dispatch('saved');
			closeSelf();
		} catch (err) {
			errorMsg = err instanceof ApiError ? err.message : 'Unable to save dish.';
		} finally {
			saving = false;
		}
	}
</script>

<dialog
	bind:this={dialogEl}
	{...dialogExtraAttrs}
	aria-labelledby="menu-drawer-title"
	on:close={closeSelf}
	on:pointerdown={(e) => (pressedOutside = isOutside(e))}
	on:pointerup={(e) => {
		if (pressedOutside && isOutside(e) && !('closedBy' in HTMLDialogElement.prototype)) {
			closeSelf();
		}
	}}
	class="w-full max-w-4xl rounded-2xl overflow-hidden shadow-2xl"
>
	<div class="bg-surface border border-border rounded-2xl overflow-hidden grid grid-cols-1 md:grid-cols-12 max-h-[92vh]">
		<!-- Left Live Customer Card Preview (Zomato Menu Editor style) -->
		<div class="hidden md:flex md:col-span-5 bg-canvas border-r border-border p-6 flex-col justify-between gap-6">
			<div class="space-y-2">
				<p class="text-xs font-medium text-ink-muted uppercase tracking-wider">Customer Preview</p>
				<p class="text-xs text-ink-secondary">Live appearance on the ordering storefront</p>
			</div>

			<div class="space-y-3">
				<div class="bg-surface border border-border rounded-xl p-4 space-y-3 shadow-sm">
					<div class="flex items-start justify-between gap-3">
						<div class="min-w-0 flex-1">
							<div class="flex items-center gap-2 mb-1">
								<span class={isVeg ? 'veg-mark' : 'nonveg-mark'}></span>
								<span class="text-[11px] text-ink-muted tabular-nums">
									{categories.find((c) => c.id === categoryId)?.name ?? 'Category'} · {prepTime}m
								</span>
							</div>
							<p class="text-sm font-semibold text-ink">
								{name.trim() || 'Untitled Dish'}
							</p>
							<p class="mt-1 text-[11px] text-ink-muted">
								Tap dish for full description in customer popup
							</p>
						</div>

						{#if item?.image_url}
							<img src={item.image_url} alt={name} class="w-20 h-20 rounded-lg object-cover shrink-0 border border-border" />
						{:else}
							<div class="w-20 h-20 rounded-lg bg-subtle border border-border flex items-center justify-center text-ink-muted shrink-0">
								<UtensilsCrossed size={20} strokeWidth={1.5} />
							</div>
						{/if}
					</div>

					<div class="flex items-center justify-between pt-2 border-t border-border text-xs">
						<div>
							<span class="text-sm font-semibold text-ink tabular-nums">
								{formatMoney(previewDirectCents(variants))}
							</span>
							{#if variants.length > 1 || addons.length > 0}
								<span class="block text-[10px] text-ink-muted">customisable</span>
							{/if}
						</div>
						<span class="px-3 py-1 rounded-lg bg-ember-soft text-ember font-semibold">+ Add</span>
					</div>
				</div>

				<p class="text-[11px] text-center text-ink-muted">Item preview on PrepOS menu</p>
			</div>

			<div class="text-xs text-ink-muted">
				{#if item}
					<label class="w-full py-2.5 px-3 rounded-lg border border-border bg-surface hover:bg-subtle text-ink font-medium inline-flex items-center justify-center gap-2 cursor-pointer transition-colors">
						<ImagePlus size={14} />
						<span>{uploadingImg ? 'Uploading photo...' : 'Upload dish photo (up to 5 MB)'}</span>
						<input type="file" accept="image/png,image/jpeg,image/webp" on:change={handleImageUpload} class="hidden" />
					</label>
				{:else}
					<p class="text-center">Save the dish first to upload its photo</p>
				{/if}
			</div>
		</div>

		<!-- Right Form Editor -->
		<div class="md:col-span-7 flex flex-col max-h-[92vh]">
			<div class="px-5 py-4 border-b border-border flex items-center justify-between gap-3 shrink-0">
				<div>
					<h1 id="menu-drawer-title" class="text-base font-semibold text-ink">
						{item ? item.name : 'Add New Menu Item'}
					</h1>
					<p class="text-xs text-ink-muted">Pricing, variants, recipe COGS &amp; add-ons</p>
				</div>
				<button
					type="button"
					on:click={closeSelf}
					aria-label="Close menu editor"
					class="p-1.5 rounded-lg text-ink-muted hover:text-ink hover:bg-subtle"
				>
					<X size={16} />
				</button>
			</div>

			<form on:submit|preventDefault={handleSave} class="flex-1 overflow-y-auto p-5 space-y-5">
				{#if errorMsg}
					<div class="p-3 rounded-lg bg-danger-soft border border-danger-border text-danger text-xs">
						{errorMsg}
					</div>
				{/if}

				<!-- Basic Info -->
				<div class="space-y-3">
					<h2 class="text-xs font-semibold uppercase tracking-wider text-ink-secondary">Basic Details</h2>

					<div class="grid grid-cols-1 sm:grid-cols-2 gap-3">
						<div>
							<label for="m-name" class="block text-xs font-medium text-ink-secondary mb-1">Dish Name</label>
							<!-- svelte-ignore a11y-autofocus -->
							<input id="m-name" type="text" required autofocus bind:value={name} class="w-full px-3 py-2 rounded-lg border border-border bg-canvas text-xs text-ink" />
						</div>
						<div>
							<label for="m-cat" class="block text-xs font-medium text-ink-secondary mb-1">Category</label>
							<select id="m-cat" bind:value={categoryId} class="w-full px-3 py-2 rounded-lg border border-border bg-canvas text-xs text-ink">
								{#each categories as c}
									<option value={c.id}>{c.name}</option>
								{/each}
							</select>
						</div>
					</div>

					<div>
						<label for="m-desc" class="block text-xs font-medium text-ink-secondary mb-1">Description</label>
						<textarea id="m-desc" rows="2" bind:value={description} class="w-full px-3 py-2 rounded-lg border border-border bg-canvas text-xs text-ink"></textarea>
					</div>

					<div class="grid grid-cols-2 sm:grid-cols-3 gap-3 items-end">
						<div>
							<label for="m-prep" class="block text-xs font-medium text-ink-secondary mb-1">Prep Time (min)</label>
							<input id="m-prep" type="number" min="1" max="180" bind:value={prepTime} class="w-full px-3 py-2 rounded-lg border border-border bg-canvas text-xs text-ink tabular-nums" />
						</div>
						<div>
							<label for="m-tags" class="block text-xs font-medium text-ink-secondary mb-1">Dietary Tags</label>
							<input id="m-tags" type="text" bind:value={dietaryTagsRaw} placeholder="high-protein, keto" class="w-full px-3 py-2 rounded-lg border border-border bg-canvas text-xs text-ink" />
						</div>
						<div class="flex items-center gap-3 pb-1.5">
							<label class="inline-flex items-center gap-1.5 text-xs text-ink cursor-pointer">
								<input type="checkbox" bind:checked={isVeg} class="accent-basil" />
								<span>Veg</span>
							</label>
							<label class="inline-flex items-center gap-1.5 text-xs text-ink cursor-pointer">
								<input type="checkbox" bind:checked={isActive} class="accent-ember" />
								<span>Active</span>
							</label>
						</div>
					</div>
				</div>

				<!-- Variants & Recipe Costing -->
				<div class="space-y-3 pt-4 border-t border-border">
					<div class="flex items-center justify-between">
						<h2 class="text-xs font-semibold uppercase tracking-wider text-ink-secondary">Item Pricing &amp; Variants</h2>
						<button type="button" on:click={addVariant} class="text-xs font-medium text-ember hover:underline inline-flex items-center gap-1">
							<Plus size={13} />
							Add variant
						</button>
					</div>

					{#each variants as v, vIdx}
						{@const cogsCents = variantCogsCents(v)}
						{@const directCents = Math.round(parseFloat(v.priceDirectDollars || '0') * 100)}
						{@const gmPct = directCents > 0 ? (((directCents - cogsCents) / directCents) * 100).toFixed(0) : '0'}
						<div class="p-3.5 rounded-xl bg-canvas border border-border space-y-3">
							<div class="flex flex-wrap items-center justify-between gap-2">
								<label class="inline-flex items-center gap-1.5 text-xs font-medium text-ink cursor-pointer">
									<input type="radio" checked={v.is_default} on:change={() => setDefaultVariant(vIdx)} class="accent-ember" />
									<span>Default portion</span>
								</label>
								<div class="flex items-center gap-3 text-[11px] tabular-nums">
									<span class="text-ink-muted">COGS {formatMoney(cogsCents)}</span>
									<span class="font-semibold text-basil">{gmPct}% GM</span>
									{#if variants.length > 1}
										<button type="button" on:click={() => removeVariant(vIdx)} aria-label="Remove variant" class="text-danger hover:opacity-80">
											<Trash2 size={13} />
										</button>
									{/if}
								</div>
							</div>

							<div class="grid grid-cols-1 sm:grid-cols-3 gap-2.5">
								<div>
									<label for={`v-name-${vIdx}`} class="block text-[11px] text-ink-muted mb-1">Variant Name</label>
									<input id={`v-name-${vIdx}`} type="text" required bind:value={v.name} class="w-full px-2.5 py-1.5 rounded-lg border border-border bg-surface text-xs text-ink" />
								</div>
								<div>
									<label for={`v-dir-${vIdx}`} class="block text-[11px] text-ink-muted mb-1">Direct Price (₹)</label>
									<input id={`v-dir-${vIdx}`} type="text" required bind:value={v.priceDirectDollars} class="w-full px-2.5 py-1.5 rounded-lg border border-border bg-surface text-xs text-ink font-mono tabular-nums" />
								</div>
								<div>
									<label for={`v-agg-${vIdx}`} class="block text-[11px] text-ink-muted mb-1">Aggregator Price (₹)</label>
									<input id={`v-agg-${vIdx}`} type="text" required bind:value={v.priceAggDollars} class="w-full px-2.5 py-1.5 rounded-lg border border-border bg-surface text-xs text-ink font-mono tabular-nums" />
								</div>
							</div>

							<!-- Recipe Ingredients for Auto Stock Deduction -->
							<div class="space-y-1.5 pt-2 border-t border-border">
								<div class="flex items-center justify-between text-[11px]">
									<span class="text-ink-secondary font-medium">Recipe Ingredients (auto-deducted)</span>
									<button type="button" on:click={() => addRecipeLine(vIdx)} class="text-ember font-medium hover:underline">
										+ Add ingredient
									</button>
								</div>
								{#each v.recipe as line, rIdx}
									<div class="flex items-center gap-2">
										<select bind:value={line.ingredient_id} class="flex-1 px-2 py-1.5 rounded-lg border border-border bg-surface text-xs text-ink">
											{#each ingredients as ing}
												<option value={ing.id}>{ing.name} ({ing.storage_unit})</option>
											{/each}
										</select>
										<input type="number" min="0.1" step="0.1" bind:value={line.quantity_required} class="w-20 px-2 py-1.5 rounded-lg border border-border bg-surface text-xs text-ink font-mono tabular-nums" />
										<button type="button" on:click={() => removeRecipeLine(vIdx, rIdx)} aria-label="Remove ingredient" class="p-1 text-ink-muted hover:text-danger">
											<X size={13} />
										</button>
									</div>
								{/each}
							</div>
						</div>
					{/each}
				</div>

				<!-- Map Add-ons -->
				<div class="space-y-3 pt-4 border-t border-border">
					<div class="flex items-center justify-between">
						<h2 class="text-xs font-semibold uppercase tracking-wider text-ink-secondary">Map Add-ons</h2>
						<button type="button" on:click={addAddon} class="text-xs font-medium text-ember hover:underline inline-flex items-center gap-1">
							<Plus size={13} />
							Add add-on
						</button>
					</div>

					{#if addons.length === 0}
						<p class="text-xs text-ink-muted">No add-ons mapped to this dish yet</p>
					{:else}
						<div class="space-y-2">
							<div class="grid grid-cols-12 gap-2 px-2.5 text-[11px] font-medium text-ink-muted">
								<span class="col-span-5">Add-on Title</span>
								<span class="col-span-2">Price (₹)</span>
								<span class="col-span-4">Stock Ingredient</span>
								<span class="col-span-1"></span>
							</div>
							{#each addons as addon, aIdx}
								<div class="grid grid-cols-12 gap-2 items-center p-2.5 rounded-lg bg-canvas border border-border">
									<input type="text" aria-label="Add-on title" placeholder="e.g. Extra Cheese" bind:value={addon.name} class="col-span-5 px-2.5 py-1.5 rounded-lg border border-border bg-surface text-xs text-ink" />
									<input type="text" aria-label="Add-on price in INR" placeholder="0.00" bind:value={addon.priceDollars} class="col-span-2 px-2 py-1.5 rounded-lg border border-border bg-surface text-xs text-ink font-mono tabular-nums" />
									<select aria-label="Linked stock ingredient" bind:value={addon.ingredient_id} class="col-span-4 px-2 py-1.5 rounded-lg border border-border bg-surface text-xs text-ink">
										<option value="">No stock link</option>
										{#each ingredients as ing}
											<option value={ing.id}>{ing.name}</option>
										{/each}
									</select>
									<button type="button" on:click={() => removeAddon(aIdx)} aria-label="Remove add-on" class="col-span-1 flex justify-center text-ink-muted hover:text-danger">
										<Trash2 size={13} />
									</button>
								</div>
							{/each}
						</div>
					{/if}
				</div>
			</form>

			<!-- Sticky Footer Actions (Discard / Save Changes) -->
			<div class="px-5 py-3.5 border-t border-border bg-surface flex items-center justify-end gap-3 shrink-0">
				<button
					type="button"
					on:click={closeSelf}
					class="px-4 py-2 rounded-lg text-xs font-semibold text-danger hover:bg-danger-soft transition-colors"
				>
					Discard
				</button>
				<button
					type="button"
					disabled={saving}
					on:click={handleSave}
					class="px-5 py-2 rounded-lg bg-ember hover:bg-ember-hover text-white text-xs font-semibold disabled:opacity-60 transition-colors"
				>
					{saving ? 'Saving...' : 'Save Changes'}
				</button>
			</div>
		</div>
	</div>
</dialog>
