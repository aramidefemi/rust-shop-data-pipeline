use crate::models::{date_key_to_naive, LineItem, naive_date_to_key};
use ahash::AHashMap;
use chrono::{Duration, Utc};
use rayon::prelude::*;
use serde::Serialize;
use std::collections::HashMap;

#[derive(Debug, Serialize)]
pub struct Summary {
    pub total_orders: usize,
    pub total_line_items: usize,
    pub gross_revenue_cents: i64,
    pub aov_cents: i64,
    pub unique_customers: usize,
    pub repeat_customer_rate: f64,
    pub parse_time_ms: u64,
    pub compute_time_ms: u64,
    pub total_time_ms: u64,
    pub rows_per_second: f64,
    pub memory_estimate: MemoryEstimate,
}

#[derive(Debug, Serialize)]
pub struct MemoryEstimate {
    pub unique_orders: usize,
    pub unique_customers: usize,
    pub unique_products: usize,
    pub estimated_bytes: usize,
}

#[derive(Debug, Serialize, Clone)]
pub struct DayData {
    pub day: String, // YYYY-MM-DD
    pub revenue_cents: i64,
    pub orders: usize,
    pub ma7_cents: f64, // 7-day moving average
}

#[derive(Debug, Serialize)]
pub struct ProductRanking {
    pub name: String,
    pub revenue_cents: i64,
    pub quantity: u32,
    pub velocity_per_day: f64,
}

#[derive(Debug, Serialize)]
pub struct CustomerSegment {
    pub segment: String,
    pub count: usize,
}

#[derive(Debug, Serialize)]
pub struct TopCustomer {
    pub customer_key: String,
    pub orders: usize,
    pub total_spent_cents: i64,
    pub recency_days: i32,
}

#[derive(Debug, Serialize)]
pub struct Anomaly {
    pub order_key: String,
    pub reason: String,
    pub value: String,
}

#[derive(Debug, Serialize)]
pub struct AnomalyReport {
    pub suspicious_orders: Vec<Anomaly>,
    pub data_health: DataHealth,
}

#[derive(Debug, Serialize)]
pub struct DataHealth {
    pub missing_emails_pct: f64,
    pub negative_values_pct: f64,
    pub currency_failures_pct: f64,
    pub duplicate_rows_estimate: usize,
}

pub struct AnalyticsEngine {
    items: Vec<LineItem>,
    days_filter: u32,
}

impl AnalyticsEngine {
    pub fn new(items: Vec<LineItem>, days_filter: u32) -> Self {
        Self { items, days_filter }
    }

    pub fn compute_all(&self, parse_time_ms: u64) -> (Summary, Vec<DayData>, Vec<ProductRanking>, Vec<ProductRanking>, Vec<CustomerSegment>, Vec<TopCustomer>, AnomalyReport) {
        let compute_start = std::time::Instant::now();

        // Filter by days if specified
        let items = if self.days_filter > 0 {
            let cutoff_date = Utc::now().date_naive() - Duration::days(self.days_filter as i64);
            let cutoff_key = naive_date_to_key(cutoff_date);
            self.items.iter()
                .filter(|item| item.date_key() >= cutoff_key)
                .cloned()
                .collect()
        } else {
            self.items.clone()
        };

        // Compute basics
        let (total_orders, unique_customers, repeat_rate) = self.compute_basics(&items);
        let gross_revenue = items.iter().map(|i| i.revenue_cents()).sum::<i64>();
        let aov = if total_orders > 0 { gross_revenue / total_orders as i64 } else { 0 };

        // Time analytics
        let revenue_by_day = self.compute_revenue_by_day(&items);
        let ma7_data = self.compute_moving_average(&revenue_by_day);

        // Product analytics
        let top_products_revenue = self.compute_top_products_by_revenue(&items);
        let top_products_qty = self.compute_top_products_by_quantity(&items);

        // Customer analytics
        let customer_segments = self.compute_customer_segments(&items);
        let top_customers = self.compute_top_customers(&items);

        // Anomalies
        let anomalies = self.compute_anomalies(&items);

        let compute_time_ms = compute_start.elapsed().as_millis() as u64;
        let total_time_ms = parse_time_ms + compute_time_ms;
        let rows_per_second = if total_time_ms > 0 {
            (items.len() as f64 / total_time_ms as f64) * 1000.0
        } else {
            0.0
        };

        let memory_estimate = self.estimate_memory(&items);

        let summary = Summary {
            total_orders,
            total_line_items: items.len(),
            gross_revenue_cents: gross_revenue,
            aov_cents: aov,
            unique_customers,
            repeat_customer_rate: repeat_rate,
            parse_time_ms,
            compute_time_ms,
            total_time_ms,
            rows_per_second,
            memory_estimate,
        };

        (summary, ma7_data, top_products_revenue, top_products_qty, customer_segments, top_customers, anomalies)
    }

