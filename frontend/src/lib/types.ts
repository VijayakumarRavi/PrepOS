export type UserRole = 'customer' | 'kitchen_staff' | 'admin';

export interface SelectedDeliveryLocation {
	mapAddress: string;
	addressDetails: string;
	label: string;
	lat: number;
	lng: number;
	receiverName: string;
	receiverPhone: string;
}

export interface UserProfile {
	id: string;
	email: string;
	full_name: string;
	phone: string;
	default_address: string;
	address_label: string;
	address_details: string;
	default_lat: number | null;
	default_lng: number | null;
	delivery_notes: string;
	role: UserRole;
	email_verified: boolean;
	has_password: boolean;
	totp_enabled: boolean;
	avatar_url: string | null;
	avatar_storage_backend: 'cloudflare_r2' | 'local_fallback';
	created_at: string;
}

export interface OAuthProvider {
	id: string;
	name: string;
	start_url: string;
}

export interface KitchenInfo {
	name: string;
	is_accepting_orders: boolean;
	default_prep_minutes: number;
	packaging_fee_cents: number;
	delivery_fee_cents: number;
	tax_rate_bps: number;
}

export interface MenuCategory {
	id: string;
	name: string;
	slug: string;
	sort_order: number;
}

export interface RecipeIngredient {
	ingredient_id: string;
	ingredient_name: string;
	storage_unit: string;
	quantity_required: number;
	is_essential: boolean;
	current_stock: number;
	is_available: boolean;
}

export interface MenuVariant {
	nutrition?: number[] | null;
	ingredients?: string[];
	id: string;
	menu_item_id: string;
	name: string;
	price_direct_cents: number;
	price_aggregator_cents: number;
	calculated_cogs_cents?: number;
	is_default: boolean;
	recipe?: RecipeIngredient[];
}

export interface MenuAddon {
	nutrition?: number[] | null;
	group_name?: string | null;
	id: string;
	menu_item_id: string;
	name: string;
	price_cents: number;
	ingredient_id: string | null;
	quantity_required: number;
	calculated_cogs_cents?: number;
	is_available: boolean;
}

export interface MenuItem {
	id: string;
	category_id: string;
	category_name: string;
	category_slug: string;
	name: string;
	description: string;
	image_url: string | null;
	dietary_tags: string[];
	prep_time_minutes: number;
	is_veg: boolean;
	is_active: boolean;
	is_available: boolean;
	unavailable_reason: string | null;
	variants: MenuVariant[];
	add_ons: MenuAddon[];
}

export interface OrderAddonSnapshot {
	addon_id: string;
	name: string;
	price_cents: number;
	cogs_cents: number;
}

export interface OrderItem {
	id: string;
	menu_item_id: string | null;
	variant_id: string | null;
	item_name: string;
	variant_name: string;
	quantity: number;
	unit_price_cents: number;
	add_ons: OrderAddonSnapshot[];
	line_total_cents: number;
	line_cogs_cents?: number;
}

export interface OrderStatusEvent {
	id: string;
	order_id: string;
	status: string;
	title: string;
	description: string;
	created_at: string;
}

export type OrderStatus =
	| 'pending'
	| 'accepted'
	| 'preparing'
	| 'ready'
	| 'out_for_delivery'
	| 'delivered'
	| 'cancelled';

export interface Order {
	id: string;
	order_number: string;
	customer_id: string | null;
	customer_name: string;
	customer_email: string;
	customer_phone: string;
	fulfillment_type: 'delivery' | 'pickup';
	delivery_address: string;
	address_details: string;
	delivery_lat: number | null;
	delivery_lng: number | null;
	kitchen_notes: string;
	channel: string;
	status: OrderStatus;
	payment_method: string;
	payment_status: string;
	subtotal_cents: number;
	discount_cents: number;
	packaging_fee_cents: number;
	delivery_fee_cents: number;
	tax_cents: number;
	total_cents: number;
	platform_commission_pct?: number;
	platform_commission_cents?: number;
	net_payout_cents?: number;
	total_cogs_cents?: number;
	net_profit_cents?: number;
	estimated_prep_minutes: number;
	cancellation_reason: string | null;
	accepted_at: string | null;
	preparing_at: string | null;
	ready_at: string | null;
	dispatched_at: string | null;
	delivered_at: string | null;
	cancelled_at: string | null;
	created_at: string;
	updated_at: string;
	items: OrderItem[];
	timeline: OrderStatusEvent[];
}

