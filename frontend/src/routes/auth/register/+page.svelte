<script lang="ts">
	import { apiFetch, ApiError } from '$lib/api';
	import { AlertCircle, CheckCircle2, Lock, Mail, Phone, User } from 'lucide-svelte';

	let full_name = '';
	let email = '';
	let phone = '';
	let password = '';
	let loading = false;
	let errorMsg = '';
	let registeredEmail = '';

	async function handleRegister() {
		errorMsg = '';
		loading = true;
		try {
			await apiFetch('/api/v1/auth/register', {
				method: 'POST',
				body: JSON.stringify({ full_name, email, phone, password })
			});
			registeredEmail = email;
		} catch (e) {
			errorMsg = e instanceof ApiError ? e.message : 'Registration failed.';
		} finally {
			loading = false;
		}
	}
</script>

<div class="max-w-md mx-auto px-4 py-12">
	<div class="bg-surface border border-border rounded-xl p-6 sm:p-8">
		{#if registeredEmail}
			<div class="text-center py-4">
				<span class="w-12 h-12 rounded-full bg-basil-soft text-basil inline-flex items-center justify-center mb-4">
					<CheckCircle2 size={24} />
				</span>
				<h1 class="text-xl font-bold text-ink">Verify your email</h1>
				<p class="mt-2 text-sm text-ink-secondary leading-relaxed">
					We queued a verification link to <strong class="text-ink">{registeredEmail}</strong>.
					Click the link in that email to activate your account before signing in.
				</p>
				<a
					href="/auth/login"
					class="mt-6 inline-flex items-center justify-center px-5 py-2.5 rounded-lg bg-ink text-canvas text-sm font-semibold"
				>
					Go to Sign In
				</a>
			</div>
		{:else}
			<h1 class="text-2xl font-bold tracking-tight text-ink">Create your account</h1>
			<p class="mt-1.5 text-sm text-ink-secondary">
				Register with a unique email. You will verify your email before first sign-in.
			</p>

			{#if errorMsg}
				<div role="alert" class="mt-4 p-3 rounded-lg bg-danger-soft border border-danger-border text-danger text-sm flex items-start gap-2">
					<AlertCircle size={16} class="mt-0.5 shrink-0" />
					<span>{errorMsg}</span>
				</div>
			{/if}

			<form on:submit|preventDefault={handleRegister} class="mt-6 space-y-4">
				<div>
					<label for="name" class="block text-sm font-medium text-ink mb-1">Full name</label>
					<div class="relative">
						<User size={16} class="absolute left-3 top-1/2 -translate-y-1/2 text-ink-muted" />
						<input
							id="name" name="name" autocomplete="name"
							type="text"
							required
							bind:value={full_name}
							placeholder="Your full name"
							class="w-full pl-9 pr-3 py-2.5 rounded-lg border border-border bg-canvas text-sm focus:outline-none focus:border-ink"
						/>
					</div>
				</div>

				<div>
					<label for="reg-email" class="block text-sm font-medium text-ink mb-1">Email address</label>
					<div class="relative">
						<Mail size={16} class="absolute left-3 top-1/2 -translate-y-1/2 text-ink-muted" />
						<input
							id="reg-email" name="reg-email" autocomplete="username" spellcheck="false"
							type="email"
							required
							bind:value={email}
							placeholder="maya@example.com"
							class="w-full pl-9 pr-3 py-2.5 rounded-lg border border-border bg-canvas text-sm focus:outline-none focus:border-ink"
						/>
					</div>
				</div>

				<div>
					<label for="phone" class="block text-sm font-medium text-ink mb-1">Phone number</label>
					<div class="relative">
						<Phone size={16} class="absolute left-3 top-1/2 -translate-y-1/2 text-ink-muted" />
						<input
							id="phone" name="phone" autocomplete="tel"
							type="tel"
							bind:value={phone}
							placeholder="+1 555 0199"
							class="w-full pl-9 pr-3 py-2.5 rounded-lg border border-border bg-canvas text-sm focus:outline-none focus:border-ink"
						/>
					</div>
				</div>

				<div>
					<label for="reg-password" class="block text-sm font-medium text-ink mb-1">Password (min 8 chars)</label>
					<div class="relative">
						<Lock size={16} class="absolute left-3 top-1/2 -translate-y-1/2 text-ink-muted" />
						<input
							id="reg-password" name="reg-password" autocomplete="new-password"
							type="password"
							required
							minlength="8"
							bind:value={password}
							placeholder="Create a strong password"
							class="w-full pl-9 pr-3 py-2.5 rounded-lg border border-border bg-canvas text-sm focus:outline-none focus:border-ink"
						/>
					</div>
				</div>

				<button
					type="submit"
					disabled={loading}
					class="w-full py-2.5 px-4 rounded-lg bg-ember hover:bg-ember-hover text-white font-semibold text-sm transition-colors disabled:opacity-60"
				>
					{loading ? 'Creating account...' : 'Create Account'}
				</button>
			</form>

			<p class="mt-5 text-center text-sm text-ink-secondary">
				Already verified? <a href="/auth/login" class="font-semibold text-ember hover:underline">Sign in</a>
			</p>
		{/if}
	</div>
</div>
