import { writable } from 'svelte/store';
import { apiFetch } from '$lib/api';
import { cart } from '$lib/stores/cart';
import type { UserProfile } from '$lib/types';

interface AuthState {
	user: UserProfile | null;
	loaded: boolean;
}

function createAuthStore() {
	const { subscribe, set, update } = writable<AuthState>({ user: null, loaded: false });
	let activeUserId: string | null = null;

	return {
		subscribe,
		async refresh(): Promise<UserProfile | null> {
			try {
				const profile = await apiFetch<UserProfile>('/api/v1/profile');
				if (activeUserId && activeUserId !== profile.id) {
					cart.clear();
				}
				activeUserId = profile.id;
				set({ user: profile, loaded: true });
				return profile;
			} catch {
				if (activeUserId) {
					cart.clear();
				}
				activeUserId = null;
				set({ user: null, loaded: true });
				return null;
			}
		},
		setUser(user: UserProfile | null) {
			if (!user || (activeUserId && activeUserId !== user.id)) {
				cart.clear();
			}
			activeUserId = user?.id ?? null;
			update((s) => ({ ...s, user, loaded: true }));
		},
		async logout() {
			try {
				await apiFetch('/api/v1/auth/logout', { method: 'POST' });
			} catch {
				// clear local state anyway
			}
			activeUserId = null;
			cart.clear();
			set({ user: null, loaded: true });
		}
	};
}

export const auth = createAuthStore();
