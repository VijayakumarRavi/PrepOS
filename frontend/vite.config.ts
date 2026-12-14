import cloudflare from '@sveltejs/adapter-cloudflare';
import node from '@sveltejs/adapter-node';
import { sveltekit } from '@sveltejs/kit/vite';
import { defineConfig } from 'vite';

export default defineConfig({
	plugins: [sveltekit({
		alias: { '$lib': 'src/lib' },
		adapter: process.env.BUILD_TARGET === 'node' ? node() : cloudflare({ config: 'sveltekit.jsonc' })
	})],
	resolve: process.env.BUILD_TARGET === 'node' ? { alias: { 'cloudflare:workers': 'node:process' } } : {},
	server: { port: 5173 }
});
