<script lang="ts">
	import { i18n } from '../i18n.svelte';
	import Icon from './Icon.svelte';

	interface Props {
		label: string;
		field: string;
		sort: string;
		dir: 'asc' | 'desc';
		onsort: (field: string) => void;
		align?: 'left' | 'right' | 'center';
		class?: string;
	}

	let { label, field, sort, dir, onsort, align = 'left', class: className = '' }: Props = $props();

	let active = $derived(sort === field);
	let alignClass = $derived(
		align === 'right' ? 'text-right' : align === 'center' ? 'text-center' : 'text-left'
	);
</script>

<th
	scope="col"
	class="table-th {alignClass} {className}"
	aria-sort={active ? (dir === 'asc' ? 'ascending' : 'descending') : 'none'}
>
	<button
		type="button"
		class="table-sort {align === 'right' ? 'ml-auto' : ''} {align === 'center'
			? 'mx-auto'
			: ''} {active ? 'table-sort-active' : ''}"
		aria-label={i18n.t('table.sortBy', { column: label })}
		onclick={() => onsort(field)}
	>
		{label}
		<Icon
			name={active ? (dir === 'asc' ? 'chevronUp' : 'chevronDown') : 'sort'}
			class="size-3.5 shrink-0 {active ? '' : 'opacity-40'}"
			strokeWidth={2}
		/>
	</button>
</th>
