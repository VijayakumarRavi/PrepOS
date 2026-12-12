import { defineConfig } from '@playwright/test';

const baseURL = process.env.PLAYWRIGHT_BASE_URL ?? 'http://127.0.0.1:4173';

export default defineConfig({
	testDir: './tests',
	testMatch: '**/*.spec.ts',
	outputDir: '.svelte-kit/test-results',
	use: { baseURL, trace: 'retain-on-failure' },
	projects: [
		{ name: 'desktop', use: { viewport: { width: 1366, height: 900 } } },
		{ name: 'mobile', use: { viewport: { width: 390, height: 844 }, isMobile: true, hasTouch: true } }
	],
	webServer: process.env.PLAYWRIGHT_BASE_URL ? undefined : {
		command: 'npm run preview -- --host 127.0.0.1 --port 4173 --strictPort',
		url: baseURL,
		reuseExistingServer: !process.env.CI
	}
});
