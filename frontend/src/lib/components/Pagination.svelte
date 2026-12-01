<script lang="ts">
	import { i18n } from '../i18n.svelte';
	import { PAGE_SIZES } from '../table-prefs.svelte';
	import Icon from './Icon.svelte';

	interface Props {
		page: number;
		perPage: number;
		total: number;
		onpage: (page: number) => void;
		onperpage?: (perPage: number) => void;
	}

	let { page, perPage, total, onpage, onperpage }: Props = $props();

	let pages = $derived(Math.max(1, Math.ceil(total / perPage)));
	let from = $derived(total === 0 ? 0 : (page - 1) * perPage + 1);
	let to = $derived(Math.min(total, page * perPage));

	/** First, last and a one-page window either side of the current page. */
	let slots = $derived.by(() => {
		const wanted = new Set<number>([1, pages, page - 1, page, page + 1]);
		const numbers = [...wanted]
			.filter((value) => value >= 1 && value <= pages)
			.sort((a, b) => a - b);
		const result: (number | 'gap')[] = [];
		let previous = 0;
		for (const value of numbers) {
			if (previous && value - previous > 1) result.push('gap');
			result.push(value);
			previous = value;
		}
		return result;
	});
</script>

<nav
	aria-label={i18n.t('common.pagination')}
	class="flex flex-col gap-3 border-t border-slate-100 px-4 py-3 sm:flex-row sm:items-center sm:justify-between"
>
	<div class="flex items-center gap-3">
		<p class="text-xs text-slate-500 tabular-nums" aria-live="polite">
			{i18n.t('common.showing', { from, to, total })}
		</p>
		{#if onperpage}
			<span class="h-4 w-px bg-slate-200" aria-hidden="true"></span>
			<label class="inline-flex items-center gap-1.5 text-xs text-slate-500">
				<select
					class="input w-auto py-1 pr-7 pl-2 text-xs"
					aria-label={i18n.t('table.pageSize')}
					value={perPage}
					onchange={(event) => onperpage?.(Number(event.currentTarget.value))}
				>
					{#each PAGE_SIZES as size (size)}
						<option value={size}>{size}</option>
					{/each}
				</select>
				<span class="hidden sm:inline">{i18n.t('table.perPage')}</span>
			</label>
		{/if}
	</div>

	<div class="flex items-center gap-1">
		<button
			type="button"
			class="btn btn-secondary px-2.5 py-1.5 text-xs"
			disabled={page <= 1}
			onclick={() => onpage(page - 1)}
		>
			<Icon name="chevronLeft" class="size-4" />
			<span class="sr-only sm:not-sr-only">{i18n.t('common.previous')}</span>
		</button>

		<div class="hidden items-center gap-1 sm:flex">
			{#each slots as slot, index (index)}
				{#if slot === 'gap'}
					<span class="px-1 text-xs text-slate-400" aria-hidden="true">…</span>
				{:else}
					<button
						type="button"
						class="grid size-8 place-items-center rounded-lg text-xs font-semibold tabular-nums transition duration-150 {slot ===
						page
							? 'bg-brand-600 text-white shadow-sm shadow-brand-600/30'
							: 'text-slate-600 hover:bg-slate-100'}"
						aria-current={slot === page ? 'page' : undefined}
						aria-label={i18n.t('table.goToPage', { page: slot })}
						onclick={() => onpage(slot)}
					>
						{slot}
					</button>
				{/if}
			{/each}
		</div>

		<span class="px-1 text-xs font-semibold text-slate-600 tabular-nums sm:hidden">
			{page} / {pages}
		</span>

		<button
			type="button"
			class="btn btn-secondary px-2.5 py-1.5 text-xs"
			disabled={page >= pages}
			onclick={() => onpage(page + 1)}
		>
			<span class="sr-only sm:not-sr-only">{i18n.t('common.next')}</span>
			<Icon name="chevronRight" class="size-4" />
		</button>
	</div>
</nav>
