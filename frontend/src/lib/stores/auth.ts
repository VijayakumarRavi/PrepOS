import { writable } from 'svelte/store';
import { ApiError, apiFetch } from '$lib/api';
import { cart } from '$lib/stores/cart';
import type { UserProfile } from '$lib/types';

interface AuthState {
	user: UserProfile | null;
	loaded: boolean;
}

function createAuthStore() {
	const { subscribe, set, update } = writable<AuthState>({ user: null, loaded: false });
	let generation = 0;
	let activeUserId: string | null = null;

	return {
		subscribe,
		async refresh(): Promise<UserProfile | null> {
			const started = generation;
			try {
				const profile = await apiFetch<UserProfile>('/api/v1/profile');
				if (started !== generation) return null;
				if (activeUserId && activeUserId !== profile.id) {
					cart.clear();
				}
				activeUserId = profile.id;
				set({ user: profile, loaded: true });
				return profile;
			} catch (error) {
				if (started !== generation) return null;
				if (activeUserId && (!(error instanceof ApiError) || error.status !== 401)) return null;
				if (activeUserId) {
					cart.clear();
				}
				activeUserId = null;
				set({ user: null, loaded: true });
				return null;
			}
		},
		setUser(user: UserProfile | null) {
			generation++;
			if (!user || (activeUserId && activeUserId !== user.id)) {
				cart.clear();
			}
			activeUserId = user?.id ?? null;
			update((s) => ({ ...s, user, loaded: true }));
		},
		async logout() {
			await apiFetch('/api/v1/auth/logout', { method: 'POST', body: '{}' });
			generation++;
			try {
				localStorage.setItem('prepos_logout', String(Date.now()));
			} catch { /* Storage may be disabled. The server has ended the session. */ }
			activeUserId = null;
			cart.clear();
			set({ user: null, loaded: true });
		}
	};
}

export const auth = createAuthStore();
