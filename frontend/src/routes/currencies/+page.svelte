<script lang="ts">
	import { onMount } from 'svelte';
	import { resolve } from '$app/paths';
	import { currency } from '#lib/currency.svelte';
	import { formatMoney } from '#lib/format';
	import { i18n } from '#lib/i18n.svelte';
	import Alert from '#lib/components/Alert.svelte';
	import EmptyState from '#lib/components/EmptyState.svelte';
	import Icon from '#lib/components/Icon.svelte';
	import PageHeader from '#lib/components/PageHeader.svelte';

	/** The store loads once for the whole session; a failed attempt can be retried. */
	let loading = $state(!currency.loaded);
	let failed = $state(false);
	let search = $state('');

	let base = $derived(currency.base);
	let rows = $derived.by(() => {
		const term = search.trim().toLowerCase();
		if (!term) return currency.list;
		return currency.list.filter(
			(row) => row.code.toLowerCase().includes(term) || row.name.toLowerCase().includes(term)
		);
	});

	async function load(): Promise<void> {
		loading = true;
		failed = false;
		// `load()` retries after a failed attempt and is a no-op once loaded.
		await currency.load();
		failed = !currency.loaded;
		loading = false;
	}

	onMount(load);
</script>

<div class="animate-fade-up space-y-5">
	<PageHeader title={i18n.t('currencies.title')} subtitle={i18n.t('currencies.subtitle')}>
		{#snippet actions()}
			<a href={resolve('/products')} class="btn btn-secondary">
				<Icon name="box" class="size-4" />
				{i18n.t('nav.catalogue')}
			</a>
		{/snippet}
	</PageHeader>

	{#if failed}
		<Alert message={i18n.t('currencies.loadFailed')} onretry={load} />
	{:else if loading && currency.list.length === 0}
		<div class="card space-y-3 p-5">
			<div class="skeleton h-5 w-40"></div>
			<div class="skeleton h-16 w-full"></div>
			<div class="skeleton h-16 w-full"></div>
			<div class="skeleton h-16 w-full"></div>
		</div>
	{:else}
		<section class="card flex flex-col gap-5 p-5 sm:flex-row sm:items-center sm:justify-between">
			<div class="flex min-w-0 items-center gap-4">
				<span
					class="grid size-14 shrink-0 place-items-center rounded-2xl bg-brand-50 text-2xl font-semibold text-brand-700"
				>
					{base.symbol}
				</span>
				<div class="min-w-0">
					<div class="flex flex-wrap items-center gap-2">
						<h2 class="text-base font-semibold text-slate-900">{base.name}</h2>
						<span class="chip font-mono">{base.code}</span>
						<span class="chip bg-brand-50 text-brand-700">{i18n.t('currencies.base')}</span>
					</div>
					<p class="mt-1 text-sm text-slate-500">{i18n.t('currencies.baseHint')}</p>
				</div>
			</div>
			<div class="shrink-0 sm:text-right">
				<p class="text-xs font-medium text-slate-500">{i18n.t('currencies.sample')}</p>
				<p class="mt-1 text-lg font-semibold text-slate-900 tabular-nums">
					{formatMoney(2150, { currency: base.code, minor_unit: base.minor_unit }, i18n.locale)}
				</p>
			</div>
		</section>

		<section class="card overflow-hidden">
			<div class="flex flex-wrap items-center gap-3 border-b border-slate-100 px-5 py-4">
				<h3 class="text-sm font-semibold text-slate-900">{i18n.t('currencies.all')}</h3>
				<span class="chip">{currency.list.length}</span>
				<div class="relative ml-auto min-w-0 flex-1 sm:max-w-64">
					<Icon
						name="search"
						class="pointer-events-none absolute top-1/2 left-2.5 size-3.5 -translate-y-1/2 text-slate-400"
					/>
					<input
						type="search"
						class="input py-1.5 pl-8 text-xs"
						placeholder={i18n.t('currencies.search')}
						aria-label={i18n.t('currencies.search')}
						bind:value={search}
					/>
				</div>
			</div>

			{#if rows.length === 0}
				<EmptyState icon="coins" title={i18n.t('currencies.empty')} />
			{:else}
				<div class="table-scroll">
					<table class="w-full min-w-[620px] border-collapse">
						<thead class="bg-slate-50/80">
							<tr>
								<th class="table-th">{i18n.t('currencies.column.code')}</th>
								<th class="table-th">{i18n.t('currencies.column.name')}</th>
								<th class="table-th">{i18n.t('currencies.column.symbol')}</th>
								<th class="table-th text-right">{i18n.t('currencies.column.scale')}</th>
								<th class="table-th text-right">{i18n.t('currencies.column.sample')}</th>
								<th class="table-th text-right">{i18n.t('currencies.column.base')}</th>
							</tr>
						</thead>
						<tbody class="divide-y divide-slate-100">
							{#each rows as row (row.code)}
								<tr class="table-row">
									<td class="table-td font-mono font-semibold text-slate-900">{row.code}</td>
									<td class="table-td text-slate-700">{row.name}</td>
									<td class="table-td text-slate-600">{row.symbol}</td>
									<td class="table-td text-right text-slate-600 tabular-nums">
										{i18n.t('currencies.digits', { digits: row.minor_unit })}
									</td>
									<td class="table-td text-right text-slate-600 tabular-nums">
										{formatMoney(
											2150,
											{ currency: row.code, minor_unit: row.minor_unit },
											i18n.locale
										)}
									</td>
									<td class="table-td text-right">
										{#if row.is_base}
											<span class="chip bg-brand-50 text-brand-700">
												{i18n.t('currencies.baseBadge')}
											</span>
										{:else}
											<span class="text-slate-500">{i18n.t('common.none')}</span>
										{/if}
									</td>
								</tr>
							{/each}
						</tbody>
					</table>
				</div>
			{/if}
		</section>

		<p class="text-xs leading-relaxed text-slate-500">{i18n.t('currencies.note')}</p>
	{/if}
</div>