    fn compute_basics(&self, items: &[LineItem]) -> (usize, usize, f64) {
        let unique_orders: std::collections::HashSet<_> = items.iter()
            .map(|i| &i.order_key)
            .collect();
        let total_orders = unique_orders.len();

        let customer_orders: AHashMap<&str, usize> = items.iter()
            .filter(|i| !i.customer_key.is_empty())
            .fold(AHashMap::new(), |mut acc, item| {
                *acc.entry(&item.customer_key).or_insert(0) += 1;
                acc
            });

        let unique_customers = customer_orders.len();
        let repeat_customers = customer_orders.values().filter(|&&count| count >= 2).count();
        let repeat_rate = if unique_customers > 0 {
            repeat_customers as f64 / unique_customers as f64
        } else {
            0.0
        };

        (total_orders, unique_customers, repeat_rate)
    }

    fn compute_revenue_by_day(&self, items: &[LineItem]) -> AHashMap<u32, (i64, usize)> {
        let mut day_map: AHashMap<u32, (i64, usize)> = AHashMap::new();

        for item in items {
            let entry = day_map.entry(item.date_key()).or_insert((0, 0));
            entry.0 += item.revenue_cents();
            entry.1 += 1;
        }

        day_map
    }

    fn compute_moving_average(&self, day_map: &AHashMap<u32, (i64, usize)>) -> Vec<DayData> {
        let mut days: Vec<_> = day_map.iter().collect();
        days.sort_by_key(|(k, _)| **k);

        let mut result = Vec::new();
        let mut window: Vec<i64> = Vec::new();

        for (date_key, (revenue, orders)) in days {
            window.push(*revenue);
            if window.len() > 7 {
                window.remove(0);
            }

            let ma7 = if window.is_empty() {
                0.0
            } else {
                window.iter().sum::<i64>() as f64 / window.len() as f64
            };

            let day_str = date_key_to_naive(*date_key)
                .map(|d| d.format("%Y-%m-%d").to_string())
                .unwrap_or_else(|| format!("{}", date_key));

            result.push(DayData {
                day: day_str,
                revenue_cents: *revenue,
                orders: *orders,
                ma7_cents: ma7,
            });
        }

        result
    }

    fn compute_top_products_by_revenue(&self, items: &[LineItem]) -> Vec<ProductRanking> {
        let mut product_map: AHashMap<&str, (i64, u32)> = AHashMap::new();

        for item in items {
            let entry = product_map.entry(&item.product_name).or_insert((0, 0));
            entry.0 += item.revenue_cents();
            entry.1 += item.quantity;
        }

        let mut products: Vec<_> = product_map.into_iter()
            .map(|(name, (revenue, qty))| ProductRanking {
                name: name.to_string(),
                revenue_cents: revenue,
                quantity: qty,
                velocity_per_day: 0.0, // Will compute if needed
            })
            .collect();

        products.par_sort_unstable_by_key(|p| -p.revenue_cents);
        products.truncate(10);
        products
    }

