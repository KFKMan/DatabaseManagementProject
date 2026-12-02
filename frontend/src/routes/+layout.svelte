<script lang="ts">
	import { onMount } from 'svelte';
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import CookieConsent from '#lib/components/CookieConsent.svelte';
	import Icon from '#lib/components/Icon.svelte';
	import ToastHost from '#lib/components/ToastHost.svelte';
	import { api } from '#lib/api';
	import { consent } from '#lib/consent.svelte';
	import { currency } from '#lib/currency.svelte';
	import { i18n, LOCALES } from '#lib/i18n.svelte';
	import { focusFirst, trapTabKey } from '#lib/focus';
	import { findNavItem, navGroups } from '#lib/nav';
	import { lockScroll } from '#lib/scroll-lock';
	import { THEME_MODES, theme, type ThemeMode } from '#lib/theme.svelte';
	import './layout.css';
	import favicon from '#lib/assets/favicon.svg';
	import type { LayoutProps } from './$types';

	let { children }: LayoutProps = $props();

	let mobileOpen = $state(false);
	let drawer = $state<HTMLElement | null>(null);
	// Build version reported by GET /api/health; shown in the footer so a bug
	// report can name the exact release. Absent until the request succeeds.
	let version = $state<string | null>(null);

	let pathname = $derived(page.url.pathname);
	let activeItem = $derived(findNavItem(pathname));
	let pageTitle = $derived(activeItem ? i18n.t(activeItem.label) : i18n.t('app.name'));

	onMount(() => {
		// Consent first: it gates whether the language choice may be stored.
		consent.init();
		i18n.init();
		theme.init();
		// One request per session: every page formats aggregates with this scale.
		currency.load();
		api
			.health()
			.then((health) => (version = health.version))
			.catch(() => {
				// The badge is informational; a failed probe must not surface an error.
			});
	});

	$effect(() => {
		document.documentElement.lang = i18n.locale;
	});

	// The drawer is a modal overlay: freeze the page behind it, move focus
	// inside and hand focus back to the menu button when it closes.
	$effect(() => {
		if (!mobileOpen) return;
		const previous = document.activeElement instanceof HTMLElement ? document.activeElement : null;
		const releaseScroll = lockScroll();
		const timer = setTimeout(() => focusFirst(drawer), 20);
		return () => {
			clearTimeout(timer);
			releaseScroll();
			previous?.focus();
		};
	});

	function isActive(href: string): boolean {
		return href === '/' ? pathname === '/' : pathname === href || pathname.startsWith(`${href}/`);
	}
</script>

<svelte:window
	onkeydown={(event) => {
		if (event.key === 'Escape' && mobileOpen) mobileOpen = false;
	}}
/>

<svelte:head>
	<link rel="icon" href={favicon} />
	<title>{pageTitle} · TechMart</title>
	<meta name="description" content="TechMart — manage products, customers, orders and sales." />
</svelte:head>

