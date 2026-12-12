import { derived, writable } from 'svelte/store';
import type { MenuAddon, MenuItem, MenuVariant } from '$lib/types';

export interface CartLine {
	key: string;
	menuItemId: string;
	itemName: string;
	isVeg: boolean;
	variantId: string;
	variantName: string;
	unitPriceCents: number;
	quantity: number;
	addons: MenuAddon[];
}

function createCartStore() {
	const { subscribe, update, set } = writable<CartLine[]>([]);
	let checkoutAttempt: { customerId: string; body: string; key: string } | undefined;

	return {
		subscribe,
		addItem(item: MenuItem, variant: MenuVariant, addons: MenuAddon[] = [], qty = 1) {
			const sortedAddonIds = [...addons].map((a) => a.id).sort().join(',');
			const key = `${item.id}:${variant.id}:${sortedAddonIds}`;
			update((lines) => {
				const existing = lines.find((l) => l.key === key);
				if (existing) {
					return lines.map((l) => (l.key === key ? { ...l, quantity: l.quantity + qty } : l));
				}
				return [
					...lines,
					{
						key,
						menuItemId: item.id,
						itemName: item.name,
						isVeg: item.is_veg,
						variantId: variant.id,
						variantName: variant.name,
						unitPriceCents: variant.price_direct_cents,
						quantity: qty,
						addons
					}
				];
			});
		},
		setQty(key: string, quantity: number) {
			update((lines) =>
				quantity <= 0
					? lines.filter((l) => l.key !== key)
					: lines.map((l) => (l.key === key ? { ...l, quantity } : l))
			);
		},
		refreshPrices(items: MenuItem[]) {
			update((lines) => lines.map((line) => {
				const item = items.find((item) => item.id === line.menuItemId);
				const variant = item?.variants.find((v) => v.id === line.variantId);
				if (!item || !variant) return line;
				return {
					...line,
					unitPriceCents: variant.price_direct_cents,
					addons: line.addons.map((addon) => item.add_ons.find((a) => a.id === addon.id) ?? addon)
				};
			}));
		},
		checkoutKey(customerId: string, body: string) {
			if (checkoutAttempt?.customerId !== customerId || checkoutAttempt.body !== body) {
				checkoutAttempt = { customerId, body, key: crypto.randomUUID() };
			}
			return checkoutAttempt.key;
		},
		clear() {
			checkoutAttempt = undefined;
			set([]);
		}
	};
}

export const cart = createCartStore();

export const cartSummary = derived(cart, ($cart) => {
	const count = $cart.reduce((acc, l) => acc + l.quantity, 0);
	const subtotalCents = $cart.reduce((acc, l) => {
		const addonsSum = l.addons.reduce((a, ad) => a + ad.price_cents, 0);
		return acc + (l.unitPriceCents + addonsSum) * l.quantity;
	}, 0);
	return { count, subtotalCents };
});
