use std::collections::{HashMap, HashSet};
use std::time::SystemTime;

use tracing::{info, warn};

use crate::errors::AppError;
use crate::models::{
    product::Product,
    report::{InventoryReport, LowStockAlert},
    warehouse::{MovementKind, StockEntry, StockMovement, Warehouse},
};
use crate::util;

pub struct InventoryService {
    pub products: HashMap<String, Product>,
    pub warehouses: HashMap<String, Warehouse>,
    pub movements: Vec<StockMovement>,
}

impl InventoryService {
    pub fn new() -> Self {
        Self {
            products: HashMap::new(),
            warehouses: HashMap::new(),
            movements: Vec::new(),
        }
    }

    // ── product catalogue ────────────────────────────────────────────────────

    pub fn register_product(&mut self, product: Product) -> Result<(), AppError> {
        if self.products.contains_key(&product.sku) {
            return Err(AppError::DuplicateSku(product.sku.clone()));
        }
        info!(sku = %product.sku, name = %product.name, category = %product.category, "product registered");
        self.products.insert(product.sku.clone(), product);
        Ok(())
    }

    pub fn discontinue_product(&mut self, sku: &str) -> Result<(), AppError> {
        let p = self.products.get_mut(sku)
            .ok_or_else(|| AppError::ProductNotFound { sku: sku.to_string() })?;
        p.discontinued = true;
        warn!(sku = %sku, "product discontinued");
        Ok(())
    }

    // ── warehouse management ─────────────────────────────────────────────────

    pub fn register_warehouse(&mut self, warehouse: Warehouse) -> Result<(), AppError> {
        info!(id = %warehouse.id, name = %warehouse.name, location = %warehouse.location, "warehouse registered");
        self.warehouses.insert(warehouse.id.clone(), warehouse);
        Ok(())
    }

    // ── stock operations ─────────────────────────────────────────────────────

    pub fn receive_stock(
        &mut self,
        warehouse_id: &str,
        sku: &str,
        qty: u32,
        reference: impl Into<String>,
    ) -> Result<(), AppError> {
        let reference = reference.into();

        if !self.products.contains_key(sku) {
            return Err(AppError::ProductNotFound { sku: sku.to_string() });
        }

        let warehouse = self.warehouses.get_mut(warehouse_id)
            .ok_or_else(|| AppError::WarehouseNotFound { id: warehouse_id.to_string() })?;

        if warehouse.total_units() + qty > warehouse.capacity {
            return Err(AppError::CapacityExceeded);
        }

        let prefix = &sku[..sku.len().min(4)];
        let entry = warehouse.stock.entry(sku.to_string()).or_insert(StockEntry {
            qty: 0,
            reserved_qty: 0,
            bin_location: format!("BIN-{}", prefix),
        });
        entry.qty += qty;

        self.movements.push(StockMovement {
            id: util::next_id("MOV"),
            warehouse_id: warehouse_id.to_string(),
            sku: sku.to_string(),
            kind: MovementKind::Receive,
            qty_delta: qty as i32,
            reference,
            recorded_at: SystemTime::now(),
        });

        info!(warehouse = %warehouse_id, sku = %sku, qty = %qty, "stock received");
        Ok(())
    }

    pub fn reserve_stock(
        &mut self,
        warehouse_id: &str,
        sku: &str,
        qty: u32,
    ) -> Result<(), AppError> {
        let warehouse = self.warehouses.get_mut(warehouse_id)
            .ok_or_else(|| AppError::WarehouseNotFound { id: warehouse_id.to_string() })?;

        let entry = warehouse.stock.get_mut(sku)
            .ok_or_else(|| AppError::InsufficientStock { sku: sku.to_string(), needed: qty, available: 0 })?;

        if entry.available() < qty {
            return Err(AppError::InsufficientStock {
                sku: sku.to_string(),
                needed: qty,
                available: entry.available(),
            });
        }

        entry.reserved_qty += qty;
        info!(warehouse = %warehouse_id, sku = %sku, qty = %qty, "stock reserved");
        Ok(())
    }

    pub fn release_reservation(
        &mut self,
        warehouse_id: &str,
        sku: &str,
        qty: u32,
    ) -> Result<(), AppError> {
        let warehouse = self.warehouses.get_mut(warehouse_id)
            .ok_or_else(|| AppError::WarehouseNotFound { id: warehouse_id.to_string() })?;

        if let Some(entry) = warehouse.stock.get_mut(sku) {
            entry.reserved_qty = entry.reserved_qty.saturating_sub(qty);
        }
        Ok(())
    }

    pub fn dispatch_stock(
        &mut self,
        warehouse_id: &str,
        sku: &str,
        qty: u32,
        reference: impl Into<String>,
    ) -> Result<(), AppError> {
        let reference = reference.into();

        let warehouse = self.warehouses.get_mut(warehouse_id)
            .ok_or_else(|| AppError::WarehouseNotFound { id: warehouse_id.to_string() })?;

        let entry = warehouse.stock.get_mut(sku)
            .ok_or_else(|| AppError::InsufficientStock { sku: sku.to_string(), needed: qty, available: 0 })?;

        if entry.qty < qty {
            return Err(AppError::InsufficientStock {
                sku: sku.to_string(),
                needed: qty,
                available: entry.qty,
            });
        }

        entry.qty -= qty;
        entry.reserved_qty = entry.reserved_qty.saturating_sub(qty);

        self.movements.push(StockMovement {
            id: util::next_id("MOV"),
            warehouse_id: warehouse_id.to_string(),
            sku: sku.to_string(),
            kind: MovementKind::Dispatch,
            qty_delta: -(qty as i32),
            reference,
            recorded_at: SystemTime::now(),
        });

        info!(warehouse = %warehouse_id, sku = %sku, qty = %qty, "stock dispatched");
        Ok(())
    }

