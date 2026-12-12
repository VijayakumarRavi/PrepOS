<script lang="ts">
	import { createEventDispatcher, tick } from 'svelte';
	import { apiFetch, ApiError } from '$lib/api';
	import { Check, Copy, KeyRound, Lock, ShieldCheck, X } from 'lucide-svelte';

	const dialogExtraAttrs: Record<string, string> = { closedby: 'any' };

	export let open = false;
	export let mode: 'setup' | 'disable' = 'setup';
	export let hasPassword = true;

	const dispatch = createEventDispatcher<{
		close: void;
		updated: { message: string };
	}>();

	let dialogEl: HTMLDialogElement | null = null;
	let pressedOutside = false;

	let loadingSetup = false;
	let totpSetup: { secret: string; otpauth_uri: string; qr_svg: string } | null = null;
	let code = '';
	let currentPassword = '';
	let submitting = false;
	let backupCodes: string[] = [];
	let errorMsg = '';
	let copiedSecret = false;
	let copiedCodes = false;

	$: if (open && dialogEl && !dialogEl.open) {
		openModal();
	} else if (!open && dialogEl && dialogEl.open) {
		dialogEl.close();
	}

	async function openModal() {
		errorMsg = '';
		code = '';
		currentPassword = '';
		backupCodes = [];
		copiedSecret = false;
		copiedCodes = false;
		dialogEl?.showModal();
		await tick();

		if (mode === 'setup') {
			loadingSetup = true;
			totpSetup = null;
			try {
				totpSetup = await apiFetch<{ secret: string; otpauth_uri: string; qr_svg: string }>(
					'/api/v1/profile/2fa/setup',
					{ method: 'POST' }
				);
			} catch (e) {
				errorMsg = e instanceof ApiError ? e.message : 'Unable to initialize authenticator setup.';
			} finally {
				loadingSetup = false;
			}
		}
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

	async function copyText(val: string, kind: 'secret' | 'codes') {
		if (typeof navigator === 'undefined' || !navigator.clipboard) return;
		await navigator.clipboard.writeText(val);
		if (kind === 'secret') {
			copiedSecret = true;
			setTimeout(() => (copiedSecret = false), 2000);
		} else {
			copiedCodes = true;
			setTimeout(() => (copiedCodes = false), 2000);
		}
	}

	async function handleEnable() {
		errorMsg = '';
		submitting = true;
		try {
			const res = await apiFetch<{ message: string; backup_codes: string[] }>(
				'/api/v1/profile/2fa/enable',
				{
					method: 'POST',
					body: JSON.stringify({ code: code.trim() })
				}
			);
			backupCodes = res.backup_codes;
			totpSetup = null;
			code = '';
			dispatch('updated', { message: res.message });
		} catch (e) {
			errorMsg = e instanceof ApiError ? e.message : 'Invalid verification code.';
		} finally {
			submitting = false;
		}
	}

	async function handleDisable() {
		errorMsg = '';
		submitting = true;
		try {
			const res = await apiFetch<{ message: string }>('/api/v1/profile/2fa/disable', {
				method: 'POST',
				body: JSON.stringify({
					current_password: hasPassword ? currentPassword : null,
					code: code.trim()
				})
			});
			dispatch('updated', { message: res.message });
			closeSelf();
		} catch (e) {
			errorMsg = e instanceof ApiError ? e.message : 'Unable to disable 2FA.';
		} finally {
			submitting = false;
		}
	}
</script>

<dialog
	bind:this={dialogEl}
	{...dialogExtraAttrs}
	aria-labelledby="twofa-dialog-title"
	on:close={closeSelf}
	on:pointerdown={(e) => (pressedOutside = isOutside(e))}
	on:pointerup={(e) => {
		if (pressedOutside && isOutside(e) && !('closedBy' in HTMLDialogElement.prototype)) {
			closeSelf();
		}
	}}
	class="w-full max-w-md rounded-2xl overflow-hidden shadow-2xl"
>
	<div class="bg-surface border border-border rounded-2xl overflow-hidden flex flex-col max-h-[90vh]">
		<div class="px-5 py-4 border-b border-border flex items-center justify-between gap-3">
			<div class="flex items-center gap-2.5 min-w-0">
				<span class="w-8 h-8 rounded-lg bg-ember-soft text-ember flex items-center justify-center shrink-0">
					<KeyRound size={16} />
				</span>
				<div class="min-w-0">
					<h1 id="twofa-dialog-title" class="text-sm font-semibold text-ink truncate">
						{#if backupCodes.length > 0}
							Save Backup Recovery Codes
						{:else if mode === 'setup'}
							Set up Two-Factor Authentication
						{:else}
							Disable Two-Factor Authentication
						{/if}
					</h1>
					<p class="text-xs text-ink-muted">Authenticator app</p>
				</div>
			</div>

			<button
				type="button"
				on:click={closeSelf}
				aria-label="Close 2FA dialog"
				class="p-1.5 rounded-lg text-ink-muted hover:text-ink hover:bg-subtle transition-colors"
			>
				<X size={16} />
			</button>
		</div>

		<div class="p-5 space-y-4 overflow-y-auto">
			{#if errorMsg}
				<div class="p-3 rounded-lg bg-danger-soft border border-danger-border text-danger text-xs">
					{errorMsg}
				</div>
			{/if}

			{#if backupCodes.length > 0}
				<div class="space-y-3">
					<div class="flex items-start gap-2.5 p-3 rounded-xl bg-basil-soft border border-basil-border text-xs text-ink">
						<ShieldCheck size={16} class="text-basil shrink-0 mt-0.5" />
						<p class="leading-relaxed">
							2FA is active. Store these 8 single-use backup codes safely in case you lose access to your authenticator app.
						</p>
					</div>

					<div class="grid grid-cols-2 gap-2">
						{#each backupCodes as bcode}
							<code class="px-3 py-2 rounded-lg bg-canvas border border-border font-mono text-xs text-center text-ink tabular-nums">
								{bcode}
							</code>
						{/each}
					</div>

					<div class="flex items-center justify-between gap-2 pt-2">
						<button
							type="button"
							on:click={() => copyText(backupCodes.join('\n'), 'codes')}
							class="px-3.5 py-2 rounded-lg border border-border bg-canvas hover:bg-subtle text-xs font-medium text-ink inline-flex items-center gap-1.5"
						>
							{#if copiedCodes}
								<Check size={14} class="text-basil" />
								<span>Copied</span>
							{:else}
								<Copy size={14} />
								<span>Copy all codes</span>
							{/if}
						</button>
						<button
							type="button"
							on:click={closeSelf}
							class="px-5 py-2 rounded-lg bg-ember hover:bg-ember-hover text-white text-xs font-semibold"
						>
							Done
						</button>
					</div>
				</div>
			{:else if mode === 'setup'}
				{#if loadingSetup}
					<div class="py-10 flex flex-col items-center justify-center gap-3 text-xs text-ink-secondary">
						<div class="w-40 h-40 rounded-xl bg-subtle animate-pulse"></div>
						<span>Generating authenticator secret</span>
					</div>
				{:else if totpSetup}
					<div class="space-y-4">
						<div class="p-4 rounded-xl bg-canvas border border-border flex flex-col items-center gap-3">
							<div class="qr-frame w-44 h-44 bg-white p-3 rounded-xl overflow-hidden flex items-center justify-center shrink-0">
								{@html totpSetup.qr_svg}
							</div>
							<p class="text-xs text-ink-secondary text-center">
								Scan with Google Authenticator, 1Password, or Bitwarden
							</p>
						</div>

						<div>
							<p class="text-xs font-medium text-ink-secondary mb-1">Or enter setup key manually</p>
							<div class="flex items-center gap-2">
								<code class="flex-1 px-3 py-2 rounded-lg bg-canvas border border-border font-mono text-xs text-ink truncate select-all">
									{totpSetup.secret}
								</code>
								<button
									type="button"
									on:click={() => copyText(totpSetup?.secret ?? '', 'secret')}
									class="px-3 py-2 rounded-lg border border-border bg-canvas hover:bg-subtle text-xs font-medium text-ink inline-flex items-center gap-1 shrink-0"
								>
									{#if copiedSecret}
										<Check size={13} class="text-basil" />
										<span>Copied</span>
									{:else}
										<Copy size={13} />
										<span>Copy</span>
									{/if}
								</button>
							</div>
						</div>

						<form on:submit|preventDefault={handleEnable} class="space-y-3 pt-1 border-t border-border">
							<div>
								<label for="twofa-enable-code" class="block text-xs font-medium text-ink-secondary mb-1">
									Enter 6-digit verification code
								</label>
								<!-- svelte-ignore a11y-autofocus -->
								<input
									id="twofa-enable-code"
									type="text"
									required
									autofocus
									inputmode="numeric"
									autocomplete="one-time-code"
									bind:value={code}
									placeholder="123456"
									class="w-full px-3.5 py-2.5 rounded-lg border border-border bg-canvas font-mono text-sm tracking-widest text-ink focus:outline-none focus:border-ember"
								/>
							</div>

							<div class="flex items-center justify-end gap-2">
								<button
									type="button"
									on:click={closeSelf}
									class="px-4 py-2 rounded-lg border border-border text-xs font-medium text-ink-secondary hover:text-ink"
								>
									Cancel
								</button>
								<button
									type="submit"
									disabled={submitting}
									class="px-5 py-2 rounded-lg bg-ember hover:bg-ember-hover text-white text-xs font-semibold disabled:opacity-60"
								>
									{submitting ? 'Verifying...' : 'Activate 2FA'}
								</button>
							</div>
						</form>
					</div>
				{/if}
			{:else}
				<form on:submit|preventDefault={handleDisable} class="space-y-4">
					<p class="text-xs text-ink-secondary leading-relaxed">
						Enter {#if hasPassword}your account password and {/if}a 6-digit authenticator code or unused backup code to turn off two-factor authentication.
					</p>

					{#if hasPassword}
						<div>
							<label for="twofa-dis-pw" class="block text-xs font-medium text-ink-secondary mb-1">
								Current password
							</label>
							<div class="relative">
								<Lock size={14} class="absolute left-3 top-1/2 -translate-y-1/2 text-ink-muted" />
								<input
									id="twofa-dis-pw"
									type="password"
									required
									bind:value={currentPassword}
									class="w-full pl-8 pr-3 py-2 rounded-lg border border-border bg-canvas text-sm text-ink focus:outline-none focus:border-ink"
								/>
							</div>
						</div>
					{/if}

					<div>
						<label for="twofa-dis-code" class="block text-xs font-medium text-ink-secondary mb-1">
							6-digit or backup code
						</label>
						<!-- svelte-ignore a11y-autofocus -->
						<input
							id="twofa-dis-code"
							type="text"
							required
							autofocus
							autocomplete="one-time-code"
							bind:value={code}
							placeholder="123456"
							class="w-full px-3.5 py-2.5 rounded-lg border border-border bg-canvas font-mono text-sm tracking-widest text-ink focus:outline-none focus:border-ink"
						/>
					</div>

					<div class="flex items-center justify-end gap-2 pt-1">
						<button
							type="button"
							on:click={closeSelf}
							class="px-4 py-2 rounded-lg border border-border text-xs font-medium text-ink-secondary hover:text-ink"
						>
							Cancel
						</button>
						<button
							type="submit"
							disabled={submitting}
							class="px-5 py-2 rounded-lg bg-danger text-white text-xs font-semibold hover:opacity-90 disabled:opacity-60"
						>
							{submitting ? 'Turning off...' : 'Turn Off 2FA'}
						</button>
					</div>
				</form>
			{/if}
		</div>
	</div>
</dialog>

<style>
	.qr-frame :global(svg) {
		width: 100%;
		height: 100%;
		display: block;
	}
</style>
