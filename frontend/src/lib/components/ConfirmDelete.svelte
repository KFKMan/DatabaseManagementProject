<script lang="ts">
	/**
	 * One confirmation dialog for every "delete this row" action.
	 *
	 * The pages differ only in the sentence they show, so the wording comes in
	 * as a prop while the buttons, busy state and layout stay identical.
	 */
	import Icon from './Icon.svelte';
	import Modal from './Modal.svelte';
	import { i18n } from '../i18n.svelte';

	interface Props {
		open: boolean;
		title: string;
		message: string;
		busy?: boolean;
		onclose: () => void;
		onconfirm: () => void;
	}

	let { open, title, message, busy = false, onclose, onconfirm }: Props = $props();
</script>

<Modal {open} {title} size="sm" onclose={() => !busy && onclose()}>
	<p class="text-sm leading-relaxed text-slate-600">{message}</p>
	{#snippet footer()}
		<div class="flex justify-end gap-2">
			<button type="button" class="btn btn-secondary" disabled={busy} onclick={onclose}>
				{i18n.t('common.cancel')}
			</button>
			<button type="button" class="btn btn-danger" disabled={busy} onclick={onconfirm}>
				{#if busy}
					<Icon name="refresh" class="size-4 animate-spin" />
					{i18n.t('common.deleting')}
				{:else}
					<Icon name="trash" class="size-4" />
					{i18n.t('common.delete')}
				{/if}
			</button>
		</div>
	{/snippet}
</Modal>
