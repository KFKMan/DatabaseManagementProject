export type ToastKind = 'success' | 'error' | 'info';

export interface Toast {
	id: number;
	kind: ToastKind;
	message: string;
}

class ToastStore {
	items = $state<Toast[]>([]);
	#next = 1;

	push(kind: ToastKind, message: string): number {
		const id = this.#next++;
		this.items = [...this.items, { id, kind, message }];
		setTimeout(() => this.dismiss(id), 5000);
		return id;
	}

	success(message: string): void {
		this.push('success', message);
	}

	error(message: string): void {
		this.push('error', message);
	}

	info(message: string): void {
		this.push('info', message);
	}

	dismiss(id: number): void {
		this.items = this.items.filter((toast) => toast.id !== id);
	}
}

export const toasts = new ToastStore();
