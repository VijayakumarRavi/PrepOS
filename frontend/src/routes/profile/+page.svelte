<script lang="ts">
	import { onMount } from 'svelte';
	import { goto } from '$app/navigation';
	import { apiFetch, ApiError } from '$lib/api';
	import { auth } from '$lib/stores/auth';
	import TwoFactorDialog from '$lib/components/TwoFactorDialog.svelte';
	import LocationPickerDialog from '$lib/components/LocationPickerDialog.svelte';
	import type { SavedAddress, SelectedDeliveryLocation, UserProfile } from '$lib/types';
	import {
		AlertCircle,
		Camera,
		CheckCircle2,
		KeyRound,
		Lock,
		Mail,
		MapPin,
		Plus,
		QrCode,
		ShieldCheck,
		Trash2
	} from 'lucide-svelte';

	let profile: UserProfile | null = null;
	let full_name = '';
	let phone = '';
	let delivery_notes = '';

	// Saved Delivery Addresses
	let addresses: SavedAddress[] = [];
	let showAddressPicker = false;
	let addressBusy = false;
	let addressMsg = '';
	let addressErr = '';

	let saving = false;
	let uploading = false;
	let errorMsg = '';
	let successMsg = '';

	// Password & reset state
	let currentPassword = '';
	let newPassword = '';
	let confirmPassword = '';
	let changingPassword = false;
	let sendingReset = false;
	let securityError = '';
	let securitySuccess = '';

	// 2FA Modal state
	let twoFactorDialogOpen = false;
	let twoFactorDialogMode: 'setup' | 'disable' = 'setup';

	onMount(async () => {
		const user = await auth.refresh();
		if (!user) {
			goto('/auth/login');
			return;
		}
		syncFromProfile(user);
		await loadAddresses();
	});

	function syncFromProfile(p: UserProfile) {
		profile = p;
		full_name = p.full_name;
		phone = p.phone;
		delivery_notes = p.delivery_notes;
	}

	async function loadAddresses() {
		try {
			const res = await apiFetch<{ addresses: SavedAddress[] }>('/api/v1/profile/addresses');
			addresses = res.addresses;
		} catch {
			// ignore load errors
		}
	}

	async function handleAddAddress(e: CustomEvent<SelectedDeliveryLocation>) {
		const loc = e.detail;
		addressErr = '';
		addressMsg = '';
		addressBusy = true;
		try {
			await apiFetch<SavedAddress>('/api/v1/profile/addresses', {
				method: 'POST',
				body: JSON.stringify({
					label: loc.label,
					map_address: loc.mapAddress,
					address_details: loc.addressDetails,
					lat: loc.lat,
					lng: loc.lng,
					receiver_name: loc.receiverName,
					receiver_phone: loc.receiverPhone,
					is_default: addresses.length === 0
				})
			});
			await loadAddresses();
			await auth.refresh();
			addressMsg = 'Delivery address saved.';
		} catch (err) {
			addressErr = err instanceof ApiError ? err.message : 'Unable to save address.';
		} finally {
			addressBusy = false;
		}
	}

	async function makeDefaultAddress(id: string) {
		addressErr = '';
		addressBusy = true;
		try {
			await apiFetch(`/api/v1/profile/addresses/${id}/default`, { method: 'PATCH' });
			await loadAddresses();
			await auth.refresh();
		} catch (err) {
			addressErr = err instanceof ApiError ? err.message : 'Unable to update default address.';
		} finally {
			addressBusy = false;
		}
	}

	async function removeAddress(id: string) {
		addressErr = '';
		addressBusy = true;
		try {
			await apiFetch(`/api/v1/profile/addresses/${id}`, { method: 'DELETE' });
			await loadAddresses();
			await auth.refresh();
		} catch (err) {
			addressErr = err instanceof ApiError ? err.message : 'Unable to delete address.';
		} finally {
			addressBusy = false;
		}
	}

	async function saveProfile() {
		errorMsg = '';
		successMsg = '';
		if (phone.trim() && (!/^\+?[0-9 ()-]+$/.test(phone.trim()) || !/^\d{7,15}$/.test(phone.replace(/\D/g, '')))) {
			errorMsg = 'Enter a phone number with 7 to 15 digits.';
			return;
		}
		saving = true;
		try {
			const updated = await apiFetch<UserProfile>('/api/v1/profile', {
				method: 'PATCH',
				body: JSON.stringify({ full_name, phone, delivery_notes })
			});
			syncFromProfile(updated);
			auth.setUser(updated);
			successMsg = 'Profile updated.';
		} catch (e) {
			errorMsg = e instanceof ApiError ? e.message : 'Failed to update profile.';
		} finally {
			saving = false;
		}
	}

	async function handleAvatarChange(event: Event) {
		const input = event.target as HTMLInputElement;
		const file = input.files?.[0];
		if (!file) return;

		errorMsg = '';
		successMsg = '';
		uploading = true;
		try {
			const fd = new FormData();
			fd.append('avatar', file);
			const updated = await apiFetch<UserProfile>('/api/v1/profile/avatar', {
				method: 'POST',
				body: fd
			});
			syncFromProfile(updated);
			auth.setUser(updated);
			successMsg = 'Profile picture updated.';
		} catch (e) {
			errorMsg = e instanceof ApiError ? e.message : 'Profile picture upload failed.';
		} finally {
			uploading = false;
			input.value = '';
		}
	}

	async function handleChangePassword() {
		securityError = '';
		securitySuccess = '';
		if (newPassword !== confirmPassword) {
			securityError = 'New password and confirmation do not match.';
			return;
		}
		if (newPassword.length < 8) {
			securityError = 'New password must be at least 8 characters.';
			return;
		}
		changingPassword = true;
		try {
			const res = await apiFetch<{ message: string }>('/api/v1/profile/change-password', {
				method: 'POST',
				body: JSON.stringify({
					current_password: profile?.has_password ? currentPassword : null,
					new_password: newPassword
				})
			});
			currentPassword = '';
			newPassword = '';
			confirmPassword = '';
			const refreshed = await auth.refresh();
			if (refreshed) syncFromProfile(refreshed);
			securitySuccess = res.message;
		} catch (e) {
			securityError = e instanceof ApiError ? e.message : 'Unable to change password.';
		} finally {
			changingPassword = false;
		}
	}

	async function handleSendPasswordReset() {
		if (!profile) return;
		securityError = '';
		securitySuccess = '';
		sendingReset = true;
		try {
			const res = await apiFetch<{ message: string }>('/api/v1/auth/forgot-password', {
				method: 'POST',
				body: JSON.stringify({ email: profile.email })
			});
			securitySuccess = res.message;
		} catch (e) {
			securityError = e instanceof ApiError ? e.message : 'Unable to send reset email.';
		} finally {
			sendingReset = false;
		}
	}

	function openTwoFactorModal(mode: 'setup' | 'disable') {
		securityError = '';
		securitySuccess = '';
		twoFactorDialogMode = mode;
		twoFactorDialogOpen = true;
	}

	async function handleTwoFactorUpdated(e: CustomEvent<{ message: string }>) {
		securityError = '';
		securitySuccess = e.detail.message;
		const refreshed = await auth.refresh();
		if (refreshed) syncFromProfile(refreshed);
	}
