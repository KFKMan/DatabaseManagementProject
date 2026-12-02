<script lang="ts">
	import { onMount } from 'svelte';
	import { resolve } from '$app/paths';
	import { api } from '#lib/api';
	import { LOW_STOCK_THRESHOLD } from '#lib/constants';
	import Alert from '#lib/components/Alert.svelte';
	import EmptyState from '#lib/components/EmptyState.svelte';
	import Icon from '#lib/components/Icon.svelte';
	import PageHeader from '#lib/components/PageHeader.svelte';
	import StatCard from '#lib/components/StatCard.svelte';
	import StatusBadge from '#lib/components/StatusBadge.svelte';
	import { currency } from '#lib/currency.svelte';
	import { formatDateTime, formatMoney, formatNumber, moneyMeta } from '#lib/format';
	import { i18n } from '#lib/i18n.svelte';
	import { describeProblem } from '#lib/problems';
	import type { Dashboard } from '#lib/types';

	let data = $state<Dashboard | null>(null);
	let loading = $state(true);
	let error = $state<string | null>(null);

	// `low_stock` is capped at five rows for the list below; the KPI must use
	// the server's full count or it would never exceed five.
	let lowStockCount = $derived(data?.low_stock_count ?? 0);
	let today = $derived(
		new Intl.DateTimeFormat(i18n.locale, { day: 'numeric', month: 'long' }).format(new Date())
	);

	async function load(): Promise<void> {
		loading = true;
		error = null;
		try {
			data = await api.dashboard();
		} catch (cause) {
			error = describeProblem(cause);
		} finally {
			loading = false;
		}
	}

	onMount(load);
</script>