{#snippet sidebar(closable: boolean)}
	<div class="flex h-full flex-col">
		<div class="flex items-center gap-1">
			<a
				href={resolve('/')}
				class="group flex min-w-0 flex-1 items-center gap-3 rounded-xl px-1 py-1"
				onclick={() => (mobileOpen = false)}
			>
				<span
					class="grid size-10 shrink-0 place-items-center rounded-xl bg-gradient-to-br from-brand-400 via-brand-500 to-violet-600 text-white shadow-lg ring-1 shadow-brand-500/40 ring-white/15 transition duration-300 group-hover:scale-105"
				>
					<Icon name="store" class="size-5" strokeWidth={2} />
				</span>
				<span class="min-w-0">
					<span class="block text-base leading-tight font-semibold tracking-tight text-white">
						{i18n.t('app.name')}
					</span>
					<span class="block truncate text-xs text-slate-400">{i18n.t('app.tagline')}</span>
				</span>
			</a>
			{#if closable}
				<button
					type="button"
					class="grid size-9 shrink-0 place-items-center rounded-lg text-slate-400 transition hover:bg-white/10 hover:text-white focus-visible:ring-2 focus-visible:ring-brand-400/50 focus-visible:outline-none"
					aria-label={i18n.t('topbar.closeMenu')}
					onclick={() => (mobileOpen = false)}
				>
					<Icon name="close" class="size-5" />
				</button>
			{/if}
		</div>

		<nav class="dark-nav mt-8 flex-1 space-y-7" aria-label={i18n.t('nav.main')}>
			{#each navGroups as group (group.label)}
				<div>
					<p class="px-3 text-[11px] font-semibold tracking-[0.12em] text-slate-400 uppercase">
						{i18n.t(group.label)}
					</p>
					<ul class="mt-2 space-y-1">
						{#each group.items as item (item.href)}
							<li>
								<a
									href={resolve(item.href)}
									class="nav-link"
									class:nav-link-active={isActive(item.href)}
									aria-current={isActive(item.href) ? 'page' : undefined}
									onclick={() => (mobileOpen = false)}
								>
									<Icon
										name={item.icon}
										class="size-5 shrink-0 transition duration-200 {isActive(item.href)
											? 'text-brand-300'
											: ''}"
									/>
									<span class="truncate">{i18n.t(item.label)}</span>
									{#if isActive(item.href)}
										<span
											class="ml-auto size-1.5 rounded-full bg-brand-400 shadow-[0_0_0_3px_rgb(99_102_241/0.2)]"
										></span>
									{/if}
								</a>
							</li>
						{/each}
					</ul>
				</div>
			{/each}
		</nav>

		<a
			href={resolve('/orders?new=1')}
			class="group mt-6 flex items-center gap-3 rounded-2xl border border-white/10 bg-white/[0.05] p-3 transition duration-200 hover:border-white/20 hover:bg-white/[0.09]"
			onclick={() => (mobileOpen = false)}
		>
			<span
				class="grid size-9 shrink-0 place-items-center rounded-xl bg-gradient-to-br from-brand-400 to-violet-500 text-white shadow-lg shadow-brand-500/30"
			>
				<Icon name="plus" class="size-4" strokeWidth={2.4} />
			</span>
			<span class="text-sm font-medium text-white">{i18n.t('orders.new')}</span>
			<Icon
				name="chevronRight"
				class="ml-auto size-4 text-slate-500 transition duration-200 group-hover:translate-x-0.5 group-hover:text-slate-300"
			/>
		</a>
	</div>
{/snippet}

<div class="min-h-dvh">
	<a
		href="#main"
		class="sr-only focus:not-sr-only focus:fixed focus:top-3 focus:left-3 focus:z-[70] focus:rounded-xl focus:bg-white focus:px-4 focus:py-2 focus:text-sm focus:font-semibold focus:text-brand-800 focus:shadow-lg focus:ring-2 focus:ring-brand-500 focus:outline-none"
	>
		{i18n.t('common.skipToContent')}
	</a>

	<aside
		class="dark-panel fixed inset-y-0 left-0 z-30 hidden w-72 overflow-hidden border-r border-white/5 bg-slate-950 px-4 py-5 lg:flex lg:flex-col"
	>
		<div
			aria-hidden="true"
			class="pointer-events-none absolute inset-0 bg-[radial-gradient(30rem_22rem_at_-10%_-5%,rgb(99_102_241/0.28),transparent_65%)]"
		></div>
		<div
			aria-hidden="true"
			class="pointer-events-none absolute inset-x-0 bottom-0 h-72 bg-[radial-gradient(26rem_20rem_at_20%_120%,rgb(139_92_246/0.2),transparent_70%)]"
		></div>
		<div class="relative flex h-full flex-col">
			{@render sidebar(false)}
		</div>
	</aside>

	{#if mobileOpen}
		<div class="fixed inset-0 z-40 lg:hidden">
			<button
				type="button"
				tabindex="-1"
				aria-hidden="true"
				class="overlay-in absolute inset-0 cursor-default bg-slate-950/60 backdrop-blur-sm"
				onclick={() => (mobileOpen = false)}
			></button>
			<div
				bind:this={drawer}
				id="mobile-navigation"
				role="dialog"
				aria-modal="true"
				aria-label={i18n.t('nav.main')}
				tabindex="-1"
				onkeydown={(event) => trapTabKey(event, drawer)}
				class="dark-panel drawer-in absolute inset-y-0 left-0 flex w-72 max-w-[85%] flex-col overflow-y-auto bg-slate-950 px-4 py-5 pb-[max(1.25rem,env(safe-area-inset-bottom))] shadow-2xl"
			>
				{@render sidebar(true)}
			</div>
		</div>
	{/if}

	<div class="lg:pl-72" class:pb-32={consent.open}>
		<header
			class="sticky top-0 z-20 border-b border-slate-200/70 bg-white/80 shadow-[0_1px_0_rgb(15_23_42/0.03)] backdrop-blur-xl"
		>
			<div class="mx-auto flex h-16 w-full max-w-[1440px] items-center gap-3 px-4 sm:px-6 lg:px-8">
				<button
					type="button"
					class="btn-icon lg:hidden"
					aria-label={i18n.t('topbar.openMenu')}
					aria-expanded={mobileOpen}
					aria-controls="mobile-navigation"
					onclick={() => (mobileOpen = true)}
				>
					<Icon name="menu" class="size-5" />
				</button>

				<div class="min-w-0">
					<h1 class="truncate text-sm font-semibold tracking-tight text-slate-900 sm:text-base">
						{pageTitle}
					</h1>
				</div>

				<div class="ml-auto flex items-center gap-2 sm:gap-3">
					<div
						class="flex items-center rounded-xl border border-slate-200 bg-slate-100/70 p-0.5"
						role="group"
						aria-label={i18n.t('topbar.theme.group')}
					>
						{#each THEME_MODES as option (option.code)}
							<button
								type="button"
								class="segment-btn grid size-7 place-items-center rounded-lg transition duration-150 {theme.mode ===
								option.code
									? 'bg-white text-brand-700 shadow-sm'
									: 'text-slate-600 hover:text-slate-800'}"
								aria-pressed={theme.mode === option.code}
								title={i18n.t(option.labelKey as Parameters<typeof i18n.t>[0])}
								onclick={() => theme.setMode(option.code as ThemeMode)}
							>
								<Icon name={option.icon} class="size-3.5" />
							</button>
						{/each}
					</div>
					<div
						class="flex items-center rounded-xl border border-slate-200 bg-slate-100/70 p-0.5"
						role="group"
						aria-label={i18n.t('topbar.language')}
					>
						{#each LOCALES as locale (locale.code)}
							<button
								type="button"
								class="segment-btn rounded-lg px-2.5 py-1 text-[11px] font-bold transition duration-150 {i18n.locale ===
								locale.code
									? 'bg-white text-brand-700 shadow-sm'
									: 'text-slate-600 hover:text-slate-800'}"
								aria-pressed={i18n.locale === locale.code}
								title={locale.label}
								onclick={() => i18n.setLocale(locale.code)}
							>
								{locale.short}
							</button>
						{/each}
					</div>
				</div>
			</div>
		</header>

		<main
			id="main"
			tabindex="-1"
			class="mx-auto w-full max-w-[1440px] px-4 py-6 focus:outline-none sm:px-6 lg:px-8 lg:py-9"
		>
			{@render children()}
		</main>

		<footer class="mx-auto w-full max-w-[1440px] px-4 pb-8 sm:px-6 lg:px-8">
			<div class="flex flex-wrap items-center gap-x-4 gap-y-2">
				<button
					type="button"
					class="text-xs font-medium text-slate-500 underline-offset-2 transition hover:text-slate-800 hover:underline"
					onclick={() => consent.reopen()}
				>
					{i18n.t('consent.settings')}
				</button>
				{#if version}
					<span class="ml-auto text-xs text-slate-500 tabular-nums" title="TechMart {version}">
						v{version}
					</span>
				{/if}
			</div>
		</footer>
	</div>
</div>

<ToastHost />
<CookieConsent />
