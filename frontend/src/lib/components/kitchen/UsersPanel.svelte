<script lang="ts">
	import { onMount } from 'svelte';
	import { apiFetch } from '$lib/api';

	type Person = {
		id: string; full_name: string; email: string; phone: string; role: string;
		is_active: boolean; email_verified: boolean; created_at: string;
	};
	type Directory = { users: Person[]; customers: number; total: number };
	let data: Directory = { users: [], customers: 0, total: 0 };
	let scope = 'customers';
	let page = 1;
	let busy = false;
	let editing = '';
	let phone = '';
	let error = '';
	let notice = '';
	$: count = scope === 'customers' ? data.customers : data.total;

	function read(filter: string, current: number) {
		return apiFetch<Directory>('/api/v1/admin/users?scope=' + filter + '&page=' + current);
	}

	export async function refresh(filter = scope, current = page) {
		if (busy) return;
		busy = true;
		error = notice = '';
		try {
			data = await read(filter, current);
			scope = filter;
			page = current;
			editing = '';
		} catch {
			error = 'Could not load users. Try refreshing.';
		} finally { busy = false; }
	}
	onMount(() => { void refresh(); });

	async function save(id: string) {
		if (busy) return;
		busy = true;
		error = notice = '';
		try {
			const result = await apiFetch<{phone: string}>('/api/v1/admin/users/' + id + '/phone', {
				method: 'PATCH', body: JSON.stringify({phone})
			});
			data.users = data.users.map(u => u.id === id ? {...u, phone: result.phone} : u);
			editing = '';
			notice = 'Contact number updated.';
		} catch { error = 'Could not save. Check the number has 7 to 15 digits, then try again.'; }
		finally { busy = false; }
	}

	function cell(value: string) {
		const safe = /^\s*[=+@-]/.test(value) ? "'" + value : value;
		return '"' + safe.replaceAll('"', '""') + '"';
	}
	async function download() {
		busy = true;
		error = notice = '';
		try {
			const lines = ['Name,Email,Phone,Role,Active,Email verified,Joined (UTC)'];
			const seen = new Set<string>();
			for (let i = 1; i <= Math.ceil(count / 100); i++) {
				const result = await read(scope, i);
				for (const u of result.users) {
					seen.add(u.id);
					lines.push([u.full_name,u.email,u.phone,u.role,String(u.is_active),String(u.email_verified),u.created_at].map(cell).join(','));
				}
			}
			if (seen.size !== count || lines.length !== count + 1) throw Error('Directory changed');
			const link = document.createElement('a');
			link.href = URL.createObjectURL(new Blob(['\uFEFF', lines.join('\r\n')], {type: 'text/csv;charset=utf-8'}));
			link.download = 'prepos-' + scope + '-' + new Date().toISOString().slice(0,10) + '.csv';
			link.click();
			setTimeout(() => URL.revokeObjectURL(link.href), 1000);
		} catch { error = 'Export failed. Refresh the directory and try again.'; }
		finally { busy = false; }
	}
</script>

<section class="bg-surface border border-border rounded-xl p-4 text-sm text-ink" aria-busy={busy}>
	<div class="flex items-center gap-2 flex-wrap mb-4">
		<button class:bg-subtle={scope === 'customers'} disabled={busy} aria-pressed={scope === 'customers'} on:click={() => refresh('customers',1)}>Customers ({data.customers})</button>
		<button class:bg-subtle={scope === 'all'} disabled={busy} aria-pressed={scope === 'all'} on:click={() => refresh('all',1)}>All users ({data.total})</button>
		<button class="ml-auto bg-ember text-white" disabled={busy || !count} on:click={download}>Export CSV ({count})</button>
	</div>
	{#if error}<p role="alert" class="text-danger">{error}</p>{/if}
	<p role="status">{busy ? 'Working…' : notice}</p>
	<div class="overflow-x-auto">
	<table class="w-full text-left">
		<thead><tr><th>User</th><th>Contact phone</th><th>Role</th><th>Status</th><th>Joined</th></tr></thead>
		<tbody>
			{#each data.users as u (u.id)}
				<tr class="border-t border-border">
					<td><strong>{u.full_name}</strong><br/>{u.email}</td>
					<td>
						{#if editing === u.id}
							<form class="flex gap-1" on:submit|preventDefault={() => save(u.id)}>
								<input type="tel" aria-label="Contact phone" maxlength="32" class="rounded-lg border border-border bg-canvas p-2 w-40" bind:value={phone} />
								<button disabled={busy} class="bg-ember text-white">Save</button>
								<button type="button" disabled={busy} on:click={() => editing = ''}>Cancel</button>
							</form>
						{:else}
							{u.phone || '—'}
							{#if u.role === 'customer'}
								<button disabled={busy} aria-label={'Edit phone for ' + u.email} on:click={() => { editing = u.id; phone = u.phone; notice = error = ''; }}>Edit</button>
							{/if}
						{/if}
					</td>
					<td>{u.role.replace('_', ' ')}</td>
					<td>{!u.is_active ? 'Inactive' : u.email_verified ? 'Verified' : 'Unverified'}</td>
					<td>{new Date(u.created_at).toLocaleDateString('en-IN',{timeZone:'Asia/Kolkata'})}</td>
				</tr>
			{:else}
				{#if !busy && !error}<tr><td colspan="5">No accounts in this view.</td></tr>{/if}
			{/each}
		</tbody>
	</table>
	</div>
	{#if count > 100}
		<button disabled={busy || page === 1} on:click={() => refresh(scope,page-1)}>Previous</button>
		Page {page} of {Math.ceil(count/100)}
		<button disabled={busy || page*100 >= count} on:click={() => refresh(scope,page+1)}>Next</button>
	{/if}
</section>

<style>
	button { padding: .5rem .75rem; border-radius: .5rem; font-weight: 600; }
	button:disabled { opacity: .55; }
	button:hover:enabled { text-decoration: underline; }
	th, td { padding: .75rem .5rem; white-space: nowrap; }
</style>
