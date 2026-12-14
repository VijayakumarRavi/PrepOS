<script lang="ts">
	import { createEventDispatcher } from 'svelte';
	import { apiFetch, ApiError, formatMoney, formatRelativeTime } from '$lib/api';
	import type { Ingredient, InventoryTransaction } from '$lib/types';
	import { AlertTriangle, Plus, Trash2 } from 'lucide-svelte';

	export let ingredients: Ingredient[] = [];
	export let lowStock: Ingredient[] = [];
	export let transactions: InventoryTransaction[] = [];

	const dispatch = createEventDispatcher<{ refresh: void }>();

	async function reprice(ing: Ingredient) {
		const value = prompt('Purchase price in ₹ per ' + ing.purchase_unit, String(ing.purchase_cost_cents / 100));
		if (value === null) return;
		if (!/^\d+(\.\d{1,2})?$/.test(value.trim())) { errorMsg = 'Enter a valid price.'; return; }
		try {
			await apiFetch('/api/v1/inventory/' + ing.id, {method:'PATCH',body:JSON.stringify({purchase_cost_cents:Math.round(Number(value)*100)})});
			errorMsg = '';
			dispatch('refresh');
		} catch { errorMsg = 'Could not update purchase cost.'; }
	}

	let errorMsg = '';
	let showCreateForm = false;
	let name = '';
	let category = 'Proteins';
	let item_type: 'ingredient' | 'packaging' = 'ingredient';
	let purchase_unit = 'kg';
	let storage_unit = 'g';
	let purchase_cost_dollars = '8.00';
	let purchase_to_storage_ratio = 1000;
	let current_stock = 5000;
	let low_stock_threshold = 1000;

	async function adjust(ing: Ingredient, delta: number, txType: 'purchase' | 'wastage') {
		errorMsg = '';
		try {
			await apiFetch(`/api/v1/inventory/${ing.id}/adjust`, {
				method: 'POST',
				body: JSON.stringify({
					delta,
					transaction_type: txType,
					notes: txType === 'purchase' ? 'Quick restock' : 'Kitchen wastage log'
				})
			});
			dispatch('refresh');
		} catch (e) {
			errorMsg = e instanceof ApiError ? e.message : 'Stock adjustment failed.';
		}
	}

	async function toggleAvailable(ing: Ingredient) {
		errorMsg = '';
		try {
			await apiFetch(`/api/v1/inventory/${ing.id}`, {
				method: 'PATCH',
				body: JSON.stringify({ is_available: !ing.is_available })
			});
			dispatch('refresh');
		} catch (e) {
			errorMsg = e instanceof ApiError ? e.message : 'Toggle failed.';
		}
	}

	async function createIngredient() {
		errorMsg = '';
		const purchase_cost_cents = Math.round(parseFloat(purchase_cost_dollars || '0') * 100);
		try {
			await apiFetch('/api/v1/inventory', {
				method: 'POST',
				body: JSON.stringify({
					name,
					category,
					item_type,
					purchase_unit,
					storage_unit,
					purchase_cost_cents,
					purchase_to_storage_ratio: Number(purchase_to_storage_ratio),
					current_stock: Number(current_stock),
					low_stock_threshold: Number(low_stock_threshold),
					is_available: true
				})
			});
			showCreateForm = false;
			name = '';
			dispatch('refresh');
		} catch (e) {
			errorMsg = e instanceof ApiError ? e.message : 'Could not create ingredient.';
		}
	}
</script>

