<script lang="ts">
	import type { Snippet } from 'svelte';
	import { i18n } from '../i18n.svelte';
	import Icon from './Icon.svelte';

	interface Props {
		count: number;
		onclear: () => void;
		children?: Snippet;
	}

	let { count, onclear, children }: Props = $props();
</script>

{#if count > 0}
	<div class="pointer-events-none fixed inset-x-3 top-20 z-30 flex justify-center sm:top-24">
		<div
			class="dark-panel bulk-bar pointer-events-auto flex max-w-full flex-wrap items-center justify-center gap-2 rounded-2xl border border-white/10 bg-slate-900/95 px-3 py-2.5 text-white shadow-[0_24px_60px_-20px_rgb(2_6_23/0.7)] backdrop-blur-md"
			role="region"
			aria-label={i18n.t('bulk.actions')}
		>
			<span
				class="grid h-7 min-w-7 place-items-center rounded-lg bg-brand-500 px-2 text-xs font-bold tabular-nums shadow-sm shadow-brand-500/40"
			>
				{count}
			</span>
			<span class="mr-1 hidden text-xs font-medium text-slate-300 sm:inline">
				{i18n.t('bulk.selected')}
			</span>
			<div class="flex flex-wrap items-center justify-center gap-2">
				{@render children?.()}
			</div>
			<button
				type="button"
				class="grid size-7 place-items-center rounded-lg text-slate-400 transition hover:bg-white/10 hover:text-white focus-visible:ring-2 focus-visible:ring-brand-400/50 focus-visible:outline-none"
				aria-label={i18n.t('bulk.clear')}
				title={i18n.t('bulk.clear')}
				onclick={onclear}
			>
				<Icon name="close" class="size-4" />
			</button>
		</div>
	</div>
{/if}
