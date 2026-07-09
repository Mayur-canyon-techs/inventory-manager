use std::collections::HashMap;
use std::time::SystemTime;

use tracing::{error, info, warn};

use crate::errors::AppError;
use crate::models::order::{LineItem, Order, OrderStatus};
use crate::models::product::Product;
use crate::models::report::SalesReport;
use crate::util;

pub struct OrderService {
    pub orders: HashMap<String, Order>,
}

impl OrderService {
    pub fn new() -> Self {
        Self { orders: HashMap::new() }
    }

    pub fn create_order(
        &mut self,
        customer_id: impl Into<String>,
        warehouse_id: impl Into<String>,
    ) -> String {
        let id = util::next_id("ORD");
        let order = Order::new(id.clone(), customer_id, warehouse_id);
        info!(order_id = %id, customer = %order.customer_id, warehouse = %order.warehouse_id, "order created");
        self.orders.insert(id.clone(), order);
        id
    }

    pub fn get(&self, order_id: &str) -> Result<&Order, AppError> {
        self.orders.get(order_id)
            .ok_or_else(|| AppError::OrderNotFound { id: order_id.to_string() })
    }

    pub fn get_mut(&mut self, order_id: &str) -> Result<&mut Order, AppError> {
        self.orders.get_mut(order_id)
            .ok_or_else(|| AppError::OrderNotFound { id: order_id.to_string() })
    }

    pub fn add_line_item(&mut self, order_id: &str, item: LineItem) -> Result<(), AppError> {
        if item.quantity == 0 {
            return Err(AppError::InvalidQuantity("quantity must be > 0".to_string()));
        }
        let order = self.get_mut(order_id)?;

        if order.status != OrderStatus::Draft {
            return Err(AppError::InvalidStatusTransition {
                from: order.status.to_string(),
                to: "add item".to_string(),
            });
        }

        // Merge into existing line if same SKU
        if let Some(existing) = order.items.iter_mut().find(|i| i.sku == item.sku) {
            existing.quantity += item.quantity;
        } else {
            order.items.push(item);
        }
        order.updated_at = SystemTime::now();
        Ok(())
    }

    pub fn remove_line_item(&mut self, order_id: &str, sku: &str) -> Result<(), AppError> {
        let order = self.get_mut(order_id)?;
        if order.status != OrderStatus::Draft {
            return Err(AppError::InvalidStatusTransition {
                from: order.status.to_string(),
                to: "remove item".to_string(),
            });
        }
        let before = order.items.len();
        order.items.retain(|i| i.sku != sku);
        if order.items.len() == before {
            return Err(AppError::ProductNotFound { sku: sku.to_string() });
        }
        order.updated_at = SystemTime::now();
        Ok(())
    }

    pub fn apply_promo(&mut self, order_id: &str, code: impl Into<String>, pct: f64) -> Result<(), AppError> {
        let order = self.get_mut(order_id)?;
        order.promo_code = Some(code.into());
        order.promo_discount_pct = pct;
        order.updated_at = SystemTime::now();
        Ok(())
    }

    pub fn transition(&mut self, order_id: &str, next: OrderStatus) -> Result<(), AppError> {
        let order = self.get_mut(order_id)?;
        if !order.status.can_transition_to(&next) {
            return Err(AppError::InvalidStatusTransition {
                from: order.status.to_string(),
                to: next.to_string(),
            });
        }
        info!(order_id = %order_id, from = %order.status, to = %next, "order status transition");
        order.status = next;
        order.updated_at = SystemTime::now();
        Ok(())
    }

    /// Marks `qty` units of `sku` as fulfilled. Returns true when the order is
    /// fully fulfilled and automatically advances its status to Fulfilled.
    pub fn fulfill_item(&mut self, order_id: &str, sku: &str, qty: u32) -> Result<bool, AppError> {
        let order = self.get_mut(order_id)?;

        if order.status.is_terminal() {
            return Err(AppError::InvalidStatusTransition {
                from: order.status.to_string(),
                to: "fulfill".to_string(),
            });
        }

        let item = order.items.iter_mut()
            .find(|i| i.sku == sku)
            .ok_or_else(|| AppError::ProductNotFound { sku: sku.to_string() })?;

        let can_fulfill = item.unfulfilled_qty().min(qty);
        if can_fulfill < qty {
            warn!(order_id = %order_id, sku = %sku, requested = %qty, capped_at = %can_fulfill,
                  "fulfill qty capped at unfulfilled amount");
        }
        item.fulfilled_qty += can_fulfill;

        let fully_done = order.is_fully_fulfilled();
        order.status = if fully_done {
            OrderStatus::Fulfilled
        } else {
            OrderStatus::PartiallyFulfilled
        };
        order.updated_at = SystemTime::now();

        if fully_done {
            info!(order_id = %order_id, "order fully fulfilled");
        }
        Ok(fully_done)
    }

