import { writable } from 'svelte/store';

export type ThemeMode = 'dark' | 'light';

function createThemeStore() {
	const initial: ThemeMode =
		typeof window !== 'undefined' && localStorage.getItem('prepos_theme') === 'light'
			? 'light'
			: 'dark';

	const { subscribe, set, update } = writable<ThemeMode>(initial);

	function apply(mode: ThemeMode) {
		if (typeof document !== 'undefined') {
			const root = document.documentElement;
			root.classList.toggle('dark', mode === 'dark');
			root.style.colorScheme = mode;
			localStorage.setItem('prepos_theme', mode);
			const meta = document.querySelector('meta[name="theme-color"]');
			if (meta) {
				meta.setAttribute('content', mode === 'dark' ? '#121214' : '#fafafa');
			}
		}
	}

	return {
		subscribe,
		init() {
			const saved =
				typeof window !== 'undefined' && localStorage.getItem('prepos_theme') === 'light'
					? 'light'
					: 'dark';
			apply(saved);
			set(saved);
		},
		toggle() {
			update((cur) => {
				const next: ThemeMode = cur === 'dark' ? 'light' : 'dark';
				apply(next);
				return next;
			});
		}
	};
}

export const theme = createThemeStore();
