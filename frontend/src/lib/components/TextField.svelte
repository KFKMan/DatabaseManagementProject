<script lang="ts">
	import type { FullAutoFill } from 'svelte/elements';
	import { i18n } from '../i18n.svelte';

	interface Props {
		label?: string;
		value?: string;
		type?: 'text' | 'email' | 'tel' | 'number' | 'password';
		placeholder?: string;
		hint?: string;
		error?: string | null;
		required?: boolean;
		disabled?: boolean;
		autocomplete?: FullAutoFill;
		inputmode?: 'text' | 'numeric' | 'decimal' | 'email' | 'tel';
		maxlength?: number;
		min?: number;
		max?: number;
		oninput?: () => void;
	}

	let {
		label,
		value = $bindable(''),
		type = 'text',
		placeholder = '',
		hint,
		error = null,
		required = false,
		disabled = false,
		autocomplete = 'off',
		inputmode,
		maxlength,
		min,
		max,
		oninput
	}: Props = $props();

	let id = $props.id();
</script>

<div>
	{#if label}
		<label class="label" for={id}>
			{label}
			{#if required}<span class="text-rose-500">*</span>{/if}
		</label>
	{/if}
	<input
		{id}
		{type}
		{placeholder}
		{disabled}
		{autocomplete}
		{inputmode}
		{maxlength}
		{min}
		{max}
		bind:value
		{oninput}
		class="input"
		class:input-error={error}
		aria-invalid={error ? 'true' : undefined}
		aria-describedby={error || hint ? `${id}-note` : undefined}
	/>
	{#if error}
		<p id="{id}-note" class="mt-1.5 text-xs font-medium text-rose-600" role="alert">
			{i18n.message(error)}
		</p>
	{:else if hint}
		<p id="{id}-note" class="mt-1.5 text-xs text-slate-500">{hint}</p>
	{/if}
</div>
