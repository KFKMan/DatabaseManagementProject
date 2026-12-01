<script lang="ts">
	interface Props {
		checked: boolean;
		indeterminate?: boolean;
		label: string;
		onchange: (checked: boolean) => void;
	}

	let { checked, indeterminate = false, label, onchange }: Props = $props();

	let input = $state<HTMLInputElement | null>(null);

	$effect(() => {
		if (input) input.indeterminate = indeterminate;
	});
</script>

<input
	bind:this={input}
	type="checkbox"
	class="checkbox"
	{checked}
	aria-label={label}
	onchange={(event) => onchange(event.currentTarget.checked)}
/>
