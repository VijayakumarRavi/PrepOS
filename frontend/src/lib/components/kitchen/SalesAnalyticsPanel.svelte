<script lang="ts">
	import { createEventDispatcher } from 'svelte';
	import { apiFetch, ApiError, formatMoney } from '$lib/api';
	import type { Expense, SalesAnalyticsReport } from '$lib/types';
	import { Plus, TrendingUp } from 'lucide-svelte';

	export let report: SalesAnalyticsReport | null = null;
	export let expenses: Expense[] = [];

	const dispatch = createEventDispatcher<{ refresh: void }>();

	let expTitle = '';
	const categories = ['Gas','Refrigeration','Electricity','Water','Packaging','Rent','Labour','Delivery','Maintenance','Other'];
	let expCategory = 'Gas';
	let usage = 1, rate = 0;
	let expAmount = '';
	let expVendor = '';
	let expDate = new Date().toLocaleDateString('sv-SE',{timeZone:'Asia/Kolkata'});
	let errorMsg = '';

	$: maxDailyRev = Math.max(1, ...(report?.daily_series.map((d) => d.revenue_cents) ?? [1]));

	async function addExpense() {
		errorMsg = '';
		const amount_cents = Math.round(parseFloat(expAmount || '0') * 100);
		try {
			await apiFetch('/api/v1/admin/expenses', {
				method: 'POST',
				body: JSON.stringify({
					expense_date: expDate,
					category: expCategory,
					title: expTitle,
					amount_cents,
					vendor: expVendor
				})
			});
			expTitle = '';
			expAmount = '';
			expVendor = '';
			dispatch('refresh');
		} catch (e) {
			errorMsg = e instanceof ApiError ? e.message : 'Failed to log expense.';
		}
	}
</script>

