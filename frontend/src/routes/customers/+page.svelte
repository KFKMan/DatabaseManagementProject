<script lang="ts">
	import { onMount } from 'svelte';
	import { page } from '$app/state';
	import { resolve } from '$app/paths';
	import { api } from '#lib/api';
	import { FIELD_LIMITS } from '#lib/constants';
	import { CrudStore, type CrudForm } from '#lib/crudStore.svelte';
	import { currency } from '#lib/currency.svelte';
	import Alert from '#lib/components/Alert.svelte';
	import BulkBar from '#lib/components/BulkBar.svelte';
	import ConfirmDelete from '#lib/components/ConfirmDelete.svelte';
	import DensityToggle from '#lib/components/DensityToggle.svelte';
	import EmptyState from '#lib/components/EmptyState.svelte';
	import Icon from '#lib/components/Icon.svelte';
	import Modal from '#lib/components/Modal.svelte';
	import PageHeader from '#lib/components/PageHeader.svelte';
	import Pagination from '#lib/components/Pagination.svelte';
	import SelectBox from '#lib/components/SelectBox.svelte';
	import SortTh from '#lib/components/SortTh.svelte';
	import { formatMoney } from '#lib/format';
	import { i18n } from '#lib/i18n.svelte';
	import { tablePrefs } from '#lib/table-prefs.svelte';
	import TextField from '#lib/components/TextField.svelte';
	import type { Customer } from '#lib/types';
	import { type CustomerFormValues, validateCustomerForm } from '#lib/validation';

	// ------------------------------------------------------------------ form

	const customerForm: CrudForm<CustomerFormValues, Customer> = {
		empty(): CustomerFormValues {
			return {
				first_name: '',
				last_name: '',
				email: '',
				phone: '',
				address: ''
			};
		},
		fromItem(customer: Customer): CustomerFormValues {
			return {
				first_name: customer.first_name,
				last_name: customer.last_name,
				email: customer.email,
				phone: customer.phone,
				address: customer.address
			};
		},
		validate(values: CustomerFormValues): Partial<Record<string, string>> {
			return validateCustomerForm(values);
		},
		payload(values: CustomerFormValues): unknown {
			return {
				first_name: values.first_name.trim(),
				last_name: values.last_name.trim(),
				email: values.email.trim(),
				phone: values.phone.trim(),
				address: values.address.trim()
			};
		}
	};

	// ------------------------------------------------------------------ store

	const crud: CrudStore<
		Customer,
		{ search?: string; sort?: string; page?: number; per_page?: number },
		CustomerFormValues
	> = new CrudStore(
		customerForm,
		{
			list: (q) => api.customers(q),
			create: (p) => api.createCustomer(p as Parameters<typeof api.createCustomer>[0]),
			update: (id, p) => api.updateCustomer(id, p as Parameters<typeof api.updateCustomer>[1]),
			remove: (id) => api.deleteCustomer(id),
			detail: (id) => api.customer(id)
		},
		() => ({
			search: crud.search.trim() || undefined,
			sort: crud.sortKey(),
			page: crud.currentPage,
			per_page: tablePrefs.pageSize
		}),
		() => {
			if (crud.currentSortField === 'orders') {
				return crud.sortDir === 'desc' ? 'orders_desc' : 'orders_asc';
			}
			return `${crud.currentSortField}${crud.sortDir === 'desc' ? '_desc' : ''}`;
		}
	);

	// ------------------------------------------------------ page-specific helpers

	function initials(customer: Customer): string {
		return `${customer.first_name.charAt(0)}${customer.last_name.charAt(0)}`.toUpperCase();
	}

	onMount(async () => {
		tablePrefs.init();
		await crud.load();
		if (page.url.searchParams.get('new') === '1') crud.openCreate();
	});

	crud.onSubmitShortcut = () => {
		const event = { preventDefault: () => {} } as unknown as SubmitEvent;
		crud.submit(
			event,
			() => 'customers.created',
			() => 'customers.updated'
		);
	};
</script>

<svelte:window onkeydown={(event) => crud.handleKeydown(event)} />