    fn compute_top_products_by_quantity(&self, items: &[LineItem]) -> Vec<ProductRanking> {
        let mut product_map: AHashMap<&str, (i64, u32)> = AHashMap::new();

        for item in items {
            let entry = product_map.entry(&item.product_name).or_insert((0, 0));
            entry.0 += item.revenue_cents();
            entry.1 += item.quantity;
        }

        let mut products: Vec<_> = product_map.into_iter()
            .map(|(name, (revenue, qty))| ProductRanking {
                name: name.to_string(),
                revenue_cents: revenue,
                quantity: qty,
                velocity_per_day: 0.0,
            })
            .collect();

        products.par_sort_unstable_by_key(|p| -(p.quantity as i64));
        products.truncate(10);
        products
    }

    fn compute_customer_segments(&self, items: &[LineItem]) -> Vec<CustomerSegment> {
        // Group by customer
        let mut customer_data: AHashMap<&str, (usize, i64, i32)> = AHashMap::new();
        let today = Utc::now().date_naive();

        for item in items {
            if item.customer_key.is_empty() {
                continue;
            }
            let entry = customer_data.entry(&item.customer_key).or_insert((0, 0, i32::MAX));
            entry.0 += 1; // frequency
            entry.1 += item.revenue_cents(); // monetary
            if let Some(date) = date_key_to_naive(item.date_key()) {
                let days_since = (today - date).num_days() as i32;
                entry.2 = entry.2.min(days_since); // recency (min = most recent)
            }
        }

        let customers: Vec<_> = customer_data.values().collect();
        if customers.is_empty() {
            return vec![
                CustomerSegment { segment: "VIP".to_string(), count: 0 },
                CustomerSegment { segment: "Loyal".to_string(), count: 0 },
                CustomerSegment { segment: "New".to_string(), count: 0 },
                CustomerSegment { segment: "At Risk".to_string(), count: 0 },
                CustomerSegment { segment: "Lost".to_string(), count: 0 },
            ];
        }

        // Compute percentiles
        let mut frequencies: Vec<usize> = customers.iter().map(|(f, _, _)| *f).collect();
        frequencies.par_sort_unstable();
        let freq_p75 = frequencies[frequencies.len() * 3 / 4];

        let mut monetary: Vec<i64> = customers.iter().map(|(_, m, _)| *m).collect();
        monetary.par_sort_unstable();
        let mon_p75 = monetary[monetary.len() * 3 / 4];

        let mut recencies: Vec<i32> = customers.iter().map(|(_, _, r)| *r).collect();
        recencies.par_sort_unstable();
        let rec_p25 = recencies[recencies.len() / 4];

        let mut segments = HashMap::new();
        segments.insert("VIP", 0);
        segments.insert("Loyal", 0);
        segments.insert("New", 0);
        segments.insert("At Risk", 0);
        segments.insert("Lost", 0);

        for (freq, mon, rec) in customers {
            let segment = if *freq >= freq_p75 && *mon >= mon_p75 && *rec <= rec_p25 {
                "VIP"
            } else if *freq >= 2 && *rec <= 90 {
                "Loyal"
            } else if *rec <= 30 {
                "New"
            } else if *rec <= 180 {
                "At Risk"
            } else {
                "Lost"
            };
            *segments.get_mut(segment).unwrap() += 1;
        }

        vec![
            CustomerSegment { segment: "VIP".to_string(), count: segments["VIP"] },
            CustomerSegment { segment: "Loyal".to_string(), count: segments["Loyal"] },
            CustomerSegment { segment: "New".to_string(), count: segments["New"] },
            CustomerSegment { segment: "At Risk".to_string(), count: segments["At Risk"] },
            CustomerSegment { segment: "Lost".to_string(), count: segments["Lost"] },
        ]
    }

