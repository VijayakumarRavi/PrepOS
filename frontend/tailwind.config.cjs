/** @type {import('tailwindcss').Config} */
module.exports = {
	darkMode: 'class',
	content: ['./src/**/*.{html,js,svelte,ts}'],
	theme: {
		extend: {
			colors: {
				canvas: 'var(--color-canvas)',
				surface: 'var(--color-surface)',
				subtle: 'var(--color-subtle)',
				border: 'var(--color-border)',
				ink: {
					DEFAULT: 'var(--color-ink)',
					secondary: 'var(--color-ink-secondary)',
					muted: 'var(--color-ink-muted)'
				},
				ember: {
					DEFAULT: 'var(--color-ember)',
					hover: 'var(--color-ember-hover)',
					soft: 'var(--color-ember-soft)'
				},
				basil: {
					DEFAULT: 'var(--color-basil)',
					soft: 'var(--color-basil-soft)',
					border: 'var(--color-basil-border)'
				},
				warn: {
					DEFAULT: 'var(--color-warn)',
					soft: 'var(--color-warn-soft)',
					border: 'var(--color-warn-border)'
				},
				danger: {
					DEFAULT: 'var(--color-danger)',
					soft: 'var(--color-danger-soft)',
					border: 'var(--color-danger-border)'
				}
			},
			fontFamily: {
				sans: ['"Plus Jakarta Sans"', 'Inter', 'system-ui', '-apple-system', 'sans-serif'],
				mono: ['"JetBrains Mono"', 'ui-monospace', 'SFMono-Regular', 'monospace']
			}
		}
	},
	plugins: []
};