export interface Ingredient {
	track_stock?: boolean;
	price_source?: string;
	id: string;
	name: string;
	category: string;
	item_type: 'ingredient' | 'packaging';
	purchase_unit: string;
	storage_unit: string;
	purchase_cost_cents: number;
	purchase_to_storage_ratio: number;
	storage_cost_per_unit_cents: number;
	current_stock: number;
	low_stock_threshold: number;
	is_available: boolean;
	created_at: string;
	updated_at: string;
}

export interface InventoryTransaction {
	id: string;
	ingredient_id: string;
	ingredient_name: string;
	transaction_type: string;
	quantity_delta: number;
	unit: string;
	cost_impact_cents: number;
	notes: string;
	created_at: string;
}

export interface KdsBatchItem {
	item_name: string;
	variant_name: string;
	total_quantity: number;
	order_count: number;
}

export interface KitchenSettings {
	id: number;
	kitchen_name: string;
	is_accepting_orders: boolean;
	default_prep_minutes: number;
	packaging_fee_cents: number;
	delivery_fee_cents: number;
	tax_rate_bps: number;
	updated_at: string;
}

export interface SalesAnalyticsReport {
	cogs_pct: number | null;
	food_sales_cents: number;
	expense_groups: {category:string; amount:number; bills:number}[];
	total_orders: number;
	active_orders: number;
	cancelled_orders: number;
	gross_sales_cents: number;
	net_payout_cents: number;
	total_cogs_cents: number;
	total_expenses_cents: number;
	gross_profit_cents: number;
	true_net_profit_cents: number;
	net_margin_pct: number;
	average_order_value_cents: number;
	by_channel: Array<{
		channel: string;
		orders_count: number;
		gross_sales_cents: number;
		net_payout_cents: number;
		cogs_cents: number;
		net_profit_cents: number;
	}>;
	daily_series: Array<{
		date: string;
		orders_count: number;
		revenue_cents: number;
		cogs_cents: number;
		profit_cents: number;
	}>;
	top_dishes: Array<{
		item_name: string;
		quantity_sold: number;
		revenue_cents: number;
		cogs_cents: number;
		profit_cents: number;
	}>;
}

export interface Expense {
	id: string;
	expense_date: string;
	category: string;
	title: string;
	amount_cents: number;
	vendor: string;
	notes: string;
	created_at: string;
}

export interface SavedAddress {
	id: string;
	user_id: string;
	label: string;
	map_address: string;
	address_details: string;
	lat: number | null;
	lng: number | null;
	receiver_name: string;
	receiver_phone: string;
	is_default: boolean;
	created_at: string;
}

export interface Review {
	id: string;
	user_id: string;
	author_name: string;
	author_avatar_url: string | null;
	order_id: string | null;
	order_number: string | null;
	menu_item_id: string | null;
	dish_name: string | null;
	verified_purchase: boolean;
	rating: number;
	title: string;
	comment: string;
	image_urls: string[];
	moderation_status: 'approved' | 'flagged_nsfw' | 'rejected';
	moderation_reason: string | null;
	report_count: number;
	is_featured: boolean;
	owner_reply: string | null;
	owner_replied_at: string | null;
	created_at: string;
}

export interface PublicReviewsResponse {
	average_rating: number;
	total_reviews: number;
	reviews: Review[];
}