    pub fn adjust_stock(
        &mut self,
        warehouse_id: &str,
        sku: &str,
        delta: i32,
        reason: impl Into<String>,
    ) -> Result<(), AppError> {
        let reason = reason.into();
        let warehouse = self.warehouses.get_mut(warehouse_id)
            .ok_or_else(|| AppError::WarehouseNotFound { id: warehouse_id.to_string() })?;

        let entry = warehouse.stock.get_mut(sku)
            .ok_or_else(|| AppError::ProductNotFound { sku: sku.to_string() })?;

        let new_qty = entry.qty as i32 + delta;
        if new_qty < 0 {
            return Err(AppError::InsufficientStock {
                sku: sku.to_string(),
                needed: delta.unsigned_abs(),
                available: entry.qty,
            });
        }
        entry.qty = new_qty as u32;

        self.movements.push(StockMovement {
            id: util::next_id("MOV"),
            warehouse_id: warehouse_id.to_string(),
            sku: sku.to_string(),
            kind: MovementKind::Adjustment,
            qty_delta: delta,
            reference: reason.clone(),
            recorded_at: SystemTime::now(),
        });

        warn!(warehouse = %warehouse_id, sku = %sku, delta = %delta, reason = %reason, "stock adjustment applied");
        Ok(())
    }

    pub fn transfer_stock(
        &mut self,
        from_id: &str,
        to_id: &str,
        sku: &str,
        qty: u32,
    ) -> Result<(), AppError> {
        // Validate source availability
        {
            let src = self.warehouses.get(from_id)
                .ok_or_else(|| AppError::WarehouseNotFound { id: from_id.to_string() })?;
            let avail = src.available_for(sku);
            if avail < qty {
                return Err(AppError::InsufficientStock { sku: sku.to_string(), needed: qty, available: avail });
            }
        }
        // Validate destination capacity
        {
            let dst = self.warehouses.get(to_id)
                .ok_or_else(|| AppError::WarehouseNotFound { id: to_id.to_string() })?;
            if dst.total_units() + qty > dst.capacity {
                return Err(AppError::CapacityExceeded);
            }
        }

        // Deduct from source (sequential borrows satisfy the borrow checker)
        {
            let src = self.warehouses.get_mut(from_id).unwrap();
            let e = src.stock.get_mut(sku).unwrap();
            e.qty -= qty;
            e.reserved_qty = e.reserved_qty.saturating_sub(qty);
        }
        // Credit to destination
        {
            let prefix = &sku[..sku.len().min(4)];
            let dst = self.warehouses.get_mut(to_id).unwrap();
            let e = dst.stock.entry(sku.to_string()).or_insert(StockEntry {
                qty: 0,
                reserved_qty: 0,
                bin_location: format!("BIN-{}", prefix),
            });
            e.qty += qty;
        }

        let ref_str = format!("XFER-{}->{}", from_id, to_id);
        let now = SystemTime::now();
        for (wh, delta) in [(from_id, -(qty as i32)), (to_id, qty as i32)] {
            self.movements.push(StockMovement {
                id: util::next_id("MOV"),
                warehouse_id: wh.to_string(),
                sku: sku.to_string(),
                kind: MovementKind::Transfer,
                qty_delta: delta,
                reference: ref_str.clone(),
                recorded_at: now,
            });
        }

        info!(from = %from_id, to = %to_id, sku = %sku, qty = %qty, "stock transferred");
        Ok(())
    }

    // ── reporting ────────────────────────────────────────────────────────────

    pub fn generate_inventory_report(&self, warehouse_id: &str) -> Result<InventoryReport, AppError> {
        let warehouse = self.warehouses.get(warehouse_id)
            .ok_or_else(|| AppError::WarehouseNotFound { id: warehouse_id.to_string() })?;

        let mut low_stock_alerts = Vec::new();
        for (sku, entry) in &warehouse.stock {
            if let Some(product) = self.products.get(sku) {
                if entry.qty <= product.low_stock_threshold {
                    low_stock_alerts.push(LowStockAlert {
                        sku: sku.clone(),
                        product_name: product.name.clone(),
                        current_qty: entry.qty,
                        threshold: product.low_stock_threshold,
                        warehouse_id: warehouse_id.to_string(),
                    });
                }
            }
        }

        let cutoff = SystemTime::now() - util::days(90);
        let recently_moved: HashSet<&str> = self.movements.iter()
            .filter(|m| m.warehouse_id == warehouse_id && m.recorded_at > cutoff)
            .map(|m| m.sku.as_str())
            .collect();

        let dead_stock_skus = warehouse.stock.keys()
            .filter(|sku| !recently_moved.contains(sku.as_str()))
            .cloned()
            .collect();

        if !low_stock_alerts.is_empty() {
            warn!(count = low_stock_alerts.len(), warehouse = %warehouse_id, "low-stock alerts");
        }

        Ok(InventoryReport {
            warehouse_id: warehouse_id.to_string(),
            total_skus: warehouse.stock.len() as u32,
            total_units: warehouse.total_units(),
            low_stock_alerts,
            dead_stock_skus,
            utilization_pct: warehouse.utilization_pct(),
        })
    }

    pub fn total_network_stock(&self, sku: &str) -> u32 {
        self.warehouses.values().map(|w| w.stock_for(sku)).sum()
    }
}