    pub fn cancel_order(&mut self, order_id: &str, reason: &str) -> Result<(), AppError> {
        let order = self.get_mut(order_id)?;
        match order.status {
            OrderStatus::Cancelled => return Err(AppError::AlreadyCancelled),
            OrderStatus::Fulfilled => return Err(AppError::OrderAlreadyFulfilled),
            OrderStatus::Refunded  => return Err(AppError::InvalidStatusTransition {
                from: "Refunded".to_string(),
                to: "Cancelled".to_string(),
            }),
            _ => {}
        }
        warn!(order_id = %order_id, reason = %reason, "order cancelled");
        order.status = OrderStatus::Cancelled;
        order.notes = format!("Cancelled: {}", reason);
        order.updated_at = SystemTime::now();
        Ok(())
    }

    pub fn refund_order(&mut self, order_id: &str) -> Result<(), AppError> {
        self.transition(order_id, OrderStatus::Refunded)
    }

    // ── analytics ────────────────────────────────────────────────────────────

    pub fn generate_sales_report(
        &self,
        label: impl Into<String>,
        products: &HashMap<String, Product>,
    ) -> SalesReport {
        let label = label.into();
        let mut total_orders = 0u32;
        let mut fulfilled_orders = 0u32;
        let mut cancelled_orders = 0u32;
        let mut gross_revenue = 0.0f64;
        let mut total_discounts = 0.0f64;
        let mut total_tax = 0.0f64;
        let mut sku_units: HashMap<String, u32> = HashMap::new();
        let mut category_revenue: HashMap<String, f64> = HashMap::new();

        for order in self.orders.values() {
            total_orders += 1;
            match order.status {
                OrderStatus::Cancelled => { cancelled_orders += 1; continue; }
                OrderStatus::Fulfilled | OrderStatus::Refunded => fulfilled_orders += 1,
                _ => {}
            }

            for item in &order.items {
                let gross = item.unit_price * item.quantity as f64;
                let disc  = gross * item.discount_pct;
                gross_revenue += gross;
                total_discounts += disc;
                *sku_units.entry(item.sku.clone()).or_insert(0) += item.fulfilled_qty;

                if let Some(product) = products.get(&item.sku) {
                    *category_revenue.entry(product.category.to_string()).or_insert(0.0) += gross - disc;
                } else {
                    error!(sku = %item.sku, "product not found in sales report");
                }
            }
            total_tax += order.tax_amount();
        }

        let net_revenue = gross_revenue - total_discounts;
        let mut top_products: Vec<(String, u32)> = sku_units.into_iter().collect();
        top_products.sort_by(|a, b| b.1.cmp(&a.1));
        top_products.truncate(10);

        let countable = (total_orders - cancelled_orders) as f64;
        SalesReport {
            period_label: label,
            total_orders,
            fulfilled_orders,
            cancelled_orders,
            gross_revenue,
            total_discounts,
            net_revenue,
            total_tax,
            revenue_by_category: category_revenue,
            top_products,
            avg_order_value: if total_orders > 0 { net_revenue / total_orders as f64 } else { 0.0 },
        }
    }

    /// Orders still in Pending/Processing that are older than `days`.
    pub fn overdue_orders(&self, days: i64) -> Vec<&Order> {
        let cutoff = SystemTime::now() - util::days(days.unsigned_abs());
        self.orders.values()
            .filter(|o| {
                matches!(o.status, OrderStatus::Pending | OrderStatus::Processing)
                    && o.created_at < cutoff
            })
            .collect()
    }

    pub fn orders_by_customer(&self, customer_id: &str) -> Vec<&Order> {
        self.orders.values()
            .filter(|o| o.customer_id == customer_id)
            .collect()
    }

    pub fn orders_by_status(&self, status: &OrderStatus) -> Vec<&Order> {
        self.orders.values()
            .filter(|o| &o.status == status)
            .collect()
    }
}