<div class="animate-fade-up space-y-5">
	<PageHeader title={i18n.t('customers.title')} subtitle={i18n.t('customers.subtitle')}>
		{#snippet actions()}
			<button type="button" class="btn btn-primary" onclick={() => crud.openCreate()}>
				<Icon name="plus" class="size-4" />
				{i18n.t('customers.new')}
			</button>
		{/snippet}
	</PageHeader>

	{#if crud.error}
		<Alert message={crud.error} onretry={() => crud.load()} />
	{/if}

	<section class="card overflow-hidden">
		<div class="border-b border-slate-100 p-4">
			<div
				class="flex flex-col gap-3 border-b border-slate-100 p-4 sm:flex-row sm:items-center sm:justify-between"
			>
				<div class="relative w-full sm:max-w-sm">
					<Icon
						name="search"
						class="pointer-events-none absolute top-1/2 left-3 size-4 -translate-y-1/2 text-slate-500"
					/>
					<input
						type="search"
						class="input pl-9"
						placeholder={i18n.t('customers.searchPlaceholder')}
						aria-label={i18n.t('common.search')}
						bind:value={crud.search}
						oninput={() => crud.onSearchInput()}
					/>
				</div>
				<div class="flex flex-wrap items-center gap-3 sm:ml-auto">
					<p class="text-xs font-medium text-slate-500 tabular-nums">
						{i18n.t('table.records', { count: crud.total })}
					</p>
					<DensityToggle />
				</div>
			</div>

			{#if crud.loading && crud.items.length === 0}
				<div class="space-y-2 p-4">
					{#each Array(5) as _, index (index)}
						<div class="skeleton h-14 w-full"></div>
					{/each}
				</div>
			{:else if crud.items.length === 0}
				<EmptyState
					icon="users"
					title={i18n.t('customers.empty')}
					hint={i18n.t('customers.emptyHint')}
				>
					{#snippet action()}
						<button type="button" class="btn btn-primary" onclick={() => crud.openCreate()}>
							<Icon name="plus" class="size-4" />
							{i18n.t('customers.new')}
						</button>
					{/snippet}
				</EmptyState>
			{:else}
				<div
					class="table-scroll table-sticky"
					class:table-compact={tablePrefs.density === 'compact'}
					class:opacity-60={crud.loading}
					role="region"
					aria-busy={crud.loading}
					aria-label={i18n.t('customers.title')}
				>
					<table class="w-full min-w-[620px] border-collapse lg:min-w-[880px]">
						<thead class="bg-slate-50/80">
							<tr>
								<th class="table-th w-10 pr-0">
									<SelectBox
										checked={crud.allSelected}
										indeterminate={crud.someSelected}
										label={i18n.t('table.selectAll')}
										onchange={() => crud.toggleAll()}
									/>
								</th>
								<SortTh
									label={i18n.t('customers.table.customer')}
									field="name"
									sort={crud.currentSortField}
									dir={crud.sortDir}
									onsort={(field) => crud.toggleSort(field)}
								/>
								<SortTh
									label={i18n.t('customers.table.email')}
									field="email"
									sort={crud.currentSortField}
									dir={crud.sortDir}
									onsort={(field) => crud.toggleSort(field)}
								/>
								<th class="table-th hidden min-[1400px]:table-cell"
									>{i18n.t('customers.table.phone')}</th
								>
								<th class="table-th hidden 2xl:table-cell">{i18n.t('customers.table.address')}</th>
								<SortTh
									label={i18n.t('customers.table.orders')}
									field="orders"
									sort={crud.currentSortField}
									dir={crud.sortDir}
									onsort={(field) => crud.toggleSort(field)}
									align="center"
								/>
								<th class="table-th text-right">{i18n.t('customers.table.spent')}</th>
								<th class="table-th text-right">{i18n.t('common.actions')}</th>
							</tr>
						</thead>
						<tbody class="divide-y divide-slate-100">
							{#each crud.items as customer, index (customer.id)}
								<tr
									class="table-row transition-colors duration-150 hover:bg-brand-50/50"
									style="--row: {index}"
									data-selected={crud.selected.includes(customer.id)}
								>
									<td class="table-td w-10 pr-0">
										<SelectBox
											checked={crud.selected.includes(customer.id)}
											label={i18n.t('table.selectRow', {
												name: `${customer.first_name} ${customer.last_name}`
											})}
											onchange={() => crud.toggleRow(customer.id)}
										/>
									</td>
									<td class="table-td max-w-56">
										<div class="flex min-w-0 items-center gap-3">
											<span
												class="grid size-9 shrink-0 place-items-center rounded-full bg-gradient-to-br from-brand-100 to-violet-100 text-xs font-bold text-brand-800 ring-1 ring-brand-100 ring-inset"
											>
												{initials(customer)}
											</span>
											<p
												class="truncate font-medium text-slate-900"
												title={`${customer.first_name} ${customer.last_name}`}
											>
												{customer.first_name}
												{customer.last_name}
											</p>
										</div>
									</td>
									<td class="table-td max-w-48">
										<a
											href="mailto:{customer.email}"
											class="block truncate text-brand-700 hover:underline"
											title={customer.email}
										>
											{customer.email}
										</a>
									</td>
									<td
										class="table-td hidden whitespace-nowrap text-slate-600 min-[1400px]:table-cell"
									>
										{customer.phone}
									</td>
									<td class="table-td hidden max-w-44 2xl:table-cell">
										<p class="truncate text-slate-600" title={customer.address}>
											{customer.address}
										</p>
									</td>
									<td class="table-td text-center">
										<span class="chip">{customer.order_count}</span>
									</td>
									<td class="table-td text-right font-semibold text-slate-900">
										{formatMoney(customer.total_spent_minor, currency.meta(), i18n.locale)}
									</td>
									<td class="table-td">
										<div class="flex items-center justify-end gap-1">
											<a
												href={resolve(`/orders?search=${encodeURIComponent(customer.email)}`)}
												class="btn-icon"
												title={i18n.t('orders.title')}
												aria-label={`${i18n.t('orders.title')}: ${customer.first_name} ${customer.last_name}`}
											>
												<Icon name="cart" class="size-4" />
											</a>
											<button
												type="button"
												class="btn-icon"
												title={i18n.t('common.edit')}
												aria-label={`${i18n.t('common.edit')}: ${customer.first_name} ${customer.last_name}`}
												onclick={() => crud.openEdit(customer)}
											>
												<Icon name="edit" class="size-4" />
											</button>
											<button
												type="button"
												class="btn-icon hover:bg-rose-50 hover:text-rose-600"
												title={i18n.t('common.delete')}
												aria-label={`${i18n.t('common.delete')}: ${customer.first_name} ${customer.last_name}`}
												onclick={() => (crud.deleteTarget = customer)}
											>
												<Icon name="trash" class="size-4" />
											</button>
										</div>
									</td>
								</tr>
							{/each}
						</tbody>
					</table>
				</div>

				<Pagination
					page={crud.currentPage}
					perPage={tablePrefs.pageSize}
					total={crud.total}
					onpage={(next) => {
						crud.currentPage = next;
						crud.load();
					}}
					onperpage={(size) => {
						tablePrefs.setPageSize(size);
						crud.currentPage = 1;
						crud.load();
					}}
				/>
			{/if}
		</div>
	</section>

	<Modal
		open={crud.modalOpen}
		title={crud.editing ? i18n.t('customers.editTitle') : i18n.t('customers.createTitle')}
		onclose={() => crud.closeModal()}
	>
		<form
			class="space-y-4"
			onsubmit={(event) =>
				crud.submit(
					event,
					() => 'customers.created',
					() => 'customers.updated'
				)}
			novalidate
		>
			<div class="grid gap-4 sm:grid-cols-2">
				<TextField
					label={i18n.t('customers.form.firstName')}
					bind:value={crud.form.first_name}
					error={crud.fieldErrors.first_name}
					autocomplete="given-name"
					maxlength={FIELD_LIMITS.name}
					required
				/>
				<TextField
					label={i18n.t('customers.form.lastName')}
					bind:value={crud.form.last_name}
					error={crud.fieldErrors.last_name}
					autocomplete="family-name"
					maxlength={FIELD_LIMITS.name}
					required
				/>
			</div>

			<TextField
				label={i18n.t('customers.form.email')}
				type="email"
				placeholder="name@domain.tld"
				bind:value={crud.form.email}
				error={crud.fieldErrors.email}
				autocomplete="email"
				required
			/>

			<TextField
				label={i18n.t('customers.form.phone')}
				type="tel"
				placeholder="+90 555 010 20 30"
				bind:value={crud.form.phone}
				error={crud.fieldErrors.phone}
				autocomplete="tel"
				required
			/>

			<TextField
				label={i18n.t('customers.form.address')}
				placeholder="Kadıköy, İstanbul"
				bind:value={crud.form.address}
				error={crud.fieldErrors.address}
				autocomplete="street-address"
				maxlength={FIELD_LIMITS.address}
				required
			/>

			<div class="flex justify-end gap-2 pt-2">
				<button
					type="button"
					class="btn btn-secondary"
					onclick={() => crud.closeModal()}
					disabled={crud.saving}
				>
					{i18n.t('common.cancel')}
				</button>
				<button type="submit" class="btn btn-primary" disabled={crud.saving}>
					{#if crud.saving}
						<Icon name="refresh" class="size-4 animate-spin" />
						{i18n.t('common.saving')}
					{:else}
						<Icon name="check" class="size-4" />
						{crud.editing ? i18n.t('common.save') : i18n.t('common.create')}
					{/if}
				</button>
			</div>
		</form>
	</Modal>

	<ConfirmDelete
		open={crud.deleteTarget !== null}
		title={i18n.t('customers.deleteTitle')}
		message={i18n.t('customers.deleteMessage', {
			name: `${crud.deleteTarget?.first_name ?? ''} ${crud.deleteTarget?.last_name ?? ''}`.trim(),
			orders: crud.deleteTarget?.order_count ?? 0
		})}
		busy={crud.deleting}
		onclose={() => (crud.deleteTarget = null)}
		onconfirm={() => crud.confirmDelete()}
	/>

	<BulkBar count={crud.selected.length} onclear={() => (crud.selected = [])}>
		<button
			type="button"
			class="bulk-btn bulk-btn-danger"
			disabled={crud.bulkBusy}
			onclick={() => (crud.bulkDeleteOpen = true)}
		>
			{#if crud.bulkBusy}
				<Icon name="refresh" class="size-3.5 animate-spin" />
			{:else}
				<Icon name="trash" class="size-3.5" />
			{/if}
			{i18n.t('bulk.delete')}
		</button>
	</BulkBar>

	<ConfirmDelete
		open={crud.bulkDeleteOpen}
		title={i18n.t('bulk.deleteTitle')}
		message={i18n.t('bulk.deleteMessage', { count: crud.selected.length })}
		busy={crud.bulkBusy}
		onclose={() => (crud.bulkDeleteOpen = false)}
		onconfirm={() => crud.confirmBulkDelete()}
	/>
</div>
