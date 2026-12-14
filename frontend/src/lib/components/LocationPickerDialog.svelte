<script lang="ts">
	import { createEventDispatcher, onDestroy, tick } from 'svelte';
	import type { SelectedDeliveryLocation } from '$lib/types';
	import {
		ArrowLeft,
		Briefcase,
		Crosshair,
		Home,
		Loader2,
		MapPin,
		Navigation,
		Phone,
		Search,
		X
	} from 'lucide-svelte';

	const dialogExtraAttrs: Record<string, string> = { closedby: 'any' };

	export let open = false;
	export let initialAddress = '';
	export let initialDetails = '';
	export let initialLabel = 'Home';
	export let initialLat: number | null = null;
	export let initialLng: number | null = null;
	export let receiverName = '';
	export let receiverPhone = '';

	const dispatch = createEventDispatcher<{
		save: SelectedDeliveryLocation;
		close: void;
	}>();

	let dialogEl: HTMLDialogElement | null = null;
	let mapContainer: HTMLDivElement | null = null;
	let mapInstance: import('leaflet').Map | null = null;
	let leafletLib: typeof import('leaflet') | null = null;

	// Default centered on Bengaluru, India (12.9716° N, 77.5946° E)
	let lat = initialLat ?? 12.9716;
	let lng = initialLng ?? 77.5946;
	let mapAddress = initialAddress || 'Move the map pin or tap Use current location';
	let addressDetails = initialDetails;
	let label = initialLabel || 'Home';
	let localName = receiverName;
	let localPhone = receiverPhone;

	let searchQuery = '';
	let searchResults: Array<{ display_name: string; lat: string; lon: string }> = [];
	let searching = false;
	let locating = false;
	let reverseLoading = false;
	let errorMsg = '';
	let pressedOutside = false;

	$: if (open && dialogEl && !dialogEl.open) {
		openDialog();
	} else if (!open && dialogEl && dialogEl.open) {
		dialogEl.close();
	}

	async function openDialog() {
		errorMsg = '';
		lat = initialLat ?? 12.9716;
		lng = initialLng ?? 77.5946;
		mapAddress = initialAddress || mapAddress;
		addressDetails = initialDetails;
		label = initialLabel || 'Home';
		localName = receiverName;
		localPhone = receiverPhone;

		dialogEl?.showModal();
		await tick();
		requestAnimationFrame(() => {
			initMap();
		});
	}

	async function initMap() {
		if (!mapContainer || typeof window === 'undefined') return;
		if (!leafletLib) {
			const mod = await import('leaflet');
			leafletLib = (mod as unknown as { default?: typeof mod }).default ?? mod;
		}

		if (mapInstance) {
			mapInstance.setView([lat, lng], 16);
			mapInstance.invalidateSize();
			setTimeout(() => mapInstance?.invalidateSize(), 150);
			return;
		}

		mapInstance = leafletLib.map(mapContainer, {
			center: [lat, lng],
			zoom: 16,
			zoomControl: true,
			attributionControl: true
		});

		leafletLib
			.tileLayer('https://tile.openstreetmap.org/{z}/{x}/{y}.png', {
				maxZoom: 19,
				className: 'osm-tile-layer',
				attribution: '&copy; OpenStreetMap'
			})
			.addTo(mapInstance);

		mapInstance.on('moveend', () => {
			if (!mapInstance) return;
			const c = mapInstance.getCenter();
			lat = Number(c.lat.toFixed(6));
			lng = Number(c.lng.toFixed(6));
			reverseGeocode(lat, lng);
		});

		// Ensure Leaflet calculates top-layer <dialog> viewport size reliably
		setTimeout(() => mapInstance?.invalidateSize(), 60);
		setTimeout(() => mapInstance?.invalidateSize(), 220);

		if (!initialAddress && initialLat === null) {
			useCurrentLocation(true);
		}
	}

	async function reverseGeocode(targetLat: number, targetLng: number) {
		reverseLoading = true;
		try {
			const resp = await fetch(
				`https://nominatim.openstreetmap.org/reverse?format=jsonv2&lat=${targetLat}&lon=${targetLng}&accept-language=en`,
				{ headers: { Accept: 'application/json' } }
			);
			if (resp.ok) {
				const data = await resp.json();
				if (data?.display_name) {
					mapAddress = data.display_name;
				}
			}
		} catch {
			mapAddress = `Pinned Location (${targetLat.toFixed(4)}, ${targetLng.toFixed(4)})`;
		} finally {
			reverseLoading = false;
		}
	}

	async function runSearch() {
		if (!searchQuery.trim()) {
			searchResults = [];
			return;
		}
		searching = true;
		errorMsg = '';
		try {
			// Bias search to India (Bengaluru & Indian cities) via Nominatim
			const resp = await fetch(
				`https://nominatim.openstreetmap.org/search?format=jsonv2&countrycodes=in&limit=5&q=${encodeURIComponent(
					searchQuery.trim()
				)}`
			);
			if (resp.ok) {
				searchResults = await resp.json();
			}
		} catch {
			errorMsg = 'Could not search address right now. You can drag the map pin manually.';
		} finally {
			searching = false;
		}
	}

	function pickSearchResult(res: { display_name: string; lat: string; lon: string }) {
		lat = Number(parseFloat(res.lat).toFixed(6));
		lng = Number(parseFloat(res.lon).toFixed(6));
		mapAddress = res.display_name;
		searchResults = [];
		mapInstance?.flyTo([lat, lng], 17);
	}

	function useCurrentLocation(silent = false) {
		if (typeof navigator === 'undefined' || !navigator.geolocation) {
			if (!silent) errorMsg = 'Geolocation is not supported by your browser.';
			return;
		}
		locating = true;
		if (!silent) errorMsg = '';
		navigator.geolocation.getCurrentPosition(
			(pos) => {
				lat = Number(pos.coords.latitude.toFixed(6));
				lng = Number(pos.coords.longitude.toFixed(6));
				mapInstance?.flyTo([lat, lng], 17);
				reverseGeocode(lat, lng);
				locating = false;
			},
			(err) => {
				locating = false;
				if (!silent) {
					errorMsg =
						err.code === err.PERMISSION_DENIED
							? 'Location permission denied. Search or move the map pin manually.'
							: 'Unable to fetch GPS location. Move the map pin manually.';
				}
			},
			{ enableHighAccuracy: true, timeout: 8000 }
		);
	}

	function handleSave() {
		errorMsg = '';
		if (!addressDetails.trim()) {
			errorMsg = 'Please enter your house/flat/floor details (Step 2).';
			return;
		}
		dispatch('save', {
			mapAddress,
			addressDetails: addressDetails.trim(),
			label,
			lat,
			lng,
			receiverName: localName.trim(),
			receiverPhone: localPhone.trim()
		});
		closeSelf();
	}

	function closeSelf() {
		open = false;
		dispatch('close');
	}

	function isOutside(e: PointerEvent): boolean {
		if (!dialogEl) return false;
		const r = dialogEl.getBoundingClientRect();
		return e.clientX < r.left || e.clientX > r.right || e.clientY < r.top || e.clientY > r.bottom;
	}

	onDestroy(() => {
		mapInstance?.remove();
		mapInstance = null;
	});
