import { writable } from 'svelte/store';

export type ThemeMode = 'dark' | 'light';

function createThemeStore() {
	const initial: ThemeMode =
		typeof document !== 'undefined' && !document.documentElement.classList.contains('dark')
			? 'light'
			: 'dark';

	const { subscribe, update } = writable<ThemeMode>(initial);

	function apply(mode: ThemeMode) {
		if (typeof document !== 'undefined') {
			const root = document.documentElement;
			root.classList.toggle('dark', mode === 'dark');
			root.style.colorScheme = mode;
			try { localStorage.setItem('prepos_theme_choice', mode); } catch { /* Session only. */ }
			const meta = document.querySelector('meta[name="theme-color"]');
			if (meta) {
				meta.setAttribute('content', mode === 'dark' ? '#121214' : '#fafafa');
			}
		}
	}

	return {
		subscribe,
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
