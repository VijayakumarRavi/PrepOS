<script lang="ts">
	import { createEventDispatcher } from 'svelte';
	import type { MenuItem } from '$lib/types';
	import { apiFetch, formatMoney } from '$lib/api';

	export let items: MenuItem[];
	const dispatch = createEventDispatcher<{refresh:void}>();
	let kind = 'variant';
	let query = '';
	let selected: string[] = [];
	let name = '', group = '', error = '', message = '';
	let price: number | undefined;
	let aggregator: number | undefined;
	let busy = false;
	$: rows = items.flatMap(d => kind === 'variant'
		? d.variants.map(v => ({id:v.id, dish:d.name, label:v.name, group:'', price:v.price_direct_cents, other:v.price_aggregator_cents, cost:v.calculated_cogs_cents ?? 0}))
		: d.add_ons.map(a => ({id:a.id, dish:d.name, label:a.name, group:a.group_name || '', price:a.price_cents, other:0, cost:a.calculated_cogs_cents ?? 0})));
	$: visible = rows.filter(r => [r.dish,r.label,r.group].join(' ').toLowerCase().includes(query.trim().toLowerCase()));
	function reset() {
		selected = [];
		name = group = query = error = '';
		price = aggregator = undefined;
	}
	async function save() {
		error = message = '';
		const changes = selected.map(id => ({
			id, name:name.trim() || undefined, group:kind === 'addon' && group.trim() || undefined,
			price:price == null ? undefined : Math.round(price*100),
			aggregator:kind === 'variant' && aggregator != null ? Math.round(aggregator*100) : undefined
		}));
		if (!confirm('Apply these edits to ' + selected.length + ' selected options?')) return;
		busy = true;
		try {
			const res = await apiFetch<{updated:number}>('/api/v1/admin/menu/bulk', {method:'PATCH',body:JSON.stringify({kind,changes})});
			message = res.updated + ' options updated.';
			reset();
			dispatch('refresh');
		} catch { error = 'No changes saved. Check for duplicate names or refresh the menu.'; }
		finally { busy = false; }
	}
</script>

<details class="bg-surface border border-border rounded-xl p-4 text-sm">
	<summary class="font-semibold cursor-pointer">Bulk edit variants and add-ons</summary>
	<form on:submit|preventDefault={save}>
		<fieldset disabled={busy} class="space-y-3 mt-4">
			<div class="flex flex-wrap gap-2">
				<select aria-label="Option type" bind:value={kind} on:change={reset}><option value="variant">Variants</option><option value="addon">Add-ons</option></select>
				<input type="search" aria-label="Find options" placeholder="Dish, option or group" bind:value={query} on:input={() => selected=[]}/>
				<button type="button" on:click={() => selected=visible.map(r=>r.id)}>Select all ({visible.length})</button>
				<button type="button" on:click={() => selected=[]}>Clear selection</button>
			</div>
			<div class="max-h-64 overflow-auto divide-y divide-border">
				{#each visible as row (row.id)}
					<label class="flex items-center gap-3 py-3">
						<input type="checkbox" bind:group={selected} value={row.id}/>
						<span class="flex-1">{row.dish}<br/><strong>{row.group} {row.label}</strong></span>
						<span class="text-xs text-right">{formatMoney(row.price)}{#if kind==='variant'} direct · {formatMoney(row.other)} aggregator{/if}<br/>
							COGS {formatMoney(row.cost)} {row.price ? '('+(100*row.cost/row.price).toFixed(1)+'%)' : ''}</span>
					</label>
				{/each}
			</div>
			<p>Only filled fields will change. Prices are per option.</p>
			<div class="flex gap-2 flex-wrap">
				<input aria-label="New name" placeholder="New name" maxlength="150" bind:value={name}/>
				<input type="number" min="0" step=".01" placeholder="Price ₹" aria-label="Price ₹" bind:value={price}/>
				{#if kind==='variant'}
					<input type="number" min="0" step=".01" placeholder="Aggregator ₹" aria-label="Aggregator ₹" bind:value={aggregator}/>
				{:else}
					<input placeholder="Group name" aria-label="Group name" maxlength="80" bind:value={group}/>
				{/if}
				<button class="bg-ember text-white disabled:opacity-50" disabled={!selected.length || (!name.trim() && !group.trim() && price == null && aggregator == null)}>Update {selected.length} selected</button>
			</div>
			<p role="status">{message}</p>
			{#if error}<p class="text-danger" role="alert">{error}</p>{/if}
		</fieldset>
	</form>
</details>
<style>
	select,input:not([type=checkbox]),button { border:1px solid var(--color-border); padding:.55rem; border-radius:.6rem; max-width:100%; }
	input,select { background:var(--color-canvas); }
</style>