    fn compute_top_customers(&self, items: &[LineItem]) -> Vec<TopCustomer> {
        let mut customer_map: AHashMap<&str, (usize, i64, i32)> = AHashMap::new();
        let today = Utc::now().date_naive();

        for item in items {
            if item.customer_key.is_empty() {
                continue;
            }
            let entry = customer_map.entry(&item.customer_key).or_insert((0, 0, i32::MAX));
            entry.0 += 1;
            entry.1 += item.revenue_cents();
            if let Some(date) = date_key_to_naive(item.date_key()) {
                let days_since = (today - date).num_days() as i32;
                entry.2 = entry.2.min(days_since);
            }
        }

        let mut customers: Vec<_> = customer_map.into_iter()
            .map(|(key, (orders, spent, recency))| TopCustomer {
                customer_key: key.to_string(),
                orders,
                total_spent_cents: spent,
                recency_days: recency,
            })
            .collect();

        customers.par_sort_unstable_by_key(|c| -c.total_spent_cents);
        customers.truncate(10);
        customers
    }

    fn compute_anomalies(&self, items: &[LineItem]) -> AnomalyReport {
        let mut suspicious = Vec::new();
        let mut missing_emails = 0;
        let mut negative_values = 0;
        let total_items = items.len();

        // Compute percentiles for anomaly detection
        let quantities: Vec<u32> = items.iter().map(|i| i.quantity).collect();
        let mut qty_sorted = quantities.clone();
        qty_sorted.par_sort_unstable();
        let qty_p99 = if qty_sorted.is_empty() { 0 } else { qty_sorted[qty_sorted.len() * 99 / 100] };

        let revenues: Vec<i64> = items.iter().map(|i| i.revenue_cents()).collect();
        let mut rev_sorted = revenues.clone();
        rev_sorted.par_sort_unstable();
        let median_revenue = if rev_sorted.is_empty() { 0 } else { rev_sorted[rev_sorted.len() / 2] };

        for item in items {
            if item.customer_key.is_empty() {
                missing_emails += 1;
            }
            if item.revenue_cents() < 0 {
                negative_values += 1;
            }

            // High quantity anomaly
            if item.quantity > qty_p99 && qty_p99 > 0 {
                suspicious.push(Anomaly {
                    order_key: item.order_key.clone(),
                    reason: "Very high quantity".to_string(),
                    value: format!("{} units (P99: {})", item.quantity, qty_p99),
                });
            }

            // High value anomaly
            if median_revenue > 0 && item.revenue_cents() > median_revenue * 10 {
                suspicious.push(Anomaly {
                    order_key: item.order_key.clone(),
                    reason: "Unusually high order value".to_string(),
                    value: format!("${:.2} (median: ${:.2})", 
                        item.revenue_cents() as f64 / 100.0,
                        median_revenue as f64 / 100.0),
                });
            }
        }

        suspicious.truncate(20); // Limit to top 20

        let missing_emails_pct = if total_items > 0 {
            (missing_emails as f64 / total_items as f64) * 100.0
        } else {
            0.0
        };

        let negative_values_pct = if total_items > 0 {
            (negative_values as f64 / total_items as f64) * 100.0
        } else {
            0.0
        };

        AnomalyReport {
            suspicious_orders: suspicious,
            data_health: DataHealth {
                missing_emails_pct,
                negative_values_pct,
                currency_failures_pct: 0.0, // Would need to track during parsing
                duplicate_rows_estimate: 0, // Would need to track during parsing
            },
        }
    }

    fn estimate_memory(&self, items: &[LineItem]) -> MemoryEstimate {
        let unique_orders: std::collections::HashSet<_> = items.iter()
            .map(|i| &i.order_key)
            .collect();
        let unique_customers: std::collections::HashSet<_> = items.iter()
            .filter(|i| !i.customer_key.is_empty())
            .map(|i| &i.customer_key)
            .collect();
        let unique_products: std::collections::HashSet<_> = items.iter()
            .map(|i| &i.product_name)
            .collect();

        // Rough estimate: strings + structs
        let estimated_bytes = items.len() * std::mem::size_of::<LineItem>()
            + unique_orders.len() * 50 // avg order key size
            + unique_customers.len() * 30 // avg email size
            + unique_products.len() * 40; // avg product name size

        MemoryEstimate {
            unique_orders: unique_orders.len(),
            unique_customers: unique_customers.len(),
            unique_products: unique_products.len(),
            estimated_bytes,
        }
    }
}
