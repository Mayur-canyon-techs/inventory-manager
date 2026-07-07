pub struct AppConfig {
    pub default_tax_rate: f64,
    pub default_shipping_cost: f64,
    pub overdue_order_threshold_days: i64,
    pub log_dir: String,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            default_tax_rate: 0.08,
            default_shipping_cost: 9.99,
            overdue_order_threshold_days: 7,
            log_dir: "logs".to_string(),
        }
    }
}
