<script lang="ts">
	import { i18n, type TranslationKey } from '../i18n.svelte';
	import { tablePrefs, type Density } from '../table-prefs.svelte';
	import Icon from './Icon.svelte';

	const options: { value: Density; icon: string; label: TranslationKey }[] = [
		{ value: 'comfortable', icon: 'rows', label: 'table.comfortable' },
		{ value: 'compact', icon: 'grid', label: 'table.compact' }
	];
</script>

<div
	class="flex items-center rounded-lg border border-slate-200 bg-slate-50 p-0.5"
	role="group"
	aria-label={i18n.t('table.density')}
>
	{#each options as option (option.value)}
		<button
			type="button"
			class="segment-btn inline-flex size-7 items-center justify-center rounded-md transition duration-150 {tablePrefs.density ===
			option.value
				? 'bg-white text-brand-700 shadow-sm'
				: 'text-slate-400 hover:text-slate-700'}"
			aria-pressed={tablePrefs.density === option.value}
			title={i18n.t(option.label)}
			onclick={() => tablePrefs.setDensity(option.value)}
		>
			<Icon name={option.icon} class="size-4" strokeWidth={2} />
			<span class="sr-only">{i18n.t(option.label)}</span>
		</button>
	{/each}
</div>
