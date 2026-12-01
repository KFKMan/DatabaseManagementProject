import { describe, expect, it } from 'vitest';
import {
	validateBarcode,
	validateCustomerForm,
	validateEmail,
	validateName,
	validateOrderForm,
	validatePhone,
	validatePrice,
	validateProductForm,
	validateQuantity,
	validateStock
} from './validation';

describe('validateName', () => {
	it('rejects a name typed as digits only (the assignment example)', () => {
		expect(validateName('12345')).toBe('validation.nameDigits');
	});

	it('accepts real product names that contain digits', () => {
		expect(validateName('Milk 1L')).toBeNull();
		expect(validateName('USB-C Cable 2m')).toBeNull();
		expect(validateName('Cheddar 200g')).toBeNull();
	});

	it('accepts Unicode names and trims them', () => {
		expect(validateName('  Ayşe Yılmaz  ')).toBeNull();
	});

	it('rejects empty values, leading digits and bad characters', () => {
		expect(validateName('   ')).toBe('validation.required');
		expect(validateName('1st Choice')).toBe('validation.nameInvalid');
		expect(validateName('Milk<script>')).toBe('validation.nameInvalid');
	});
});

describe('field rules', () => {
	it('validates e-mail addresses', () => {
		expect(validateEmail('ayse.yilmaz@example.com')).toBeNull();
		expect(validateEmail('not-an-email')).toBe('validation.emailInvalid');
		expect(validateEmail('')).toBe('validation.required');
	});

	it('validates phone numbers', () => {
		expect(validatePhone('+90 505 111 22 33')).toBeNull();
		expect(validatePhone('123')).toBe('validation.phoneInvalid');
		expect(validatePhone('abc 12345')).toBe('validation.phoneInvalid');
	});

	it('requires 6–32 digit barcodes', () => {
		expect(validateBarcode('8690000000018')).toBeNull();
		expect(validateBarcode('12345')).toBe('validation.barcodeInvalid');
		expect(validateBarcode('86900ABC')).toBe('validation.barcodeInvalid');
	});

	it('rejects zero, negative and malformed prices', () => {
		expect(validatePrice('24.99')).toBeNull();
		expect(validatePrice('0')).toBe('validation.pricePositive');
		expect(validatePrice('-5')).toBe('validation.priceInvalid');
		expect(validatePrice('1.999')).toBe('validation.priceInvalid');
	});

	it('accepts non-negative whole stock counts', () => {
		expect(validateStock('0')).toBeNull();
		expect(validateStock('120')).toBeNull();
		expect(validateStock('-1')).toBe('validation.stockInvalid');
		expect(validateStock('1.5')).toBe('validation.stockInvalid');
	});

	it('requires order quantities between 1 and 10 000', () => {
		expect(validateQuantity('1')).toBeNull();
		expect(validateQuantity('0')).toBe('validation.quantityInvalid');
		expect(validateQuantity('10001')).toBe('validation.quantityTooLarge');
		// The digit hint must name the quantity box, not the stock box.
		expect(validateQuantity('two')).toBe('validation.wholeNumber');
	});
});

describe('whole-form validation', () => {
	it('collects every invalid product field', () => {
		const errors = validateProductForm({
			name: '12345',
			barcode: 'x',
			price: '0',
			stock: '-2',
			category_id: null,
			supplier_id: null
		});
		expect(Object.keys(errors).sort()).toEqual([
			'barcode',
			'category_id',
			'name',
			'price',
			'stock',
			'supplier_id'
		]);
	});

	it('passes a valid customer form', () => {
		expect(
			validateCustomerForm({
				first_name: 'Ayşe',
				last_name: 'Yılmaz',
				email: 'ayse@example.com',
				phone: '+90 505 111 22 33',
				address: 'Kadıköy, İstanbul'
			})
		).toEqual({});
	});

	it('requires a customer and at least one complete order line', () => {
		const errors = validateOrderForm({
			customer_id: null,
			items: [{ product_id: null, quantity: '1' }]
		});
		expect(errors.customer_id).toBe('validation.selectRequired');
		expect(errors['items.0.product_id']).toBe('validation.selectRequired');
	});
});