</script>

<div class="max-w-2xl mx-auto px-4 sm:px-6 py-8">
	<h1 class="text-2xl font-bold tracking-tight text-ink">Account &amp; Delivery Profile</h1>
	<p class="mt-1 text-sm text-ink-secondary">
		Manage your personal details, saved delivery addresses, and account security.
	</p>

	{#if profile}
		<div class="mt-6 bg-surface border border-border rounded-xl p-6 space-y-6">
			<!-- Profile Picture Upload -->
			<div class="flex flex-col sm:flex-row items-start sm:items-center gap-5 pb-6 border-b border-border">
				<div class="relative">
					{#if profile.avatar_url}
						<img
							src={profile.avatar_url}
							alt={profile.full_name}
							class="w-20 h-20 rounded-full object-cover border border-border"
						/>
					{:else}
						<div class="w-20 h-20 rounded-full bg-subtle border border-border flex items-center justify-center text-2xl font-bold text-ink-secondary">
							{profile.full_name.slice(0, 1).toUpperCase()}
						</div>
					{/if}
				</div>

				<div class="flex-1">
					<div class="flex items-center gap-2 flex-wrap">
						<h2 class="text-base font-bold text-ink">{profile.full_name}</h2>
						<span class="inline-flex items-center gap-1 px-2 py-0.5 rounded-full bg-basil-soft text-basil text-xs font-semibold">
							<ShieldCheck size={12} />
							Verified
						</span>
						<span class="px-2 py-0.5 rounded bg-subtle text-ink-secondary text-xs font-medium capitalize">
							{profile.role.replace('_', ' ')}
						</span>
					</div>
					<p class="text-xs text-ink-secondary mt-0.5">{profile.email}</p>

					<div class="mt-3 flex items-center gap-3 flex-wrap">
						<label class="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-lg border border-border bg-canvas hover:bg-subtle text-xs font-semibold text-ink cursor-pointer">
							<Camera size={14} />
							<span>{uploading ? 'Uploading...' : 'Change Profile Picture'}</span>
							<input
								type="file"
								accept="image/png,image/jpeg,image/webp"
								on:change={handleAvatarChange}
								class="hidden"
							/>
						</label>
						<span class="text-[11px] text-ink-muted">PNG, JPEG, or WebP up to 5 MB</span>
					</div>
				</div>
			</div>

			{#if errorMsg}
				<div role="alert" class="p-3 rounded-lg bg-danger-soft border border-danger-border text-danger text-sm flex items-center gap-2">
					<AlertCircle size={16} />
					<span>{errorMsg}</span>
				</div>
			{/if}

			{#if successMsg}
				<div class="p-3 rounded-lg bg-basil-soft border border-basil-border text-basil text-sm flex items-center gap-2">
					<CheckCircle2 size={16} />
					<span>{successMsg}</span>
				</div>
			{/if}

			<form on:submit|preventDefault={saveProfile} class="space-y-4">
				<div class="grid grid-cols-1 sm:grid-cols-2 gap-4">
					<div>
						<label for="p-name" class="block text-xs font-semibold text-ink-secondary mb-1">Full Name</label>
						<input
							id="p-name"
							type="text"
							required
							bind:value={full_name}
							class="w-full px-3 py-2 rounded-lg border border-border bg-canvas text-sm focus:outline-none focus:border-ink"
						/>
					</div>
					<div>
						<label for="p-phone" class="block text-xs font-semibold text-ink-secondary mb-1">Phone</label>
						<input
							id="p-phone"
              autocomplete="tel"
              maxlength="32"
              placeholder="+91 98765 43210"
							type="tel"
							bind:value={phone}
							class="w-full px-3 py-2 rounded-lg border border-border bg-canvas text-sm focus:outline-none focus:border-ink"
						/>
					</div>
				</div>

				<div>
					<label for="p-notes" class="block text-xs font-semibold text-ink-secondary mb-1">Delivery Instructions</label>
					<input
						id="p-notes"
						type="text"
						bind:value={delivery_notes}
						placeholder="Gate code, drop-off preference"
						class="w-full px-3 py-2 rounded-lg border border-border bg-canvas text-sm focus:outline-none focus:border-ink"
					/>
				</div>

				<button
					type="submit"
					disabled={saving}
					class="px-5 py-2.5 rounded-lg bg-ember hover:bg-ember-hover text-white text-sm font-semibold disabled:opacity-60"
				>
					{saving ? 'Saving...' : 'Save Changes'}
				</button>
			</form>
		</div>

		<!-- Saved Delivery Addresses -->
		<div class="mt-6 bg-surface border border-border rounded-xl p-6 space-y-4">
			<div class="flex flex-wrap items-center justify-between gap-3 pb-4 border-b border-border">
				<div>
					<h2 class="text-base font-bold text-ink flex items-center gap-2">
						<MapPin size={16} class="text-ember" />
						<span>Saved Delivery Addresses</span>
					</h2>
					<p class="text-xs text-ink-secondary mt-0.5">
						Save Home, Work, or friend addresses for fast one-tap checkout.
					</p>
				</div>
				<button
					type="button"
					on:click={() => (showAddressPicker = true)}
					class="px-3.5 py-2 rounded-lg bg-ember hover:bg-ember-hover text-white text-xs font-semibold inline-flex items-center gap-1.5"
				>
					<Plus size={14} />
					<span>Add New Address</span>
				</button>
			</div>

			{#if addressErr}
				<div class="p-3 rounded-lg bg-danger-soft border border-danger-border text-danger text-xs">
					{addressErr}
				</div>
			{/if}
			{#if addressMsg}
				<div class="p-3 rounded-lg bg-basil-soft border border-basil-border text-basil text-xs">
					{addressMsg}
				</div>
			{/if}

			{#if addresses.length === 0}
				<p class="text-xs text-ink-secondary py-2">
					No delivery addresses saved yet. Add an address on the map for quick checkout.
				</p>
			{:else}
				<div class="divide-y divide-border">
					{#each addresses as addr (addr.id)}
						<div class="py-3.5 flex flex-col sm:flex-row sm:items-center justify-between gap-3">
							<div class="space-y-1 min-w-0">
								<div class="flex items-center gap-2">
									<span class="text-xs font-semibold text-ink">{addr.label}</span>
									{#if addr.is_default}
										<span class="px-2 py-0.5 rounded bg-basil-soft text-basil text-[11px] font-medium">
											Default
										</span>
									{/if}
								</div>
								<p class="text-xs font-medium text-ink">
									{addr.address_details}
								</p>
								<p class="text-xs text-ink-secondary">{addr.map_address}</p>
								{#if addr.receiver_name || addr.receiver_phone}
									<p class="text-[11px] text-ink-muted">
										{addr.receiver_name} {addr.receiver_phone ? `· ${addr.receiver_phone}` : ''}
									</p>
								{/if}
							</div>

							<div class="flex items-center gap-2 shrink-0">
								{#if !addr.is_default}
									<button
										type="button"
										disabled={addressBusy}
										on:click={() => makeDefaultAddress(addr.id)}
										class="px-3 py-1.5 rounded-lg border border-border bg-canvas hover:bg-subtle text-xs font-medium text-ink disabled:opacity-50"
									>
										Set Default
									</button>
								{/if}
								<button
									type="button"
									disabled={addressBusy}
									on:click={() => removeAddress(addr.id)}
									aria-label="Delete saved address"
									class="p-1.5 rounded-lg border border-border text-ink-muted hover:text-danger hover:border-danger-border disabled:opacity-50"
								>
									<Trash2 size={14} />
								</button>
							</div>
						</div>
					{/each}
				</div>
			{/if}
		</div>

		<!-- Security: Password & Two-Factor Authentication -->
		<div class="mt-6 bg-surface border border-border rounded-xl p-6 space-y-6">
			<div class="flex flex-wrap items-center justify-between gap-3 pb-4 border-b border-border">
				<div>
					<h2 class="text-base font-bold text-ink flex items-center gap-2">
						<Lock size={16} class="text-ember" />
						<span>Password & Security</span>
					</h2>
					<p class="text-xs text-ink-secondary mt-0.5">
						Update your password, request an email reset link, or add authenticator app verification.
					</p>
				</div>
				<button
					type="button"
					disabled={sendingReset}
					on:click={handleSendPasswordReset}
					class="px-3 py-1.5 rounded-lg border border-border bg-canvas hover:bg-subtle text-xs font-semibold text-ink inline-flex items-center gap-1.5 disabled:opacity-60"
				>
					<Mail size={13} />
					<span>{sendingReset ? 'Sending...' : 'Email Reset Link'}</span>
				</button>
			</div>

			{#if securityError}
				<div class="p-3 rounded-lg bg-danger-soft border border-danger-border text-danger text-sm flex items-center gap-2">
					<AlertCircle size={16} />
					<span>{securityError}</span>
				</div>
			{/if}

			{#if securitySuccess}
				<div class="p-3 rounded-lg bg-basil-soft border border-basil-border text-basil text-sm flex items-center gap-2">
					<CheckCircle2 size={16} />
					<span>{securitySuccess}</span>
				</div>
			{/if}

			<form on:submit|preventDefault={handleChangePassword} class="space-y-4">
				<h3 class="text-sm font-semibold text-ink">
					{profile.has_password ? 'Change Password' : 'Set Account Password'}
				</h3>
				<div class="grid grid-cols-1 sm:grid-cols-3 gap-3">
					{#if profile.has_password}
						<div>
							<label for="cur-pw" class="block text-xs font-semibold text-ink-secondary mb-1">Current Password</label>
							<input
								id="cur-pw" name="cur-pw" autocomplete="current-password"
								type="password"
								required
								bind:value={currentPassword}
								class="w-full px-3 py-2 rounded-lg border border-border bg-canvas text-sm focus:outline-none focus:border-ink"
							/>
						</div>
					{/if}
					<div>
						<label for="new-pw" class="block text-xs font-semibold text-ink-secondary mb-1">New Password</label>
						<input
							id="new-pw" name="new-pw" autocomplete="new-password"
							type="password"
							required
							minlength="8"
							bind:value={newPassword}
							class="w-full px-3 py-2 rounded-lg border border-border bg-canvas text-sm focus:outline-none focus:border-ink"
						/>
					</div>
					<div>
						<label for="conf-pw" class="block text-xs font-semibold text-ink-secondary mb-1">Confirm New</label>
						<input
							id="conf-pw" name="conf-pw" autocomplete="new-password"
							type="password"
							required
							minlength="8"
							bind:value={confirmPassword}
							class="w-full px-3 py-2 rounded-lg border border-border bg-canvas text-sm focus:outline-none focus:border-ink"
						/>
					</div>
				</div>
				<button
					type="submit"
					disabled={changingPassword}
					class="px-4 py-2 rounded-lg border border-border bg-canvas hover:bg-subtle text-xs font-semibold text-ink disabled:opacity-60"
				>
					{changingPassword ? 'Updating Password...' : profile.has_password ? 'Update Password' : 'Set Password'}
				</button>
			</form>

			<!-- Two-Factor Authentication -->
			<div class="pt-5 border-t border-border space-y-4">
				<div class="flex flex-wrap items-center justify-between gap-2">
					<div>
						<h3 class="text-sm font-semibold text-ink flex items-center gap-2">
							<KeyRound size={15} class="text-ember" />
							<span>Two-Factor Authentication</span>
						</h3>
						<p class="text-xs text-ink-secondary mt-0.5">
							Use Google Authenticator, 1Password, or Bitwarden for a 6-digit verification step at sign-in.
						</p>
					</div>
					<div class="flex flex-wrap items-center gap-2">
						{#if profile.totp_enabled}
							<span class="px-2.5 py-1 rounded-full bg-basil-soft border border-basil-border text-basil text-xs font-semibold">
								2FA Enabled
							</span>
						{:else}
							<span class="px-2.5 py-1 rounded-full bg-subtle text-ink-secondary text-xs font-medium">
								Not Enabled
							</span>
						{/if}
					</div>
				</div>

				{#if !profile.totp_enabled}
					<button
						type="button"
						on:click={() => openTwoFactorModal('setup')}
						class="px-4 py-2 rounded-lg bg-ember hover:bg-ember-hover text-white text-xs font-semibold inline-flex items-center gap-1.5"
					>
						<QrCode size={14} />
						<span>Enable Two-Factor Authentication</span>
					</button>
				{:else}
					<button
						type="button"
						on:click={() => openTwoFactorModal('disable')}
						class="px-4 py-2 rounded-lg border border-danger-border bg-danger-soft text-danger text-xs font-semibold hover:opacity-90"
					>
						Manage / Disable 2FA
					</button>
				{/if}
			</div>
		</div>
	{/if}
</div>

{#if profile}
	<TwoFactorDialog
		bind:open={twoFactorDialogOpen}
		mode={twoFactorDialogMode}
		hasPassword={profile.has_password}
		on:updated={handleTwoFactorUpdated}
	/>
	<LocationPickerDialog
		bind:open={showAddressPicker}
		receiverName={profile.full_name}
		receiverPhone={profile.phone}
		on:save={handleAddAddress}
	/>
{/if}
