<script lang="ts">
	import { i18n } from '../i18n.svelte';
	import type { OrderStatus } from '../types';

	interface Props {
		status: OrderStatus;
	}

	let { status }: Props = $props();

	const tones: Record<OrderStatus, string> = {
		PENDING: 'bg-amber-50 text-amber-700 ring-amber-600/20',
		PAID: 'bg-sky-50 text-sky-700 ring-sky-600/20',
		SHIPPED: 'bg-violet-50 text-violet-700 ring-violet-600/20',
		DELIVERED: 'bg-emerald-50 text-emerald-700 ring-emerald-600/20',
		CANCELLED: 'bg-rose-50 text-rose-700 ring-rose-600/20'
	};

	const dots: Record<OrderStatus, string> = {
		PENDING: 'bg-amber-500',
		PAID: 'bg-sky-500',
		SHIPPED: 'bg-violet-500',
		DELIVERED: 'bg-emerald-500',
		CANCELLED: 'bg-rose-500'
	};
</script>

<span
	class="inline-flex items-center gap-1.5 rounded-full px-2.5 py-1 text-xs font-semibold ring-1 ring-inset {tones[
		status
	]}"
>
	<span class="size-1.5 rounded-full {dots[status]}" aria-hidden="true"></span>
	{i18n.t(`status.${status}` as const)}
</span>
