use std::collections::HashMap;

#[derive(Debug, Clone)]
pub struct SalesReport {
    pub period_label: String,
    pub total_orders: u32,
    pub fulfilled_orders: u32,
    pub cancelled_orders: u32,
    pub gross_revenue: f64,
    pub total_discounts: f64,
    pub net_revenue: f64,
    pub total_tax: f64,
    pub revenue_by_category: HashMap<String, f64>,
    /// Top 10 SKUs by units sold, sorted descending.
    pub top_products: Vec<(String, u32)>,
    pub avg_order_value: f64,
}

#[derive(Debug, Clone)]
pub struct InventoryReport {
    pub warehouse_id: String,
    pub total_skus: u32,
    pub total_units: u32,
    pub low_stock_alerts: Vec<LowStockAlert>,
    /// SKUs present in the warehouse but with no movement in the last 90 days.
    pub dead_stock_skus: Vec<String>,
    pub utilization_pct: f64,
}

#[derive(Debug, Clone)]
pub struct LowStockAlert {
    pub sku: String,
    pub product_name: String,
    pub current_qty: u32,
    pub threshold: u32,
    pub warehouse_id: String,
}

#[derive(Debug, Clone)]
pub struct CustomerReport {
    pub total_customers: u32,
    pub tier_breakdown: HashMap<String, u32>,
    pub top_customers_by_spend: Vec<(String, f64)>,
    pub avg_lifetime_value: f64,
}