</script>

<dialog
	bind:this={dialogEl}
	{...dialogExtraAttrs}
	aria-labelledby="loc-picker-title"
	on:close={closeSelf}
	on:pointerdown={(e) => (pressedOutside = isOutside(e))}
	on:pointerup={(e) => {
		if (pressedOutside && isOutside(e) && !('closedBy' in HTMLDialogElement.prototype)) {
			closeSelf();
		}
	}}
	class="w-full max-w-xl rounded-2xl overflow-hidden shadow-2xl"
>
	<div class="bg-surface border border-border rounded-2xl overflow-hidden flex flex-col max-h-[92vh]">
		<!-- Top Header & Search -->
		<div class="p-4 bg-surface border-b border-border space-y-3">
			<div class="flex items-center justify-between gap-3">
				<div class="flex items-center gap-2.5">
					<button
						type="button"
						on:click={closeSelf}
						aria-label="Close location picker"
						class="p-1.5 rounded-lg bg-subtle text-ink-secondary hover:text-ink"
					>
						<ArrowLeft size={16} />
					</button>
					<div>
						<h2 id="loc-picker-title" class="text-base font-semibold text-ink">
							Select delivery location
						</h2>
						<p class="text-[11px] text-ink-muted">OpenStreetMap India · Drag map under pin</p>
					</div>
				</div>
				<button
					type="button"
					on:click={closeSelf}
					aria-label="Close"
					class="p-1.5 rounded-lg text-ink-muted hover:text-ink"
				>
					<X size={16} />
				</button>
			</div>

			<div class="relative">
				<Search size={15} class="absolute left-3 top-1/2 -translate-y-1/2 text-ink-muted" />
				<input
					type="search"
					bind:value={searchQuery}
					on:keydown={(e) => e.key === 'Enter' && (e.preventDefault(), runSearch())}
					placeholder="Search Indiranagar, Horamavu, Koramangala"
					class="w-full pl-9 pr-20 py-2.5 rounded-xl bg-subtle text-sm text-ink placeholder:text-ink-muted focus:outline-none focus:ring-1 focus:ring-ember"
				/>
				<button
					type="button"
					on:click={runSearch}
					disabled={searching}
					class="absolute right-1.5 top-1/2 -translate-y-1/2 px-2.5 py-1 rounded-lg bg-surface text-xs font-semibold text-ink hover:text-ember"
				>
					{searching ? '...' : 'Find'}
				</button>

				{#if searchResults.length > 0}
					<ul class="absolute z-[1200] left-0 right-0 mt-1.5 bg-surface border border-border rounded-xl shadow-xl divide-y divide-border max-h-44 overflow-y-auto">
						{#each searchResults as item}
							<li>
								<button
									type="button"
									on:click={() => pickSearchResult(item)}
									class="w-full text-left px-3 py-2.5 text-xs text-ink hover:bg-subtle flex items-start gap-2"
								>
									<MapPin size={14} class="text-ember shrink-0 mt-0.5" />
									<span class="line-clamp-2">{item.display_name}</span>
								</button>
							</li>
						{/each}
					</ul>
				{/if}
			</div>
		</div>

		<!-- Step 1: Interactive Street Map with Center Pin & GPS -->
		<div class="relative h-64 sm:h-72 bg-subtle shrink-0 overflow-hidden">
			<div bind:this={mapContainer} class="absolute inset-0 w-full h-full z-0"></div>

			<div class="pointer-events-none absolute inset-0 z-[1050] flex flex-col items-center justify-center -translate-y-4">
				<div class="px-3 py-1.5 rounded-lg bg-ink text-canvas text-[11px] font-semibold shadow-lg mb-1.5">
					Move pin to your exact delivery location
				</div>
				<div class="w-8 h-8 rounded-full bg-ember text-white flex items-center justify-center shadow-lg ring-4 ring-ember/25">
					<MapPin size={16} />
				</div>
			</div>

			<button
				type="button"
				on:click={() => useCurrentLocation(false)}
				disabled={locating}
				class="absolute bottom-3 left-1/2 -translate-x-1/2 z-[1050] px-3.5 py-2 rounded-full bg-surface/95 backdrop-blur border border-border text-xs font-semibold text-ember inline-flex items-center gap-1.5 shadow-lg hover:bg-subtle"
			>
				{#if locating}
					<Loader2 size={14} class="animate-spin" />
					<span>Detecting GPS...</span>
				{:else}
					<Crosshair size={14} />
					<span>Use current location</span>
				{/if}
			</button>
		</div>

		<!-- Step 2: Delivery Details Sheet -->
		<div class="p-4 sm:p-5 bg-surface space-y-4 overflow-y-auto">
			<div>
				<p class="text-[11px] font-semibold text-ink-muted mb-1.5">Delivery details</p>
				<div class="p-3 rounded-xl bg-subtle flex items-start gap-2.5">
					<MapPin size={16} class="text-ember shrink-0 mt-0.5" />
					<div class="min-w-0 flex-1">
						<p class="text-xs font-semibold text-ink leading-snug">
							{reverseLoading ? 'Updating street address...' : mapAddress}
						</p>
						<p class="text-[11px] font-mono text-ink-muted mt-0.5 tabular-nums">
							Pin: {lat.toFixed(5)}, {lng.toFixed(5)}
						</p>
					</div>
				</div>
			</div>

			<div>
				<label for="addr-details" class="block text-xs font-semibold text-ink-secondary mb-1">
					Address details* <span class="font-normal text-ink-muted">(House No., Flat, Floor)</span>
				</label>
				<input
					id="addr-details"
					type="text"
					bind:value={addressDetails}
					placeholder="e.g. House No. 15, 2nd Floor"
					class="w-full px-3.5 py-2.5 rounded-xl bg-subtle text-sm text-ink placeholder:text-ink-muted focus:outline-none focus:ring-1 focus:ring-ember"
				/>
			</div>

			<div class="grid grid-cols-1 sm:grid-cols-2 gap-3">
				<div>
					<label for="rec-name" class="block text-xs font-semibold text-ink-secondary mb-1">
						Receiver name
					</label>
					<input
						id="rec-name"
						type="text"
						bind:value={localName}
						placeholder="Your name"
						class="w-full px-3 py-2 rounded-xl bg-subtle text-xs text-ink focus:outline-none focus:ring-1 focus:ring-ember"
					/>
				</div>
				<div>
					<label for="rec-phone" class="block text-xs font-semibold text-ink-secondary mb-1">
						Receiver phone
					</label>
					<div class="relative">
						<Phone size={13} class="absolute left-3 top-1/2 -translate-y-1/2 text-ink-muted" />
						<input
							id="rec-phone"
							type="tel"
							bind:value={localPhone}
							placeholder="+91 98765 43210"
							class="w-full pl-8 pr-3 py-2 rounded-xl bg-subtle text-xs text-ink focus:outline-none focus:ring-1 focus:ring-ember"
						/>
					</div>
				</div>
			</div>

			<div>
				<p class="text-xs font-semibold text-ink-secondary mb-1.5">Save address as</p>
				<div class="flex items-center gap-2">
					{#each [
						{ id: 'Home', icon: Home },
						{ id: 'Work', icon: Briefcase },
						{ id: 'Other', icon: Navigation }
					] as tag}
						<button
							type="button"
							on:click={() => (label = tag.id)}
							class="px-3 py-1.5 rounded-lg text-xs font-semibold inline-flex items-center gap-1.5 transition-colors {label === tag.id
								? 'bg-ember-soft text-ember'
								: 'bg-subtle text-ink-secondary hover:text-ink'}"
						>
							<svelte:component this={tag.icon} size={13} />
							{tag.id}
						</button>
					{/each}
				</div>
			</div>

			{#if errorMsg}
				<p class="text-xs text-danger font-medium">{errorMsg}</p>
			{/if}

			<button
				type="button"
				on:click={handleSave}
				class="w-full py-3 rounded-xl bg-ember hover:bg-ember-hover text-white font-semibold text-sm transition-colors"
			>
				Save address
			</button>
		</div>
	</div>
</dialog>
