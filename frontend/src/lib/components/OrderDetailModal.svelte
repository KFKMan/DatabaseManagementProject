<script lang="ts">
	import { formatDateTime, formatMoney, moneyMeta } from '#lib/format';
	import { i18n } from '#lib/i18n.svelte';
	import type { OrderDetail, OrderStatus } from '#lib/types';
	import { ORDER_STATUSES } from '#lib/types';
	import Icon from '#lib/components/Icon.svelte';
	import Modal from '#lib/components/Modal.svelte';
	import StatusBadge from '#lib/components/StatusBadge.svelte';

	interface Props {
		open: boolean;
		/** The loaded order, or `null` while the first request is in flight. */
		detail: OrderDetail | null;
		loading: boolean;
		/** The status select's own value; the caller resets it when a change is refused. */
		statusDraft: OrderStatus | '';
		statusSaving: boolean;
		onclose: () => void;
		onstatus: (next: OrderStatus) => void;
		ondelete: () => void;
	}

	let { open, detail, loading, statusDraft, statusSaving, onclose, onstatus, ondelete }: Props =
		$props();
</script>

{#snippet footer()}
	{#if detail}
		<div class="flex items-center justify-between gap-3">
			<button
				type="button"
				class="btn btn-ghost px-3 py-2 text-xs text-rose-600 hover:bg-rose-50"
				onclick={ondelete}
			>
				<Icon name="trash" class="size-4" />
				{i18n.t('common.delete')}
			</button>
			<button type="button" class="btn btn-secondary" onclick={onclose}>
				{i18n.t('common.close')}
			</button>
		</div>
	{/if}
{/snippet}

<Modal
	{open}
	{footer}
	title={i18n.t('orders.detailTitle', { id: detail?.id ?? '' })}
	subtitle={detail
		? `${detail.customer_first_name} ${detail.customer_last_name} · ${detail.customer_email}`
		: undefined}
	size="lg"
	{onclose}
>
	{#if loading || !detail}
		<div class="space-y-3">
			<div class="skeleton h-20 w-full"></div>
			<div class="skeleton h-32 w-full"></div>
		</div>
	{:else}
		<div class="space-y-5">
			<div class="grid gap-3 sm:grid-cols-3">
				<div class="rounded-xl border border-slate-200 bg-slate-50/60 p-3">
					<p class="text-[11px] font-semibold tracking-wide text-slate-500 uppercase">
						{i18n.t('orders.table.date')}
					</p>
					<p class="mt-1 text-sm font-medium text-slate-800">
						{formatDateTime(detail.order_date, i18n.locale)}
					</p>
				</div>
				<div class="rounded-xl border border-slate-200 bg-slate-50/60 p-3">
					<p class="text-[11px] font-semibold tracking-wide text-slate-500 uppercase">
						{i18n.t('orders.table.items')}
					</p>
					<p class="mt-1 text-sm font-medium text-slate-800">
						{detail.item_count} ·
						{formatMoney(detail.total_amount_minor, moneyMeta(detail), i18n.locale)}
					</p>
				</div>
				<div class="rounded-xl border border-slate-200 bg-slate-50/60 p-3">
					<p class="text-[11px] font-semibold tracking-wide text-slate-500 uppercase">
						{i18n.t('orders.table.status')}
					</p>
					<div class="mt-1.5"><StatusBadge status={detail.status} /></div>
				</div>
			</div>

			<div class="flex flex-col gap-2 sm:flex-row sm:items-center">
				<label class="label mb-0 shrink-0" for="order-status">{i18n.t('orders.changeStatus')}</label
				>
				<div class="flex items-center gap-2">
					<select
						id="order-status"
						class="input w-auto py-2 text-sm"
						value={statusDraft}
						disabled={statusSaving}
						onchange={(event) => onstatus(event.currentTarget.value as OrderStatus)}
					>
						{#each ORDER_STATUSES as value (value)}
							<option {value}>{i18n.t(`status.${value}`)}</option>
						{/each}
					</select>
					{#if statusSaving}
						<Icon name="refresh" class="size-4 animate-spin text-slate-500" />
					{/if}
				</div>
				<p class="mt-1 text-xs text-slate-500">{i18n.t('orders.statusStockHint')}</p>
			</div>

			<div>
				<h3 class="mb-2 text-sm font-semibold text-slate-900">{i18n.t('orders.itemsTitle')}</h3>
				<div
					class="table-scroll rounded-xl border border-slate-200"
					role="region"
					aria-busy={loading}
					aria-label={i18n.t('orders.itemsTitle')}
				>
					<table class="w-full min-w-[560px] border-collapse">
						<thead class="bg-slate-50/80">
							<tr>
								<th class="table-th">{i18n.t('orders.product')}</th>
								<th class="table-th text-center">{i18n.t('orders.qty')}</th>
								<th class="table-th text-right">{i18n.t('orders.unitPrice')}</th>
								<th class="table-th text-right">{i18n.t('orders.lineTotal')}</th>
							</tr>
						</thead>
						<tbody class="divide-y divide-slate-100">
							{#each detail.items as item (item.id)}
								<tr>
									<td class="table-td">
										<p class="font-medium text-slate-800">{item.product_name}</p>
										<p class="font-mono text-xs text-slate-500">{item.product_barcode}</p>
									</td>
									<td class="table-td text-center">{item.quantity}</td>
									<td class="table-td text-right text-slate-600">
										{formatMoney(item.unit_price_minor, moneyMeta(item), i18n.locale)}
									</td>
									<td class="table-td text-right font-semibold text-slate-900">
										{formatMoney(item.line_total_minor, moneyMeta(item), i18n.locale)}
									</td>
								</tr>
							{/each}
						</tbody>
					</table>
				</div>
			</div>
		</div>
	{/if}
</Modal>