{#if report}
	<div class="space-y-6">
		<!-- Financial KPI Strip -->
		<div class="grid grid-cols-2 lg:grid-cols-5 gap-4">
			<div class="bg-surface border border-border rounded-xl p-4">
				<p class="text-xs font-medium text-ink-muted">Gross Sales (30d)</p>
				<p class="mt-1 text-xl font-bold tabular-nums text-ink">{formatMoney(report.gross_sales_cents)}</p>
				<p class="text-[11px] text-ink-secondary mt-1 tabular-nums">{report.total_orders} orders · AOV {formatMoney(report.average_order_value_cents)}</p>
			</div>
			<div class="bg-surface border border-border rounded-xl p-4">
				<p class="text-xs font-medium text-ink-muted">Net Bank Payout</p>
				<p class="mt-1 text-xl font-bold tabular-nums text-ink">{formatMoney(report.net_payout_cents)}</p>
				<p class="text-[11px] text-ink-secondary mt-1">After commissions & tax</p>
			</div>
			<div class="bg-surface border border-border rounded-xl p-4">
				<p class="text-xs font-medium text-ink-muted">Estimated recipe COGS</p>
				<p class="mt-1 text-xl font-bold tabular-nums text-ink">{formatMoney(report.total_cogs_cents)}</p>
				<p class="text-[11px] text-ink-secondary mt-1">{report.cogs_pct == null ? 'No food sales yet' : report.cogs_pct + '% of food sales after discounts'}</p>
			</div>
			<div class="bg-surface border border-border rounded-xl p-4">
				<p class="text-xs font-medium text-ink-muted">OpEx Logged</p>
				<p class="mt-1 text-xl font-bold tabular-nums text-ink">{formatMoney(report.total_expenses_cents)}</p>
				<p class="text-[11px] text-ink-secondary mt-1">{report.expense_groups.reduce((n,g)=>n+g.bills,0)} recorded bills</p>
			</div>
			<div class="bg-surface border border-border rounded-xl p-4">
				<p class="text-xs font-medium text-ink-muted">Estimated net profit</p>
				<p class="mt-1 text-xl font-bold tabular-nums {report.true_net_profit_cents >= 0 ? 'text-basil' : 'text-danger'}">
					{formatMoney(report.true_net_profit_cents)}
				</p>
				<p class="text-[11px] text-ink-secondary mt-1 tabular-nums">{report.net_margin_pct.toFixed(1)}% net margin</p>
			</div>
		</div>

		<!-- Daily Sales Chart + Channel Economics -->
		<div class="grid grid-cols-1 lg:grid-cols-12 gap-6">
			<section class="lg:col-span-5 bg-surface border border-border rounded-xl p-5">
				<h3 class="text-sm font-bold text-ink inline-flex items-center gap-1.5 mb-4">
					<TrendingUp size={15} class="text-ember" />
					Daily Revenue vs Profit
				</h3>
				{#if report.daily_series.length === 0}
					<p class="text-xs text-ink-muted py-6">No completed sales recorded yet.</p>
				{:else}
					<div class="space-y-3">
						{#each report.daily_series as pt}
							<div>
								<div class="flex justify-between text-xs tabular-nums mb-1">
									<span class="font-mono text-ink-secondary">{pt.date} ({pt.orders_count})</span>
									<span class="font-semibold text-ink">{formatMoney(pt.revenue_cents)}</span>
								</div>
								<div class="h-2.5 rounded-full bg-subtle overflow-hidden">
									<div
										class="h-full bg-ember rounded-full"
										style="width: {Math.max(4, Math.round((pt.revenue_cents / maxDailyRev) * 100))}%"
									></div>
								</div>
							</div>
						{/each}
					</div>
				{/if}
			</section>

			<section class="lg:col-span-7 bg-surface border border-border rounded-xl p-5 overflow-x-auto">
				<h3 class="text-sm font-bold text-ink mb-3">Channel Economics (Direct vs Aggregators)</h3>
				<table class="w-full text-left text-xs">
					<thead class="border-b border-border text-ink-muted">
						<tr>
							<th class="py-2 pr-3">Channel</th>
							<th class="py-2 pr-3 text-right">Orders</th>
							<th class="py-2 pr-3 text-right">Gross</th>
							<th class="py-2 pr-3 text-right">Net Payout</th>
							<th class="py-2 pr-3 text-right">COGS</th>
							<th class="py-2 text-right">Net Profit</th>
						</tr>
					</thead>
					<tbody class="divide-y divide-border tabular-nums">
						{#each report.by_channel as ch}
							<tr>
								<td class="py-2.5 pr-3 font-semibold capitalize text-ink">{ch.channel.replace('_', ' ')}</td>
								<td class="py-2.5 pr-3 text-right">{ch.orders_count}</td>
								<td class="py-2.5 pr-3 text-right">{formatMoney(ch.gross_sales_cents)}</td>
								<td class="py-2.5 pr-3 text-right">{formatMoney(ch.net_payout_cents)}</td>
								<td class="py-2.5 pr-3 text-right text-ink-secondary">{formatMoney(ch.cogs_cents)}</td>
								<td class="py-2.5 text-right font-bold {ch.net_profit_cents >= 0 ? 'text-basil' : 'text-danger'}">
									{formatMoney(ch.net_profit_cents)}
								</td>
							</tr>
						{/each}
					</tbody>
				</table>
			</section>
		</div>

		<!-- Top Dishes & Expenses -->
		<div class="grid grid-cols-1 lg:grid-cols-12 gap-6">
			<section class="lg:col-span-6 bg-surface border border-border rounded-xl p-5">
				<h3 class="text-sm font-bold text-ink mb-3">Top Selling Dishes</h3>
				<table class="w-full text-left text-xs">
					<thead class="border-b border-border text-ink-muted">
						<tr>
							<th class="py-2 pr-3">Dish</th>
							<th class="py-2 pr-3 text-right">Qty</th>
							<th class="py-2 pr-3 text-right">Revenue</th>
							<th class="py-2 text-right">Gross Margin</th>
						</tr>
					</thead>
					<tbody class="divide-y divide-border tabular-nums">
						{#each report.top_dishes as dish}
							<tr>
								<td class="py-2 pr-3 font-medium text-ink">{dish.item_name}</td>
								<td class="py-2 pr-3 text-right font-mono">{dish.quantity_sold}</td>
								<td class="py-2 pr-3 text-right">{formatMoney(dish.revenue_cents)}</td>
								<td class="py-2 text-right font-semibold text-basil">{formatMoney(dish.profit_cents)}</td>
							</tr>
						{/each}
					</tbody>
				</table>
			</section>

			<section class="lg:col-span-6 bg-surface border border-border rounded-xl p-5 space-y-4">
				<h3 class="text-sm font-bold text-ink">Operational Expenses</h3>
				{#if errorMsg}
					<p class="text-xs text-danger">{errorMsg}</p>
				{/if}
				<div class="grid grid-cols-2 gap-2 text-xs">
					{#each report.expense_groups as g}
						<p>{g.category} · {formatMoney(g.amount)}</p>
					{/each}
				</div>
				<p class="text-xs">Log each bill once. Split fridge usage out of the electricity total if recording it separately.</p>
				<details class="text-sm">
					<summary class="cursor-pointer">Estimate cost from units</summary>
					<p class="my-2 text-xs">Use kWh for electricity, kg for gas or packs for supplies. For refrigeration use daily kWh × days. Estimates enter reporting only when logged.</p>
					<label>Units <input class="bg-canvas border border-border rounded p-1 w-24" type="number" min="0" step="any" bind:value={usage}/></label>
					<label>₹ per unit <input class="bg-canvas border border-border rounded p-1 w-24" type="number" min="0" step="any" bind:value={rate}/></label>
					<button class="underline ml-2" disabled={!(rate>0 && usage>0)} on:click={()=>expAmount=(rate*usage).toFixed(2)}>Use {formatMoney(Math.round((rate*usage || 0)*100))}</button>
				</details>
				<form on:submit|preventDefault={addExpense} class="grid grid-cols-2 sm:grid-cols-4 gap-2">
					<select bind:value={expCategory} aria-label="Expense category" class="col-span-2 rounded bg-canvas border border-border p-2">{#each categories as category}<option>{category}</option>{/each}</select>
					<input type="date" aria-label="Bill date" required bind:value={expDate} class="col-span-2 rounded bg-canvas border border-border p-2" />
					<input type="text" required bind:value={expTitle} placeholder="Expense title" class="col-span-2 px-2.5 py-1.5 rounded-lg border border-border bg-canvas text-xs" />
					<input type="text" inputmode="decimal" pattern="[0-9]+([.][0-9][0-9]?)?" required bind:value={expAmount} placeholder="Amount (₹)" class="px-2.5 py-1.5 rounded-lg border border-border bg-canvas text-xs" />
					<button type="submit" class="px-3 py-1.5 rounded-lg bg-ink text-canvas text-xs font-semibold inline-flex items-center justify-center gap-1">
						<Plus size={13} />
						Log
					</button>
				</form>
				<ul class="divide-y divide-border text-xs max-h-48 overflow-y-auto">
					{#each expenses as exp}
						<li class="py-2 flex justify-between gap-2">
							<div>
								<span class="font-semibold text-ink">{exp.category} · {exp.title}</span>
								<span class="text-ink-muted ml-1.5">· {exp.expense_date}</span>
							</div>
							<span class="font-mono font-bold tabular-nums text-ink">{formatMoney(exp.amount_cents)}</span>
						</li>
					{/each}
				</ul>
			</section>
		</div>
	</div>
{/if}