<div class="animate-fade-up space-y-6">
	<PageHeader title={i18n.t('dashboard.title')} eyebrow={i18n.t('dashboard.overview')}>
		{#snippet actions()}
			<button type="button" class="btn btn-secondary" onclick={load} disabled={loading}>
				<Icon name="refresh" class="size-4 {loading ? 'animate-spin' : ''}" />
				{i18n.t('common.refresh')}
			</button>
			<a href={resolve('/orders?new=1')} class="btn btn-primary">
				<Icon name="plus" class="size-4" />
				{i18n.t('orders.new')}
			</a>
		{/snippet}
	</PageHeader>

	{#if error}
		<Alert message={error} onretry={load} />
	{/if}

	{#if loading && !data}
		<div class="skeleton h-56 w-full rounded-3xl"></div>
		<div class="grid gap-4 sm:grid-cols-2 xl:grid-cols-4">
			{#each Array(4) as _, index (index)}
				<div class="card space-y-3 p-5">
					<div class="skeleton h-4 w-24"></div>
					<div class="skeleton h-8 w-32"></div>
					<div class="skeleton h-3 w-20"></div>
				</div>
			{/each}
		</div>
	{:else if data}
		<!-- Revenue hero: the one number the manager should see first. -->
		<section
			class="dark-panel relative overflow-hidden rounded-3xl border border-white/10 bg-slate-950 p-6 text-white shadow-[0_30px_80px_-40px_rgb(49_46_129/0.7)] sm:p-8"
			aria-labelledby="revenue-heading"
		>
			<div
				aria-hidden="true"
				class="pointer-events-none absolute inset-0 bg-[radial-gradient(34rem_22rem_at_0%_-10%,rgb(99_102_241/0.4),transparent_65%)]"
			></div>
			<div
				aria-hidden="true"
				class="pointer-events-none absolute -right-24 -bottom-32 size-80 rounded-full bg-[radial-gradient(circle,rgb(139_92_246/0.35),transparent_70%)]"
			></div>
			<div
				aria-hidden="true"
				class="pointer-events-none absolute inset-0 [background-image:linear-gradient(to_right,white_1px,transparent_1px),linear-gradient(to_bottom,white_1px,transparent_1px)] [background-size:48px_48px] opacity-[0.06]"
			></div>

			<div class="relative flex flex-col gap-8 lg:flex-row lg:items-end lg:justify-between">
				<div class="min-w-0">
					<span
						class="inline-flex items-center gap-2 rounded-full border border-white/10 bg-white/[0.06] px-3 py-1 text-[11px] font-semibold tracking-[0.14em] text-brand-200 uppercase"
					>
						<span class="relative flex size-2">
							<span
								class="absolute inline-flex size-full animate-ping rounded-full bg-emerald-400 opacity-60"
							></span>
							<span class="relative inline-flex size-2 rounded-full bg-emerald-400"></span>
						</span>
						{today}
					</span>

					<h3 id="revenue-heading" class="mt-5 text-sm font-medium text-slate-400">
						{i18n.t('dashboard.revenue')}
					</h3>
					<p class="value-in mt-1 text-4xl font-semibold tracking-tight tabular-nums sm:text-5xl">
						{formatMoney(data.total_revenue_minor, currency.meta(), i18n.locale)}
					</p>
					<p class="mt-2 max-w-md text-sm leading-relaxed text-slate-400">
						{i18n.t('dashboard.revenueHint', { currency: currency.base.code })}
					</p>

					<div class="mt-6 flex flex-wrap items-center gap-2">
						<a href={resolve('/reports')} class="btn btn-primary">
							<Icon name="chart" class="size-4" />
							{i18n.t('nav.reports')}
						</a>
						<a
							href={resolve('/orders')}
							class="inline-flex items-center gap-1.5 rounded-xl border border-white/15 bg-white/[0.06] px-3.5 py-2 text-sm font-semibold text-white transition duration-200 hover:border-white/25 hover:bg-white/[0.12] focus-visible:ring-2 focus-visible:ring-brand-400/60 focus-visible:outline-none"
						>
							{i18n.t('dashboard.viewAll')}
							<Icon name="arrowUpRight" class="size-4" />
						</a>
					</div>
				</div>

				<div class="grid grid-cols-2 gap-3 sm:max-w-md lg:min-w-72">
					<div class="rounded-2xl border border-white/10 bg-white/[0.05] p-4">
						<p class="text-[11px] font-medium text-slate-400">{i18n.t('dashboard.avgOrder')}</p>
						<p class="mt-1.5 text-xl font-semibold tabular-nums sm:text-2xl">
							{formatMoney(data.average_order_minor, currency.meta(), i18n.locale)}
						</p>
					</div>
					<div class="rounded-2xl border border-white/10 bg-white/[0.05] p-4">
						<p class="text-[11px] font-medium text-slate-400">
							{i18n.t('dashboard.criticalStock')}
						</p>
						<p
							class="mt-1.5 flex items-baseline gap-1.5 text-xl font-semibold tabular-nums sm:text-2xl"
						>
							{formatNumber(lowStockCount, i18n.locale)}
							<span class="text-xs font-medium text-slate-400">
								{i18n.t('dashboard.lowStockHint')}
							</span>
						</p>
					</div>
				</div>
			</div>
		</section>

		<div class="stagger grid gap-4 sm:grid-cols-2 xl:grid-cols-4">
			<StatCard
				label={i18n.t('dashboard.categories')}
				value={formatNumber(data.categories, i18n.locale)}
				icon="tag"
				tone="sky"
			/>
			<StatCard
				label={i18n.t('dashboard.products')}
				value={formatNumber(data.products, i18n.locale)}
				icon="box"
				tone="violet"
			/>
			<StatCard
				label={i18n.t('dashboard.customers')}
				value={formatNumber(data.customers, i18n.locale)}
				icon="users"
				tone="amber"
			/>
			<StatCard
				label={i18n.t('dashboard.orders')}
				value={formatNumber(data.orders, i18n.locale)}
				icon="cart"
				tone="brand"
			/>
		</div>

		<div class="grid gap-6 xl:grid-cols-3">
			<section class="card overflow-hidden xl:col-span-2">
				<div class="flex items-center justify-between gap-3 border-b border-slate-100 px-5 py-4">
					<div>
						<h3 class="text-sm font-semibold text-slate-900">{i18n.t('dashboard.recentOrders')}</h3>
					</div>
					<a
						href={resolve('/orders')}
						class="inline-flex items-center gap-1 text-xs font-semibold text-brand-700 hover:text-brand-800"
					>
						{i18n.t('dashboard.viewAll')}
						<Icon name="chevronRight" class="size-3.5" />
					</a>
				</div>

				{#if data.recent_orders.length === 0}
					<EmptyState icon="cart" title={i18n.t('dashboard.noOrders')} />
				{:else}
					<div
						class="table-scroll table-sticky"
						role="region"
						aria-busy={loading}
						aria-label={i18n.t('dashboard.recentOrders')}
					>
						<table class="w-full min-w-[460px] border-collapse sm:min-w-[560px]">
							<thead class="bg-slate-50/80">
								<tr>
									<th class="table-th">{i18n.t('orders.table.order')}</th>
									<th class="table-th">{i18n.t('orders.table.customer')}</th>
									<th class="table-th hidden sm:table-cell">{i18n.t('orders.table.date')}</th>
									<th class="table-th">{i18n.t('orders.table.status')}</th>
									<th class="table-th text-right">{i18n.t('orders.table.total')}</th>
								</tr>
							</thead>
							<tbody class="divide-y divide-slate-100">
								{#each data.recent_orders as order, index (order.id)}
									<tr
										class="table-row transition-colors duration-150 hover:bg-brand-50/50"
										style="--row: {index}"
									>
										<td class="table-td font-semibold text-slate-900">
											<a
												href={resolve(`/orders?order=${order.id}`)}
												class="text-brand-700 hover:underline"
											>
												#{order.id}
											</a>
										</td>
										<td class="table-td">
											{order.customer_first_name}
											{order.customer_last_name}
										</td>
										<td class="table-td hidden whitespace-nowrap text-slate-500 sm:table-cell">
											{formatDateTime(order.order_date, i18n.locale)}
										</td>
										<td class="table-td"><StatusBadge status={order.status} /></td>
										<td class="table-td text-right font-semibold text-slate-900">
											{formatMoney(order.total_amount_minor, moneyMeta(order), i18n.locale)}
										</td>
									</tr>
								{/each}
							</tbody>
						</table>
					</div>
				{/if}
			</section>

			<div class="stagger space-y-6">
				<section class="card overflow-hidden">
					<div class="flex items-center justify-between gap-3 border-b border-slate-100 px-5 py-4">
						<h3 class="flex items-center gap-2 text-sm font-semibold text-slate-900">
							<Icon name="alert" class="size-4 text-amber-500" />
							{i18n.t('dashboard.lowStock')}
						</h3>
						<span class="chip">{i18n.t('dashboard.lowStockHint')}</span>
					</div>
					{#if data.low_stock.length === 0}
						<EmptyState icon="check" title={i18n.t('dashboard.noLowStock')} />
					{:else}
						<ul class="divide-y divide-slate-100">
							{#each data.low_stock as product (product.id)}
								<li class="px-5 py-3.5 transition-colors hover:bg-slate-50/70">
									<div class="flex items-center justify-between gap-3">
										<div class="min-w-0">
											<p class="truncate text-sm font-medium text-slate-800">{product.name}</p>
											<p class="truncate text-xs text-slate-500">{product.category_name}</p>
										</div>
										<span
											class="shrink-0 rounded-full px-2.5 py-1 text-xs font-semibold ring-1 ring-inset {product.stock ===
											0
												? 'bg-rose-50 text-rose-700 ring-rose-600/20'
												: 'bg-amber-50 text-amber-700 ring-amber-600/20'}"
										>
											{i18n.t('dashboard.stockLeft', { count: product.stock })}
										</span>
									</div>
									<div class="mt-2 h-1 overflow-hidden rounded-full bg-slate-100">
										<div
											class="bar bg-gradient-to-r from-rose-500 to-amber-400"
											style="--bar-width: {Math.max(
												4,
												Math.min(100, (product.stock / LOW_STOCK_THRESHOLD) * 100)
											)}%"
										></div>
									</div>
								</li>
							{/each}
						</ul>
					{/if}
				</section>

				<section class="card p-5">
					<h3 class="text-sm font-semibold text-slate-900">{i18n.t('dashboard.quickActions')}</h3>
					<div class="mt-3 grid grid-cols-2 gap-2">
						<a href={resolve('/products?new=1')} class="quick-action group">
							<Icon name="box" class="size-4 text-violet-600" />
							<span>{i18n.t('dashboard.addProduct')}</span>
							<Icon
								name="chevronRight"
								class="ml-auto size-3.5 text-slate-400 transition duration-200 group-hover:translate-x-0.5"
							/>
						</a>
						<a href={resolve('/customers?new=1')} class="quick-action group">
							<Icon name="users" class="size-4 text-amber-600" />
							<span>{i18n.t('dashboard.newCustomer')}</span>
							<Icon
								name="chevronRight"
								class="ml-auto size-3.5 text-slate-400 transition duration-200 group-hover:translate-x-0.5"
							/>
						</a>
						<a href={resolve('/orders?new=1')} class="quick-action group">
							<Icon name="cart" class="size-4 text-brand-600" />
							<span>{i18n.t('dashboard.newOrder')}</span>
							<Icon
								name="chevronRight"
								class="ml-auto size-3.5 text-slate-400 transition duration-200 group-hover:translate-x-0.5"
							/>
						</a>
						<a href={resolve('/reports')} class="quick-action group">
							<Icon name="chart" class="size-4 text-sky-600" />
							<span>{i18n.t('dashboard.openReports')}</span>
							<Icon
								name="chevronRight"
								class="ml-auto size-3.5 text-slate-400 transition duration-200 group-hover:translate-x-0.5"
							/>
						</a>
					</div>
				</section>
			</div>
		</div>
	{/if}
</div>

<style>
	.quick-action {
		display: flex;
		align-items: center;
		gap: 0.5rem;
		border-radius: 0.75rem;
		border: 1px solid var(--color-slate-200);
		padding: 0.625rem 0.75rem;
		font-size: 0.75rem;
		font-weight: 500;
		color: var(--color-slate-700);
		transition:
			background-color 0.15s,
			border-color 0.15s,
			transform 0.15s;
	}

	.quick-action:hover {
		background-color: var(--color-slate-50);
		border-color: var(--color-slate-300);
		transform: translateY(-1px);
	}
</style>