<div class="space-y-6">
	{#if lowStock.length > 0}
		<div class="bg-warn-soft border border-warn-border rounded-xl p-4">
			<h3 class="text-xs font-bold uppercase tracking-wider text-warn inline-flex items-center gap-1.5">
				<AlertTriangle size={14} />
				Shopping & Low-Stock Alerts ({lowStock.length})
			</h3>
			<div class="mt-2.5 flex flex-wrap gap-2">
				{#each lowStock as ing}
					<div class="px-3 py-1.5 rounded-lg bg-surface border border-warn-border text-xs flex items-center gap-2">
						<span class="font-semibold text-ink">{ing.name}</span>
						<span class="font-mono text-danger tabular-nums">
							{ing.current_stock.toFixed(0)} {ing.storage_unit}
						</span>
						<button
							type="button"
							on:click={() => adjust(ing, ing.purchase_to_storage_ratio, 'purchase')}
							class="text-[11px] font-bold text-ember hover:underline"
						>
							+1 {ing.purchase_unit}
						</button>
					</div>
				{/each}
			</div>
		</div>
	{/if}

	{#if errorMsg}
		<div class="p-3 rounded-lg bg-danger-soft border border-danger-border text-danger text-xs">{errorMsg}</div>
	{/if}

	<div class="flex items-center justify-between">
		<h2 class="text-base font-bold text-ink">Ingredients & Packaging Stock</h2>
		<button
			type="button"
			on:click={() => (showCreateForm = !showCreateForm)}
			class="px-3.5 py-1.5 rounded-lg bg-ink text-canvas text-xs font-semibold inline-flex items-center gap-1.5"
		>
			<Plus size={14} />
			Add Ingredient
		</button>
	</div>

	{#if showCreateForm}
		<form on:submit|preventDefault={createIngredient} class="bg-surface border border-border rounded-xl p-5 grid grid-cols-1 sm:grid-cols-4 gap-3">
			<input type="text" required bind:value={name} placeholder="Name (e.g. Fresh Cilantro)" class="px-3 py-2 rounded-lg border border-border bg-canvas text-xs" />
			<input type="text" required bind:value={category} placeholder="Category" class="px-3 py-2 rounded-lg border border-border bg-canvas text-xs" />
			<select bind:value={item_type} class="px-3 py-2 rounded-lg border border-border bg-canvas text-xs">
				<option value="ingredient">Ingredient</option>
				<option value="packaging">Packaging</option>
			</select>
			<input type="text" required bind:value={purchase_unit} placeholder="Purchase unit (kg)" class="px-3 py-2 rounded-lg border border-border bg-canvas text-xs" />
			<input type="text" required bind:value={storage_unit} placeholder="Storage unit (g)" class="px-3 py-2 rounded-lg border border-border bg-canvas text-xs" />
			<input type="text" required bind:value={purchase_cost_dollars} placeholder="Cost (₹)" class="px-3 py-2 rounded-lg border border-border bg-canvas text-xs" />
			<input type="number" step="0.1" min="0.1" required bind:value={purchase_to_storage_ratio} placeholder="Ratio" class="px-3 py-2 rounded-lg border border-border bg-canvas text-xs" />
			<input type="number" step="1" min="0" required bind:value={current_stock} placeholder="Current stock" class="px-3 py-2 rounded-lg border border-border bg-canvas text-xs" />
			<div class="sm:col-span-4 flex justify-end gap-2">
				<button type="button" on:click={() => (showCreateForm = false)} class="px-3 py-1.5 rounded-lg border border-border text-xs">Cancel</button>
				<button type="submit" class="px-4 py-1.5 rounded-lg bg-ember text-white text-xs font-bold">Save Ingredient</button>
			</div>
		</form>
	{/if}

	<!-- Inventory Table -->
	<div class="bg-surface border border-border rounded-xl overflow-x-auto">
		<p class="text-xs p-3">Recipe prices use retail estimates from 14 Dec 2026. Select a price to edit it. Adding stock starts inventory deductions for that ingredient.</p>
		<table class="w-full text-left text-xs">
			<thead class="bg-subtle border-b border-border text-ink-secondary">
				<tr>
					<th class="px-4 py-3 font-semibold">Item</th>
					<th class="px-4 py-3 font-semibold">Type</th>
					<th class="px-4 py-3 font-semibold text-right">Stock</th>
					<th class="px-4 py-3 font-semibold text-right">Threshold</th>
					<th class="px-4 py-3 font-semibold text-right">Purchase Cost</th>
					<th class="px-4 py-3 font-semibold">Status</th>
					<th class="px-4 py-3 font-semibold text-right">Quick Actions</th>
				</tr>
			</thead>
			<tbody class="divide-y divide-border">
				{#each ingredients as ing (ing.id)}
					{@const isLow = ing.track_stock !== false && ing.current_stock <= ing.low_stock_threshold}
					<tr class="hover:bg-canvas/60">
						<td class="px-4 py-3">
							<p class="font-semibold text-ink">{ing.name}</p>
							<p class="text-[11px] text-ink-muted">{ing.category}</p>
						</td>
						<td class="px-4 py-3 capitalize text-ink-secondary">{ing.item_type}</td>
						<td class="px-4 py-3 text-right font-mono font-bold tabular-nums {isLow ? 'text-danger' : 'text-ink'}">
							{#if ing.track_stock === false}Cost only{:else}{ing.current_stock.toFixed(1)} {ing.storage_unit}{/if}
						</td>
						<td class="px-4 py-3 text-right font-mono tabular-nums text-ink-muted">
							{ing.low_stock_threshold.toFixed(0)} {ing.storage_unit}
						</td>
						<td class="px-4 py-3 text-right font-mono tabular-nums text-ink">
							<button class="underline" title="Edit purchase price" on:click={() => reprice(ing)}>{formatMoney(ing.purchase_cost_cents)} / {ing.purchase_unit}</button>
							{#if ing.price_source}<br/><a href={ing.price_source} target="_blank" rel="noreferrer" class="text-xs underline">Retail reference</a>{/if}
						</td>
						<td class="px-4 py-3">
							<button
								type="button"
								on:click={() => toggleAvailable(ing)}
								class="px-2 py-0.5 rounded-full text-[11px] font-semibold {ing.is_available
									? 'bg-basil-soft text-basil'
									: 'bg-danger-soft text-danger'}"
							>
								{ing.is_available ? 'In Use' : 'Disabled'}
							</button>
						</td>
						<td class="px-4 py-3 text-right space-x-1.5 whitespace-nowrap">
							<button
								type="button"
								on:click={() => adjust(ing, ing.purchase_to_storage_ratio, 'purchase')}
								class="px-2.5 py-1 rounded border border-border hover:bg-subtle font-semibold text-ink"
							>
								+1 {ing.purchase_unit}
							</button>
							<button
								type="button"
								on:click={() => adjust(ing, Math.max(1, ing.low_stock_threshold * 0.25), 'wastage')}
								title="Record Spoilage / Wastage"
								class="px-2 py-1 rounded border border-danger-border text-danger hover:bg-danger-soft inline-flex items-center gap-1"
							>
								<Trash2 size={12} />
								Waste
							</button>
						</td>
					</tr>
				{/each}
			</tbody>
		</table>
	</div>

	<!-- Stock & Wastage Ledger -->
	<section class="bg-surface border border-border rounded-xl p-5">
		<h3 class="text-sm font-bold text-ink mb-3">Recent Stock & Wastage Ledger</h3>
		<div class="overflow-x-auto">
			<table class="w-full text-left text-xs">
				<thead class="border-b border-border text-ink-muted">
					<tr>
						<th class="py-2 pr-3">Time</th>
						<th class="py-2 pr-3">Ingredient</th>
						<th class="py-2 pr-3">Event</th>
						<th class="py-2 pr-3 text-right">Delta</th>
						<th class="py-2 pr-3 text-right">Cost Impact</th>
						<th class="py-2">Notes</th>
					</tr>
				</thead>
				<tbody class="divide-y divide-border">
					{#each transactions.slice(0, 20) as tx}
						<tr>
							<td class="py-2 pr-3 text-ink-muted whitespace-nowrap">{formatRelativeTime(tx.created_at)}</td>
							<td class="py-2 pr-3 font-medium text-ink">{tx.ingredient_name}</td>
							<td class="py-2 pr-3 capitalize text-ink-secondary">{tx.transaction_type.replace('_', ' ')}</td>
							<td class="py-2 pr-3 text-right font-mono tabular-nums {tx.quantity_delta >= 0 ? 'text-basil' : 'text-danger'}">
								{tx.quantity_delta >= 0 ? '+' : ''}{tx.quantity_delta.toFixed(1)} {tx.unit}
							</td>
							<td class="py-2 pr-3 text-right font-mono tabular-nums text-ink">
								{formatMoney(Math.abs(tx.cost_impact_cents))}
							</td>
							<td class="py-2 text-ink-secondary">{tx.notes}</td>
						</tr>
					{/each}
				</tbody>
			</table>
		</div>
	</section>
</div>
